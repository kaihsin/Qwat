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
    MuzzleFlash { origin: Vec3, direction: Vec3 },
    HitImpact   { position: Vec3 },
    AbilityActivate { kind: AbilityVfxKind, position: Vec3 },
    Death       { entity: Entity },
}

pub enum AbilityVfxKind { BioticField, TacticalVisor }
```

`VfxEvent` is a Bevy message (same pattern as `DamageEvent`). All callers write events; `spawn_vfx` reads and spawns. No caller touches hanabi directly.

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
- Triggered by `DamageEvent` — requires `hit_position: Option<Vec3>` (see dependency change below)
- Skipped silently if `hit_position` is `None`

### Projectile Trail
- Looping `ParticleEffect` component added directly to the projectile entity at spawn
- ~15 active white/blue particles emitting backward along velocity
- Cleaned up automatically when the projectile entity despawns
- **Exception:** added directly at spawn in `fire_hitscan`, not via `VfxEvent`, since it must be parented to the projectile entity

### Biotic Field Glow
- Looping ring of ~40 green particles
- Attached as a child entity to the `BioticField` entity at field spawn
- Despawned with the field entity

### Tactical Visor Pulse
- Radial burst of ~50 cyan particles around the player camera origin
- 0.5s lifetime, no loop
- Fires on ability activation

### Death Ragdoll
- On `DeathEvent`: switch dead entity's `LockedAxes` to allow rotation (fully dynamic)
- Apply a random directional impulse to send the body tumbling
- Attach `DespawnAfter(Timer::from_seconds(3.0, TimerMode::Once))` for cleanup
- No new joint constraints needed — avian3d physics handles tumble automatically

---

## Systems & Ordering

All systems run in `Update`:

```
fire_hitscan        → writes VfxEvent::MuzzleFlash
apply_damage_system → writes VfxEvent::HitImpact (already writes DeathEvent)
use_abilities       → writes VfxEvent::AbilityActivate
death_to_vfx        → reads DeathEvent, writes VfxEvent::Death

spawn_vfx           → reads all VfxEvent, spawns ParticleEffect entities
tick_despawn        → ticks DespawnAfter timers, despawns finished entities
```

`spawn_vfx` is ordered `.after()` all writer systems. `tick_despawn` is a generic system reusable for ragdoll cleanup and any future timed despawns.

---

## Dependency Changes

### `DamageEvent` (`src/weapons/damage.rs`)
Add `pub hit_position: Option<Vec3>`.
- `hitscan.rs`: fill from raycast hit point
- `projectile.rs`: fill from collision position
- All existing consumers (`apply_damage_system`, HUD hit marker, kill feed) are unaffected — the field is additive

### `Cargo.toml`
Add `bevy_hanabi = "0.18"`.

---

## Testing

No automated tests (VFX is render-world only). Verification is by:

1. **Compile-time**: `spawn_vfx` exhaustively matches all `VfxEvent` variants — compiler enforces no variant is silently skipped
2. **Manual smoke test checklist**:
   - [ ] Fire weapon → muzzle flash appears and vanishes within ~1 frame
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
