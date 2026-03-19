---
title: Bullet VFX & Hit Feedback
status: Implemented
---

# RFC 010 — Bullet VFX & Hit Feedback


## Design

**Date:** 2026-03-18
**Project:** Qwat (Bevy 0.18 FPS)
**Scope:** Improve bullet visual clarity and hit feedback legibility

---

## Overview

Two focused improvements:

1. **Bullet visual clarity** — player bullets are currently large and bright yellow, making them hard to track in motion. Halve the radius and switch to a muted brown-gray so they read as physical projectiles rather than glowing orbs.
2. **Hit feedback** — the crosshair color-change on hit is subtle and easy to miss. Replace (and supplement) it with a second crosshair layer rotated 45° (an "×") that flashes once per hit and fades out. The "+" crosshair remains static and unchanged.

Hit impact particles (`HitImpact` VFX) are currently disabled and produced broken square artifacts; they are removed as dead code in this RFC.

---

## Changes

### 1. Bullet size and color (`src/weapons/projectile.rs`)

| Property | Before | After |
|---|---|---|
| Mesh | `Sphere::new(0.02)` | `Sphere::new(0.01)` |
| Base color | `Color::srgb(1.0, 0.9, 0.3)` — bright yellow | `Color::srgb(0.55, 0.4, 0.25)` — muted brown |
| Emissive | `LinearRgba::new(5.0, 3.5, 0.5, 1.0)` — strong yellow glow | `LinearRgba::new(1.2, 0.8, 0.4, 1.0)` — dim warm glow |

Bot bullet color and size are unchanged (red-orange, already distinct).

### 2. "×" hit crosshair (`src/ui/mod.rs`)

The existing `HitMarker` resource already fires on each player hit and counts down `0.15` seconds. No new resource or system is needed.

In `draw_hud`, after the "+" lines are drawn, check `hit_marker.timer > 0.0` and draw four diagonal lines (NE / SE / SW / NW) at 45°. Each line starts at inner corner `(±gap, ±gap)` from center and extends to outer tip `(±(gap + len), ±(gap + len))` — where `gap = 4.0` and `len = 8.0` (base values; the "×" always uses the base length, even when Tactical Visor is active). Stroke thickness is the same as the "+" (`t = 1.5`). Alpha fades linearly: `alpha = (hit_marker.timer / 0.15 * 255.0) as u8`. Color: `(255, 80, 80, alpha)`.

The `if hit_active` branch in the `crosshair_color` computation is removed — the "×" flash is the hit signal. The resulting logic is `if ult_active { amber } else { white }`, preserving the Tactical Visor tint. As a result, the "+" crosshair no longer changes color on hit; the "×" overlay is the sole hit signal, by design.

### 3. Dead code removal

**`src/weapons/projectile.rs`** — in `move_projectiles`, remove the `hit_position` binding and the `vfx_writer.write(VfxEvent::HitImpact { ... })` call. If `vfx_writer` is then the only remaining `MessageWriter` usage in that function, also remove it from the function signature.

**`src/vfx/mod.rs`** — remove the `HitImpact` variant from `VfxEvent` and the disabled `HitImpact` arm from `spawn_vfx`.

**`src/vfx/effects.rs`** — remove the `hit_impact_effect` constructor, the `hit_impact` field from `VfxAssets`, and its initialization in `setup_vfx_assets`.

---

## Constraints and Non-Goals

- Bot bullet appearance unchanged
- No new crates, no new Bevy systems
- No audio
- No network / replication

---

## Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Remove broken HitImpact dead code, halve player bullet size, change bullet color to muted brown, and add a fading "×" crosshair overlay that flashes once on each hit.

**Architecture:** Three independent edits across four files — no new types, no new systems. Dead code is removed first so the codebase compiles cleanly throughout. Visual changes are purely cosmetic constant replacements and a small egui draw block addition.

**Tech Stack:** Rust, Bevy 0.18, egui (via bevy_egui)

---

## Chunk 1: Dead code removal

### Task 1: Remove HitImpact across all three files

**Files:**
- Modify: `src/weapons/projectile.rs:98-99`
- Modify: `src/vfx/mod.rs:15` and `src/vfx/mod.rs:71-73`
- Modify: `src/vfx/effects.rs:14` and `src/vfx/effects.rs:71-112` and `src/vfx/effects.rs:453`

- [x] **Step 1: Remove hit_position and vfx_writer.write in `move_projectiles`**

In `src/weapons/projectile.rs`, inside `move_projectiles`, the hit branch currently reads:

```rust
            commands.entity(entity).despawn();
            let hit_position = transform.translation + *direction * hit.distance;
            vfx_writer.write(crate::vfx::VfxEvent::HitImpact { position: hit_position });
        } else {
```

Replace with:

```rust
            commands.entity(entity).despawn();
        } else {
```

- [x] **Step 2: Remove `vfx_writer` parameter from `move_projectiles`**

`vfx_writer` is only used for the `HitImpact` write — after Step 1 it is unused. Remove it from the function signature and imports:

Remove this line from the function parameters:
```rust
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
```

- [x] **Step 3: Remove `HitImpact` variant from `VfxEvent` in `src/vfx/mod.rs`**

Current enum:
```rust
pub enum VfxEvent {
    MuzzleFlash { origin: Vec3, direction: Vec3 },
    HitImpact { position: Vec3 },
    ProjectileTrail { entity: Entity },
    AbilityActivate { kind: AbilityVfxKind, position: Vec3 },
    Death { entity: Entity },
}
```

Remove the `HitImpact` line:
```rust
pub enum VfxEvent {
    MuzzleFlash { origin: Vec3, direction: Vec3 },
    ProjectileTrail { entity: Entity },
    AbilityActivate { kind: AbilityVfxKind, position: Vec3 },
    Death { entity: Entity },
}
```

- [x] **Step 4: Remove the disabled `HitImpact` arm from `spawn_vfx`**

Remove:
```rust
            VfxEvent::HitImpact { .. } => {
                // Disabled — particles appeared as red squares
            }
```

- [x] **Step 5: Remove `hit_impact` field from `VfxAssets` in `src/vfx/effects.rs`**

Remove this line from the struct:
```rust
    pub hit_impact: Handle<EffectAsset>,
```

- [x] **Step 6: Remove `hit_impact_effect` constructor function**

Delete the entire function from line 71 to 112:
```rust
/// Red-orange sparks (~30 particles, once, hemisphere scatter).
fn hit_impact_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    // ... (entire body) ...
}
```

- [x] **Step 7: Remove `hit_impact` initialization in `setup_vfx_assets`**

Remove this line:
```rust
        hit_impact:           hit_impact_effect(&mut effects),
```

- [x] **Step 8: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -10
```

Expected: no errors.

- [x] **Step 9: Commit**

```bash
git add src/weapons/projectile.rs src/vfx/mod.rs src/vfx/effects.rs
git commit -m "refactor(vfx): remove dead HitImpact event, effect, and emit site"
```

---

## Chunk 2: Visual improvements

### Task 2: Bullet size and color

**Files:**
- Modify: `src/weapons/projectile.rs:23-29`

- [x] **Step 1: Update player bullet mesh, color, and emissive**

In `setup_projectile_assets`, replace the player_material block and mesh:

```rust
        mesh: meshes.add(Sphere::new(0.01)),
        player_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.4, 0.25),
            emissive: LinearRgba::new(1.2, 0.8, 0.4, 1.0),
            unlit: true,
            ..default()
        }),
```

Also update the doc comment on `player_material`:
```rust
    /// Player bullet: muted brown
    pub player_material: Handle<StandardMaterial>,
```

Bot bullet (`bot_material`) is unchanged.

- [x] **Step 2: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -10
```

Expected: no errors.

- [x] **Step 3: Commit**

```bash
git add src/weapons/projectile.rs
git commit -m "feat(vfx): halve player bullet size and change color to muted brown"
```

---

### Task 3: "×" hit crosshair overlay

**Files:**
- Modify: `src/ui/mod.rs:330-367`

- [x] **Step 1: Remove the `hit_active` branch from `crosshair_color`**

Current code at line 330:
```rust
    let hit_active = hit_marker.timer > 0.0;
    let crosshair_color = if hit_active {
        egui::Color32::from_rgb(255, 80, 80)
    } else if ult_active {
        egui::Color32::from_rgb(255, 200, 60)
    } else {
        egui::Color32::WHITE
    };
```

Replace with:
```rust
    let crosshair_color = if ult_active {
        egui::Color32::from_rgb(255, 200, 60)
    } else {
        egui::Color32::WHITE
    };
```

Also remove the now-unused `hit_active` binding — it will be reintroduced inline in Step 2.

- [x] **Step 2: Add the "×" overlay after the "+" lines**

After the closing brace of the `if !ult_active { fg.circle_filled(...) }` block (line 367), add:

```rust
    // ── Hit "×" overlay — flashes once per hit, fades over 0.15 s ────────
    if hit_marker.timer > 0.0 {
        let alpha = (hit_marker.timer / 0.15 * 255.0).clamp(0.0, 255.0) as u8;
        let x_color = egui::Color32::from_rgba_unmultiplied(255, 80, 80, alpha);
        let x_gap = 4.0_f32;
        let x_len = 8.0_f32;
        // NW ray
        fg.line_segment(
            [
                egui::pos2(center.x - x_gap,         center.y - x_gap),
                egui::pos2(center.x - x_gap - x_len, center.y - x_gap - x_len),
            ],
            egui::Stroke::new(t, x_color),
        );
        // SE ray
        fg.line_segment(
            [
                egui::pos2(center.x + x_gap,         center.y + x_gap),
                egui::pos2(center.x + x_gap + x_len, center.y + x_gap + x_len),
            ],
            egui::Stroke::new(t, x_color),
        );
        // NE ray
        fg.line_segment(
            [
                egui::pos2(center.x + x_gap,         center.y - x_gap),
                egui::pos2(center.x + x_gap + x_len, center.y - x_gap - x_len),
            ],
            egui::Stroke::new(t, x_color),
        );
        // SW ray
        fg.line_segment(
            [
                egui::pos2(center.x - x_gap,         center.y + x_gap),
                egui::pos2(center.x - x_gap - x_len, center.y + x_gap + x_len),
            ],
            egui::Stroke::new(t, x_color),
        );
    }
```

- [x] **Step 3: Compile-check**

```bash
cd c:/Users/Kai/Qwat && cargo check 2>&1 | tail -10
```

Expected: no errors.

- [x] **Step 4: Commit**

```bash
git add src/ui/mod.rs
git commit -m "feat(ui): add fading x crosshair overlay on hit, remove crosshair color-change"
```

---
