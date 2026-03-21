---
title: VFX & Movement Polish
status: Draft
---

# RFC 011 — VFX & Movement Polish

## Design

**Date:** 2026-03-18
**Project:** Qwat (Bevy 0.18 FPS)
**Scope:** Phantom Q screen tint, Breacher Q expanding ring, sprint toggle, ground slide

---

## Overview

Four focused improvements:

1. **Phantom Q tint** — Thermal Sight active state has no distinct screen overlay; Phantom and Soldier both use the same amber border. Replace with a dark desaturate dim + cyan screen-edge glow while `ThermalSight` is present on the player.
2. **Breacher Q ring** — The ready-indicator ring is too large; shrink it. On cast, spawn an expanding blue ring that grows outward over the dash duration. Also bump charge distance from 8 m → 10 m.
3. **Sprint toggle** — Remove stamina and cooldown. Shift toggles sprint on/off unconditionally.
4. **Ground slide** — Ctrl while sprinting + grounded = slide: capsule shrinks, camera drops, player locked to forward direction at sprint speed for 0.5 s. Jump during slide preserves horizontal momentum. Hanabi dust trail spawned as child entity for the slide duration.

---

## Changes

### 1. Phantom Q — Thermal Sight screen tint (`src/ui/mod.rs`)

| Condition | Before | After |
|---|---|---|
| Soldier ult active | Amber border strips + amber crosshair | Unchanged |
| Phantom ult active (`ThermalSight` present) | Same amber border (wrong) | Dark full-screen dim + cyan border strips |
| Phantom ult inactive | No overlay | No overlay |

**Dark dim:** `Painter::filled_rect(screen, Color32::from_rgba_unmultiplied(8, 8, 20, 110))` — near-black with a slight blue cast, 43 % opacity. Applied before the cyan strips so strips appear on top.

**Cyan border:** Same four-strip technique as the amber overlay, but color `Color32::from_rgb(0, 200, 220)`, border width `8.0` (vs Soldier's `6.0`), alpha `200` (more vivid).

`draw_hud` gains a new query param `thermal_query: Query<(), With<ThermalSight>>`. The `ult_active` variable is renamed `soldier_ult_active` and gated on `!thermal_active` to prevent amber overlay bleed-through when playing Phantom.

---

### 2. Breacher Q — Ring changes

#### 2a. Shrink ready-indicator (`src/heroes/abilities.rs`)

`setup_charge_indicator_assets`: `Annulus::new(0.3, 0.5)` → `Annulus::new(0.12, 0.20)`.

#### 2b. Bump charge distance (`src/heroes/roster/breacher.rs` + `src/heroes/abilities.rs`)

| Location | Before | After |
|---|---|---|
| `breacher.rs` — `charge_distance` | `8.0` | `10.0` |
| `abilities.rs` — hardcoded speed in `tick_kinetic_charge` | `20.0_f32` (8 m / 0.4 s) | `25.0_f32` (10 m / 0.4 s) |

#### 2c. Expanding ring on cast (`src/heroes/abilities.rs`)

New `ExpandingRing` component drives a world-space flat ring that grows from nothing to a 3 m radius over the 0.4 s charge duration:

```rust
#[derive(Component)]
pub struct ExpandingRing {
    pub elapsed: f32,
    pub duration: f32,
    pub max_radius: f32,
}
```

New `ExpandingRingAssets` resource holds a pre-built `Handle<Mesh>` (`Annulus::new(0.85, 1.0)`) and a `Handle<StandardMaterial>` (blue emissive, unlit, alpha blend):

```rust
StandardMaterial {
    base_color: Color::srgba(0.2, 0.6, 1.0, 0.7),
    emissive: LinearRgba::new(0.5, 2.0, 5.0, 1.0),
    unlit: true,
    alpha_mode: AlphaMode::Blend,
    ..default()
}
```

Spawned at the player's feet (y = 0) when Q fires, with `Transform::IDENTITY` (scale grows in `tick_expanding_rings`). The system:

```rust
pub fn tick_expanding_rings(
    mut commands: Commands,
    mut query: Query<(Entity, &mut ExpandingRing, &mut Transform)>,
    time: Res<Time>,
) {
    for (entity, mut ring, mut tf) in &mut query {
        ring.elapsed += time.delta_secs();
        let t = (ring.elapsed / ring.duration).min(1.0);
        let radius = ring.max_radius * t;
        tf.scale = Vec3::new(radius, 1.0, radius);
        // Fade alpha linearly from 0.7 → 0 — handled by alpha on the material;
        // for simplicity, despawn when elapsed >= duration.
        if ring.elapsed >= ring.duration {
            commands.entity(entity).despawn();
        }
    }
}
```

---

### 3. Sprint toggle (`src/player/controller.rs`)

Remove `SPRINT_DURATION`, `SPRINT_COOLDOWN`. Slim `SprintAbility` to a single field:

```rust
#[derive(Component, Default)]
pub struct SprintAbility {
    pub active: bool,
}
```

`tick_sprint` becomes:

```rust
pub fn tick_sprint(
    input: Res<InputState>,
    mut query: Query<&mut SprintAbility, With<Player>>,
) {
    let Ok(mut sprint) = query.single_mut() else { return };
    if input.ability_shift {
        sprint.active = !sprint.active;
    }
}
```

`input.ability_shift` is already `just_pressed` (see `input.rs:91`), so toggling on it is correct.

`move_player` is unchanged — it already reads `sprint_opt.map(|s| s.active)`.

---

### 4. Ground slide (`src/player/input.rs`, `src/player/controller.rs`, `src/vfx/effects.rs`, `src/vfx/mod.rs`)

#### InputState addition (`src/player/input.rs`)

New field `glide: bool`. In `gather_input`, before the abilities block:

```rust
input.glide = keyboard.just_pressed(KeyCode::ControlLeft)
    || keyboard.just_pressed(KeyCode::ControlRight);
```

#### Sliding component + constants (`src/player/controller.rs`)

```rust
const EYE_HEIGHT_SLIDE: f32 = 0.1;
const SLIDE_DURATION:   f32 = 0.5;

#[derive(Component)]
pub struct Sliding {
    pub remaining: f32,
    pub direction: Vec3,
    /// Child entity holding the dust ParticleEffect.
    pub dust_entity: Entity,
}
```

#### `tick_slide` system (`src/player/controller.rs`)

Handles the full slide lifecycle — start, tick, and end:

```rust
pub fn tick_slide(
    mut commands: Commands,
    input: Res<InputState>,
    time: Res<Time>,
    mut player_query: Query<(
        Entity,
        &Player,
        &Grounded,
        &SprintAbility,
        Option<&mut Sliding>,
        &mut LinearVelocity,
        Has<Respawning>,
    ), With<Player>>,
    mut camera_query: Query<&mut Transform, With<PlayerCamera>>,
    vfx_assets: Option<Res<crate::vfx::effects::VfxAssets>>,
) {
    let Ok((
        player_entity, player, grounded, sprint, sliding_opt, mut velocity, is_respawning
    )) = player_query.single_mut() else { return };

    if is_respawning { return; }

    // ── Start slide ────────────────────────────────────────────────────────
    if sliding_opt.is_none() && input.glide && sprint.active && grounded.0 {
        // Compute flat forward direction from current velocity
        let dir = Vec3::new(velocity.x, 0.0, velocity.z).normalize_or_zero();
        let dir = if dir == Vec3::ZERO {
            // Facing direction fallback: use player yaw
            Quat::from_rotation_y(player.yaw) * Vec3::NEG_Z
        } else { dir };

        // Shrink capsule
        commands.entity(player_entity).insert(Collider::capsule(0.4, 0.4));

        // Lower camera
        if let Ok(mut cam_tf) = camera_query.single_mut() {
            cam_tf.translation.y = EYE_HEIGHT_SLIDE;
        }

        // Spawn dust trail child
        let dust_entity = if let Some(va) = vfx_assets.as_ref() {
            commands.spawn((
                bevy_hanabi::ParticleEffect::new(va.dust_slide.clone()),
                Transform::from_translation(
                    // Positioned at player feet in world — parented below
                    Vec3::ZERO,
                ),
            )).id()
        } else {
            commands.spawn(Transform::default()).id() // dummy if assets unavailable
        };
        // Parent dust entity to player
        commands.entity(player_entity).add_child(dust_entity);

        commands.entity(player_entity).insert(Sliding {
            remaining: SLIDE_DURATION,
            direction: dir,
            dust_entity,
        });
        return;
    }

    // ── Tick slide ─────────────────────────────────────────────────────────
    let Some(mut sliding) = sliding_opt else { return };

    let base_speed = MOVE_SPEED * SPRINT_MULTIPLIER;
    velocity.x = sliding.direction.x * base_speed;
    velocity.z = sliding.direction.z * base_speed;

    // Slide-jump: preserve horizontal momentum, end slide
    if input.jump && grounded.0 {
        velocity.y = JUMP_IMPULSE;
        // Fall through to end-slide cleanup below
        sliding.remaining = 0.0;
    }

    sliding.remaining -= time.delta_secs();

    // ── End slide ──────────────────────────────────────────────────────────
    if sliding.remaining <= 0.0 {
        commands.entity(sliding.dust_entity).despawn();
        commands.entity(player_entity)
            .insert(Collider::capsule(0.4, 1.0))
            .remove::<Sliding>();
        if let Ok(mut cam_tf) = camera_query.single_mut() {
            cam_tf.translation.y = EYE_HEIGHT;
        }
    }
}
```

#### `move_player` guard

Add `Has<Sliding>` to the query tuple. Skip horizontal velocity assignment while sliding:

```rust
let is_sliding = /* Has<Sliding> result */;
// ...
if !is_sliding {
    velocity.x = wish_dir.x * speed;
    velocity.z = wish_dir.z * speed;
}
// jump while NOT sliding (slide-jump is handled in tick_slide)
if input.jump && grounded.0 && !is_sliding {
    velocity.y = JUMP_IMPULSE;
    input.jump = false;
}
```

#### Dust slide effect (`src/vfx/effects.rs`)

```rust
/// Warm tan/grey dust puff (~20/s, looping, low scatter).
fn dust_slide_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    let lifetime = writer.lit(0.4_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.3_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center, radius,
        dimension: ShapeDimension::Surface,
    };

    // Low lateral scatter, slight upward drift
    let speed = writer.lit(1.2_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let size = writer.lit(0.05_f32).expr();
    let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.75, 0.65, 0.50, 0.8), // warm tan
        Vec4::new(0.55, 0.50, 0.40, 0.0), // fade out
    );

    let effect = EffectAsset::new(64, SpawnerSettings::rate(20.0.into()), module)
        .with_name("dust_slide")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .init(init_size)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}
```

Add `dust_slide: Handle<EffectAsset>` to `VfxAssets` and initialize in `setup_vfx_assets`.

---

## Constraints and Non-Goals

- No audio
- No network / replication
- No new crates
- Slide camera transition is instant snap (no lerp)
- `ExpandingRing` opacity is fixed on the material — no per-frame alpha fade (despawn at end of duration is sufficient for a 0.4 s effect)
- Sprint auto-disables on slide start (slide takes over movement)

---

## Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Phantom Q cyan tint, Breacher expanding ring + larger charge, sprint toggle, ground slide with capsule shrink + dust trail.

**Architecture:** Four independent chunks. Each chunk is self-contained and can be implemented and committed in isolation.

**Tech Stack:** Rust, Bevy 0.18, avian3d, egui (bevy_egui), bevy_hanabi

---

## Chunk 1 — Phantom Q screen tint

**Files:** `src/ui/mod.rs`

- [ ] **Step 1: Add `ThermalSight` query parameter to `draw_hud`**

  Import `ThermalSight` at the top of `src/ui/mod.rs`:
  ```rust
  use crate::heroes::abilities::ThermalSight;
  ```

  Add to `draw_hud` function parameters:
  ```rust
  thermal_query: Query<(), With<ThermalSight>>,
  ```

- [ ] **Step 2: Add `thermal_active` boolean and rename `ult_active`**

  Replace the current line:
  ```rust
  let ult_active = hero.map(|h| h.abilities.ult.is_active()).unwrap_or(false);
  ```
  With:
  ```rust
  let thermal_active = thermal_query.single().is_ok();
  let soldier_ult_active = !thermal_active && hero.map(|h| h.abilities.ult.is_active()).unwrap_or(false);
  ```

  Replace all remaining uses of `ult_active` in `draw_hud` with `soldier_ult_active`.

- [ ] **Step 3: Add Phantom thermal overlay block**

  After the `// ── Tactical Visor overlay` block (around line 265), add:

  ```rust
  // ── Thermal Sight overlay ──────────────────────────────────────────────
  if thermal_active {
      // Dark desaturate dim
      let bg = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, "thermal_dim".into()));
      bg.rect_filled(screen, 0.0, egui::Color32::from_rgba_unmultiplied(8, 8, 20, 110));

      // Cyan screen-edge border (4 strips)
      let border = 8.0_f32;
      let cyan = egui::Color32::from_rgba_unmultiplied(0, 200, 220, 200);
      let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, "thermal_border".into()));
      // Top
      fg.rect_filled(egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, screen.min.y + border)), 0.0, cyan);
      // Bottom
      fg.rect_filled(egui::Rect::from_min_max(egui::pos2(screen.min.x, screen.max.y - border), screen.max), 0.0, cyan);
      // Left
      fg.rect_filled(egui::Rect::from_min_max(screen.min, egui::pos2(screen.min.x + border, screen.max.y)), 0.0, cyan);
      // Right
      fg.rect_filled(egui::Rect::from_min_max(egui::pos2(screen.max.x - border, screen.min.y), screen.max), 0.0, cyan);
  }
  ```

- [ ] **Step 4: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```

  Expected: no errors.

- [ ] **Step 5: Commit**

  ```bash
  git add src/ui/mod.rs
  git commit -m "feat(vfx): add Phantom Q cyan desaturate tint, fix amber overlay bleed-through"
  ```

---

## Chunk 2 — Breacher Q ring

**Files:** `src/heroes/roster/breacher.rs`, `src/heroes/abilities.rs`, `src/main.rs` (or plugin registration)

- [ ] **Step 1: Bump charge distance in `breacher.rs`**

  Change:
  ```rust
  charge_distance: 8.0,
  ```
  To:
  ```rust
  charge_distance: 10.0,
  ```

- [ ] **Step 2: Fix hardcoded charge speed in `tick_kinetic_charge`**

  In `src/heroes/abilities.rs` around line 630:
  ```rust
  let charge_speed = 20.0_f32;
  ```
  Change to:
  ```rust
  let charge_speed = 25.0_f32; // 10 m / 0.4 s
  ```

- [ ] **Step 3: Shrink ChargeIndicator annulus**

  In `setup_charge_indicator_assets` (`src/heroes/abilities.rs` around line 679):
  ```rust
  let mesh = meshes.add(Annulus::new(0.3, 0.5));
  ```
  Change to:
  ```rust
  let mesh = meshes.add(Annulus::new(0.12, 0.20));
  ```

- [ ] **Step 4: Add `ExpandingRing` component and `ExpandingRingAssets` resource**

  In `src/heroes/abilities.rs`, after the `ChargeIndicator` block (around line 686), add:

  ```rust
  /// Spawned on cast of Kinetic Charge; grows outward over the dash duration.
  #[derive(Component)]
  pub struct ExpandingRing {
      pub elapsed: f32,
      pub duration: f32,
      pub max_radius: f32,
  }

  #[derive(Resource)]
  pub struct ExpandingRingAssets {
      pub mesh: Handle<Mesh>,
      pub material: Handle<StandardMaterial>,
  }

  pub fn setup_expanding_ring_assets(
      mut commands: Commands,
      mut meshes: ResMut<Assets<Mesh>>,
      mut materials: ResMut<Assets<StandardMaterial>>,
  ) {
      commands.insert_resource(ExpandingRingAssets {
          mesh: meshes.add(Annulus::new(0.85, 1.0)),
          material: materials.add(StandardMaterial {
              base_color: Color::srgba(0.2, 0.6, 1.0, 0.7),
              emissive: LinearRgba::new(0.5, 2.0, 5.0, 1.0),
              unlit: true,
              alpha_mode: AlphaMode::Blend,
              ..default()
          }),
      });
  }

  pub fn tick_expanding_rings(
      mut commands: Commands,
      mut query: Query<(Entity, &mut ExpandingRing, &mut Transform)>,
      time: Res<Time>,
  ) {
      for (entity, mut ring, mut tf) in &mut query {
          ring.elapsed += time.delta_secs();
          let t = (ring.elapsed / ring.duration).min(1.0);
          let r = ring.max_radius * t;
          tf.scale = Vec3::new(r, 1.0, r);
          if ring.elapsed >= ring.duration {
              commands.entity(entity).despawn();
          }
      }
  }
  ```

- [ ] **Step 5: Spawn `ExpandingRing` in `use_abilities` Breacher Q branch**

  Add `expanding_ring_assets: Option<Res<ExpandingRingAssets>>` to `use_abilities` parameters.

  In the Breacher Q branch (around line 485, after `vfx_writer.write(...)`), add:

  ```rust
  if let Some(era) = expanding_ring_assets.as_ref() {
      commands.spawn((
          crate::game::GameWorld,
          ExpandingRing {
              elapsed: 0.0,
              duration: charge_duration,
              max_radius: 3.0,
          },
          Mesh3d(era.mesh.clone()),
          MeshMaterial3d(era.material.clone()),
          Transform {
              translation: Vec3::new(player_translation.x, 0.05, player_translation.z),
              ..default()
          },
          GlobalTransform::default(),
          Visibility::Visible,
          InheritedVisibility::default(),
          ViewVisibility::default(),
      ));
  }
  ```

- [ ] **Step 6: Register `setup_expanding_ring_assets` and `tick_expanding_rings`**

  In `src/main.rs` (or the heroes plugin), add to `Startup`:
  ```rust
  setup_expanding_ring_assets,
  ```
  And to `Update` (in the `InGame` set):
  ```rust
  tick_expanding_rings,
  ```

- [ ] **Step 7: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```

  Expected: no errors.

- [ ] **Step 8: Commit**

  ```bash
  git add src/heroes/roster/breacher.rs src/heroes/abilities.rs src/main.rs
  git commit -m "feat(vfx): Breacher expanding ring on charge, smaller indicator, 10m dash"
  ```

---

## Chunk 3 — Sprint toggle

**Files:** `src/player/controller.rs`

- [ ] **Step 1: Remove stamina constants and slim `SprintAbility`**

  Remove lines:
  ```rust
  pub const SPRINT_DURATION: f32 = 3.0;
  pub const SPRINT_COOLDOWN: f32 = 8.0;
  ```

  Replace `SprintAbility` struct and its `Default` impl:
  ```rust
  /// Universal sprint state — present on the player entity for all heroes.
  #[derive(Component, Default)]
  pub struct SprintAbility {
      pub active: bool,
  }
  ```

- [ ] **Step 2: Rewrite `tick_sprint`**

  Replace the entire function body:
  ```rust
  /// Toggle sprint on Shift just-pressed.
  pub fn tick_sprint(
      input: Res<InputState>,
      mut query: Query<&mut SprintAbility, With<Player>>,
  ) {
      let Ok(mut sprint) = query.single_mut() else { return };
      if input.ability_shift {
          sprint.active = !sprint.active;
      }
  }
  ```

  Remove the `time: Res<Time>` parameter (no longer needed).

- [ ] **Step 3: Update unit tests**

  Remove or replace the two existing sprint tests (`sprint_drains_stamina_while_held`, `sprint_deactivates_when_stamina_empty`) with:

  ```rust
  #[test]
  fn sprint_toggles_on_shift() {
      let mut s = SprintAbility::default();
      assert!(!s.active);
      // Simulate toggle on
      s.active = !s.active;
      assert!(s.active);
      // Simulate toggle off
      s.active = !s.active;
      assert!(!s.active);
  }
  ```

- [ ] **Step 4: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```

  Expected: no errors.

- [ ] **Step 5: Commit**

  ```bash
  git add src/player/controller.rs
  git commit -m "feat(movement): replace sprint stamina/cooldown with Shift toggle"
  ```

---

## Chunk 4 — Ground slide

**Files:** `src/player/input.rs`, `src/player/controller.rs`, `src/vfx/effects.rs`, `src/vfx/mod.rs`, `src/main.rs`

- [ ] **Step 1: Add `glide` field to `InputState`**

  In `src/player/input.rs`, add to the `InputState` struct:
  ```rust
  pub glide: bool,
  ```

  In `gather_input`, before the abilities block, add:
  ```rust
  input.glide = keyboard.just_pressed(KeyCode::ControlLeft)
      || keyboard.just_pressed(KeyCode::ControlRight);
  ```

- [ ] **Step 2: Add `dust_slide` effect to `VfxAssets`**

  In `src/vfx/effects.rs`, add to `VfxAssets`:
  ```rust
  pub dust_slide: Handle<EffectAsset>,
  ```

  Add the constructor function (see Design section above) and initialize in `setup_vfx_assets`:
  ```rust
  dust_slide: dust_slide_effect(&mut effects),
  ```

- [ ] **Step 3: Add `Sliding` component and constants to `controller.rs`**

  Add constants after existing `EYE_HEIGHT`:
  ```rust
  const EYE_HEIGHT_SLIDE: f32 = 0.1;
  const SLIDE_DURATION:   f32 = 0.5;
  ```

  Add component:
  ```rust
  /// Present on the player while a ground slide is active.
  #[derive(Component)]
  pub struct Sliding {
      pub remaining: f32,
      pub direction: Vec3,
      /// Child entity holding the dust ParticleEffect; despawned on slide end.
      pub dust_entity: Entity,
  }
  ```

  Add required imports at the top:
  ```rust
  use bevy_hanabi::ParticleEffect;
  use crate::vfx::effects::VfxAssets;
  ```

- [ ] **Step 4: Add `tick_slide` system**

  Add the full `tick_slide` system as described in the Design section (start slide, tick override velocity, handle slide-jump, end slide — restoring capsule + camera + despawning dust).

  Key implementation notes:
  - Start condition: `sliding_opt.is_none() && input.glide && sprint.active && grounded.0`
  - Slide direction: normalize current horizontal velocity; fallback to yaw-forward if zero
  - Slide speed: `MOVE_SPEED * SPRINT_MULTIPLIER`
  - Slide-jump: set `velocity.y = JUMP_IMPULSE`, set `sliding.remaining = 0.0` (triggers end-slide cleanup on same frame tick)
  - `input.jump` is NOT consumed here (leave it set `false` via the existing consume-in-move-player path) — instead set remaining to 0 and let the end-slide path run; the jump flag will be consumed normally by the guard added in Step 5

- [ ] **Step 5: Guard `move_player` horizontal assignment behind `!is_sliding`**

  Add `Has<Sliding>` to `move_player`'s query tuple. Then:

  ```rust
  // Preserve vertical velocity (gravity); replace horizontal — unless sliding
  if !is_sliding {
      velocity.x = wish_dir.x * speed;
      velocity.z = wish_dir.z * speed;
  }

  if input.jump && grounded.0 && !is_sliding {
      velocity.y = JUMP_IMPULSE;
      input.jump = false;
  }
  ```

  Remove the original unconditional jump block (it's now inside the `!is_sliding` guard).

- [ ] **Step 6: Register `tick_slide` in the game plugin / `main.rs`**

  Add to the `Update` `InGame` system set, ordered to run before `move_player`:
  ```rust
  tick_slide.before(move_player),
  ```

- [ ] **Step 7: Compile-check**

  ```bash
  cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -20
  ```

  Expected: no errors.

- [ ] **Step 8: Commit**

  ```bash
  git add src/player/input.rs src/player/controller.rs src/vfx/effects.rs src/vfx/mod.rs src/main.rs
  git commit -m "feat(movement): add ground slide with capsule crouch, slide-jump, dust trail"
  ```

---
