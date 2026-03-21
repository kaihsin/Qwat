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

> Use `superpowers:writing-plans` to expand this into a chunked implementation plan.
