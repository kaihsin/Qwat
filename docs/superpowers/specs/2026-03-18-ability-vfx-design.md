# Ability VFX Design

**Date:** 2026-03-18
**Project:** Qwat (Bevy 0.18 FPS)
**Scope:** Per-ability VFX for all three heroes — Soldier, Breacher, Phantom

---

## Overview

Upgrade every hero ability with two layers of VFX:
1. **Persistent communicative indicators** — WGSL shader materials on world geometry that visualize gameplay information (blast radius, charge path, holographic decoys)
2. **Action-moment particles** — bevy_hanabi effects for activation bursts, trails, and ambient ambiance

All shaders use empty `AsBindGroup` structs and read time from `globals.time` (Bevy 0.18 constraint; `#[uniform]` fields cause a storage/uniform mismatch crash and must not be used). Shader assets live under `assets/shaders/` to match existing project convention.

---

## Per-Ability VFX Breakdown

### Soldier — Biotic Field (E)

| Layer | Description |
|---|---|
| Particles | Gold-green mist rising from the field disc; attached as a child `ParticleEffect` entity, despawned recursively when `tick_biotic_fields` calls `commands.entity(disc).despawn()` |
| Shader | Pulsing gold-green border ring on the ground plane using `BioticFieldRingMaterial` (new; `assets/shaders/biotic_field_ring.wgsl`) |

The disc entity spawned by `use_e_soldier` gains two children via `.with_children(...)`:
- A flat ring mesh (`Annulus` or a custom flat quad) with `BioticFieldRingMaterial` and a radius that matches `biotic_field_radius` — set explicitly on the mesh geometry, not derived from parent Transform scale
- A `ParticleEffect` using the `biotic_field_mist` hanabi effect

Both children are recursively despawned when the parent disc is despawned by `tick_biotic_fields`.

### Soldier — Tactical Visor (Q)

| Layer | Description |
|---|---|
| Activation burst | Amber radial shockwave on activation |

`VfxEvent::AbilityActivate { kind: AbilityVfxKind::TacticalVisor, position }` already fires on activation. The `spawn_vfx` handler for `TacticalVisor` is enhanced to spawn a larger burst effect. Continuous ambient loop is out of scope for this iteration.

### Breacher — Proximity Mine (E)

| Layer | Description |
|---|---|
| Shader | Ground danger ring: animated red ring at `mine_radius` (1.5 m), using `MineRadiusMaterial` (`assets/shaders/mine_radius.wgsl`) |
| Particles | Idle red sparks while armed |
| Detonation | Explosion burst + shockwave ring on trigger |

The mine entity spawns two children via `.with_children(...)` immediately after creation:
- A flat ring mesh with `MineRadiusMaterial`, radius set to `mine_radius` on the mesh geometry
- A `ParticleEffect` using the `mine_idle_sparks` hanabi effect

On detonation, `tick_proximity_mines` sends:
```rust
VfxEvent::AbilityActivate {
    kind: AbilityVfxKind::MineDetonate,
    position: mine_translation,
}
```

### Breacher — Kinetic Charge (Q)

| Layer | Description |
|---|---|
| Shader | `ChargeIndicatorMaterial` (`assets/shaders/charge_indicator.wgsl`) — floor arc showing charge distance and direction; shown only when ability is ready (no `KineticCharge` component present and cooldown == 0) |
| Particles | Blue-white speed trail during the dash |

A single child entity carrying `ChargeIndicatorMaterial` is spawned in `spawn_player` only when the selected hero is Breacher (checked via `if let HeroAbilityKit::Breacher { .. } = def.kit`). The entity starts with `Visibility::Hidden`.

`tick_charge_indicator` (new system, `Update`, `InGame` only) reads `KineticCharge` presence and Breacher E cooldown:
- If ability is ready and no charge is active → `Visibility::Inherited` (visible)
- Otherwise → `Visibility::Hidden`

On charge fire, `use_q_breacher` sends:
```rust
VfxEvent::AbilityActivate {
    kind: AbilityVfxKind::KineticChargeDash { direction: charge_dir },
    position: player_translation,
}
```

`spawn_vfx` spawns the `charge_trail` hanabi effect at `position`, oriented by `direction`.

### Phantom — Decoy (E)

| Layer | Description |
|---|---|
| Shader | `HologramMaterial` (`assets/shaders/hologram.wgsl`) — scanline + opacity flicker — replaces `StandardMaterial` on the decoy mesh |
| Particles | Blue ghost trail as a child `ParticleEffect` entity |

`spawn_decoy` (inside `use_e_phantom`) creates the decoy mesh with `HologramMaterial` instead of `StandardMaterial` and attaches a `decoy_trail` hanabi child via `.with_children(...)`. Both are despawned when the parent decoy entity is despawned by `tick_decoys`.

### Phantom — Thermal Sight (Q)

| Layer | Description |
|---|---|
| Activation pulse | Cyan radial shockwave burst |
| Material swap | Existing `ThermalHighlight` mechanism swaps enemy bot materials to a high-emissive variant — boost the emissive value for more visual impact |

`use_q_phantom` sends:
```rust
VfxEvent::AbilityActivate {
    kind: AbilityVfxKind::ThermalSightActivate,
    position: player_translation,
}
```

`spawn_vfx` spawns the `thermal_pulse` hanabi effect.

---

## Architecture

### New WGSL Shaders (4 files)

All shaders: empty `AsBindGroup` struct + `globals.time` from `bevy_pbr::mesh_view_bindings`. Located under `assets/shaders/`.

| File | Material Struct | Purpose |
|---|---|---|
| `assets/shaders/biotic_field_ring.wgsl` | `BioticFieldRingMaterial` | Pulsing gold-green ring at biotic field radius |
| `assets/shaders/mine_radius.wgsl` | `MineRadiusMaterial` | Animated red danger ring at mine blast radius |
| `assets/shaders/charge_indicator.wgsl` | `ChargeIndicatorMaterial` | Floor arc showing Kinetic Charge distance/direction |
| `assets/shaders/hologram.wgsl` | `HologramMaterial` | Scanline opacity flicker for decoy mesh |

### New Hanabi Effects (6)

Added to `src/vfx/effects.rs` alongside existing effects:

| Constant | Effect | Trigger |
|---|---|---|
| `biotic_field_mist` | Gold-green rising mist particles | Biotic Field spawn (child entity) |
| `mine_idle_sparks` | Red sparks while mine is armed | Mine spawn (child entity) |
| `mine_explosion` | Explosion burst + shockwave | MineDetonate VfxEvent |
| `charge_trail` | Blue-white speed streak | KineticChargeDash VfxEvent |
| `decoy_trail` | Blue ghost trail behind decoy | Decoy spawn (child entity) |
| `thermal_pulse` | Cyan radial activation wave | ThermalSightActivate VfxEvent |

### New AbilityVfxKind Variants

The existing `VfxEvent::AbilityActivate { kind: AbilityVfxKind, position: Vec3 }` shape is preserved. New kind variants that need directional data carry it inside the variant; position always comes from the outer `VfxEvent::AbilityActivate::position` field.

```rust
pub enum AbilityVfxKind {
    BioticField { duration_secs: f32 },      // existing
    TacticalVisor,                            // existing
    MineDetonate,                             // new — position from outer field
    KineticChargeDash { direction: Vec3 },   // new — position + direction together
    ThermalSightActivate,                     // new — position from outer field
}
```

### New Systems

| System | Schedule | Purpose |
|---|---|---|
| `tick_charge_indicator` | `Update`, `InGame` | Toggle charge arc visibility based on Breacher cooldown/active state |

Mine and decoy VFX children are attached inline as helper function calls within `use_e_breacher` and `use_e_phantom` respectively — not as separate Bevy systems.

### Wiring

- `VfxPlugin` registers `MaterialPlugin` for all 4 new material types
- `VfxAssets` gains handles for the 6 new hanabi effects (loaded in `setup_vfx_assets`)
- `spawn_vfx` match arms added for `MineDetonate`, `KineticChargeDash`, `ThermalSightActivate`
- Charge indicator child spawned in `spawn_player` only when `def.kit` matches `HeroAbilityKit::Breacher { .. }`
- `tick_charge_indicator` added to the `Update` system set under `InGame`

---

## File Change Summary

| File | Change type |
|---|---|
| `assets/shaders/biotic_field_ring.wgsl` | New |
| `assets/shaders/mine_radius.wgsl` | New |
| `assets/shaders/charge_indicator.wgsl` | New |
| `assets/shaders/hologram.wgsl` | New |
| `src/vfx/effects.rs` | Add 6 hanabi effect constructors |
| `src/vfx/mod.rs` | Register 4 MaterialPlugins, expand AbilityVfxKind, expand spawn_vfx |
| `src/heroes/abilities.rs` | Biotic field/mine/decoy VFX children inline; tick_charge_indicator system |
| `src/player/controller.rs` | Spawn charge indicator child in spawn_player (Breacher only) |

---

## Constraints and Non-Goals

- No new third-party crates; bevy_hanabi + custom WGSL only
- Shaders must use empty `AsBindGroup` structs (Bevy 0.18 constraint)
- Shader assets go in `assets/shaders/` (existing project convention)
- No ambient looping particle effect for Tactical Visor in this iteration
- No audio — out of scope
- No network replication — single-player only
- Bot abilities do not get VFX indicators (bots don't use abilities)
