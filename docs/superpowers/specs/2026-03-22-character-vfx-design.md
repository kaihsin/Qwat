---
title: Character VFX — Damage Numbers, Hitboxes, Hero Models
status: Draft
date: 2026-03-22
project: Qwat (Bevy 0.18 FPS)
scope: Damage number pop-ups, head/body hitbox split, per-hero model asset slots
---

# Character VFX Design

## Overview

Three focused improvements to character feedback and visual identity:

1. **Damage numbers** — cumulated pop-up numbers above enemies on hit (Apex/Deadlock style).
2. **Head/body hitboxes** — split the single capsule collider into body + head zones; headshots deal 1.5× damage.
3. **Hero model slots** — wire up per-hero glTF asset loading now; capsule fallback until art is ready.

---

## Architecture Notes

**`MessageReader` fan-out:** Bevy 0.18's `bevy::ecs::message::MessageReader` gives each registered reader its own independent view of the message queue — multiple systems can read the same message type in the same frame without consuming each other's events. This is confirmed by the existing pattern: `apply_damage_system`, `tick_hit_marker`, and `tick_hit_indicators` all hold `MessageReader<DamageEvent>` and run concurrently without missing events. `accumulate_damage` follows this same pattern.

**avian3d child collider identity:** `SpatialQuery::cast_shape` returns `ShapeHitData { entity, .. }` where `entity` is the entity that owns the `Collider` component — not the parent rigid body. Child entities with `Collider` but no `RigidBody` attach their shape to the parent body's compound shape, but the hit `entity` field still refers to the child. This means querying `With<HeadZone>` on the hit entity is correct. Verify this with a quick integration test during implementation if uncertain.

**Child entity despawn:** `despawn_game_world` (`src/game/mod.rs:194`) uses bare `despawn()` which does not despawn children. All child entities spawned as part of the game world **must** carry `GameWorld` themselves to be cleaned up correctly.

---

## 1. Damage Numbers

### Data Model

New file: `src/vfx/damage_numbers.rs`.

```rust
pub struct DmgEntry {
    pub total: f32,
    pub timer: f32,       // counts down from 0.5 s; reset on each new hit
    pub world_pos: Vec3,  // updated each hit
    pub is_headshot: bool,// true if any hit in the window was a headshot
}

#[derive(Resource, Default)]
pub struct DmgAccumulator(pub HashMap<Entity, DmgEntry>);
```

### Systems

| System | Responsibility | Schedule |
|---|---|---|
| `reset_dmg_accumulator` | Clears `DmgAccumulator` on game start to prevent stale entity-ID collisions across sessions. | `OnEnter(AppState::InGame)` |
| `accumulate_damage` | Reads `DamageEvent`, upserts into `DmgAccumulator`: adds `amount`, resets `timer` to `0.5`, updates `world_pos`, ORs `is_headshot`. | `Update / InGame` |
| `tick_damage_numbers` | Decrements `timer` by `dt`. Removes entries where `timer <= 0`. | `Update / InGame`, after `accumulate_damage` |
| `draw_damage_numbers` | Egui pass: projects `world_pos` to screen, draws animated number. | `EguiPrimaryContextPass` |

`accumulate_damage` and `tick_damage_numbers` are ordered explicitly (`.chain()` or `.after()`). `draw_damage_numbers` runs in `EguiPrimaryContextPass` alongside the existing `draw_hud`, as a separate system.

`draw_damage_numbers` requires: `Res<DmgAccumulator>`, `EguiContexts`, `Query<(&Camera, &GlobalTransform), With<PlayerCamera>>` — same camera query pattern as `draw_hud`.

### Animation

- **Y offset:** `(0.5 - timer) * 40.0` px upward — floats as it ages.
- **Alpha:** `(timer / 0.2).min(1.0)` — fades over the last 0.2 s of the window.
- **Color:** white (`255, 255, 255`) for body hits; gold (`255, 215, 0`) for any headshot in the window.
- **Text:** rounded integer, e.g. `"47"`. Bold, large font.

### `DamageEvent` change

Add `is_headshot: bool` to the existing `DamageEvent` struct in `src/weapons/damage.rs`. All existing writers pass `false`; only projectile head-zone hits pass `true`.

---

## 2. Head/Body Hitboxes

### New Component

In `src/weapons/damage.rs`:

```rust
#[derive(Component)]
pub struct HeadZone;
```

No `Health`, no mesh — purely a physics trigger for hit classification.

### Bot Spawning (`src/ai/bot.rs`)

Each bot spawn gets a head child entity tagged with `GameWorld` (required for cleanup — see architecture note):

```rust
commands.spawn((/* bot bundle with GameWorld */))
    .with_child((
        Collider::sphere(0.25),
        Transform::from_xyz(0.0, 0.9, 0.0),
        HeadZone,
        GameWorld,   // ← required: despawn_game_world uses bare despawn()
    ));
```

**Geometry rationale:** `Collider::capsule(0.4, 1.0)` — radius `0.4`, cylindrical segment length `1.0`, total height `1.8` m. The capsule's center is at `y = 0`, so the top of the cylindrical segment is at `y = 0.5`, and the top hemisphere apex is at `y = 0.9`. Placing the head sphere center at `y = 0.9` with radius `0.25` puts it just above the body capsule's top — anatomically correct, no overlap with the body hitbox.

### Projectile Hit Logic (`src/weapons/projectile.rs`)

`move_projectiles` gains two additional queries:

- `head_zones: Query<&ChildOf, With<HeadZone>>`
- existing `has_health: Query<(), With<Health>>`

Hit resolution order:

1. Hit entity has `HeadZone` → resolve parent via `ChildOf` → emit `DamageEvent { target: parent, amount: base * 1.5, is_headshot: true, source }`.
2. Hit entity has `Health` → emit `DamageEvent { target: entity, amount: base, is_headshot: false, source }`.
3. Otherwise → geometry hit, despawn projectile, no damage.

The headshot multiplier (`1.5`) is a constant in `projectile.rs` — not per-hero.

### Hit Marker (`src/ui/mod.rs`)

Extend `tick_hit_marker` to read `is_headshot` from `DamageEvent`: flash the crosshair **gold** instead of white when `is_headshot` is true.

---

## 3. Hero Model Asset Slots

### `HeroDefinition` (`src/heroes/definition.rs`)

Add one field:

```rust
pub struct HeroDefinition {
    // ... existing fields ...
    /// glTF scene path, e.g. `"models/heroes/soldier.glb#Scene0"`.
    /// `None` = use capsule placeholder.
    pub model_path: Option<&'static str>,
}
```

**Breaking change:** `HeroDefinition` is used as `pub static` struct literals in all three roster files. Adding this field requires updating `SOLDIER`, `BREACHER`, and `PHANTOM` simultaneously. Set `model_path: None` on all three. The compiler will catch any missed site.

### `HeroModelAssets` Resource (`src/heroes/mod.rs`)

```rust
#[derive(Resource, Default)]
pub struct HeroModelAssets(pub HashMap<&'static str, Handle<Scene>>);
```

Loaded at `Startup` by `load_hero_models`: iterates the roster, calls `asset_server.load(path)` for each `Some(path)`, stores the handle keyed on the path `&'static str`. Handles remain unresolved until the `.glb` file exists — no crash, no special handling needed.

### Bot Spawner (`src/ai/bot.rs`)

After spawning the bot, attach a `SceneRoot` child if a handle exists. The child must carry `GameWorld` for cleanup:

```rust
if let Some(path) = hero_def.model_path {
    if let Some(handle) = hero_model_assets.0.get(path) {
        commands.entity(bot_entity).with_child((
            SceneRoot(handle.clone()),
            Transform::IDENTITY,
            GameWorld,   // ← required for despawn cleanup
        ));
    }
}
// Capsule mesh stays on bot entity as visual fallback — no change when no model.
```

### Player Spawner (`src/player/controller.rs`)

Same pattern: after spawning the player entity, check `HeroModelAssets` for the selected hero's `model_path` and attach a `SceneRoot` + `GameWorld` child if a handle exists.

### Separation of concerns

Hitbox geometry (capsule + `HeadZone` child) is always the physics source of truth. The `SceneRoot` child is purely cosmetic. When real art ships, the capsule mesh can be hidden or removed in a follow-up pass.

---

## Files Changed

| File | Change |
|---|---|
| `src/weapons/damage.rs` | Add `HeadZone` component; add `is_headshot: bool` to `DamageEvent` |
| `src/weapons/projectile.rs` | Head zone detection + 1.5× multiplier in `move_projectiles` |
| `src/vfx/damage_numbers.rs` | New file — `DmgAccumulator`, `accumulate_damage`, `tick_damage_numbers`, `draw_damage_numbers` |
| `src/vfx/mod.rs` | Register `damage_numbers` module + systems |
| `src/ui/mod.rs` | Gold crosshair flash on headshot in `tick_hit_marker`; register `draw_damage_numbers` in `EguiPrimaryContextPass` |
| `src/heroes/definition.rs` | Add `model_path: Option<&'static str>` to `HeroDefinition` (breaking — all statics must be updated) |
| `src/heroes/mod.rs` | `HeroModelAssets` resource + `load_hero_models` startup system |
| `src/heroes/roster/soldier.rs` | Set `model_path: None` |
| `src/heroes/roster/breacher.rs` | Set `model_path: None` |
| `src/heroes/roster/phantom.rs` | Set `model_path: None` |
| `src/ai/bot.rs` | `HeadZone` child spawn (with `GameWorld`); `SceneRoot` child if model loaded (with `GameWorld`) |
| `src/player/controller.rs` | `SceneRoot` child if model loaded for player hero (with `GameWorld`) |

---

## Out of Scope

- Audio on headshot (separate RFC).
- Shield/armor zone (separate RFC).
- Actual hero art assets — placeholder paths only.
- Damage number screen shake or scale pop animation.
- Removing or hiding the capsule mesh fallback once a real model loads.
- **Hitscan headshot detection** — hitscan weapons use a direct ray cast against the body capsule only. `HeadZone` classification applies to projectile weapons only. Hitscan headshots always emit `is_headshot: false`.
