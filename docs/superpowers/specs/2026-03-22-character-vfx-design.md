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

| System | Responsibility |
|---|---|
| `accumulate_damage` | Reads `DamageEvent` each frame. Upserts into `DmgAccumulator`: adds `amount`, resets `timer` to `0.5`, updates `world_pos`, ORs `is_headshot`. |
| `tick_damage_numbers` | Decrements `timer` by `dt`. Removes entries where `timer <= 0`. |
| `draw_damage_numbers` | Runs in egui pass. Projects `world_pos` to screen. Draws animated number. |

### Animation

- **Y offset:** `(0.5 - timer) * 40.0` px upward — floats as it ages.
- **Alpha:** `(timer / 0.2).min(1.0)` — fades over the last 0.2 s of the window.
- **Color:** white (`255, 255, 255`) for body hits; gold (`255, 215, 0`) for any headshot in the window.
- **Text:** rounded integer, e.g. `"47"`. Bold, large font.

### `DamageEvent` change

Add `is_headshot: bool` to the existing `DamageEvent` struct in `src/weapons/damage.rs`. All existing writers (bot firing, etc.) pass `false`. Only projectile head-zone hits pass `true`.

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

Each bot spawn gets a head child entity. Geometry: `Collider::sphere(0.25)` at `y = 0.9` (near the top of the `Capsule3d::new(0.4, 1.0)` body):

```rust
commands.spawn((/* bot bundle */))
    .with_child((
        Collider::sphere(0.25),
        Transform::from_xyz(0.0, 0.9, 0.0),
        HeadZone,
    ));
```

### Projectile Hit Logic (`src/weapons/projectile.rs`)

`move_projectiles` gains two additional queries:

- `head_zones: Query<&ChildOf, With<HeadZone>>`
- existing `has_health: Query<(), With<Health>>`

Hit resolution order:

1. Hit entity has `HeadZone` → resolve parent via `ChildOf` → emit `DamageEvent { target: parent, amount: base * 1.5, is_headshot: true }`.
2. Hit entity has `Health` → emit `DamageEvent { target: entity, amount: base, is_headshot: false }`.
3. Otherwise → geometry hit, despawn projectile, no damage.

The headshot multiplier (`1.5`) is a constant in `projectile.rs` — not per-hero.

### Hit Marker (`src/ui/mod.rs`)

Existing `HitMarker` flash: read `DamageEvent.is_headshot` to flash the crosshair **gold** instead of white on a headshot confirmation.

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

All three existing roster constants (`SOLDIER`, `BREACHER`, `PHANTOM`) set `model_path: None` until art is ready.

### `HeroModelAssets` Resource (`src/heroes/mod.rs`)

```rust
#[derive(Resource, Default)]
pub struct HeroModelAssets(pub HashMap<&'static str, Handle<Scene>>);
```

Loaded at `Startup` by `load_hero_models`: iterates the roster, calls `asset_server.load(path)` for each `Some(path)`, stores the handle. Handles remain unresolved until the `.glb` file exists — no crash, no special handling needed.

### Bot Spawner (`src/ai/bot.rs`)

After spawning the bot, attach a `SceneRoot` child if a handle exists:

```rust
if let Some(path) = hero_def.model_path {
    if let Some(handle) = hero_model_assets.0.get(path) {
        commands.entity(bot_entity).with_child((
            SceneRoot(handle.clone()),
            Transform::IDENTITY,
        ));
    }
}
// Capsule mesh stays as fallback — no change needed when no model.
```

### Player Spawner (`src/player/controller.rs`)

Same pattern: after spawning the player entity, check `HeroModelAssets` for the selected hero's `model_path` and attach a `SceneRoot` child if a handle exists.

### Separation of concerns

Hitbox geometry (capsule + `HeadZone` child) is **always** the physics source of truth. The `SceneRoot` child is purely cosmetic. When real art ships, the capsule mesh can be hidden or removed in a follow-up.

---

## Files Changed

| File | Change |
|---|---|
| `src/weapons/damage.rs` | Add `HeadZone` component; add `is_headshot: bool` to `DamageEvent` |
| `src/weapons/projectile.rs` | Head zone detection + 1.5× multiplier in `move_projectiles` |
| `src/vfx/damage_numbers.rs` | New file — `DmgAccumulator`, all three systems |
| `src/vfx/mod.rs` | Register `damage_numbers` module + systems |
| `src/ui/mod.rs` | Gold crosshair flash on headshot; `draw_damage_numbers` egui call |
| `src/heroes/definition.rs` | Add `model_path: Option<&'static str>` to `HeroDefinition` |
| `src/heroes/mod.rs` | `HeroModelAssets` resource + `load_hero_models` startup system |
| `src/heroes/roster/*.rs` | Set `model_path: None` on all three hero constants |
| `src/ai/bot.rs` | `HeadZone` child spawn; `SceneRoot` child if model loaded |
| `src/player/controller.rs` | `SceneRoot` child if model loaded for player hero |

---

## Out of Scope

- Audio on headshot (separate RFC).
- Shield/armor zone (separate RFC).
- Actual hero art assets — placeholder paths only.
- Damage number screen shake or scale pop animation.
