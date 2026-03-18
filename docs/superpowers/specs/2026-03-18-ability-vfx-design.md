# Ability VFX Design

**Date:** 2026-03-18
**Project:** Qwat (Bevy 0.18 FPS)
**Scope:** Per-ability VFX for all three heroes — Soldier, Breacher, Phantom

---

## Overview

Upgrade every hero ability with two layers of VFX:
1. **Persistent communicative indicators** — WGSL shader materials on world geometry that visualize gameplay information (blast radius, charge path, holographic decoys)
2. **Action-moment particles** — bevy_hanabi effects for activation bursts, trails, and ambient ambiance

All shaders use empty `AsBindGroup` structs and read time from `globals.time` (Bevy 0.18 compatibility; avoids storage/uniform mismatch crash).

---

## Per-Ability VFX Breakdown

### Soldier — Biotic Field (E)

| Layer | Description |
|---|---|
| Particles | Gold-green mist rising from the field disc; continuous while active |
| Shader | Pulsing gold-green border ring on the ground plane; radius matches `biotic_field_radius` |

The disc entity spawned by `use_e_soldier` gains a child with `BioticFieldRingMaterial` (new shader). A hanabi `biotic_field_mist` emitter is also attached as a child and despawns with the disc via the existing `DespawnAfter` timer.

### Soldier — Tactical Visor (Q)

| Layer | Description |
|---|---|
| Particles | Amber radial shockwave burst on activation; continuous ambient amber energy particles while active |
| Existing | `tactical_visor_pulse` hanabi effect already exists — extend it for the ambient loop |

`VfxEvent::Ability(AbilityVfxKind::TacticalVisor)` already fires; enhance the spawned effect.

### Breacher — Proximity Mine (E)

| Layer | Description |
|---|---|
| Shader | Ground danger ring: animated red ring at `mine_radius` (1.5 m) using `mine_radius.wgsl` |
| Particles | Idle red sparks while armed |
| Detonation | Explosion burst + shockwave ring on trigger |

Mine entity spawns two children on creation: a flat ring mesh with `MineRadiusMaterial` and a hanabi `mine_idle_sparks` emitter. On detonation `tick_proximity_mines` sends `VfxEvent::Ability(AbilityVfxKind::MineDetonate { position })`.

### Breacher — Kinetic Charge (Q)

| Layer | Description |
|---|---|
| Shader | `charge_indicator.wgsl` — floor arc showing charge direction and distance; displayed when ability is ready (not on cooldown) |
| Particles | Blue-white speed trail behind the player during the dash |

A persistent child entity on the player carries `ChargeIndicatorMaterial`. It is shown/hidden by a new `tick_charge_indicator` system that reads `KineticCharge` presence and cooldown state. When the charge fires, `VfxEvent::Ability(AbilityVfxKind::KineticChargeDash { origin, direction })` spawns the trail effect.

### Phantom — Decoy (E)

| Layer | Description |
|---|---|
| Shader | `hologram.wgsl` — scanline + opacity flicker on the decoy mesh instead of `StandardMaterial` |
| Particles | Blue ghost trail emitter as child of the decoy entity |

`spawn_decoy` (inside `use_e_phantom`) uses `HologramMaterial` for the decoy mesh. A hanabi `decoy_trail` emitter is added as a child.

### Phantom — Thermal Sight (Q)

| Layer | Description |
|---|---|
| Shader | Cyan radial shockwave burst on activation (hanabi `thermal_pulse` effect) |
| Material swap | Enemy bots gain intensified emissive glow while Thermal Sight is active (existing `ThermalHighlight` mechanism — already present, boost the emissive value) |

`VfxEvent::Ability(AbilityVfxKind::ThermalSightActivate { origin })` spawns the pulse.

---

## Architecture

### New WGSL Shaders (3 files)

All shaders: empty `AsBindGroup` struct + `globals.time` for animation.

| File | Material Struct | Purpose |
|---|---|---|
| `src/vfx/shaders/mine_radius.wgsl` | `MineRadiusMaterial` | Animated red danger ring at mine blast radius |
| `src/vfx/shaders/charge_indicator.wgsl` | `ChargeIndicatorMaterial` | Floor arc showing charge distance/direction |
| `src/vfx/shaders/hologram.wgsl` | `HologramMaterial` | Scanline opacity flicker for decoy mesh |

`BioticFieldRingMaterial` already exists (gold circuit shader from a previous feature) — reuse it for the Biotic Field ring.

### New Hanabi Effects (7)

Added to `src/vfx/effects.rs` alongside existing effects:

| Constant | Effect | Trigger |
|---|---|---|
| `biotic_field_mist` | Gold-green rising mist particles | Biotic Field spawn |
| `visor_ambient` | Amber energy loop while Tactical Visor active | TacticalVisor VfxEvent |
| `mine_idle_sparks` | Red sparks while mine is armed | Mine spawn |
| `mine_explosion` | Explosion burst + shockwave | MineDetonate VfxEvent |
| `charge_trail` | Blue-white speed streak | KineticChargeDash VfxEvent |
| `decoy_trail` | Blue ghost trail behind decoy | Decoy spawn |
| `thermal_pulse` | Cyan radial activation wave | ThermalSightActivate VfxEvent |

### New AbilityVfxKind Variants

```rust
pub enum AbilityVfxKind {
    BioticField { duration_secs: f32 },   // existing
    TacticalVisor,                         // existing
    MineDetonate { position: Vec3 },       // new
    KineticChargeDash { origin: Vec3, direction: Vec3 }, // new
    ThermalSightActivate { origin: Vec3 }, // new
}
```

### New Systems

| System | Location | Purpose |
|---|---|---|
| `tick_charge_indicator` | `src/heroes/abilities.rs` | Show/hide charge arc child based on cooldown |
| `setup_mine_vfx_children` | called from mine spawn site | Attach ring mesh + sparks to new mine |
| `setup_decoy_vfx_children` | called from decoy spawn site | Attach hologram material + trail to decoy |

### Wiring

- `VfxPlugin` registers all 3 new `MaterialPlugin<T>` entries
- `VfxAssets` gains handles for the 7 new hanabi effects
- `spawn_vfx` match arm expanded for the 3 new `AbilityVfxKind` variants
- Charge indicator child spawned once in `spawn_player`; toggled by `tick_charge_indicator` (added to Update schedule, `InGame` only)

---

## File Change Summary

| File | Change type |
|---|---|
| `src/vfx/shaders/mine_radius.wgsl` | New |
| `src/vfx/shaders/charge_indicator.wgsl` | New |
| `src/vfx/shaders/hologram.wgsl` | New |
| `src/vfx/effects.rs` | Add 7 hanabi effect constructors |
| `src/vfx/mod.rs` | Register materials, expand VfxEvent, expand spawn_vfx |
| `src/heroes/abilities.rs` | Mine/decoy VFX children, tick_charge_indicator |
| `src/player/controller.rs` | Spawn charge indicator child in spawn_player |

---

## Constraints and Non-Goals

- No new third-party crates; bevy_hanabi + custom WGSL only
- Shaders do not use `#[uniform]` fields — Bevy 0.18 AsBindGroup constraint
- No audio — out of scope
- No network replication — single-player only
- Bot abilities do not get VFX indicators (bots don't use abilities)
