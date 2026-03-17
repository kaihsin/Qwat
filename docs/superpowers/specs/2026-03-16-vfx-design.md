# VFX System Design

**Date:** 2026-03-16
**RFC:** 008-polish-content (VFX slice)
**Status:** Approved

---

## Motivation

Add visual polish to Qwat via a GPU particle system (`bevy_hanabi`). Five effects are in scope: muzzle flash, projectile trail, hit impact, ability VFX (biotic field + tactical visor), and death ragdoll. All are triggered through a single `VfxEvent` message so callers never touch hanabi directly.

---

## Architecture

### New module: `src/vfx/`

```
src/vfx/
├── mod.rs        — VfxPlugin, VfxEvent message, system registration
├── effects.rs    — hanabi EffectAsset definitions, VfxAssets resource
└── ragdoll.rs    — death ragdoll: joint decomposition + physics handoff
```

### VfxEvent

```rust
pub enum VfxEvent {
    MuzzleFlash     { origin: Vec3, direction: Vec3 },
    HitImpact       { position: Vec3 },
    ProjectileTrail { entity: Entity },
    AbilityActivate { kind: AbilityVfxKind, position: Vec3 },
    Death           { entity: Entity },
}

pub enum AbilityVfxKind { BioticField, TacticalVisor }
```

`VfxEvent` is a Bevy message (same pattern as `DamageEvent`). All callers write events; `spawn_vfx` reads and spawns. No caller touches hanabi directly. `app.add_message::<VfxEvent>()` is registered in `VfxPlugin::build`.

### VfxAssets resource

Pre-built `Handle<EffectAsset>` for each effect, initialized in `VfxPlugin::build`. Hanabi effect graphs are built once at startup, not per-spawn.

---

## Individual Effects

### Muzzle Flash
- ~20 bright yellow-orange particles from weapon origin
- Tight cone spread along fire direction
- 0.05s lifetime, no loop
- One `ParticleEffect` entity per shot, auto-despawned when effect finishes

### Hit Impact
- ~30 red-orange spark particles at hit position
- Hemisphere scatter, 0.3s lifetime, no loop
- `VfxEvent::HitImpact { position }` is emitted directly from the two hit callsites:
  - `move_projectiles` in `projectile.rs`: position computed from collision point
  - `fire_hitscan` in `hitscan.rs`: position computed from raycast hit distance
- `DamageEvent` is **not** modified — hit position is available at the callsites without piggybacking on the damage message

### Projectile Trail
- Looping `ParticleEffect` component inserted onto the projectile entity by `spawn_vfx`
- ~15 active white/blue particles emitting backward along velocity
- Cleaned up automatically when the projectile entity despawns
- Emitted as `VfxEvent::ProjectileTrail { entity }` from both `fire_hitscan` and `bot_attack` at projectile spawn time; `spawn_vfx` looks up the entity and calls `commands.entity(entity).insert(ParticleEffect {...})`
- Both callsites must capture the spawned entity ID before emitting: `let projectile_entity = commands.spawn((...)).id();` then `vfx_writer.write(VfxEvent::ProjectileTrail { entity: projectile_entity });`

### Biotic Field Glow
- Looping ring of ~40 green particles spawned at the field's world position
- `VfxEvent::AbilityActivate { kind: BioticField, position }` carries the position; `spawn_vfx` spawns a new `ParticleEffect` entity at that position (not a child, since the event carries no entity handle)
- The biotic field is a static disc so no following is needed; the glow entity carries its own `DespawnAfter` timer matching the field duration

### Tactical Visor Pulse
- Radial burst of ~50 cyan particles around the player camera origin
- 0.5s lifetime, no loop
- Fires on ability activation

### Death Ragdoll
- Ragdoll applies only to **non-player entities** (bot corpses). The player entity is excluded because the existing respawn system in `game/mod.rs` (`track_deaths` + `tick_respawning`) already owns the player death lifecycle and must keep the entity alive through respawn.
- On `VfxEvent::Death { entity }`: if the entity does **not** have the `Player` component:
  - Switch `LockedAxes` to allow rotation (fully dynamic)
  - Apply a random directional impulse for tumble
  - Attach `DespawnAfter(Timer::from_seconds(6.0, TimerMode::Once))` — long enough for the ragdoll to be visually satisfying; by the time `tick_despawn` fires, `tick_respawning` will have already moved the entity underground (`y = -100.0`) so it is no longer visible
- `DespawnAfter` is defined in `src/game/mod.rs` (shared utility, not in `ragdoll.rs`) so `tick_despawn` can be registered in `GamePlugin`
- No new joint constraints needed — avian3d handles tumble automatically once rotation is unlocked

---

## Systems & Ordering

All systems run in `Update`:

```
fire_hitscan     → writes VfxEvent::MuzzleFlash, VfxEvent::HitImpact, VfxEvent::ProjectileTrail
bot_attack       → writes VfxEvent::ProjectileTrail
move_projectiles → writes VfxEvent::HitImpact
use_abilities    → writes VfxEvent::AbilityActivate (biotic field + tactical visor branches)
death_to_vfx     → reads DeathEvent, writes VfxEvent::Death

spawn_vfx        → reads all VfxEvent, spawns/inserts ParticleEffect entities
tick_despawn     → ticks DespawnAfter timers, despawns finished entities (in GamePlugin)
```

`spawn_vfx` is ordered `.after()` all writer systems. `death_to_vfx` and the existing `track_deaths` system in `GamePlugin` both read `DeathEvent` independently in the same frame — Bevy messages support multiple readers, so ordering between them is not significant. `VfxAssets` is initialized via `add_systems(Startup, setup_vfx_assets)` registered in `VfxPlugin::build` (same pattern as `setup_projectile_assets` and `setup_biotic_field_assets`).

All `Update` systems (`spawn_vfx`, `death_to_vfx`, `tick_despawn`) must be guarded with `.run_if(in_state(AppState::InGame))`, matching the convention used in `WeaponsPlugin` and `GamePlugin`.

`use_abilities` requires a `MessageWriter<VfxEvent>` added to its parameter list. The two emission callsites within `use_abilities` are:
1. Biotic field branch (E): emit `VfxEvent::AbilityActivate { kind: BioticField, position: land }` after `hero.abilities.e.activate()`
2. Tactical visor branch (Q): emit `VfxEvent::AbilityActivate { kind: TacticalVisor, position: cam_pos }` after `hero.abilities.ult.activate()`

---

## Dependency Changes

### `Cargo.toml`
Add `bevy_hanabi = "0.18"`.

### `src/main.rs`
Register `VfxPlugin` alongside existing plugins.

No changes to `DamageEvent` — hit position is read directly at the callsites in `fire_hitscan` and `move_projectiles`.

---

## Testing

No automated tests (VFX is render-world only). Verification is by:

1. **Compile-time**: `spawn_vfx` exhaustively matches all `VfxEvent` variants — compiler enforces no variant is silently skipped
2. **Manual smoke test checklist**:
   - [ ] Fire weapon → muzzle flash appears and vanishes within ~3 frames at 60fps
   - [ ] Bullet in flight → trail visible behind projectile
   - [ ] Hit enemy → spark burst at contact point
   - [ ] Place biotic field → green particle ring appears and despawns with field
   - [ ] Activate tactical visor → cyan pulse around camera
   - [ ] Kill enemy → body tumbles and despawns after ~3s
3. **No regression**: existing `DamageEvent` consumers unaffected by additive `hit_position` field

---

## Out of Scope

- Sprint VFX (sprint may become a global ability for all heroes later)
- Death dissolve shader
- Ability VFX for heroes not yet implemented (Medic, Phantom, Blaze)
- LOD or culling for distant VFX (deferred to performance pass)
