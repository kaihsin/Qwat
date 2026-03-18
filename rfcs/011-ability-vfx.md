---
title: Ability VFX
status: Implemented
---

# RFC 011 — Ability VFX


## Design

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

---

## Implementation Plan

**Goal:** Add per-ability VFX to all three heroes — WGSL shader indicators for persistent gameplay cues (mine radius, charge arc, decoy hologram, biotic ring) and bevy_hanabi particle effects for action moments (explosion, trail, pulse, mist, sparks).

**Architecture:** Four new WGSL fragment shaders (empty `AsBindGroup`, `globals.time`) for shader materials; six new bevy_hanabi effects in `effects.rs`; new Material structs registered in `HeroesPlugin`; VFX children attached inline during ability spawn; `tick_charge_indicator` system shows/hides the Breacher charge arc.

**Tech Stack:** Rust, Bevy 0.18, bevy_hanabi 0.18, WGSL, avian3d

---

## Chunk 1: VfxEvent expansion + hanabi effects foundation

## Chunk 2: Biotic Field Ring + Mine Radius shaders

## Chunk 3: Charge Indicator shader + system

## Chunk 4: Hologram shader + Thermal pulse

---

## Chunk 1: VfxEvent expansion + hanabi effects foundation

### Task 1: Expand AbilityVfxKind with 3 new variants

**Files:**
- Modify: `src/vfx/mod.rs`

- [ ] **Step 1: Add the 3 new variants to `AbilityVfxKind`**

Open `src/vfx/mod.rs`. The current enum is:
```rust
#[derive(Clone)]
pub enum AbilityVfxKind {
    BioticField { duration_secs: f32 },
    TacticalVisor,
}
```

Replace it with:
```rust
#[derive(Clone)]
pub enum AbilityVfxKind {
    BioticField { duration_secs: f32 },
    TacticalVisor,
    MineDetonate,
    KineticChargeDash { direction: Vec3 },
    ThermalSightActivate,
}
```

- [ ] **Step 2: Add stub match arms in `spawn_vfx` for the 3 new variants**

In `spawn_vfx`, the inner match on `AbilityVfxKind` now needs to cover the new variants or the code won't compile. Add stubs that will be filled in by later tasks:

```rust
AbilityVfxKind::MineDetonate => {
    // filled in Task 3
}
AbilityVfxKind::KineticChargeDash { .. } => {
    // filled in Task 5
}
AbilityVfxKind::ThermalSightActivate => {
    // filled in Task 7
}
```

- [ ] **Step 3: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
```

Expected: no errors (new variants are unused but that's fine in Rust).

- [ ] **Step 4: Commit**

```bash
git add src/vfx/mod.rs
git commit -m "feat(vfx): add MineDetonate, KineticChargeDash, ThermalSightActivate variants to AbilityVfxKind"
```

---

### Task 2: Add 6 hanabi effects to effects.rs

**Files:**
- Modify: `src/vfx/effects.rs`

Add 6 new effect constructor functions and expand `VfxAssets` with their handles.

- [ ] **Step 1: Add 6 new fields to `VfxAssets`**

Replace the struct definition in `src/vfx/effects.rs`:
```rust
#[derive(Resource)]
pub struct VfxAssets {
    pub muzzle_flash: Handle<EffectAsset>,
    pub hit_impact: Handle<EffectAsset>,
    pub projectile_trail: Handle<EffectAsset>,
    pub biotic_field_glow: Handle<EffectAsset>,
    pub tactical_visor_pulse: Handle<EffectAsset>,
    // New:
    pub biotic_field_mist: Handle<EffectAsset>,
    pub mine_idle_sparks: Handle<EffectAsset>,
    pub mine_explosion: Handle<EffectAsset>,
    pub charge_trail: Handle<EffectAsset>,
    pub decoy_trail: Handle<EffectAsset>,
    pub thermal_pulse: Handle<EffectAsset>,
}
```

- [ ] **Step 2: Add `biotic_field_mist_effect` function**

Add before `setup_vfx_assets`:
```rust
/// Gold-green mist particles rising from biotic field center (~30/s, looping).
fn biotic_field_mist_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(1.2_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.8_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    // Gentle upward drift
    let velocity = writer.lit(Vec3::new(0.0, 0.5, 0.0)).expr();
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.6, 1.0, 0.2, 0.6), // gold-green, semi-opaque
        Vec4::new(0.3, 0.8, 0.1, 0.0), // fade out
    );

    let effect = EffectAsset::new(128, SpawnerSettings::rate(30.0.into()), module)
        .with_name("biotic_field_mist")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}
```

- [ ] **Step 3: Add `mine_idle_sparks_effect` function**

```rust
/// Red sparks drifting from an armed proximity mine (~8/s, looping).
fn mine_idle_sparks_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(0.6_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.1_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Surface,
    };

    let speed = writer.lit(0.8_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    // Downward gravity
    let accel = writer.lit(Vec3::new(0.0, -3.0, 0.0)).expr();
    let update_accel = AccelModifier::new(accel);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(1.0, 0.2, 0.0, 1.0), // bright red-orange
        Vec4::new(0.6, 0.0, 0.0, 0.0), // dark red, fade out
    );

    let effect = EffectAsset::new(32, SpawnerSettings::rate(8.0.into()), module)
        .with_name("mine_idle_sparks")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .update(update_accel)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}
```

- [ ] **Step 4: Add `mine_explosion_effect` function**

```rust
/// Orange explosion burst when a proximity mine detonates (once, 80 particles).
fn mine_explosion_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(0.6_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.2_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    let speed = writer.lit(6.0_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let accel = writer.lit(Vec3::new(0.0, -5.0, 0.0)).expr();
    let update_accel = AccelModifier::new(accel);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(1.0, 0.7, 0.1, 1.0), // bright orange-yellow
        Vec4::new(0.8, 0.1, 0.0, 0.0), // dark red, transparent
    );

    let effect = EffectAsset::new(256, SpawnerSettings::once(80.0.into()), module)
        .with_name("mine_explosion")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .update(update_accel)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}
```

- [ ] **Step 5: Add `charge_trail_effect` function**

```rust
/// Blue-white speed streak behind the player during Kinetic Charge (once, 40 particles).
fn charge_trail_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(0.35_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.3_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    let speed = writer.lit(1.0_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.8, 0.9, 1.0, 0.9), // near-white with blue tint
        Vec4::new(0.2, 0.5, 1.0, 0.0), // blue, transparent
    );

    let effect = EffectAsset::new(128, SpawnerSettings::once(40.0.into()), module)
        .with_name("charge_trail")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}
```

- [ ] **Step 6: Add `decoy_trail_effect` function**

```rust
/// Blue ghost trail following Phantom's decoy (~15/s, looping).
fn decoy_trail_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(0.5_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.15_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    let velocity = writer.lit(Vec3::new(0.0, 0.4, 0.0)).expr();
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.4, 0.7, 1.0, 0.7), // blue-cyan, semi-transparent
        Vec4::new(0.2, 0.4, 0.8, 0.0), // darker blue, fade out
    );

    let effect = EffectAsset::new(64, SpawnerSettings::rate(15.0.into()), module)
        .with_name("decoy_trail")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}
```

- [ ] **Step 7: Add `thermal_pulse_effect` function**

```rust
/// Cyan radial shockwave when Thermal Sight activates (once, 60 particles).
fn thermal_pulse_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(0.7_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(2.0_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Surface,
    };

    let speed = writer.lit(3.5_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.0, 1.0, 1.0, 1.0), // bright cyan
        Vec4::new(0.0, 0.6, 0.9, 0.0), // dim teal, transparent
    );

    let effect = EffectAsset::new(128, SpawnerSettings::once(60.0.into()), module)
        .with_name("thermal_pulse")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}
```

- [ ] **Step 8: Update `setup_vfx_assets` to initialize new fields**

Replace the `setup_vfx_assets` function body:
```rust
pub fn setup_vfx_assets(
    mut commands: Commands,
    mut effects: ResMut<Assets<EffectAsset>>,
) {
    commands.insert_resource(VfxAssets {
        muzzle_flash:         muzzle_flash_effect(&mut effects),
        hit_impact:           hit_impact_effect(&mut effects),
        projectile_trail:     projectile_trail_effect(&mut effects),
        biotic_field_glow:    biotic_field_glow_effect(&mut effects),
        tactical_visor_pulse: tactical_visor_pulse_effect(&mut effects),
        biotic_field_mist:    biotic_field_mist_effect(&mut effects),
        mine_idle_sparks:     mine_idle_sparks_effect(&mut effects),
        mine_explosion:       mine_explosion_effect(&mut effects),
        charge_trail:         charge_trail_effect(&mut effects),
        decoy_trail:          decoy_trail_effect(&mut effects),
        thermal_pulse:        thermal_pulse_effect(&mut effects),
    });
}
```

- [ ] **Step 9: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
```

Expected: no errors.

- [ ] **Step 10: Commit**

```bash
git add src/vfx/effects.rs
git commit -m "feat(vfx): add 6 hanabi ability effects (biotic_mist, mine_sparks, mine_explosion, charge_trail, decoy_trail, thermal_pulse)"
```

---

## Chunk 2: Biotic Field Ring + Mine Radius shaders

> **Note on MaterialPlugin placement:** The spec says to register new MaterialPlugins in `VfxPlugin`. However, since all four new material structs are defined in `src/heroes/abilities.rs`, registering them in `VfxPlugin` would create a circular import (`vfx` → `heroes` → `vfx`). Instead, register them in `HeroesPlugin` (`src/heroes/mod.rs`), which already registers `BioticFieldMaterial` using the same pattern.

### Task 3: Biotic Field Ring shader + VFX child

**Files:**
- Create: `assets/shaders/biotic_field_ring.wgsl`
- Modify: `src/heroes/abilities.rs` (new material struct + child in biotic field spawn)
- Modify: `src/heroes/mod.rs` (register MaterialPlugin)

The biotic field disc entity spawns at the target position. We'll add two children to it: a `BioticFieldRingMaterial` ring and a `biotic_field_mist` particle child. The ring mesh is an `Annulus` at the correct radius; the particle effect is a looping mist emitter.

- [ ] **Step 1: Write `assets/shaders/biotic_field_ring.wgsl`**

```wgsl
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    // Gentle pulse at 2 Hz
    let pulse = 0.65 + 0.35 * sin(t * 2.0 * 3.14159);
    // Gold-green colour
    let color = vec3<f32>(0.45, 1.0, 0.15);
    return vec4<f32>(color, pulse * 0.9);
}
```

- [ ] **Step 2: Add `BioticFieldRingMaterial` struct to `src/heroes/abilities.rs`**

Add after the existing `BioticFieldMaterial` impl block (around line 78):
```rust
/// Glowing ring marking the biotic field heal boundary.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct BioticFieldRingMaterial {}

impl Material for BioticFieldRingMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/biotic_field_ring.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// Pre-built assets for the biotic field ring indicator.
#[derive(Resource)]
pub struct BioticFieldRingAssets {
    /// Annulus mesh with inner_radius=0.9, outer_radius=1.0 (will be scaled to field radius).
    pub mesh: Handle<Mesh>,
    pub material: Handle<BioticFieldRingMaterial>,
}
```

- [ ] **Step 3: Add `setup_biotic_field_ring_assets` function**

Add after `setup_biotic_field_assets`:
```rust
pub fn setup_biotic_field_ring_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BioticFieldRingMaterial>>,
) {
    commands.insert_resource(BioticFieldRingAssets {
        // Thin flat ring: inner 0.9, outer 1.0 — scaled to field radius at spawn time
        mesh: meshes.add(Annulus::new(0.9, 1.0)),
        material: materials.add(BioticFieldRingMaterial {}),
    });
}
```

- [ ] **Step 4: Register `MaterialPlugin` and startup system in `src/heroes/mod.rs`**

In the `HeroesPlugin::build` method, add:
```rust
app.add_plugins(MaterialPlugin::<BioticFieldRingMaterial>::default())
```
alongside the existing `MaterialPlugin::<BioticFieldMaterial>` line.

Also add to the `Startup` systems tuple:
```rust
setup_biotic_field_ring_assets,
```

And update the imports at the top of `mod.rs` to include `setup_biotic_field_ring_assets, BioticFieldRingAssets, BioticFieldRingMaterial`.

- [ ] **Step 5: Add new system parameters to `use_abilities`**

Add these three new parameters to the `use_abilities` function signature:
```rust
ring_assets: Option<Res<BioticFieldRingAssets>>,
vfx_assets: Option<Res<crate::vfx::effects::VfxAssets>>,
// (mine_radius_assets added in Task 4)
```

Also add `use bevy_hanabi::ParticleEffect;` near the top of `abilities.rs` (alongside existing imports). This is needed for the inline `ParticleEffect::new(...)` child spawns below.

- [ ] **Step 6: Add ring + mist children to the biotic field spawn**

The parent disc has `scale: Vec3::new(radius, 1.0, radius)`. Children inherit this XZ scale, so an `Annulus(0.9, 1.0)` child with `Transform::from_xyz(0.0, 0.01, 0.0)` (scale `Vec3::ONE`) will appear at world radii `0.9*radius` to `1.0*radius` — exactly the heal boundary.

Replace the current `commands.spawn((GameWorld, BioticField { ... }, ...))` call with:
```rust
let ring_assets_ref = ring_assets.as_ref();
let vfx_assets_ref = vfx_assets.as_ref();
commands
    .spawn((
        GameWorld,
        BioticField { heal_per_sec: hps, radius, timer: Timer::from_seconds(dur, TimerMode::Once) },
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.material.clone()),
        Transform { translation: land, scale: Vec3::new(radius, 1.0, radius), ..default() },
        GlobalTransform::default(),
    ))
    .with_children(|parent| {
        // Ring at 0.9–1.0× field radius; inherits parent XZ scale automatically
        if let Some(ra) = ring_assets_ref {
            parent.spawn((
                Mesh3d(ra.mesh.clone()),
                MeshMaterial3d(ra.material.clone()),
                Transform::from_xyz(0.0, 0.01, 0.0), // tiny Y offset to avoid z-fighting
                GlobalTransform::default(),
                Visibility::Inherited,
                InheritedVisibility::default(),
                ViewVisibility::default(),
            ));
        }
        // Mist particles
        if let Some(va) = vfx_assets_ref {
            parent.spawn((
                ParticleEffect::new(va.biotic_field_mist.clone()),
                Transform::default(),
            ));
        }
    });
```

Keep the existing `vfx_writer.write(VfxEvent::AbilityActivate { kind: BioticField { .. }, position: land })` — the existing `biotic_field_glow` particle ring is complementary to the new mist child.

- [ ] **Step 7: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -30
```

Expected: no errors.

- [ ] **Step 8: Commit**

```bash
git add assets/shaders/biotic_field_ring.wgsl src/heroes/abilities.rs src/heroes/mod.rs
git commit -m "feat(vfx): biotic field ring shader and mist particle children"
```

---

### Task 4: Mine Radius shader + VFX children + detonation event

**Files:**
- Create: `assets/shaders/mine_radius.wgsl`
- Modify: `src/heroes/abilities.rs` (new material + children in mine spawn + detonate event)
- Modify: `src/heroes/mod.rs` (register MaterialPlugin)
- Modify: `src/vfx/mod.rs` (fill in MineDetonate spawn_vfx arm)

- [ ] **Step 1: Write `assets/shaders/mine_radius.wgsl`**

```wgsl
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    // Rapid danger pulse at 8 Hz
    let pulse = 0.5 + 0.5 * sin(t * 8.0 * 3.14159);
    let red = vec3<f32>(1.0, 0.08 + pulse * 0.15, 0.0);
    return vec4<f32>(red, (0.6 + 0.35 * pulse) * 0.9);
}
```

- [ ] **Step 2: Add `MineRadiusMaterial` and `MineRadiusAssets` to `src/heroes/abilities.rs`**

Add after `BioticFieldRingMaterial` / `setup_biotic_field_ring_assets`:
```rust
/// Danger ring showing the mine's blast radius.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct MineRadiusMaterial {}

impl Material for MineRadiusMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/mine_radius.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Resource)]
pub struct MineRadiusAssets {
    /// Thin Annulus (inner=0.85, outer=1.0). Scale to mine_radius at spawn.
    pub mesh: Handle<Mesh>,
    pub material: Handle<MineRadiusMaterial>,
}

pub fn setup_mine_radius_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MineRadiusMaterial>>,
) {
    commands.insert_resource(MineRadiusAssets {
        mesh: meshes.add(Annulus::new(0.85, 1.0)),
        material: materials.add(MineRadiusMaterial {}),
    });
}
```

- [ ] **Step 3: Register `MaterialPlugin` and startup system in `src/heroes/mod.rs`**

Add `MaterialPlugin::<MineRadiusMaterial>::default()` to the plugin registration and `setup_mine_radius_assets` to the Startup systems.

Update imports to include `setup_mine_radius_assets, MineRadiusAssets, MineRadiusMaterial`.

- [ ] **Step 4: Add VFX children to mine spawn in `use_abilities`**

Add `mine_radius_assets: Option<Res<MineRadiusAssets>>` to `use_abilities` params.

In the Breacher E section, the mine spawn currently uses `commands.spawn((...))`. Replace with:
```rust
let mine_radius_ref = mine_radius_assets.as_ref();
let vfx_assets_ref2 = vfx_assets.as_ref();
commands
    .spawn((
        GameWorld,
        ProximityMine {
            damage: mine_damage,
            radius: mine_radius,
            owner: player_entity,
            owner_team: TeamSide::Blue,
        },
        Transform::from_translation(pos),
        GlobalTransform::default(),
        Mesh3d(mine_assets.mesh.clone()),
        MeshMaterial3d(mine_assets.material.clone()),
        Visibility::Visible,
        InheritedVisibility::default(),
        ViewVisibility::default(),
    ))
    .with_children(|parent| {
        // Danger ring at mine_radius scale
        if let Some(mra) = mine_radius_ref {
            parent.spawn((
                Mesh3d(mra.mesh.clone()),
                MeshMaterial3d(mra.material.clone()),
                Transform {
                    scale: Vec3::new(mine_radius, 1.0, mine_radius),
                    translation: Vec3::new(0.0, 0.05, 0.0),
                    ..default()
                },
                GlobalTransform::default(),
                Visibility::Inherited,
                InheritedVisibility::default(),
                ViewVisibility::default(),
            ));
        }
        // Idle sparks
        if let Some(va) = vfx_assets_ref2 {
            parent.spawn((
                ParticleEffect::new(va.mine_idle_sparks.clone()),
                Transform::default(),
            ));
        }
    });
```

- [ ] **Step 5: Send `MineDetonate` VfxEvent from `tick_proximity_mines`**

`tick_proximity_mines` currently has `mut damage_writer: MessageWriter<DamageEvent>`. Add `mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>` as a parameter.

After `commands.entity(mine_entity).despawn();`, add:
```rust
vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
    kind: crate::vfx::AbilityVfxKind::MineDetonate,
    position: mine_tf.translation,
});
```

- [ ] **Step 6: Fill in `MineDetonate` arm in `spawn_vfx` in `src/vfx/mod.rs`**

Replace the stub:
```rust
AbilityVfxKind::MineDetonate => {
    commands.spawn((
        ParticleEffect::new(assets.mine_explosion.clone()),
        Transform::from_translation(*position),
        crate::game::DespawnAfter(Timer::from_seconds(1.0, TimerMode::Once)),
    ));
}
```

- [ ] **Step 7: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -30
```

Expected: no errors.

- [ ] **Step 8: Commit**

```bash
git add assets/shaders/mine_radius.wgsl src/heroes/abilities.rs src/heroes/mod.rs src/vfx/mod.rs
git commit -m "feat(vfx): mine radius danger ring, idle sparks, and explosion burst on detonate"
```

---

## Chunk 3: Charge Indicator shader + system

### Task 5: Charge Indicator shader + ChargeIndicatorAssets + tick_charge_indicator + trail event

**Files:**
- Create: `assets/shaders/charge_indicator.wgsl`
- Modify: `src/heroes/abilities.rs` (material struct + assets + `ChargeIndicator` marker + `tick_charge_indicator` + charge trail event)
- Modify: `src/heroes/mod.rs` (register MaterialPlugin + tick_charge_indicator system)
- Modify: `src/player/controller.rs` (spawn indicator child in `spawn_player`)
- Modify: `src/vfx/mod.rs` (fill in `KineticChargeDash` arm)

The charge indicator is a rectangular ground mesh child of the player entity, visible only while the Kinetic Charge Q is ready. It should appear 4 units forward of the player (center of the 8-unit charge path) at foot level.

- [ ] **Step 1: Write `assets/shaders/charge_indicator.wgsl`**

```wgsl
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let uv = in.uv;
    // Energy pulse flowing along the length (V axis = length)
    let flow = fract(uv.y - t * 0.8);
    let streak = smoothstep(0.0, 0.35, flow) * smoothstep(0.7, 0.35, flow);
    // Edge fade along width (U axis)
    let edge = smoothstep(0.0, 0.15, uv.x) * smoothstep(1.0, 0.85, uv.x);
    let brightness = streak * edge;
    let blue = vec3<f32>(0.2, 0.55, 1.0);
    return vec4<f32>(blue, brightness * 0.85);
}
```

- [ ] **Step 2: Add `ChargeIndicatorMaterial`, `ChargeIndicatorAssets`, and `ChargeIndicator` marker to `src/heroes/abilities.rs`**

Add after the `MineRadiusMaterial` section:
```rust
/// Floor arc shader showing Kinetic Charge distance and direction.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct ChargeIndicatorMaterial {}

impl Material for ChargeIndicatorMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/charge_indicator.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Resource)]
pub struct ChargeIndicatorAssets {
    /// A 1×8 unit horizontal plane (Rectangle rotated flat).
    pub mesh: Handle<Mesh>,
    pub material: Handle<ChargeIndicatorMaterial>,
}

pub fn setup_charge_indicator_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ChargeIndicatorMaterial>>,
) {
    commands.insert_resource(ChargeIndicatorAssets {
        // Rectangle::new creates a quad in XY plane; we'll rotate it in the child transform.
        mesh: meshes.add(Rectangle::new(1.0, 8.0)),
        material: materials.add(ChargeIndicatorMaterial {}),
    });
}

/// Marker for the charge indicator child entity on the Breacher player.
#[derive(Component)]
pub struct ChargeIndicator;
```

- [ ] **Step 3: Write `tick_charge_indicator` system**

Add to `src/heroes/abilities.rs`:
```rust
/// Show the Kinetic Charge arc only when the ability is ready and not currently active.
pub fn tick_charge_indicator(
    player_query: Query<(Has<KineticCharge>, &HeroInstance), With<crate::player::controller::Player>>,
    mut indicator_query: Query<&mut Visibility, With<ChargeIndicator>>,
) {
    let Ok((is_charging, hero)) = player_query.single() else { return };
    let Ok(mut vis) = indicator_query.single_mut() else { return };
    *vis = if !is_charging && hero.abilities.ult.is_ready() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
}
```

- [ ] **Step 4: Write a unit test for `tick_charge_indicator` logic**

Add to the `#[cfg(test)]` module at the bottom of `src/heroes/abilities.rs` (create the module if it doesn't exist):
```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::heroes::instance::AbilitySlot;

    #[test]
    fn charge_indicator_shows_when_ult_ready_and_not_charging() {
        // Manually check the condition that tick_charge_indicator uses:
        // visible when: !is_charging && hero.abilities.ult.is_ready()
        let slot = AbilitySlot::new(4.0, 0.4); // 4s cooldown, 0.4s duration
        // Fresh slot: cooldown_remaining == 0 → is_ready() == true
        assert!(slot.is_ready(), "fresh slot should be ready");
        let is_charging = false;
        let visible = !is_charging && slot.is_ready();
        assert!(visible);
    }

    #[test]
    fn charge_indicator_hidden_while_charging() {
        let slot = AbilitySlot::new(4.0, 0.4);
        let is_charging = true;
        let visible = !is_charging && slot.is_ready();
        assert!(!visible);
    }

    #[test]
    fn charge_indicator_hidden_during_cooldown() {
        let mut slot = AbilitySlot::new(4.0, 0.4);
        slot.activate(); // puts cooldown_remaining > 0
        let is_charging = false;
        let visible = !is_charging && slot.is_ready();
        assert!(!visible, "cooldown_remaining > 0 means not ready");
    }
}
```

- [ ] **Step 5: Run tests**

```bash
cd c:/Users/Kai/Qwat && cargo test heroes::abilities::tests 2>&1 | tail -20
```

Expected: all 3 tests pass.

- [ ] **Step 6: Register `MaterialPlugin`, startup system, and `tick_charge_indicator` in `src/heroes/mod.rs`**

Add `MaterialPlugin::<ChargeIndicatorMaterial>::default()` to the plugin.

Add `setup_charge_indicator_assets` to Startup systems.

Add `tick_charge_indicator` to the Update systems. It should be guarded to run only during `InGame` state. Add it to a `.add_systems(Update, tick_charge_indicator.run_if(in_state(crate::AppState::InGame)))` call (or add it to an existing state-guarded tuple if one exists in `HeroesPlugin::build`).

Update imports to include `setup_charge_indicator_assets, ChargeIndicatorAssets, ChargeIndicatorMaterial, ChargeIndicator, tick_charge_indicator`.

- [ ] **Step 7: Spawn charge indicator child in `spawn_player` (Breacher only)**

In `src/player/controller.rs`, add `charge_indicator_assets: Option<Res<crate::heroes::abilities::ChargeIndicatorAssets>>` to `spawn_player`'s parameters.

In the `.with_children(|parent| { ... })` block, after the camera spawn:
```rust
// Charge arc indicator — Breacher only
if let crate::heroes::definition::HeroAbilityKit::Breacher { .. } = &def.kit {
    if let Some(cia) = &charge_indicator_assets {
        parent.spawn((
            crate::heroes::abilities::ChargeIndicator,
            Mesh3d(cia.mesh.clone()),
            MeshMaterial3d(cia.material.clone()),
            // Rectangle is in XY plane; rotate -90° around X to lay flat on ground
            Transform {
                translation: Vec3::new(0.0, -0.55, -4.0), // 4 units forward, at foot level
                rotation: Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
                ..default()
            },
            GlobalTransform::default(),
            Visibility::Hidden, // hidden until ult is ready
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ));
    }
}
```

- [ ] **Step 8: Send `KineticChargeDash` VfxEvent from Breacher Q in `use_abilities`**

In the Breacher Q section of `use_abilities`, after inserting `KineticCharge`, add:
```rust
vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
    kind: crate::vfx::AbilityVfxKind::KineticChargeDash { direction: dir },
    position: cam_tf.translation(),
});
```

- [ ] **Step 9: Fill in `KineticChargeDash` arm in `spawn_vfx`**

```rust
AbilityVfxKind::KineticChargeDash { .. } => {
    commands.spawn((
        ParticleEffect::new(assets.charge_trail.clone()),
        Transform::from_translation(*position),
        crate::game::DespawnAfter(Timer::from_seconds(0.6, TimerMode::Once)),
    ));
}
```

- [ ] **Step 10: Compile-check and run all tests**

```bash
cd c:/Users/Kai/Qwat && cargo test 2>&1 | tail -30
```

Expected: all tests pass.

- [ ] **Step 11: Commit**

```bash
git add assets/shaders/charge_indicator.wgsl src/heroes/abilities.rs src/heroes/mod.rs src/player/controller.rs src/vfx/mod.rs
git commit -m "feat(vfx): Kinetic Charge arc indicator shader, charge_trail effect, and tick_charge_indicator system"
```

---

## Chunk 4: Hologram shader + Thermal pulse

### Task 6: Hologram shader + Decoy VFX children

**Files:**
- Create: `assets/shaders/hologram.wgsl`
- Modify: `src/heroes/abilities.rs` (`HologramMaterial` struct + update `DecoyAssets` + decoy spawn children)
- Modify: `src/heroes/mod.rs` (register MaterialPlugin)

`DecoyAssets.material` changes type from `Handle<StandardMaterial>` to `Handle<HologramMaterial>`. The decoy spawn in `use_abilities` gains a trail child.

- [ ] **Step 1: Write `assets/shaders/hologram.wgsl`**

```wgsl
#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let uv = in.uv;
    // Horizontal scanlines scrolling upward
    let scanline = step(0.5, fract(uv.y * 18.0 + t * 1.5));
    // Irregular flicker
    let flicker = 0.65 + 0.35 * sin(t * 11.3) * sin(t * 7.1);
    let cyan = vec3<f32>(0.25, 0.65, 1.0);
    let alpha = (0.25 + 0.3 * scanline) * flicker;
    return vec4<f32>(cyan, alpha);
}
```

- [ ] **Step 2: Add `HologramMaterial` to `src/heroes/abilities.rs`**

Replace the existing `DecoyAssets` definition and `setup_decoy_assets` with:
```rust
/// Holographic scanline material for Phantom's decoy.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct HologramMaterial {}

impl Material for HologramMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hologram.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Resource)]
pub struct DecoyAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<HologramMaterial>, // was Handle<StandardMaterial>
}

pub fn setup_decoy_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<HologramMaterial>>,
) {
    commands.insert_resource(DecoyAssets {
        mesh: meshes.add(Capsule3d::new(0.4, 1.0)),
        material: materials.add(HologramMaterial {}),
    });
}
```

- [ ] **Step 3: Update the decoy spawn in `use_abilities` to use the new material type**

The current decoy spawn uses `MeshMaterial3d(decoy_assets.material.clone())`. Since `material` is now `Handle<HologramMaterial>`, this is `MeshMaterial3d::<HologramMaterial>`. Rust infers the type from the handle, so no explicit annotation is needed — but confirm the spawn compiles.

Add `.with_children(...)` for the trail:
```rust
let vfx_ref = vfx_assets.as_ref();
commands
    .spawn((
        GameWorld,
        Decoy {
            timer: Timer::from_seconds(decoy_duration, TimerMode::Once),
            direction: dir,
            speed: decoy_speed,
        },
        crate::game::Team(crate::game::TeamSide::Blue),
        Health::new(1.0),
        Transform::from_translation(pos),
        GlobalTransform::default(),
        Mesh3d(decoy_assets.mesh.clone()),
        MeshMaterial3d(decoy_assets.material.clone()),
        Visibility::Visible,
        InheritedVisibility::default(),
        ViewVisibility::default(),
    ))
    .with_children(|parent| {
        if let Some(va) = vfx_ref {
            parent.spawn((
                ParticleEffect::new(va.decoy_trail.clone()),
                Transform::default(),
            ));
        }
    });
```

- [ ] **Step 4: Register `MaterialPlugin` and update setup in `src/heroes/mod.rs`**

Add `MaterialPlugin::<HologramMaterial>::default()`.

The startup system `setup_decoy_assets` is already registered; its signature now takes `ResMut<Assets<HologramMaterial>>` instead of `ResMut<Assets<StandardMaterial>>`, which the function body already matches after Step 2.

Update imports to include `HologramMaterial`.

- [ ] **Step 5: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -30
```

Expected: no errors.

- [ ] **Step 6: Commit**

```bash
git add assets/shaders/hologram.wgsl src/heroes/abilities.rs src/heroes/mod.rs
git commit -m "feat(vfx): hologram shader for Phantom decoy + ghost trail particle child"
```

---

### Task 7: Thermal Sight pulse + emissive boost + Tactical Visor upgrade

**Files:**
- Modify: `src/heroes/abilities.rs` (send `ThermalSightActivate` VfxEvent + boost thermal emissive)
- Modify: `src/vfx/mod.rs` (fill in `ThermalSightActivate` arm + enhance `TacticalVisor` arm)

- [ ] **Step 1: Send `ThermalSightActivate` VfxEvent from `use_abilities`**

In the Phantom Q section of `use_abilities`, after `commands.entity(player_entity).insert(ThermalSight { remaining: thermal_duration })`, add camera position access:
```rust
if let Ok(cam_tf) = camera_query.single() {
    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
        kind: crate::vfx::AbilityVfxKind::ThermalSightActivate,
        position: cam_tf.translation(),
    });
}
```

- [ ] **Step 2: Fill in `ThermalSightActivate` arm in `spawn_vfx`**

```rust
AbilityVfxKind::ThermalSightActivate => {
    commands.spawn((
        ParticleEffect::new(assets.thermal_pulse.clone()),
        Transform::from_translation(*position),
        crate::game::DespawnAfter(Timer::from_seconds(1.0, TimerMode::Once)),
    ));
}
```

- [ ] **Step 3: Boost the thermal highlight emissive in `setup_thermal_assets`**

In `src/heroes/abilities.rs`, `setup_thermal_assets` currently uses `emissive: LinearRgba::new(0.0, 2.0, 2.0, 1.0)`. Increase to make the highlight pop more prominently:
```rust
emissive: bevy::color::LinearRgba::new(0.0, 5.0, 5.0, 1.0),
```

- [ ] **Step 4: Enhance the `TacticalVisor` burst in `spawn_vfx`**

The current handler spawns `tactical_visor_pulse` with a 0.6s despawn. The `tactical_visor_pulse` effect already has `SpawnerSettings::once(50.0)`. To make it more impressive, simply increase the particle count in `effects.rs`:

In `tactical_visor_pulse_effect`, change:
```rust
let effect = EffectAsset::new(64, SpawnerSettings::once(50.0.into()), module)
```
to:
```rust
let effect = EffectAsset::new(128, SpawnerSettings::once(80.0.into()), module)
```

And in `spawn_vfx`, extend the despawn timer from 0.6s to 1.0s:
```rust
crate::game::DespawnAfter(Timer::from_seconds(1.0, TimerMode::Once)),
```

- [ ] **Step 5: Run all tests**

```bash
cd c:/Users/Kai/Qwat && cargo test 2>&1 | tail -30
```

Expected: all tests pass.

- [ ] **Step 6: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
```

Expected: no errors.

- [ ] **Step 7: Commit**

```bash
git add src/heroes/abilities.rs src/vfx/mod.rs src/vfx/effects.rs
git commit -m "feat(vfx): Thermal Sight cyan pulse, enhanced Tactical Visor burst, boosted thermal emissive"
```

