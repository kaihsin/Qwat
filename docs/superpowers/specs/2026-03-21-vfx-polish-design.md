---
title: VFX Polish — Bloom, Particle Redesign, Screen Shake
status: Draft
date: 2026-03-21
project: Qwat (Bevy 0.18 FPS)
---

# RFC 012 — VFX Polish: Bloom, Particle Redesign, Screen Shake

## Goal

Raise ability VFX from placeholder quality to Valorant/Overwatch style — clean, readable, stylized with strong color contrast and physical weight. Three independent improvements applied in order of impact.

## Scope

- **In:** Bloom post-processing, 3 redesigned particle effects, camera trauma shake
- **Out:** Map visuals, audio, network replication, new crates, combat feedback (deferred)

---

## 1. Bloom

Add a `Bloom` component to the player camera entity.

**Settings:**
```rust
Bloom {
    intensity: 0.25,
    low_frequency_boost: 0.4,
    ..default()
}
```

Low intensity keeps competitive readability (no visual noise on walls or floor). The `low_frequency_boost` adds a soft halo around bright emissives without washing out the scene.

**Emissive tuning** — several materials need their emissive values raised to benefit from bloom:

| Material | Current emissive | After |
|---|---|---|
| `ExpandingRing` | `[0.5, 2.0, 5.0]` | unchanged (already strong) |
| Mine explosion particles | orange/red color only | add emissive boost to material |
| Charge trail particles | near-white | add emissive boost |
| Thermal pulse particles | cyan color only | add emissive boost |

Emissive values on `StandardMaterial` use `LinearRgba` — values above 1.0 are HDR and bloom will pick them up.

---

## 2. Particle Redesign (3 effects)

All three effects are in `src/vfx/effects.rs`. The existing sphere-burst pattern is replaced with shaped emitters appropriate to each ability.

### 2a. Breacher Q — Kinetic Charge trail (`charge_trail`)

**Problem:** Generic sphere burst reads as random noise, not propulsion.

**After:** Tight forward-burst. bevy_hanabi 0.18 has no cone emitter; use `SetVelocityCircleModifier` (fires radially outward in a disc plane). Rotate the spawned effect entity to face the charge direction — the disc naturally becomes a forward-facing ring burst.
- Spawner: `SpawnerSettings::once(40.0.into())` (unchanged)
- Position: `SetPositionSphereModifier` with `radius: 0.1` (tight, near origin)
- Velocity: `SetVelocityCircleModifier { origin: Vec3::ZERO, axis: Vec3::Y, speed: writer.lit(12.0_f32).expr() }` — disc normal `Vec3::Y`; the entity is rotated to face the charge direction so Y aligns forward.
- Lifetime: `0.2s` (short — reads as propulsion exhaust)
- Color: bright blue-white core (`[0.7, 0.9, 1.0, 1.0]`) → transparent
- Size: `0.04`

### 2b. Breacher E — Mine explosion (`mine_explosion`)

**Problem:** Single-layer sphere burst, low drama.

**After:** Two-layer burst — bright core + slow smoke ring.

**Layer 1 — core burst** (existing `mine_explosion` effect, redesigned):
- Spawner: `once(80.0)` (unchanged)
- Position: tight sphere `radius: 0.2`
- Velocity: sphere, `speed: 9.0`
- Lifetime: `0.35s`
- Color: white-orange `[1.0, 0.85, 0.4, 1.0]` → transparent
- Size: `0.06`

**Layer 2 — smoke** (new `mine_smoke` effect, spawned alongside core):
- Spawner: `once(40.0)`
- Position: sphere surface `radius: 0.4`
- Velocity: sphere, `speed: 1.8`
- Lifetime: `0.9s`
- Color: grey-tan `[0.55, 0.50, 0.45, 0.6]` → transparent
- Size: `0.12` (larger, soft)

`mine_smoke: Handle<EffectAsset>` added to `VfxAssets`. Both effects spawned together in `spawn_vfx` on the `VfxEvent::AbilityActivate(MineExplode)` branch.

### 2c. Phantom Q — Thermal pulse (`thermal_pulse`)

**Problem:** Sphere surface burst doesn't read as "vision wave" — looks like a generic hit effect.

**After:** Radial disc shockwave — particles spawn on a flat horizontal disc and fire outward.
- Spawner: `once(100.0)`
- Position: `SetPositionCircleModifier` — `radius: 0.1`, `axis: Vec3::Y`, `dimension: ShapeDimension::Surface`
- Velocity: `SetVelocityTangentModifier` — fires radially outward from center on the XZ plane, `speed: 7.0`
- Lifetime: `0.4s`
- Color: bright cyan `[0.0, 0.9, 1.0, 1.0]` → transparent
- Size: `0.05`

---

## 3. Screen Shake (Camera Trauma)

### Component

```rust
#[derive(Component, Default)]
pub struct CameraShake {
    pub trauma: f32, // 0.0–1.0
}
```

Added to the player camera entity at spawn (in `src/player/camera.rs`).

### Event

```rust
#[derive(Event)]
pub struct ShakeEvent {
    pub magnitude: f32, // typically 0.3–0.8
}
```

Registered in the player plugin.

### System — `tick_camera_shake`

```rust
pub fn tick_camera_shake(
    mut shake_events: EventReader<ShakeEvent>,
    mut query: Query<(&mut CameraShake, &mut Transform), With<PlayerCamera>>,
    time: Res<Time>,
) {
    let Ok((mut shake, mut tf)) = query.single_mut() else { return };

    for ev in shake_events.read() {
        shake.trauma = (shake.trauma + ev.magnitude).min(1.0);
    }

    // Apply offset (quadratic feel)
    let t = shake.trauma * shake.trauma;
    let max_offset = 0.04;
    // Use a deterministic noise source: time-based sin/cos with incommensurate frequencies
    let ox = (time.elapsed_secs() * 37.1).sin() * max_offset * t;
    let oy = (time.elapsed_secs() * 29.3).cos() * max_offset * t;
    // Additive on both axes — preserves any base offset written by other systems
    // (tick_slide lowers camera Y; future systems may write non-zero X).
    tf.translation.x += ox;
    tf.translation.y += oy;

    // Decay
    shake.trauma = (shake.trauma - 4.0 * time.delta_secs()).max(0.0);
}
```

**Schedule:** `tick_camera_shake` runs in `Update` (same schedule as `update_camera_pitch`). `tick_slide` runs in `FixedUpdate`. Because `FixedUpdate` always completes before `Update` within a frame, the ordering is guaranteed without an explicit `.after()` constraint — `tick_slide` writes camera Y in `FixedUpdate`, then `tick_camera_shake` adds its offset on top in `Update`.

**Respawn guard:** Add `Has<Respawning>` to the query; return early if `is_respawning` to avoid applying shake offset while the camera is being reset.

**`EYE_HEIGHT` visibility:** Make `EYE_HEIGHT` a `pub const` in `controller.rs` so `camera.rs` can reference it if needed.

### Trigger Points

`ShakeEvent` is written inside `use_abilities` (for cast events) and inside the hit/damage system (for damage taken):

| Trigger | Magnitude |
|---|---|
| Breacher Q cast | `0.6` |
| Breacher E explosion (proximity trigger) | `0.5` |
| Phantom Q cast | `0.4` |
| Player takes damage | `0.3` |

---

## Files Changed

| File | Change |
|---|---|
| `src/player/camera.rs` | Add `CameraShake` component, `tick_camera_shake` system |
| `src/player/mod.rs` | Register `ShakeEvent`, register `tick_camera_shake` |
| `src/vfx/effects.rs` | Redesign `charge_trail`, `mine_explosion`, `thermal_pulse`; add `mine_smoke: Handle<EffectAsset>` to `VfxAssets` |
| `src/vfx/mod.rs` | Spawn `mine_smoke` alongside `mine_explosion`; write `ShakeEvent` on ability cast |
| `src/heroes/abilities.rs` | Write `ShakeEvent` on Breacher Q, Phantom Q cast |
| `src/player/controller.rs` | Add `Bloom { intensity: 0.25, low_frequency_boost: 0.4, ..default() }` to camera bundle in `spawn_player`; make `EYE_HEIGHT` `pub const`; write `ShakeEvent` on damage taken. Note: `Bloom` has `#[require(Hdr)]` — adding it automatically enables HDR on the camera. Verify `Tonemapping` is appropriate (default `ToneMapping::BlenderFilmic` is fine). |

---

## Constraints

- No new crates
- No audio
- No network replication
- Shake applies only to local player camera
- `tick_camera_shake` runs after `tick_slide` to avoid Y-position conflict
- Bloom intensity kept low (0.25) to preserve competitive readability

---

## Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Upgrade ability VFX to Valorant/Overwatch quality via bloom post-processing, shaped particle effects, and camera trauma shake.

**Architecture:** Three independent chunks — each compiles and commits cleanly in isolation. Chunk 1 (Bloom) is the highest-leverage change and should land first so later visual iteration has correct lighting context.

**Tech Stack:** Rust, Bevy 0.18, bevy_hanabi 0.18, avian3d 0.5

---

## Chunk 1 — Bloom

### Task 1: Add Bloom to player camera

**Files:**
- Modify: `src/player/controller.rs:17` — make `EYE_HEIGHT` `pub const`
- Modify: `src/player/controller.rs:129-133` — add `Bloom` to camera bundle

- [ ] **Step 1: Make `EYE_HEIGHT` pub**

  In `src/player/controller.rs` line 17, change:
  ```rust
  const EYE_HEIGHT: f32 = 0.6;
  ```
  To:
  ```rust
  pub const EYE_HEIGHT: f32 = 0.6;
  ```

- [ ] **Step 2: Add Bloom import**

  At the top of `src/player/controller.rs`, add to the existing `use bevy::prelude::*;` block (or on its own line):
  ```rust
  use bevy::post_process::bloom::Bloom;
  ```

- [ ] **Step 3: Add Bloom to camera spawn**

  In `spawn_player`, find the camera child spawn (lines 129–133):
  ```rust
  parent.spawn((
      Camera3d::default(),
      PlayerCamera::default(),
      Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
  ));
  ```
  Change to:
  ```rust
  parent.spawn((
      Camera3d::default(),
      PlayerCamera::default(),
      Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
      Bloom {
          intensity: 0.25,
          low_frequency_boost: 0.4,
          ..default()
      },
  ));
  ```
  Note: `Bloom` carries `#[require(Hdr)]` — this automatically enables HDR on the camera. No other changes needed for HDR.

- [ ] **Step 4: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```
  Expected: no errors.

- [ ] **Step 5: Commit**

  ```bash
  cd c:/Users/Kai/Qwat && git add src/player/controller.rs
  git commit -m "feat(vfx): add Bloom post-processing to player camera (HDR, intensity 0.25)"
  ```

---

## Chunk 2 — Particle Redesign

### Task 2: Redesign `charge_trail` effect

**Files:**
- Modify: `src/vfx/effects.rs:301-333` — replace `charge_trail_effect` body

- [ ] **Step 1: Replace `charge_trail_effect`**

  Replace the entire `charge_trail_effect` function (lines 302–333) with:
  ```rust
  /// Directional disc burst behind Breacher during Kinetic Charge (once, 40 particles).
  /// SetVelocityCircleModifier fires particles radially outward in the plane perpendicular
  /// to `axis`. The spawned entity is rotated so its Y axis faces the charge direction,
  /// making this a forward-facing ring burst that reads as propulsion exhaust.
  fn charge_trail_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
      let writer = ExprWriter::new();

      let lifetime = writer.lit(0.2_f32).expr();
      let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

      let center = writer.lit(Vec3::ZERO).expr();
      let radius = writer.lit(0.1_f32).expr();
      let init_pos = SetPositionSphereModifier {
          center,
          radius,
          dimension: ShapeDimension::Surface,
      };

      let center = writer.lit(Vec3::ZERO).expr();
      let axis   = writer.lit(Vec3::Y).expr();
      let speed  = writer.lit(12.0_f32).expr();
      let init_vel = SetVelocityCircleModifier { center, axis, speed };

      let size = writer.lit(0.04_f32).expr();
      let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

      let module = writer.finish();

      let gradient = HanabiGradient::linear(
          Vec4::new(0.7, 0.9, 1.0, 1.0), // bright blue-white
          Vec4::new(0.2, 0.5, 1.0, 0.0), // blue, transparent
      );

      let effect = EffectAsset::new(128, SpawnerSettings::once(40.0.into()), module)
          .with_name("charge_trail")
          .init(init_pos)
          .init(init_vel)
          .init(init_lifetime)
          .init(init_size)
          .render(ColorOverLifetimeModifier::new(gradient));

      effects.add(effect)
  }
  ```

- [ ] **Step 2: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```
  Expected: no errors.

- [ ] **Step 3: Commit**

  ```bash
  cd c:/Users/Kai/Qwat && git add src/vfx/effects.rs
  git commit -m "feat(vfx): charge_trail — directional disc burst, reads as propulsion exhaust"
  ```

---

### Task 3: Redesign `mine_explosion`, add `mine_smoke`, spawn both on detonation

**Files:**
- Modify: `src/vfx/effects.rs:264-299` — replace `mine_explosion_effect` body
- Modify: `src/vfx/effects.rs:11-24` — add `mine_smoke` field to `VfxAssets`
- Modify: `src/vfx/effects.rs:441-458` — add `mine_smoke_effect` function + initialize in `setup_vfx_assets`
- Modify: `src/vfx/mod.rs:88-94` — spawn `mine_smoke` alongside `mine_explosion` in `MineDetonate` branch

- [ ] **Step 1: Redesign `mine_explosion_effect`**

  Replace the entire `mine_explosion_effect` function (lines 264–299) with:
  ```rust
  /// Bright white-orange core burst when a proximity mine detonates (once, 80 particles).
  fn mine_explosion_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
      let writer = ExprWriter::new();

      let lifetime = writer.lit(0.35_f32).expr();
      let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

      let center = writer.lit(Vec3::ZERO).expr();
      let radius = writer.lit(0.2_f32).expr();
      let init_pos = SetPositionSphereModifier {
          center,
          radius,
          dimension: ShapeDimension::Volume,
      };

      let speed = writer.lit(9.0_f32).expr();
      let init_vel = SetVelocitySphereModifier { center, speed };

      let size = writer.lit(0.06_f32).expr();
      let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

      let module = writer.finish();

      let gradient = HanabiGradient::linear(
          Vec4::new(1.0, 0.85, 0.4, 1.0), // bright white-orange
          Vec4::new(1.0, 0.3, 0.0, 0.0),  // orange-red, transparent
      );

      let effect = EffectAsset::new(256, SpawnerSettings::once(80.0.into()), module)
          .with_name("mine_explosion")
          .init(init_pos)
          .init(init_vel)
          .init(init_lifetime)
          .init(init_size)
          .render(ColorOverLifetimeModifier::new(gradient));

      effects.add(effect)
  }
  ```

- [ ] **Step 2: Add `mine_smoke_effect` function**

  Add this new function just before `setup_vfx_assets` (i.e., after `dust_slide_effect`):
  ```rust
  /// Slow grey-tan smoke cloud spawned alongside mine_explosion (once, 40 particles).
  fn mine_smoke_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
      let writer = ExprWriter::new();

      let lifetime = writer.lit(0.9_f32).expr();
      let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

      let center = writer.lit(Vec3::ZERO).expr();
      let radius = writer.lit(0.4_f32).expr();
      let init_pos = SetPositionSphereModifier {
          center,
          radius,
          dimension: ShapeDimension::Surface,
      };

      let speed = writer.lit(1.8_f32).expr();
      let init_vel = SetVelocitySphereModifier { center, speed };

      let size = writer.lit(0.12_f32).expr();
      let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

      let module = writer.finish();

      let gradient = HanabiGradient::linear(
          Vec4::new(0.55, 0.50, 0.45, 0.6), // grey-tan, semi-opaque
          Vec4::new(0.40, 0.38, 0.35, 0.0), // fade out
      );

      let effect = EffectAsset::new(128, SpawnerSettings::once(40.0.into()), module)
          .with_name("mine_smoke")
          .init(init_pos)
          .init(init_vel)
          .init(init_lifetime)
          .init(init_size)
          .render(ColorOverLifetimeModifier::new(gradient));

      effects.add(effect)
  }
  ```

- [ ] **Step 3: Add `mine_smoke` to `VfxAssets`**

  In the `VfxAssets` struct (lines 11–24), add after `mine_explosion`:
  ```rust
  pub mine_smoke: Handle<EffectAsset>,
  ```

  In `setup_vfx_assets` (the `commands.insert_resource(VfxAssets { ... })` block), add after `mine_explosion`:
  ```rust
  mine_smoke: mine_smoke_effect(&mut effects),
  ```

- [ ] **Step 4: Spawn both effects on mine detonation**

  In `src/vfx/mod.rs`, find the `AbilityVfxKind::MineDetonate` branch (lines 88–93):
  ```rust
  AbilityVfxKind::MineDetonate => {
      commands.spawn((
          ParticleEffect::new(assets.mine_explosion.clone()),
          Transform::from_translation(*position),
          crate::game::DespawnAfter(Timer::from_seconds(1.0, TimerMode::Once)),
      ));
  }
  ```
  Replace with:
  ```rust
  AbilityVfxKind::MineDetonate => {
      commands.spawn((
          ParticleEffect::new(assets.mine_explosion.clone()),
          Transform::from_translation(*position),
          crate::game::DespawnAfter(Timer::from_seconds(1.0, TimerMode::Once)),
      ));
      commands.spawn((
          ParticleEffect::new(assets.mine_smoke.clone()),
          Transform::from_translation(*position),
          crate::game::DespawnAfter(Timer::from_seconds(1.5, TimerMode::Once)),
      ));
  }
  ```

- [ ] **Step 5: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```
  Expected: no errors.

- [ ] **Step 6: Commit**

  ```bash
  cd c:/Users/Kai/Qwat && git add src/vfx/effects.rs src/vfx/mod.rs
  git commit -m "feat(vfx): mine explosion two-layer burst — bright core + slow smoke"
  ```

---

### Task 4: Redesign `thermal_pulse` effect

**Files:**
- Modify: `src/vfx/effects.rs:370-401` — replace `thermal_pulse_effect` body

- [ ] **Step 1: Replace `thermal_pulse_effect`**

  Replace the entire `thermal_pulse_effect` function (lines 370–401) with:
  ```rust
  /// Cyan radial disc shockwave when Thermal Sight activates (once, 100 particles).
  /// Particles spawn on a flat horizontal circle and fire radially outward — reads as
  /// a "vision wave" sweeping the ground plane.
  fn thermal_pulse_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
      let writer = ExprWriter::new();

      let lifetime = writer.lit(0.4_f32).expr();
      let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

      // Spawn on a flat disc in the XZ plane
      let center = writer.lit(Vec3::ZERO).expr();
      let axis   = writer.lit(Vec3::Y).expr();
      let radius = writer.lit(0.1_f32).expr();
      let init_pos = SetPositionCircleModifier {
          center,
          axis,
          radius,
          dimension: ShapeDimension::Surface,
      };

      // Fire radially outward in the XZ plane
      let origin = writer.lit(Vec3::ZERO).expr();
      let t_axis = writer.lit(Vec3::Y).expr();
      let speed  = writer.lit(7.0_f32).expr();
      let init_vel = SetVelocityTangentModifier { origin, axis: t_axis, speed };

      let size = writer.lit(0.05_f32).expr();
      let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

      let module = writer.finish();

      let gradient = HanabiGradient::linear(
          Vec4::new(0.0, 0.9, 1.0, 1.0), // bright cyan
          Vec4::new(0.0, 0.6, 0.9, 0.0), // teal, transparent
      );

      let effect = EffectAsset::new(256, SpawnerSettings::once(100.0.into()), module)
          .with_name("thermal_pulse")
          .init(init_pos)
          .init(init_vel)
          .init(init_lifetime)
          .init(init_size)
          .render(ColorOverLifetimeModifier::new(gradient));

      effects.add(effect)
  }
  ```

- [ ] **Step 2: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```
  Expected: no errors.

- [ ] **Step 3: Commit**

  ```bash
  cd c:/Users/Kai/Qwat && git add src/vfx/effects.rs
  git commit -m "feat(vfx): thermal_pulse — radial disc shockwave replaces sphere burst"
  ```

---

## Chunk 3 — Screen Shake

### Task 5: Add `CameraShake`, `ShakeEvent`, and `tick_camera_shake` to `camera.rs`

**Files:**
- Modify: `src/player/camera.rs` — add component, event, system

- [ ] **Step 1: Add imports and `ShakeEvent`**

  At the top of `src/player/camera.rs`, replace:
  ```rust
  use bevy::prelude::*;
  use crate::player::input::InputState;
  ```
  With:
  ```rust
  use bevy::ecs::message::{Message, MessageReader};
  use bevy::prelude::*;
  use crate::game::Respawning;
  use crate::player::controller::Player;
  use crate::player::input::InputState;

  /// Written by ability casts and damage events; read by tick_camera_shake.
  #[derive(Message, Clone)]
  pub struct ShakeEvent {
      pub magnitude: f32,
  }
  ```

- [ ] **Step 2: Add `CameraShake` component**

  After the `PlayerCamera` impl block (after line 15), add:
  ```rust
  /// Attached to the player camera; drives time-decaying positional shake.
  #[derive(Component, Default)]
  pub struct CameraShake {
      pub trauma: f32,      // 0.0–1.0; accumulated from ShakeEvents
      last_offset: Vec2,    // shake offset applied last frame, subtracted next frame
  }
  ```

- [ ] **Step 3: Add `tick_camera_shake` system**

  After `update_camera_pitch`, add:
  ```rust
  /// Applies quadratic camera trauma shake in Update (after FixedUpdate tick_slide).
  /// Uses last_offset to additively remove the previous frame's offset before applying
  /// a new one — preserves any Y base set by tick_slide (crouch position).
  pub fn tick_camera_shake(
      mut shake_reader: MessageReader<ShakeEvent>,
      mut shake_query: Query<(&mut CameraShake, &mut Transform), With<PlayerCamera>>,
      player_query: Query<Has<Respawning>, With<Player>>,
      time: Res<Time>,
  ) {
      let Ok((mut shake, mut tf)) = shake_query.single_mut() else { return };
      let is_respawning = player_query.single().unwrap_or(false);

      // Always drain the reader to prevent message buildup
      for ev in shake_reader.read() {
          if !is_respawning {
              shake.trauma = (shake.trauma + ev.magnitude).min(1.0);
          }
      }

      // Remove last frame's offset (restores whatever tick_slide / other systems wrote)
      tf.translation.x -= shake.last_offset.x;
      tf.translation.y -= shake.last_offset.y;

      if is_respawning {
          shake.trauma = 0.0;
          shake.last_offset = Vec2::ZERO;
          return;
      }

      // Decay trauma (~0.25s full recovery from magnitude 1.0)
      shake.trauma = (shake.trauma - 4.0 * time.delta_secs()).max(0.0);

      // Quadratic feel: small trauma = barely visible, high trauma = dramatic
      let t = shake.trauma * shake.trauma;
      let max_offset = 0.04_f32;
      let ox = (time.elapsed_secs() * 37.1).sin() * max_offset * t;
      let oy = (time.elapsed_secs() * 29.3).cos() * max_offset * t;

      tf.translation.x += ox;
      tf.translation.y += oy;
      shake.last_offset = Vec2::new(ox, oy);
  }
  ```

- [ ] **Step 4: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```
  Expected: no errors.

---

### Task 6: Register `ShakeEvent` and `tick_camera_shake` in `PlayerPlugin`

**Files:**
- Modify: `src/player/mod.rs` — import, register event, register system, add `CameraShake` to camera spawn
- Modify: `src/player/controller.rs:129-133` — add `CameraShake` to camera bundle

- [ ] **Step 1: Update imports in `src/player/mod.rs`**

  Change line 9:
  ```rust
  use camera::{update_camera_pitch, PlayerCamera};
  ```
  To:
  ```rust
  use camera::{tick_camera_shake, update_camera_pitch, CameraShake, PlayerCamera, ShakeEvent};
  ```

- [ ] **Step 2: Register `ShakeEvent` and `tick_camera_shake` in `PlayerPlugin::build`**

  In `src/player/mod.rs`, inside `impl Plugin for PlayerPlugin`, add after `app.init_resource::<InputState>()`:
  ```rust
  .add_message::<ShakeEvent>()
  ```

  Add `tick_camera_shake` to the `Update` systems block (line 38):
  ```rust
  .add_systems(Update, (update_player_yaw, update_camera_pitch, tick_camera_shake).run_if(in_state(AppState::InGame)))
  ```

- [ ] **Step 3: Re-export `ShakeEvent` from `src/player/mod.rs`**

  After line 17 (`pub use controller::SelectedHero;`), add:
  ```rust
  pub use camera::ShakeEvent;
  ```

- [ ] **Step 4: Add `CameraShake` to camera bundle in `spawn_player`**

  In `src/player/controller.rs`, find the camera child spawn (lines 129–133) which now looks like:
  ```rust
  parent.spawn((
      Camera3d::default(),
      PlayerCamera::default(),
      Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
      Bloom { intensity: 0.25, low_frequency_boost: 0.4, ..default() },
  ));
  ```
  Add `CameraShake::default()`:
  ```rust
  parent.spawn((
      Camera3d::default(),
      PlayerCamera::default(),
      Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
      Bloom { intensity: 0.25, low_frequency_boost: 0.4, ..default() },
      crate::player::camera::CameraShake::default(),
  ));
  ```

- [ ] **Step 5: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```
  Expected: no errors.

- [ ] **Step 6: Commit**

  ```bash
  cd c:/Users/Kai/Qwat && git add src/player/camera.rs src/player/mod.rs src/player/controller.rs
  git commit -m "feat(vfx): CameraShake component + tick_camera_shake system wired to PlayerPlugin"
  ```

---

### Task 7: Wire `ShakeEvent` triggers

**Files:**
- Modify: `src/heroes/abilities.rs:427-442` — add `shake_writer` param, write on Breacher Q and Phantom Q
- Modify: `src/vfx/mod.rs:58-62` — add `shake_writer` param to `spawn_vfx`, write on `MineDetonate`
- Modify: `src/player/controller.rs` — add `player_damage_shake` system

- [ ] **Step 1: Wire shake on Breacher Q and Phantom Q in `use_abilities`**

  In `src/heroes/abilities.rs`, add to `use_abilities` parameter list (after `expanding_ring_assets`):
  ```rust
  mut shake_writer: MessageWriter<crate::player::ShakeEvent>,
  ```

  After the Breacher Q VFX write (line ~610, after `vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate { kind: crate::vfx::AbilityVfxKind::KineticChargeDash { .. }, .. })`), add:
  ```rust
  shake_writer.write(crate::player::ShakeEvent { magnitude: 0.6 });
  ```

  After the Phantom Q VFX write (line ~687, after `vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate { kind: crate::vfx::AbilityVfxKind::ThermalSightActivate, .. })`), add:
  ```rust
  shake_writer.write(crate::player::ShakeEvent { magnitude: 0.4 });
  ```

- [ ] **Step 2: Wire shake on mine detonation in `spawn_vfx`**

  In `src/vfx/mod.rs`, add to `spawn_vfx` parameter list:
  ```rust
  mut shake_writer: MessageWriter<crate::player::ShakeEvent>,
  ```

  In the `AbilityVfxKind::MineDetonate` branch (after the two `commands.spawn` calls added in Task 3), add:
  ```rust
  shake_writer.write(crate::player::ShakeEvent { magnitude: 0.5 });
  ```

- [ ] **Step 3: Add `player_damage_shake` system**

  In `src/player/controller.rs`, add after the `tick_sprint` function:
  ```rust
  /// Writes a ShakeEvent when the local player takes damage.
  pub fn player_damage_shake(
      mut damage_reader: bevy::ecs::message::MessageReader<crate::weapons::damage::DamageEvent>,
      mut shake_writer: bevy::ecs::message::MessageWriter<crate::player::camera::ShakeEvent>,
      player_query: Query<(), With<Player>>,
  ) {
      for event in damage_reader.read() {
          if player_query.get(event.target).is_ok() {
              shake_writer.write(crate::player::camera::ShakeEvent { magnitude: 0.3 });
          }
      }
  }
  ```

- [ ] **Step 4: Register `player_damage_shake` in `PlayerPlugin`**

  In `src/player/mod.rs`, update the import on line 10:
  ```rust
  use controller::{move_player, player_damage_shake, reset_movement_on_respawn, tick_slide, tick_sprint, update_grounded, update_player_yaw, Player};
  ```

  **Replace** (do not add a second `.add_systems` call) the Update systems line added in Task 6 Step 2 with:
  ```rust
  .add_systems(Update, (update_player_yaw, update_camera_pitch, tick_camera_shake, player_damage_shake).run_if(in_state(AppState::InGame)))
  ```

- [ ] **Step 5: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```
  Expected: no errors.

- [ ] **Step 6: Commit**

  ```bash
  cd c:/Users/Kai/Qwat && git add src/heroes/abilities.rs src/vfx/mod.rs src/player/controller.rs src/player/mod.rs
  git commit -m "feat(vfx): wire ShakeEvent triggers — Breacher Q (0.6), Phantom Q (0.4), mine (0.5), damage (0.3)"
  ```
