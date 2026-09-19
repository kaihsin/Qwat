---
title: Blocky Characters
status: Draft
---

# RFC 012 — Blocky Characters

## Design

**Date:** 2026-09-19
**Project:** Qwat (Bevy 0.18 FPS)
**Scope:** Minecraft-style cube character rig for bots, Phantom decoy, Thermal Sight, death corpses, and first-person arms; per-hero skins designed for future skin variants.

---

## Overview

Every character is currently a capsule mesh. Replace it with a procedural, Minecraft-proportioned rig built from flat-colored `Cuboid` meshes: head, torso, two arms, two legs, plus eye cubes and per-skin accessory cubes. Limbs are child entities with pivots at the neck, shoulders and hips so they can be animated in code.

Goals:

1. **One rig, many consumers.** Bots, decoy, corpse and the thermal x-ray all use the same `spawn_blocky_rig`. The first-person arms reuse the same arm geometry.
2. **Per-hero appearance.** Each hero has its own skin (palette + accessories). Team identity is **not** encoded in the model — the existing world-space health bars already do that (ally green, enemy red, `src/ui/mod.rs:573-587`).
3. **Skin-extensible.** Skins are static data on `HeroDefinition`; a future skin-select UI only needs to set an index on `HeroInstance`.
4. **Animation.** Walk swing driven by movement, attack pose with head pitch and fire recoil, stiff topple on death.

Colliders and gameplay are unchanged, with one exception: the headshot zone moves down to the visual head's center, which requires a projectile-side headshot test (see *HeadZone*).

### Supersedes

`docs/superpowers/plans/2026-03-29-character-skin-system.md` (untracked; GLB mesh-swap + RON registry skin system) is superseded by this RFC's procedural skin model. `HeroDefinition::model_path` / `HeroModelAssets` are left in place and untouched; they remain a glTF escape hatch.

---

## Geometry

Unit: one Minecraft pixel, `PX = 1.8 / 32 = 0.05625 m`, so a 32 px tall character exactly fills the existing capsule (`Collider::capsule(0.4, 1.0)` → y ∈ [-0.9, 0.9] around the body origin).

| Part | Size (px, x×y×z) | Pivot (body space, m) | Cube center relative to pivot |
|---|---|---|---|
| Head | 8×8×8 | neck `(0, 0.45, 0)` | `(0, +4 PX, 0)` → world center y = 0.675, top = 0.9 |
| Torso | 8×12×4 | `(0, -0.225, 0)` (hip line) | `(0, +6 PX, 0)` → spans y ∈ [-0.225, 0.45] |
| Arm L / R | 4×12×4 | shoulder `(∓6 PX, 0.3375, 0)` | `(0, -4 PX, 0)` → spans y ∈ [-0.225, 0.45] |
| Leg L / R | 4×12×4 | hip `(∓2 PX, -0.225, 0)` | `(0, -6 PX, 0)` → spans y ∈ [-0.9, -0.225] |

- Front of the rig faces **local +Z**, matching `bot_move` (`Quat::from_rotation_y(atan2(to.x, to.z))`). `ArmL`/`LegL` sit on the rig's −X side (named by rig-space side, not anatomical left).
- Arms span x ∈ [-0.45, 0.45], poking 5 cm outside the 0.4 m capsule radius. Visual only; acceptable.
- **Segmenting for color:** each arm is two cubes — sleeve (top 8 px) and hand (bottom 4 px); each leg is two cubes — pants (top 9 px) and boots (bottom 3 px). Head is one cube in `skin` color; eyes are two `2×1×0.5 px` cubes, centers at `(±2, 5, 4.25)` px relative to the neck pivot (i.e. spanning y 4.5–5.5 px, protruding 0.5 px from the head's +Z face at z = 4 px).
- **Accessory rule:** accessories must not intersect the eye boxes (enforced by a test), so headgear never hides or z-fights with the face.

### HeadZone

`pub const HEAD_CENTER_Y: f32 = 0.675;` lives in `src/character/rig.rs`. `spawn_player` and `spawn_bots` use it for the `HeadZone` child (was hard-coded `0.9`). Radius stays `0.25` (≈ head half-extent 0.225).

**Problem:** projectiles resolve hits with `cast_shape`, which returns only the first collider (`src/weapons/projectile.rs:90-118`). At y = 0.675 the body capsule's top cap still has horizontal radius ≈ 0.36 > 0.25, so the sphere is almost entirely inside the capsule and a horizontal shot would always hit the body first.

**Fix (`src/weapons/projectile.rs`):** keep the `HeadZone` collider (a direct hit on it is still a headshot). In the *body-hit* branch, before emitting a body `DamageEvent`, look up the hit entity's `HeadZone` child (the existing `head_zones` query gains `&GlobalTransform`) and test the projectile's swept segment against the head sphere analytically:

```rust
/// True if the segment start→end, inflated by `probe_r`, intersects the sphere.
pub fn segment_hits_sphere(start: Vec3, end: Vec3, probe_r: f32, center: Vec3, radius: f32) -> bool;
```

Called with `start = transform.translation`, `end = start + dir × (hit.distance + 0.8)`, `probe_r = 0` (so upper-chest hits aren't credited), `radius = HEAD_RADIUS (0.25)`. If true → headshot (`HEADSHOT_MULTIPLIER`, `is_headshot: true`); else body hit. No change to the body collider, ground checks, or movement.

---

## Architecture — new module `src/character/`

| File | Responsibility |
|---|---|
| `mod.rs` | `CharacterPlugin`: inits `BlockyMeshes`, `BlockyMaterials`; registers animation and viewmodel systems. |
| `skin.rs` | `BlockySkin`, `BlockyPalette`, `Accessory`, `RigPart`; per-hero default skin statics. |
| `rig.rs` | Geometry constants, `RigMaterials` trait, mesh/material caches, `spawn_blocky_rig`, rig components. |
| `animation.rs` | Pure pose functions + systems that drive pivots. |
| `viewmodel.rs` | First-person arms + overlay camera. |

### `skin.rs` — data

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RigPart { Head, Torso, ArmL, ArmR, LegL, LegR }

#[derive(Clone, Copy, Debug)]
pub struct BlockyPalette {
    pub skin: Color,     // head + hands
    pub shirt: Color,    // torso
    pub sleeves: Color,  // upper arms
    pub pants: Color,
    pub boots: Color,
    pub eyes: Color,
}

#[derive(Clone, Copy, Debug)]
pub struct Accessory {
    pub part: RigPart,
    pub size_px: Vec3,
    /// Center of the accessory cube relative to the part's pivot, in px.
    pub offset_px: Vec3,
    pub color: Color,
}

#[derive(Debug)]
pub struct BlockySkin {
    pub id: &'static str,            // globally unique, e.g. "soldier.default"
    pub name: &'static str,          // display name, e.g. "Default"
    pub palette: BlockyPalette,
    pub accessories: &'static [Accessory],
}
```

All fields are `const`-constructible (`Color::srgb`, `Vec3::new`), so skins are `static`s next to each hero in `src/heroes/roster/*.rs`.

**Default skins (one per hero):**

| Hero | Palette (skin / shirt / sleeves / pants / boots / eyes) | Accessories |
|---|---|---|
| Soldier | tan `(0.85,0.68,0.52)` / olive `(0.33,0.40,0.22)` / olive dark `(0.27,0.33,0.18)` / khaki `(0.55,0.50,0.36)` / black `(0.12,0.12,0.12)` / dark `(0.1,0.1,0.15)` | Helmet 9×3×9 olive on Head, offset `(0,7,0)` (spans y 5.5–8.5); brim 9×1×2 olive dark, offset `(0,6,5)` |
| Breacher | brown `(0.60,0.42,0.30)` / steel `(0.45,0.48,0.52)` / steel dark `(0.35,0.37,0.40)` / charcoal `(0.22,0.22,0.24)` / black / dark | Heavy helmet 9×3×9 steel on Head, offset `(0,7,0)`; helmet crest 1×2×7 steel dark, offset `(0,9,0)`; shoulder pads 5×3×5 steel on ArmL and ArmR, offset `(0,1,0)` |
| Phantom | pale `(0.88,0.80,0.74)` / violet `(0.25,0.15,0.35)` / violet dark `(0.18,0.10,0.26)` / black `(0.10,0.08,0.12)` / black / cyan `(0.2,0.9,1.0)` | Hood top 9×2×9 violet on Head, offset `(0,8,0)`; hood back 9×7×1 violet on Head, offset `(0,4.5,-4.5)` |

### Hero integration

- `HeroDefinition` gains `pub skins: &'static [BlockySkin]` (index 0 = default). The three roster files and the test `HeroDefinition` literals in `definition.rs` / `instance.rs` get updated (tests use a `TEST_SKIN` static).
- `HeroInstance` gains `pub skin: usize` (always `0` for now) and a method `pub fn skin(&self) -> &'static BlockySkin` that returns `&def.skins[self.skin]`, falling back to `&def.skins[0]` if out of range.
- Future skin variants = append to a hero's `skins` slice + set `HeroInstance::skin`. No other code changes required.

### `rig.rs` — building

```rust
pub const PX: f32 = 1.8 / 32.0;
pub const HEAD_CENTER_Y: f32 = 0.675;
pub const HEAD_RADIUS: f32 = 0.25;

impl RigPart {
    /// Base cube size of the part in px (head 8³, torso 8×12×4, limbs 4×12×4).
    pub const fn size_px(self) -> Vec3;
    /// Pivot position in body space (m) and cube-center offset from the pivot (m), per the Geometry table.
    pub const fn pivot(self) -> Vec3;
    pub const fn cube_offset(self) -> Vec3;
}

/// Supplies a material handle for a given color. Lets one builder produce
/// StandardMaterial rigs (bots, corpses) and HologramMaterial rigs (decoy).
pub trait RigMaterials {
    type M: Material;
    fn for_color(&mut self, color: Color) -> Handle<Self::M>;
}

/// Caches one StandardMaterial per distinct sRGBA color.
pub struct PaletteMaterials<'a> {
    pub cache: &'a mut BlockyMaterials,
    pub assets: &'a mut Assets<StandardMaterial>,
}
impl RigMaterials for PaletteMaterials<'_> { type M = StandardMaterial; /* get-or-insert */ }

/// Every part uses the same handle (decoy hologram).
pub struct UniformMaterial<M: Material>(pub Handle<M>);
impl<M: Material> RigMaterials for UniformMaterial<M> { type M = M; /* clone */ }

#[derive(Resource, Default)]
pub struct BlockyMeshes(HashMap<[u32; 3], Handle<Mesh>>);   // key = size_px f32 bits
#[derive(Resource, Default)]
pub struct BlockyMaterials(HashMap<[u8; 4], Handle<StandardMaterial>>); // key = srgba u8

pub fn spawn_blocky_rig<R: RigMaterials>(
    commands: &mut Commands,
    host: Entity,
    skin: &'static BlockySkin,
    mesh_cache: &mut BlockyMeshes,
    meshes: &mut Assets<Mesh>,
    materials: &mut R,
) -> Entity; // returns the RigRoot entity
```

**Entity tree** (all children carry `Transform`, `Visibility::Inherited`):

```
host (bot / decoy / corpse)          + RigSkin(&'static BlockySkin)
 └ RigRoot                           + BlockyRig
    ├ RigPivot(Head)   @ neck        → head cube, 2 eye cubes, head accessories
    ├ RigPivot(Torso)  @ hip line    → torso cube, torso accessories
    ├ RigPivot(ArmL)   @ shoulder    → sleeve, hand, accessories
    ├ RigPivot(ArmR)   @ shoulder    → sleeve, hand, accessories
    ├ RigPivot(LegL)   @ hip         → pants, boots, accessories
    └ RigPivot(LegR)   @ hip         → pants, boots, accessories
```

- Every mesh entity gets `RigMesh` + `RigOwner(host)`. Mesh entities have no colliders.
- `spawn_blocky_rig` inserts `RigSkin(skin)` on the host and parents `RigRoot` to it.
- **Despawn:** Bevy 0.18 `despawn()` is recursive over `Children`, so rig entities do **not** carry `GameWorld` (avoids double-despawn warnings from `despawn_game_world`). Implementation must verify recursion with a test; if not recursive, tag `RigRoot` descendants with `GameWorld` instead.

---

## Animation (`animation.rs`)

### Components

```rust
#[derive(Component, Default)]
pub struct RigMotion { pub last_pos: Option<Vec3>, pub phase: f32, pub speed: f32 }

#[derive(Component, Default)]
pub struct RigAim { pub pitch: f32, pub aiming: bool, pub recoil: f32, pub last_fire_timer: f32 }
```

`RigMotion` and `RigAim` are inserted on the **host** by consumers that animate (bots, decoy). Corpses get neither → neutral pose, never updated.

### Pure functions (unit-tested)

```rust
pub struct Pose { pub head_pitch: f32, pub arm_l: f32, pub arm_r: f32, pub leg_l: f32, pub leg_r: f32 }

/// Swing amplitude = MAX_SWING (45°) × clamp(speed / FULL_SWING_SPEED, 0, 1).
/// Legs: leg_l = +a·sin(phase), leg_r = −a·sin(phase). Arms opposite their leg.
pub fn walk_pose(phase: f32, speed: f32) -> Pose;

/// If aiming: arm_r = −90° (pointing forward) + recoil kick (recoil × 20°), head_pitch = pitch
/// clamped to ±60°. Otherwise returns `base` unchanged.
pub fn apply_aim(base: Pose, aim: &RigAim) -> Pose;

/// True when a weapon's fire_timer jumped up since last frame (a shot was fired).
pub fn shot_fired(prev_timer: f32, timer: f32) -> bool; // timer > prev_timer + 1e-4
```

All `Pose` fields are rotation angles about the pivot's local X axis, applied as `Quat::from_rotation_x(angle)`. Sign convention: a negative angle swings a limb toward +Z (forward) and tilts the head up (`R_x(θ)·(0,0,1) = (0, −sin θ, cos θ)`).

### Systems (in `Update`, ordered)

1. **`update_rig_motion`** — for hosts with `RigMotion` + `GlobalTransform`: horizontal speed = `|Δpos.xz| / dt` (so translation-driven decoys animate without `LinearVelocity`); smoothed toward target with `speed = lerp(speed, raw, 1 − e^(−10·dt))`; `phase += speed × STRIDE_RATE × dt`. First frame (`last_pos == None`) just records position. **Teleport guard:** if the host moved more than `TELEPORT_DISTANCE` (2 m) horizontally in one frame, treat it as a teleport (respawn): set `speed = 0`, keep `phase`, record the position. Physics bodies measure speed from `LinearVelocity` (avian moves them only on the 64 Hz fixed step, so frame deltas spike); the decoy uses the position delta.
2. **`update_bot_aim`** — for bots (`BotController`, `Weapon`, `RigAim`): `aiming = target.is_some()`; with `d = target.translation − (host.translation + Y·HEAD_CENTER_Y)`, `pitch = −atan2(d.y, |d.xz|)` (negative = look up, per the convention above); if `shot_fired(last_fire_timer, weapon.fire_timer)` set `recoil = 1.0`; `recoil` decays linearly over 0.12 s; store `last_fire_timer`.
3. **`apply_rig_pose`** — for each `RigPivot` → find its host via `RigRoot`'s parent → compute `apply_aim(walk_pose(...), aim)` (missing components = defaults) → set pivot `rotation = Quat::from_rotation_x(angle)`. Torso pivot is always identity.

When a bot is `Respawning`, its rig is hidden with the host; no special handling.

---

## Consumers

### Bots (`src/ai/bot.rs`)

- Remove the capsule `Mesh3d` / `MeshMaterial3d` and the per-bot orange material from the bot root.
- After spawning the bot, call `spawn_blocky_rig(…, &SOLDIER.skins[0], PaletteMaterials)` (bots use `SOLDIER` stats, so they wear Soldier's default skin). Roster skins are declared as `pub static SOLDIER_SKINS: [BlockySkin; 1]` and referenced as `skins: &SOLDIER_SKINS`; insert `RigMotion::default()` and `RigAim::default()` on the bot.
- `HeadZone` child moves to `HEAD_CENTER_Y`.

### Player (`src/player/controller.rs`)

- `HeadZone` child moves to `HEAD_CENTER_Y`. No third-person body is spawned for the local player.

### Phantom decoy (`src/heroes/abilities.rs`)

- `DecoyAssets.mesh` is removed; `DecoyAssets.material` (hologram) stays.
- The decoy entity no longer has `Mesh3d` / `MeshMaterial3d`. After spawning, call `spawn_blocky_rig(…, hero.skin(), UniformMaterial(decoy_assets.material.clone()))` and insert `RigMotion::default()`.
- Decoy rotation: `Quat::from_rotation_y(atan2(dir.x, dir.z))` so its +Z face points along travel direction.
- Spawn position: the decoy currently spawns at the camera translation, which is `EYE_HEIGHT` (0.6 m) above the body origin. Spawn at `cam_pos − Vec3::Y * EYE_HEIGHT` so the rig's feet sit on the ground.
- Hologram `AlphaMode::Blend` over ~15 overlapping cubes may show minor sorting artifacts; accepted for this RFC.

### Thermal Sight (`src/heroes/abilities.rs::tick_thermal_sight`)

The bot root no longer owns a material. Replace the per-bot swap with a per-mesh swap plus a per-part overlay:

- **Apply (first frame):**
  - For every entity with `RigMesh`, `RigOwner(owner)` and `MeshMaterial3d<StandardMaterial>` where `owner` has `BotController`: insert `ThermalHighlight { original }` and swap to `highlight_material`.
  - For every `RigPivot(part)` under a bot's rig (6 per bot, *not* per mesh — avoids ~15 stacked depth-always blended cubes): spawn a `ThermalXRayOverlay` child of the pivot, using the cached cuboid for that part's base size (`part.size_px()`, from `BlockyMeshes`), positioned at the part's cube center, with `Transform::scale = 1.05`. Being a child of the pivot, it follows the animated limb.
- **Restore (expiry):** same logic as today, now iterating `RigMesh` entities with `ThermalHighlight`; overlays are despawned via the existing `ThermalXRayOverlay` query.
- `ThermalXRayAssets.mesh` (capsule) is removed; the material stays.
- Materials are shared across bots via `BlockyMaterials`; swapping the per-entity `MeshMaterial3d` handle does not affect other bots.

### Death corpse (`src/vfx/ragdoll.rs::handle_ragdoll`)

"Whole body topples" is implemented as a **scripted topple, not physics**. A physics box spawned on the death frame would overlap the dead bot's capsule and `HeadZone` (the bot only moves to y = −100 on the next `tick_respawning`, `src/game/mod.rs:274`), producing a violent depenetration impulse.

- Skip if the dying entity has `Decoy` or has no `RigSkin`.
- Spawn a corpse host with `GameWorld` (fixes the existing gap where corpses survive a return to menu), `DespawnAfter(6 s)`, `Corpse { right_axis, sign, t: 0.0 }`, and `Transform` = the dead entity's translation **and rotation** (from `GlobalTransform`).
- Attach `spawn_blocky_rig(…, skin, PaletteMaterials)`, but parent `RigRoot` under a `CorpsePivot` child placed at the feet (`y = −0.9`), with the rig root offset `+0.9` inside it, so rotating the pivot tips the body over its feet.
- `tick_corpses` (in `ragdoll.rs`): `t += dt`; angle = `sign × 90° × min(t / 0.45, 1)²` (ease-in, reads as gravity); `CorpsePivot.rotation = Quat::from_axis_angle(Vec3::X, angle)` in the corpse's local frame. `sign` is random ±1 (falls forward or backward). No `RigMotion` / `RigAim` → neutral stiff pose.
- No collider, no `RigidBody`. On flat ground the body ends lying at floor level; on stairs slight clipping is accepted.

### First-person arms (`viewmodel.rs`)

- **Where spawned:** inside `spawn_player`'s camera `with_children` block (runs once per match; the player entity is reused across respawns, `src/game/mod.rs:250-301`). No separate spawn system, so it's idempotent by construction.
- **Camera orders:** the egui `UiCamera` currently uses `order: 1` (`src/ui/mod.rs:132-146`). Move it to `order: 2`; the `ViewModelCamera` takes `order: 1`, so the HUD draws over the arms.
- **Overlay camera:** `ViewModelCamera`, child of `PlayerCamera`, `Camera3d`, `Camera { order: 1, clear_color: ClearColorConfig::None, .. }`, `RenderLayers::layer(1)`, `Hdr` and the same tonemapping as the main camera, **no `Bloom`** (it would re-bloom the whole shared image; mirrors how `UiCamera` is set up). `Camera3d`'s default depth load op is `Clear`, so the arms always draw on top of the world and never clip into walls.
- **FOV:** `sync_viewmodel_fov` copies the main camera's `Projection` onto the viewmodel camera each frame (the main FOV is animated between π/3 and 0.38 for ADS, `abilities.rs:181-219`).
- **Arms:** a `ViewModelRoot` child of `PlayerCamera` holding a right arm (sleeve + hand cubes from the player's `hero.skin()`, `PaletteMaterials`) at rest offset `(0.35, -0.35, -0.5)` (camera space; camera looks −Z), rotated so the arm points forward/up, all on `RenderLayers::layer(1)` with `NotShadowCaster`. A mirrored left arm is spawned hidden and shown only while `SprintAbility` is active.
- **Lighting:** add `RenderLayers::from_layers(&[0, 1])` to the scene's directional light so the arms are lit. Implementation verifies lighting renders on layer 1.
- **Motion:** bob = `(sin(phase)·0.02, |cos(phase)|·0.015, 0)` driven by a `RigMotion` on the player host; recoil = `shot_fired` on the player's `Weapon` → kick `+0.06` along +Z (toward camera) and −10° pitch, decaying over 0.12 s.
- **Hidden** while `AimingDownSight` is present and while the player is `Respawning`.

---

## Error handling & edge cases

- **Empty `skins` slice:** prevented by a test asserting every roster hero has ≥ 1 skin; `HeroInstance::skin()` falls back to index 0.
- **Duplicate skin ids:** test asserts all skin ids across the roster are unique.
- **Corpse eligibility:** no corpse if the dying entity has `Decoy` or lacks `RigSkin`. No panic.
- **Teleports (respawn):** ignored by the `TELEPORT_DISTANCE` guard, so respawned bots don't play a phantom walk cycle.
- **`dt == 0`** in `update_rig_motion`: skip the speed update for that frame.
- **Pitch at vertical targets:** clamped to ±60°.

---

## Testing

Unit tests (pure, no `App`):

- `walk_pose`: speed 0 → all angles 0; `leg_l == -leg_r`; `arm_l == -leg_l`; amplitude never exceeds 45°.
- `apply_aim`: not aiming → pose unchanged; aiming → `arm_r ≈ -90°`, head pitch clamped at ±60°.
- `shot_fired`: timer reset upward → true; decreasing → false.
- `segment_hits_sphere`: segment through center → true; segment passing at distance `radius + probe_r + ε` → false; segment ending just short of the sphere → false; horizontal segment at `HEAD_CENTER_Y` through a body-origin at 0 → true (the case the body capsule used to swallow).
- Teleport guard: a horizontal jump above `TELEPORT_DISTANCE` is a teleport; a vertical drop is not.
- Corpse topple angle: `t = 0` → 0; `t ≥ 0.45` → exactly ±90°; monotonic in between.
- Geometry: head top == 0.9, feet bottom == −0.9, head cube center == `HEAD_CENTER_Y`, torso top == neck pivot y.
- Accessory rule: for every roster skin, no `Head` accessory box intersects either eye box.
- Skins: each roster hero has ≥ 1 skin; skin ids unique; `HeroInstance::skin()` falls back on out-of-range index.
- `BlockyMaterials`: same color twice → same handle.

`App` tests (`MinimalPlugins` + `AssetPlugin` + mesh/material asset registration):

- `spawn_blocky_rig` with `SOLDIER`'s default skin → 6 `RigPivot`s, `12 + accessories.len()` `RigMesh` entities (head 1, eyes 2, torso 1, arms 4, legs 4), all with `RigOwner(host)`.
- Despawning the host despawns all rig descendants (verifies recursive despawn assumption).

Manual: run the game; check bot walk swing, attack pose, head pitch, recoil; decoy walks on the ground; thermal overlay tracks limbs; corpse topples over its feet; FP arms don't clip walls, hide in ADS, FOV follows ADS zoom, HUD draws over them; no double bloom; headshots register on the visual head from level, above and below.

---

## Constraints and Non-Goals

- No textures / UV mapping — flat colors only.
- No skin-select UI in this RFC (data model only).
- No third-person model for the local player.
- No per-part hitboxes — capsule collider + `HeadZone` (+ analytic head test) only.
- No physics ragdoll — the corpse topple is scripted.

### Delivery phases (for the implementation plan)

1. **Phase A — rig core:** `character` module (skins, rig, animation), hero skin data, bots **with Thermal Sight in the same change**, headshot fix, corpse.
2. **Phase B — consumers:** decoy, first-person arms + camera order change.

Each phase leaves the game compiling and playable, and every commit keeps all existing features working. In particular, Thermal Sight is never broken on the branch.
- No networking considerations.

---

## Implementation Plan

# Blocky Characters Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace capsule characters with a procedural Minecraft-style cube rig (bots, decoy, thermal overlay, corpse, first-person arms) with per-hero skins.

**Architecture:** A new `src/character/` module holds pure skin data (`skin.rs`), rig geometry and a `RigBuilder` that spawns cube entities under pivot entities (`rig.rs`), pure pose math plus systems that rotate pivots (`animation.rs`), and the first-person arms (`viewmodel.rs`). Consumers call `RigBuilder::spawn_rig` on their host entity. Colliders don't change. Headshots get an analytic ray-vs-sphere test because the head sphere now sits inside the body capsule.

**Tech Stack:** Rust 2024, Bevy 0.18.1, avian3d 0.5. Tests use `cargo test` with `MinimalPlugins` + `AssetPlugin` apps or `World::run_system_once`.

**Baseline:** `cargo test --quiet` → 47 passed on `main` at the time of writing.

### Refinements vs. the design above

These are implementation-level details. The behaviour is unchanged.

- The free function `spawn_blocky_rig(...)` becomes `RigBuilder::new(mesh_cache, meshes, materials).spawn_rig(commands, host, skin)`. The builder also exposes `spawn_part` for the viewmodel arm and carries `RigRenderOptions` (render layers, shadow casting), so the viewmodel can reuse it.
- Geometry is stored in px (`RigPart::pivot_px`, `cube_offset_px`, `segments()`) and multiplied by `PX` at spawn time.
- Recoil sign: the aiming arm sits at −90°, and recoil makes it **more negative** (the arm kicks upward): `arm_r = −90° − recoil × 20°`. Viewmodel kick pitch is `+10°` about camera X, which lifts the arm up.
- For the headshot segment, `end = start + dir × (hit.distance + 0.8)`, not the full frame movement. This avoids crediting a head the projectile would only reach after passing through the body.
- The first-person arm pivot starts at camera-space `(0.30, −0.38, −0.20)`, not `(0.35, −0.35, −0.5)`, so the cut shoulder face stays off-screen. Tune it in the manual check.
- Thermal Sight moves into Phase A and ships in the same commit as the bot rig (Task 7), with an App-level regression test, so Thermal Sight never breaks on the branch.

### File map

| File | Action | Responsibility |
|---|---|---|
| `src/character/mod.rs` | Create | `CharacterPlugin`: cache resources + system registration |
| `src/character/skin.rs` | Create | `RigPart`, `PaletteSlot`, `BlockyPalette`, `Accessory`, `BlockySkin`, `TEST_SKINS` |
| `src/character/rig.rs` | Create | Geometry, `Segment`, `aabb_overlaps`, caches, `RigMaterials`, `RigBuilder`, rig components |
| `src/character/animation.rs` | Create | `Pose`, `walk_pose`, `apply_aim`, `shot_fired`, `advance_motion`, `aim_pitch`, `RigMotion`, `RigAim`, systems |
| `src/character/viewmodel.rs` | Create | Overlay camera, FP arms, bob/recoil, FOV sync |
| `src/main.rs` | Modify | `mod character;` + plugin |
| `src/heroes/definition.rs` | Modify | `skins` field; test literal |
| `src/heroes/instance.rs` | Modify | `skin` index + `skin()`; test literals |
| `src/heroes/roster/{soldier,breacher,phantom}.rs` | Modify | Skin statics + `skins:` |
| `src/heroes/roster/mod.rs` | Modify | Roster skin tests |
| `src/ai/bot.rs` | Modify | Rig instead of capsule; `HeadZone` height |
| `src/player/controller.rs` | Modify | `HeadZone` height; viewmodel spawn; `RigMotion` |
| `src/weapons/projectile.rs` | Modify | `segment_hits_sphere` + body-hit head test |
| `src/vfx/ragdoll.rs` | Rewrite | Scripted topple corpse |
| `src/vfx/mod.rs` | Modify | Register `tick_corpses` |
| `src/heroes/abilities.rs` | Modify | Decoy rig; per-part thermal |
| `src/ui/mod.rs` | Modify | UI camera order 1 → 2 |
| `src/map/mod.rs` | Modify | Directional light on layers 0 and 1 |

---

## Chunk 1 — Phase A: rig core, bots + thermal, headshots, corpse

### Task 1: Skin data model + module wiring

**Files:**
- Create: `src/character/mod.rs`, `src/character/skin.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Create `src/character/skin.rs` with a failing test**

```rust
//! Data model for blocky character skins. Pure data — no ECS systems.

use bevy::prelude::*;

/// A rigged body part. Each part gets its own pivot entity in the rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RigPart { Head, Torso, ArmL, ArmR, LegL, LegR }

impl RigPart {
    pub const ALL: [RigPart; 6] = [
        RigPart::Head, RigPart::Torso, RigPart::ArmL,
        RigPart::ArmR, RigPart::LegL, RigPart::LegR,
    ];
}

/// Which palette color a rig segment is painted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteSlot { Skin, Shirt, Sleeves, Pants, Boots, Eyes }

#[derive(Clone, Copy, Debug)]
pub struct BlockyPalette {
    /// Head + hands.
    pub skin: Color,
    /// Torso.
    pub shirt: Color,
    /// Upper arms.
    pub sleeves: Color,
    pub pants: Color,
    pub boots: Color,
    pub eyes: Color,
}

impl BlockyPalette {
    pub fn color(&self, slot: PaletteSlot) -> Color {
        todo!()
    }
}

/// An extra cube attached to a part's pivot (helmets, hoods, pads).
#[derive(Clone, Copy, Debug)]
pub struct Accessory {
    pub part: RigPart,
    pub size_px: Vec3,
    /// Center of the accessory cube relative to the part's pivot, in px.
    pub offset_px: Vec3,
    pub color: Color,
}

#[derive(Debug)]
pub struct BlockySkin {
    /// Globally unique, e.g. "soldier.default".
    pub id: &'static str,
    /// Display name, e.g. "Default".
    pub name: &'static str,
    pub palette: BlockyPalette,
    pub accessories: &'static [Accessory],
}

#[cfg(test)]
pub static TEST_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "test.default",
    name: "Test",
    palette: BlockyPalette {
        skin: Color::WHITE, shirt: Color::WHITE, sleeves: Color::WHITE,
        pants: Color::WHITE, boots: Color::WHITE, eyes: Color::BLACK,
    },
    accessories: &[],
}];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_maps_each_slot() {
        let p = BlockyPalette {
            skin: Color::srgb(0.1, 0.0, 0.0), shirt: Color::srgb(0.2, 0.0, 0.0),
            sleeves: Color::srgb(0.3, 0.0, 0.0), pants: Color::srgb(0.4, 0.0, 0.0),
            boots: Color::srgb(0.5, 0.0, 0.0), eyes: Color::srgb(0.6, 0.0, 0.0),
        };
        assert_eq!(p.color(PaletteSlot::Skin), p.skin);
        assert_eq!(p.color(PaletteSlot::Shirt), p.shirt);
        assert_eq!(p.color(PaletteSlot::Sleeves), p.sleeves);
        assert_eq!(p.color(PaletteSlot::Pants), p.pants);
        assert_eq!(p.color(PaletteSlot::Boots), p.boots);
        assert_eq!(p.color(PaletteSlot::Eyes), p.eyes);
    }
}
```

- [ ] **Step 2: Create `src/character/mod.rs`**

```rust
//! Procedural Minecraft-style character rig. See rfcs/012-blocky-characters.md.

pub mod skin;

use bevy::prelude::*;

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, _app: &mut App) {}
}
```

- [ ] **Step 3: Wire into `src/main.rs`**

Add `mod character;` after `mod ai;`, and `.add_plugins(character::CharacterPlugin)` after `.add_plugins(HeroesPlugin)`.

- [ ] **Step 4: Run the test and confirm it fails**

Run: `cargo test --quiet character::skin`
Expected: FAIL, panicked at `not yet implemented`.

- [ ] **Step 5: Implement `color`**

```rust
    pub fn color(&self, slot: PaletteSlot) -> Color {
        match slot {
            PaletteSlot::Skin => self.skin,
            PaletteSlot::Shirt => self.shirt,
            PaletteSlot::Sleeves => self.sleeves,
            PaletteSlot::Pants => self.pants,
            PaletteSlot::Boots => self.boots,
            PaletteSlot::Eyes => self.eyes,
        }
    }
```

- [ ] **Step 6: Run the test and confirm it passes**

Run: `cargo test --quiet character::skin`
Expected: `1 passed`.

- [ ] **Step 7: Commit**

```bash
git add src/character src/main.rs
git commit -m "feat(character): add blocky skin data model and CharacterPlugin"
```

---

### Task 2: Rig geometry

**Files:**
- Create: `src/character/rig.rs`
- Modify: `src/character/mod.rs` (add `pub mod rig;`)

- [ ] **Step 1: Write `src/character/rig.rs` with geometry and tests**

```rust
//! Rig geometry (in Minecraft pixels) and the rig builder.

use bevy::prelude::*;

use crate::character::skin::{PaletteSlot, RigPart};

/// One Minecraft pixel in metres: a 32 px character fills the 1.8 m capsule.
pub const PX: f32 = 1.8 / 32.0;
/// Body-space height of the head cube's center (neck 8 px + half head 4 px).
pub const HEAD_CENTER_Y: f32 = 12.0 * PX;
/// Radius of the headshot sphere around `HEAD_CENTER_Y`.
pub const HEAD_RADIUS: f32 = 0.25;

/// One colored cube of a part, positioned relative to the part's pivot.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub size_px: Vec3,
    pub offset_px: Vec3,
    pub slot: PaletteSlot,
}

const fn seg(size: [f32; 3], offset: [f32; 3], slot: PaletteSlot) -> Segment {
    Segment {
        size_px: Vec3::new(size[0], size[1], size[2]),
        offset_px: Vec3::new(offset[0], offset[1], offset[2]),
        slot,
    }
}

static HEAD_SEGMENTS: [Segment; 3] = [
    seg([8.0, 8.0, 8.0], [0.0, 4.0, 0.0], PaletteSlot::Skin),
    seg([2.0, 1.0, 0.5], [-2.0, 5.0, 4.25], PaletteSlot::Eyes),
    seg([2.0, 1.0, 0.5], [2.0, 5.0, 4.25], PaletteSlot::Eyes),
];
static TORSO_SEGMENTS: [Segment; 1] = [seg([8.0, 12.0, 4.0], [0.0, 6.0, 0.0], PaletteSlot::Shirt)];
static ARM_SEGMENTS: [Segment; 2] = [
    seg([4.0, 8.0, 4.0], [0.0, -2.0, 0.0], PaletteSlot::Sleeves),
    seg([4.0, 4.0, 4.0], [0.0, -8.0, 0.0], PaletteSlot::Skin),
];
static LEG_SEGMENTS: [Segment; 2] = [
    seg([4.0, 9.0, 4.0], [0.0, -4.5, 0.0], PaletteSlot::Pants),
    seg([4.0, 3.0, 4.0], [0.0, -10.5, 0.0], PaletteSlot::Boots),
];

impl RigPart {
    /// Size of the part's whole cube in px (used for the thermal overlay).
    pub const fn size_px(self) -> Vec3 {
        match self {
            RigPart::Head => Vec3::new(8.0, 8.0, 8.0),
            RigPart::Torso => Vec3::new(8.0, 12.0, 4.0),
            _ => Vec3::new(4.0, 12.0, 4.0),
        }
    }

    /// Pivot position in body space (origin = capsule center), in px.
    pub const fn pivot_px(self) -> Vec3 {
        match self {
            RigPart::Head => Vec3::new(0.0, 8.0, 0.0),
            RigPart::Torso => Vec3::new(0.0, -4.0, 0.0),
            RigPart::ArmL => Vec3::new(-6.0, 6.0, 0.0),
            RigPart::ArmR => Vec3::new(6.0, 6.0, 0.0),
            RigPart::LegL => Vec3::new(-2.0, -4.0, 0.0),
            RigPart::LegR => Vec3::new(2.0, -4.0, 0.0),
        }
    }

    /// Center of the part's whole cube relative to its pivot, in px.
    pub const fn cube_offset_px(self) -> Vec3 {
        match self {
            RigPart::Head => Vec3::new(0.0, 4.0, 0.0),
            RigPart::Torso => Vec3::new(0.0, 6.0, 0.0),
            RigPart::ArmL | RigPart::ArmR => Vec3::new(0.0, -4.0, 0.0),
            RigPart::LegL | RigPart::LegR => Vec3::new(0.0, -6.0, 0.0),
        }
    }

    /// Colored cubes making up this part.
    pub fn segments(self) -> &'static [Segment] {
        match self {
            RigPart::Head => &HEAD_SEGMENTS,
            RigPart::Torso => &TORSO_SEGMENTS,
            RigPart::ArmL | RigPart::ArmR => &ARM_SEGMENTS,
            RigPart::LegL | RigPart::LegR => &LEG_SEGMENTS,
        }
    }
}

/// True if two axis-aligned boxes overlap with positive volume (touching faces don't count).
pub fn aabb_overlaps(center_a: Vec3, size_a: Vec3, center_b: Vec3, size_b: Vec3) -> bool {
    let gap = (center_a - center_b).abs() - (size_a + size_b) * 0.5;
    gap.max_element() < -1e-4
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (bottom, top) of a segment in body-space metres.
    fn span_y(part: RigPart, s: &Segment) -> (f32, f32) {
        let c = part.pivot_px().y + s.offset_px.y;
        ((c - s.size_px.y / 2.0) * PX, (c + s.size_px.y / 2.0) * PX)
    }

    fn close(a: f32, b: f32) -> bool { (a - b).abs() < 1e-5 }

    #[test]
    fn head_top_is_capsule_top() {
        let head = &RigPart::Head.segments()[0];
        assert!(close(span_y(RigPart::Head, head).1, 0.9));
    }

    #[test]
    fn feet_bottom_is_capsule_bottom() {
        for leg in [RigPart::LegL, RigPart::LegR] {
            let bottom = leg.segments().iter().map(|s| span_y(leg, s).0).fold(f32::MAX, f32::min);
            assert!(close(bottom, -0.9), "{leg:?} bottom = {bottom}");
        }
    }

    #[test]
    fn head_center_matches_const() {
        let c = (RigPart::Head.pivot_px().y + RigPart::Head.cube_offset_px().y) * PX;
        assert!(close(c, HEAD_CENTER_Y));
        assert!(close(HEAD_CENTER_Y, 0.675));
    }

    #[test]
    fn torso_top_meets_neck() {
        let torso = &RigPart::Torso.segments()[0];
        assert!(close(span_y(RigPart::Torso, torso).1, RigPart::Head.pivot_px().y * PX));
    }

    #[test]
    fn segments_fill_base_cube() {
        for part in RigPart::ALL {
            let body: Vec<_> = part.segments().iter().filter(|s| s.slot != PaletteSlot::Eyes).collect();
            let lo = body.iter().map(|s| s.offset_px.y - s.size_px.y / 2.0).fold(f32::MAX, f32::min);
            let hi = body.iter().map(|s| s.offset_px.y + s.size_px.y / 2.0).fold(f32::MIN, f32::max);
            let c = part.cube_offset_px().y;
            let h = part.size_px().y / 2.0;
            assert!(close(lo, c - h) && close(hi, c + h), "{part:?}: {lo}..{hi} vs {}..{}", c - h, c + h);
        }
    }

    #[test]
    fn aabb_overlap_rules() {
        let one = Vec3::ONE;
        assert!(aabb_overlaps(Vec3::ZERO, one, Vec3::splat(0.5), one));
        assert!(!aabb_overlaps(Vec3::ZERO, one, Vec3::new(1.0, 0.0, 0.0), one), "touching is not overlap");
        assert!(!aabb_overlaps(Vec3::ZERO, one, Vec3::new(2.0, 0.0, 0.0), one));
    }
}
```

- [ ] **Step 2: Register the module**

In `src/character/mod.rs`, add `pub mod rig;` below `pub mod skin;`.

- [ ] **Step 3: Run the tests**

Run: `cargo test --quiet character::rig`
Expected: `6 passed`. These tests pin the geometry table from the design. If one fails, the constants are wrong. Fix the constants, not the test.

- [ ] **Step 4: Commit**

```bash
git add src/character
git commit -m "feat(character): rig geometry in Minecraft pixels with layout tests"
```

---

### Task 3: Hero skins

**Files:**
- Modify: `src/heroes/definition.rs`, `src/heroes/instance.rs`, `src/heroes/roster/{mod,soldier,breacher,phantom}.rs`

- [ ] **Step 1: Write the failing roster tests in `src/heroes/roster/mod.rs`**

Append:

```rust
#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{breacher::BREACHER, phantom::PHANTOM, soldier::SOLDIER};
    use crate::character::rig::aabb_overlaps;
    use crate::character::skin::{PaletteSlot, RigPart};
    use crate::heroes::definition::HeroDefinition;

    fn roster() -> [&'static HeroDefinition; 3] { [&SOLDIER, &BREACHER, &PHANTOM] }

    #[test]
    fn every_hero_has_a_default_skin() {
        for hero in roster() {
            assert!(!hero.skins.is_empty(), "{} has no skins", hero.name);
        }
    }

    #[test]
    fn skin_ids_are_unique() {
        let mut seen = HashSet::new();
        for hero in roster() {
            for skin in hero.skins {
                assert!(seen.insert(skin.id), "duplicate skin id {}", skin.id);
            }
        }
    }

    #[test]
    fn head_accessories_do_not_cover_eyes() {
        let eyes: Vec<_> = RigPart::Head.segments().iter().filter(|s| s.slot == PaletteSlot::Eyes).collect();
        for hero in roster() {
            for skin in hero.skins {
                for acc in skin.accessories.iter().filter(|a| a.part == RigPart::Head) {
                    for eye in &eyes {
                        assert!(
                            !aabb_overlaps(acc.offset_px, acc.size_px, eye.offset_px, eye.size_px),
                            "{}: accessory {acc:?} overlaps an eye", skin.id,
                        );
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 2: Add the `skins` field to `HeroDefinition`**

In `src/heroes/definition.rs`, add after `model_path`:

```rust
    /// Blocky skins for this hero; index 0 is the default. Never empty.
    pub skins: &'static [crate::character::skin::BlockySkin],
```

In the test literal `TEST_HERO` in the same file, add `skins: &crate::character::skin::TEST_SKINS,`.

- [ ] **Step 3: Add the skin index to `HeroInstance`**

In `src/heroes/instance.rs`:
- Add the field `pub skin: usize,` after `ultimate_charge`, with the doc comment `/// Index into def.skins. Always 0 until a skin-select UI exists.`
- Add `skin: 0,` in `new()`'s struct literal.
- Add this method inside `impl HeroInstance`:

```rust
    /// The skin this hero wears; falls back to the default if the index is out of range.
    pub fn skin(&self) -> &'static crate::character::skin::BlockySkin {
        self.def.skins.get(self.skin).unwrap_or(&self.def.skins[0])
    }
```

In the three test `HeroDefinition` literals, add `skins: &crate::character::skin::TEST_SKINS,`. Then add this test:

```rust
    #[test]
    fn skin_falls_back_to_default_when_out_of_range() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Phantom {
                decoy_duration: 3.0, decoy_speed: 3.5, e_cooldown: 12.0, thermal_duration: 5.0,
            },
            model_path: None,
            skins: &crate::character::skin::TEST_SKINS,
        };
        let mut inst = HeroInstance::new(&HERO);
        assert_eq!(inst.skin().id, "test.default");
        inst.skin = 7;
        assert_eq!(inst.skin().id, "test.default");
    }
```

- [ ] **Step 4: Add the roster skins**

`src/heroes/roster/soldier.rs`: add these imports and the static, and set `skins: &SOLDIER_SKINS,` in `SOLDIER`:

```rust
use bevy::prelude::{Color, Vec3};
use crate::character::skin::{Accessory, BlockyPalette, BlockySkin, RigPart};

const OLIVE: Color = Color::srgb(0.33, 0.40, 0.22);
const OLIVE_DARK: Color = Color::srgb(0.27, 0.33, 0.18);

pub static SOLDIER_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "soldier.default",
    name: "Default",
    palette: BlockyPalette {
        skin: Color::srgb(0.85, 0.68, 0.52),
        shirt: OLIVE,
        sleeves: OLIVE_DARK,
        pants: Color::srgb(0.55, 0.50, 0.36),
        boots: Color::srgb(0.12, 0.12, 0.12),
        eyes: Color::srgb(0.10, 0.10, 0.15),
    },
    accessories: &[
        // Helmet (spans y 5.5–8.5 px above the neck, clear of the eyes at 4.5–5.5)
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 3.0, 9.0), offset_px: Vec3::new(0.0, 7.0, 0.0), color: OLIVE },
        // Brim
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 1.0, 2.0), offset_px: Vec3::new(0.0, 6.0, 5.0), color: OLIVE_DARK },
    ],
}];
```

`src/heroes/roster/breacher.rs` (same imports, then `skins: &BREACHER_SKINS,`):

```rust
const STEEL: Color = Color::srgb(0.45, 0.48, 0.52);
const STEEL_DARK: Color = Color::srgb(0.35, 0.37, 0.40);

pub static BREACHER_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "breacher.default",
    name: "Default",
    palette: BlockyPalette {
        skin: Color::srgb(0.60, 0.42, 0.30),
        shirt: STEEL,
        sleeves: STEEL_DARK,
        pants: Color::srgb(0.22, 0.22, 0.24),
        boots: Color::srgb(0.12, 0.12, 0.12),
        eyes: Color::srgb(0.10, 0.10, 0.15),
    },
    accessories: &[
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 3.0, 9.0), offset_px: Vec3::new(0.0, 7.0, 0.0), color: STEEL },
        // Crest
        Accessory { part: RigPart::Head, size_px: Vec3::new(1.0, 2.0, 7.0), offset_px: Vec3::new(0.0, 9.0, 0.0), color: STEEL_DARK },
        // Shoulder pads
        Accessory { part: RigPart::ArmL, size_px: Vec3::new(5.0, 3.0, 5.0), offset_px: Vec3::new(0.0, 1.0, 0.0), color: STEEL },
        Accessory { part: RigPart::ArmR, size_px: Vec3::new(5.0, 3.0, 5.0), offset_px: Vec3::new(0.0, 1.0, 0.0), color: STEEL },
    ],
}];
```

`src/heroes/roster/phantom.rs` (same imports, then `skins: &PHANTOM_SKINS,`):

```rust
const VIOLET: Color = Color::srgb(0.25, 0.15, 0.35);

pub static PHANTOM_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "phantom.default",
    name: "Default",
    palette: BlockyPalette {
        skin: Color::srgb(0.88, 0.80, 0.74),
        shirt: VIOLET,
        sleeves: Color::srgb(0.18, 0.10, 0.26),
        pants: Color::srgb(0.10, 0.08, 0.12),
        boots: Color::srgb(0.10, 0.08, 0.12),
        eyes: Color::srgb(0.2, 0.9, 1.0),
    },
    accessories: &[
        // Hood top + back
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 2.0, 9.0), offset_px: Vec3::new(0.0, 8.0, 0.0), color: VIOLET },
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 7.0, 1.0), offset_px: Vec3::new(0.0, 4.5, -4.5), color: VIOLET },
    ],
}];
```

- [ ] **Step 5: Run the full test suite**

Run: `cargo test --quiet`
Expected: all tests pass: 47 baseline + 1 skin + 6 rig + 3 roster + 1 fallback = 58.

- [ ] **Step 6: Commit**

```bash
git add src/heroes
git commit -m "feat(heroes): per-hero blocky skins with default skin per roster hero"
```

---

### Task 4: Rig builder, caches and components

**Files:**
- Modify: `src/character/rig.rs`, `src/character/mod.rs`

- [ ] **Step 1: Write the failing builder tests**

Append to the `tests` module in `rig.rs`:

```rust
    use bevy::ecs::system::RunSystemOnce;
    use crate::heroes::roster::soldier::SOLDIER;

    fn rig_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Mesh>().init_asset::<StandardMaterial>();
        app.init_resource::<BlockyMeshes>().init_resource::<BlockyMaterials>();
        app
    }

    fn spawn_soldier_rig(app: &mut App) -> Entity {
        let host = app.world_mut().spawn(Transform::default()).id();
        app.world_mut()
            .run_system_once(move |mut commands: Commands,
                                   mut mesh_cache: ResMut<BlockyMeshes>,
                                   mut meshes: ResMut<Assets<Mesh>>,
                                   mut cache: ResMut<BlockyMaterials>,
                                   mut mats: ResMut<Assets<StandardMaterial>>| {
                RigBuilder::new(&mut mesh_cache, &mut meshes, PaletteMaterials::new(&mut cache, &mut mats))
                    .spawn_rig(&mut commands, host, &SOLDIER.skins[0]);
            })
            .unwrap();
        host
    }

    #[test]
    fn rig_has_six_pivots_and_all_cubes() {
        let mut app = rig_app();
        let host = spawn_soldier_rig(&mut app);
        let world = app.world_mut();
        assert_eq!(world.query::<&RigPivot>().iter(world).count(), 6);
        let expected = 12 + SOLDIER.skins[0].accessories.len();
        let owners: Vec<RigOwner> = world.query_filtered::<&RigOwner, With<RigMesh>>().iter(world).copied().collect();
        assert_eq!(owners.len(), expected);
        assert!(owners.iter().all(|o| o.0 == host));
        assert!(world.get::<RigSkin>(host).is_some());
    }

    #[test]
    fn despawning_host_despawns_rig() {
        let mut app = rig_app();
        let host = spawn_soldier_rig(&mut app);
        app.world_mut().despawn(host);
        let world = app.world_mut();
        assert_eq!(world.query::<&RigMesh>().iter(world).count(), 0);
        assert_eq!(world.query::<&RigPivot>().iter(world).count(), 0);
    }

    #[test]
    fn material_cache_reuses_handles_per_color() {
        let mut cache = BlockyMaterials::default();
        let mut assets = Assets::<StandardMaterial>::default();
        let a = cache.get(&mut assets, Color::srgb(0.2, 0.4, 0.6));
        let b = cache.get(&mut assets, Color::srgb(0.2, 0.4, 0.6));
        let c = cache.get(&mut assets, Color::srgb(0.9, 0.4, 0.6));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
```

- [ ] **Step 2: Run the tests and confirm they fail**

Run: `cargo test --quiet character::rig`
Expected: compile error, because `RigBuilder`, `BlockyMeshes` and the other types don't exist yet.

- [ ] **Step 3: Implement the builder**

Add to `rig.rs` above `#[cfg(test)]`, and extend the imports at the top:

```rust
use std::collections::HashMap;

use bevy::camera::visibility::RenderLayers;
use bevy::color::ColorToPacked;
use bevy::light::NotShadowCaster;

use crate::character::skin::BlockySkin;
```

```rust
// ── Components ────────────────────────────────────────────────────────────────

/// On any entity hosting a rig: the skin it wears (read by the corpse spawner).
#[derive(Component, Clone, Copy)]
pub struct RigSkin(pub &'static BlockySkin);

/// Marker on the rig root (direct child of the host).
#[derive(Component)]
pub struct BlockyRig;

/// A part's pivot (neck/shoulder/hip). Animation rotates this about local X.
#[derive(Component, Clone, Copy, Debug)]
pub struct RigPivot(pub RigPart);

/// Marker on every rig cube entity.
#[derive(Component)]
pub struct RigMesh;

/// The host entity a rig cube belongs to.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RigOwner(pub Entity);

// ── Asset caches ──────────────────────────────────────────────────────────────

/// One cuboid mesh per distinct size (in px), shared by all rigs.
#[derive(Resource, Default)]
pub struct BlockyMeshes(HashMap<[u32; 3], Handle<Mesh>>);

impl BlockyMeshes {
    pub fn get(&mut self, meshes: &mut Assets<Mesh>, size_px: Vec3) -> Handle<Mesh> {
        let key = size_px.to_array().map(f32::to_bits);
        self.0
            .entry(key)
            .or_insert_with(|| {
                let s = size_px * PX;
                meshes.add(Cuboid::new(s.x, s.y, s.z))
            })
            .clone()
    }
}

/// One StandardMaterial per distinct sRGBA color, shared by all rigs.
#[derive(Resource, Default)]
pub struct BlockyMaterials(HashMap<[u8; 4], Handle<StandardMaterial>>);

impl BlockyMaterials {
    pub fn get(&mut self, assets: &mut Assets<StandardMaterial>, color: Color) -> Handle<StandardMaterial> {
        let key = color.to_srgba().to_u8_array();
        self.0
            .entry(key)
            .or_insert_with(|| assets.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.9,
                ..default()
            }))
            .clone()
    }
}

/// Supplies a material handle for a color, so one builder can make
/// StandardMaterial rigs (bots, corpses) and HologramMaterial rigs (decoy).
pub trait RigMaterials {
    type M: Material;
    fn for_color(&mut self, color: Color) -> Handle<Self::M>;
}

/// Flat-colored StandardMaterials from the shared cache.
pub struct PaletteMaterials<'a> {
    cache: &'a mut BlockyMaterials,
    assets: &'a mut Assets<StandardMaterial>,
}

impl<'a> PaletteMaterials<'a> {
    pub fn new(cache: &'a mut BlockyMaterials, assets: &'a mut Assets<StandardMaterial>) -> Self {
        Self { cache, assets }
    }
}

impl RigMaterials for PaletteMaterials<'_> {
    type M = StandardMaterial;
    fn for_color(&mut self, color: Color) -> Handle<StandardMaterial> {
        self.cache.get(self.assets, color)
    }
}

/// The same material for every cube (e.g. the decoy hologram).
pub struct UniformMaterial<M: Material>(pub Handle<M>);

impl<M: Material> RigMaterials for UniformMaterial<M> {
    type M = M;
    fn for_color(&mut self, _color: Color) -> Handle<M> {
        self.0.clone()
    }
}

// ── Builder ───────────────────────────────────────────────────────────────────

/// Per-cube render settings. The default is world layer 0 with shadows on.
#[derive(Clone, Default)]
pub struct RigRenderOptions {
    pub layers: RenderLayers,
    pub no_shadows: bool,
}

pub struct RigBuilder<'a, R: RigMaterials> {
    mesh_cache: &'a mut BlockyMeshes,
    meshes: &'a mut Assets<Mesh>,
    materials: R,
    pub render: RigRenderOptions,
}

impl<'a, R: RigMaterials> RigBuilder<'a, R> {
    pub fn new(mesh_cache: &'a mut BlockyMeshes, meshes: &'a mut Assets<Mesh>, materials: R) -> Self {
        Self { mesh_cache, meshes, materials, render: RigRenderOptions::default() }
    }

    /// Spawn a full rig under `host` (host → BlockyRig → 6 pivots → cubes) and
    /// insert `RigSkin` on `host`. Returns the BlockyRig root.
    pub fn spawn_rig(&mut self, commands: &mut Commands, host: Entity, skin: &'static BlockySkin) -> Entity {
        let root = commands.spawn((BlockyRig, Transform::default(), Visibility::Inherited)).id();
        for part in RigPart::ALL {
            let pivot = self.spawn_part(commands, host, part, skin);
            commands.entity(root).add_child(pivot);
        }
        commands.entity(host).insert(RigSkin(skin)).add_child(root);
        root
    }

    /// Spawn one part's pivot (at its body-space position) with its segments and
    /// the skin's accessories for that part. The caller parents the returned pivot.
    pub fn spawn_part(&mut self, commands: &mut Commands, host: Entity, part: RigPart, skin: &'static BlockySkin) -> Entity {
        let pivot = commands
            .spawn((RigPivot(part), Transform::from_translation(part.pivot_px() * PX), Visibility::Inherited))
            .id();
        for s in part.segments() {
            self.spawn_cube(commands, pivot, host, s.size_px, s.offset_px, skin.palette.color(s.slot));
        }
        for a in skin.accessories.iter().filter(|a| a.part == part) {
            self.spawn_cube(commands, pivot, host, a.size_px, a.offset_px, a.color);
        }
        pivot
    }

    fn spawn_cube(&mut self, commands: &mut Commands, parent: Entity, host: Entity, size_px: Vec3, offset_px: Vec3, color: Color) {
        let mut cube = commands.spawn((
            RigMesh,
            RigOwner(host),
            Mesh3d(self.mesh_cache.get(self.meshes, size_px)),
            MeshMaterial3d(self.materials.for_color(color)),
            Transform::from_translation(offset_px * PX),
            Visibility::Inherited,
            self.render.layers.clone(),
        ));
        if self.render.no_shadows {
            cube.insert(NotShadowCaster);
        }
        let id = cube.id();
        commands.entity(parent).add_child(id);
    }
}
```

- [ ] **Step 4: Initialise the caches in `CharacterPlugin`**

```rust
impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<rig::BlockyMeshes>()
            .init_resource::<rig::BlockyMaterials>();
    }
}
```

- [ ] **Step 5: Run the tests and confirm they pass**

Run: `cargo test --quiet character::rig`
Expected: `9 passed`. If `despawning_host_despawns_rig` fails, Bevy's despawn isn't recursive in this version. In that case, stop and report it; the design says to tag rig entities with `GameWorld` instead.

- [ ] **Step 6: Commit**

```bash
git add src/character
git commit -m "feat(character): RigBuilder with shared mesh/material caches"
```

---

### Task 5: Pose math

**Files:**
- Create: `src/character/animation.rs`
- Modify: `src/character/mod.rs` (add `pub mod animation;`)

- [ ] **Step 1: Write `animation.rs` with stubs and tests**

```rust
//! Pure pose math + systems that rotate rig pivots.

use bevy::prelude::*;

use crate::character::skin::RigPart;

/// Max limb swing at full speed.
pub const MAX_SWING: f32 = std::f32::consts::FRAC_PI_4;
/// Horizontal speed (m/s) at which swing reaches MAX_SWING.
pub const FULL_SWING_SPEED: f32 = 6.0;
/// Walk phase advance per metre travelled (rad/m).
pub const STRIDE_RATE: f32 = 1.6;
/// A per-frame horizontal jump above this (m) is a teleport (respawn), not walking.
pub const TELEPORT_DISTANCE: f32 = 2.0;
/// Right arm angle while aiming (points along +Z).
pub const AIM_ARM: f32 = -std::f32::consts::FRAC_PI_2;
/// Extra arm lift at full recoil.
pub const RECOIL_KICK: f32 = 20.0 * std::f32::consts::PI / 180.0;
/// Seconds for recoil to decay from 1 to 0.
pub const RECOIL_TIME: f32 = 0.12;
pub const MAX_HEAD_PITCH: f32 = 60.0 * std::f32::consts::PI / 180.0;

/// Rotation angles about each pivot's local X (negative = limb forward / head up).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub head_pitch: f32,
    pub arm_l: f32,
    pub arm_r: f32,
    pub leg_l: f32,
    pub leg_r: f32,
}

impl Pose {
    pub fn angle(&self, part: RigPart) -> f32 {
        match part {
            RigPart::Head => self.head_pitch,
            RigPart::Torso => 0.0,
            RigPart::ArmL => self.arm_l,
            RigPart::ArmR => self.arm_r,
            RigPart::LegL => self.leg_l,
            RigPart::LegR => self.leg_r,
        }
    }
}

/// Walk state on a rig host, driven by how far it moved.
#[derive(Component, Default, Debug)]
pub struct RigMotion {
    pub last_pos: Option<Vec3>,
    pub phase: f32,
    pub speed: f32,
}

/// Aim state on a rig host (bots).
#[derive(Component, Default, Debug)]
pub struct RigAim {
    pub pitch: f32,
    pub aiming: bool,
    pub recoil: f32,
    pub last_fire_timer: f32,
}

pub fn walk_pose(phase: f32, speed: f32) -> Pose { todo!() }
pub fn apply_aim(base: Pose, aim: &RigAim) -> Pose { todo!() }
pub fn shot_fired(prev_timer: f32, timer: f32) -> bool { todo!() }
/// Returns (speed, phase) after one frame given the measured horizontal speed `raw`.
pub fn advance_motion(speed: f32, phase: f32, raw: f32, dt: f32) -> (f32, f32) { todo!() }
/// True if the host jumped too far in one frame to be walking.
pub fn is_teleport(last: Vec3, pos: Vec3) -> bool { todo!() }
/// Head pitch toward a target offset `d` (from the head center); negative = look up.
pub fn aim_pitch(d: Vec3) -> f32 { todo!() }

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool { (a - b).abs() < 1e-4 }

    #[test]
    fn idle_pose_is_neutral() {
        assert_eq!(walk_pose(1.3, 0.0), Pose::default());
    }

    #[test]
    fn limbs_oppose_and_are_clamped() {
        for phase in [0.3_f32, 1.57, 2.9, 4.4] {
            let p = walk_pose(phase, 100.0);
            assert!(close(p.leg_l, -p.leg_r));
            assert!(close(p.arm_l, -p.leg_l));
            assert!(close(p.arm_r, -p.leg_r));
            assert!(p.leg_l.abs() <= MAX_SWING + 1e-6);
        }
        assert!(close(walk_pose(std::f32::consts::FRAC_PI_2, FULL_SWING_SPEED).leg_l, MAX_SWING));
    }

    #[test]
    fn aim_only_applies_when_aiming() {
        let base = walk_pose(1.0, 3.0);
        let idle = RigAim { pitch: 0.5, ..default() };
        assert_eq!(apply_aim(base, &idle), base);

        let aiming = RigAim { pitch: -2.0, aiming: true, ..default() };
        let p = apply_aim(base, &aiming);
        assert!(close(p.arm_r, AIM_ARM));
        assert!(close(p.head_pitch, -MAX_HEAD_PITCH));
        assert!(close(p.leg_l, base.leg_l), "legs keep walking");

        let recoiling = RigAim { recoil: 1.0, aiming: true, ..default() };
        assert!(close(apply_aim(base, &recoiling).arm_r, AIM_ARM - RECOIL_KICK));
    }

    #[test]
    fn shot_detected_on_timer_reset() {
        assert!(shot_fired(0.0, 0.125));
        assert!(!shot_fired(0.125, 0.1));
        assert!(!shot_fired(0.0, 0.0));
    }

    #[test]
    fn motion_converges() {
        let (mut s, mut p) = (0.0, 0.0);
        for _ in 0..120 { (s, p) = advance_motion(s, p, 6.0, 1.0 / 60.0); }
        assert!((s - 6.0).abs() < 0.01, "speed {s}");
        assert!(p > 0.0);
    }

    #[test]
    fn teleport_detection_is_horizontal_distance() {
        assert!(!is_teleport(Vec3::ZERO, Vec3::new(0.3, 0.0, 0.0)), "one physics step of sprinting");
        assert!(!is_teleport(Vec3::ZERO, Vec3::new(0.0, -100.0, 0.0)), "vertical drop is not horizontal");
        assert!(is_teleport(Vec3::ZERO, Vec3::new(30.0, 0.0, 5.0)));
    }

    #[test]
    fn aim_pitch_sign() {
        assert!(aim_pitch(Vec3::new(0.0, 1.0, 1.0)) < 0.0, "target above → look up (negative)");
        assert!(aim_pitch(Vec3::new(0.0, -1.0, 1.0)) > 0.0);
        assert!(close(aim_pitch(Vec3::new(3.0, 0.0, 4.0)), 0.0));
    }
}
```

- [ ] **Step 2: Register the module and run the tests**

Add `pub mod animation;` to `src/character/mod.rs`.
Run: `cargo test --quiet character::animation`
Expected: 7 FAIL with `not yet implemented`.

- [ ] **Step 3: Implement the functions**

```rust
pub fn walk_pose(phase: f32, speed: f32) -> Pose {
    let s = MAX_SWING * (speed / FULL_SWING_SPEED).clamp(0.0, 1.0) * phase.sin();
    Pose { head_pitch: 0.0, leg_l: s, leg_r: -s, arm_l: -s, arm_r: s }
}

pub fn apply_aim(base: Pose, aim: &RigAim) -> Pose {
    if !aim.aiming {
        return base;
    }
    Pose {
        head_pitch: aim.pitch.clamp(-MAX_HEAD_PITCH, MAX_HEAD_PITCH),
        arm_r: AIM_ARM - aim.recoil * RECOIL_KICK,
        ..base
    }
}

pub fn shot_fired(prev_timer: f32, timer: f32) -> bool {
    timer > prev_timer + 1e-4
}

pub fn advance_motion(speed: f32, phase: f32, raw: f32, dt: f32) -> (f32, f32) {
    let speed = speed + (raw - speed) * (1.0 - (-10.0 * dt).exp());
    (speed, phase + speed * STRIDE_RATE * dt)
}

pub fn aim_pitch(d: Vec3) -> f32 {
    -f32::atan2(d.y, d.xz().length())
}

pub fn is_teleport(last: Vec3, pos: Vec3) -> bool {
    (pos - last).xz().length() > TELEPORT_DISTANCE
}
```

- [ ] **Step 4: Run the tests and confirm they pass**

Run: `cargo test --quiet character::animation`
Expected: `7 passed`.

- [ ] **Step 5: Commit**

```bash
git add src/character
git commit -m "feat(character): pure pose math for walk swing, aim and recoil"
```

---

### Task 6: Animation systems

**Files:**
- Modify: `src/character/animation.rs`, `src/character/mod.rs`

- [ ] **Step 1: Write a failing system test**

Append to `animation.rs` tests:

```rust
    use bevy::ecs::system::RunSystemOnce;
    use crate::character::rig::{BlockyRig, RigPivot};

    #[test]
    fn apply_rig_pose_rotates_pivots_from_host_motion() {
        let mut world = World::new();
        world
            .spawn((RigMotion { speed: FULL_SWING_SPEED, phase: std::f32::consts::FRAC_PI_2, last_pos: None }, Transform::default()))
            .with_children(|host| {
                host.spawn((BlockyRig, Transform::default())).with_children(|root| {
                    root.spawn((RigPivot(RigPart::LegL), Transform::default()));
                    root.spawn((RigPivot(RigPart::Torso), Transform::default()));
                });
            });
        world.run_system_once(apply_rig_pose).unwrap();

        let mut q = world.query::<(&RigPivot, &Transform)>();
        for (pivot, tf) in q.iter(&world) {
            let expected = Quat::from_rotation_x(if pivot.0 == RigPart::LegL { MAX_SWING } else { 0.0 });
            assert!(tf.rotation.abs_diff_eq(expected, 1e-4), "{:?}: {:?}", pivot.0, tf.rotation);
        }
    }
```

Run: `cargo test --quiet character::animation`
Expected: compile error, because `apply_rig_pose` isn't defined.

- [ ] **Step 2: Implement the systems**

Add to `animation.rs` (imports at the top):

```rust
use avian3d::prelude::LinearVelocity;

use crate::ai::bot::BotController;
use crate::character::rig::{BlockyRig, RigPivot, HEAD_CENTER_Y};
use crate::weapons::hitscan::Weapon;
```

```rust
/// Advance each rig host's walk cycle.
/// Physics bodies (bots, player) use `LinearVelocity`: avian moves them only on the
/// 64 Hz fixed step with no interpolation, so per-frame position deltas would spike.
/// The decoy has no velocity (moved by `tick_decoys` every frame), so it uses the delta.
pub fn update_rig_motion(
    time: Res<Time>,
    mut query: Query<(&Transform, Option<&LinearVelocity>, &mut RigMotion)>,
) {
    let dt = time.delta_secs();
    for (tf, velocity, mut motion) in &mut query {
        let pos = tf.translation;
        let Some(last) = motion.last_pos.replace(pos) else { continue };
        if is_teleport(last, pos) {
            motion.speed = 0.0;
            continue;
        }
        if dt <= 0.0 {
            continue;
        }
        let raw = match velocity {
            Some(v) => v.0.xz().length(),
            None => (pos - last).xz().length() / dt,
        };
        (motion.speed, motion.phase) = advance_motion(motion.speed, motion.phase, raw, dt);
    }
}

/// Bots: aim the head at the target, raise the gun arm, and kick on each shot.
pub fn update_bot_aim(
    time: Res<Time>,
    mut bots: Query<(&BotController, &Transform, &Weapon, &mut RigAim)>,
    // All bots are on Red, so targets are never bots; revisit if bots get teams.
    targets: Query<&Transform, Without<BotController>>,
) {
    let dt = time.delta_secs();
    for (controller, tf, weapon, mut aim) in &mut bots {
        let target = controller.target.and_then(|t| targets.get(t).ok());
        aim.aiming = target.is_some();
        aim.pitch = target
            .map(|t| aim_pitch(t.translation - (tf.translation + Vec3::Y * HEAD_CENTER_Y)))
            .unwrap_or(0.0);
        aim.recoil = if shot_fired(aim.last_fire_timer, weapon.fire_timer) {
            1.0
        } else {
            (aim.recoil - dt / RECOIL_TIME).max(0.0)
        };
        aim.last_fire_timer = weapon.fire_timer;
    }
}

/// Rotate every rig pivot from its host's motion + aim. Hosts without either
/// (e.g. corpses) get the neutral pose.
pub fn apply_rig_pose(
    hosts: Query<(Option<&RigMotion>, Option<&RigAim>)>,
    roots: Query<&ChildOf, With<BlockyRig>>,
    mut pivots: Query<(&RigPivot, &ChildOf, &mut Transform)>,
) {
    for (pivot, pivot_parent, mut tf) in &mut pivots {
        let Ok(root_parent) = roots.get(pivot_parent.parent()) else { continue };
        let Ok((motion, aim)) = hosts.get(root_parent.parent()) else { continue };
        let base = motion.map(|m| walk_pose(m.phase, m.speed)).unwrap_or_default();
        let pose = aim.map(|a| apply_aim(base, a)).unwrap_or(base);
        tf.rotation = Quat::from_rotation_x(pose.angle(pivot.0));
    }
}
```

Note that `hosts` has no filter and `pivots` takes `&mut Transform`. They don't conflict because `hosts` reads only `RigMotion` and `RigAim`.

- [ ] **Step 3: Register the systems in `CharacterPlugin`**

```rust
use crate::AppState;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<rig::BlockyMeshes>()
            .init_resource::<rig::BlockyMaterials>()
            .add_systems(
                Update,
                (
                    animation::update_rig_motion,
                    animation::update_bot_aim.after(crate::ai::bot::bot_attack),
                    animation::apply_rig_pose,
                )
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}
```

- [ ] **Step 4: Run all tests**

Run: `cargo test --quiet`
Expected: all pass (58 + 3 rig + 7 anim + 1 system = 69).

- [ ] **Step 5: Commit**

```bash
git add src/character
git commit -m "feat(character): systems driving rig pivots from motion and bot aim"
```

---

### Task 7: Bots wear the rig, HeadZone moves, and Thermal Sight goes per-cube (one commit)

Removing the bot's root material breaks Thermal Sight, which swaps that material. So the thermal rewrite ships in the **same task and commit** as the bot change, and no commit on the branch has a broken Thermal Sight. A new App-level test guards the behaviour.

**Files:**
- Modify: `src/ai/bot.rs:1-110`, `src/player/controller.rs:156-162`
- Modify: `src/heroes/abilities.rs` (`ThermalHighlight` doc, `ThermalXRayAssets`, `setup_thermal_xray_assets`, `tick_thermal_sight`, new `thermal_tests` module)

- [ ] **Step 1: Change `spawn_bots`**

In `src/ai/bot.rs`:
- Add these imports:

```rust
use crate::character::animation::{RigAim, RigMotion};
use crate::character::rig::{BlockyMaterials, BlockyMeshes, PaletteMaterials, RigBuilder, HEAD_CENTER_Y};
```

- Add these system params after `hero_model_assets`:

```rust
    mut mesh_cache: ResMut<BlockyMeshes>,
    mut rig_materials: ResMut<BlockyMaterials>,
```

- Delete `let mesh = meshes.add(Capsule3d::new(0.4, 1.0));`, the `bot_mat` block and its comment, and the `Mesh3d(mesh.clone()),` and `MeshMaterial3d(bot_mat),` bundle entries.
- Before the `for` loop, add:

```rust
    let mut rig = RigBuilder::new(&mut mesh_cache, &mut meshes, PaletteMaterials::new(&mut rig_materials, &mut materials));
```

- Change the `HeadZone` child to `Transform::from_xyz(0.0, HEAD_CENTER_Y, 0.0),`.
- After `.id();` of `bot_entity`, add:

```rust
        // Bots use Soldier stats, so they wear Soldier's default skin.
        rig.spawn_rig(&mut commands, bot_entity, &SOLDIER.skins[0]);
        commands.entity(bot_entity).insert((RigMotion::default(), RigAim::default()));
```

- [ ] **Step 2: Move the player's HeadZone**

In `src/player/controller.rs`, change the HeadZone `Transform::from_xyz(0.0, 0.9, 0.0)` to `Transform::from_xyz(0.0, crate::character::rig::HEAD_CENTER_Y, 0.0)`.

- [ ] **Step 3: Drop the capsule from `ThermalXRayAssets`**

```rust
#[derive(Resource)]
pub struct ThermalXRayAssets {
    pub material: Handle<ThermalXRayMaterial>,
}

pub fn setup_thermal_xray_assets(
    mut commands: Commands,
    mut materials: ResMut<Assets<ThermalXRayMaterial>>,
) {
    commands.insert_resource(ThermalXRayAssets {
        material: materials.add(ThermalXRayMaterial::default()),
    });
}
```

Update the `ThermalHighlight` doc comment to: `/// Added to each bot rig cube while Thermal Sight is active. Saves its original material.`

- [ ] **Step 4: Rewrite `tick_thermal_sight` to work per rig cube**

```rust
pub fn tick_thermal_sight(
    mut commands: Commands,
    mut player_query: Query<(Entity, &mut ThermalSight), With<crate::player::controller::Player>>,
    mut cube_query: Query<(Entity, &crate::character::rig::RigOwner, &mut MeshMaterial3d<StandardMaterial>), With<crate::character::rig::RigMesh>>,
    bots: Query<(), With<crate::ai::bot::BotController>>,
    pivot_query: Query<(Entity, &crate::character::rig::RigPivot, &ChildOf)>,
    rig_roots: Query<&ChildOf, With<crate::character::rig::BlockyRig>>,
    highlight_query: Query<&ThermalHighlight>,
    assets: Option<Res<ThermalSightAssets>>,
    xray_assets: Option<Res<ThermalXRayAssets>>,
    xray_overlay_query: Query<Entity, With<ThermalXRayOverlay>>,
    (mut rig_mesh_cache, mut meshes): (ResMut<crate::character::rig::BlockyMeshes>, ResMut<Assets<Mesh>>),
    time: Res<Time>,
) {
    use crate::character::rig::PX;

    let Ok((player_entity, mut sight)) = player_query.single_mut() else { return };
    let Some(assets) = assets else { return };

    sight.remaining = (sight.remaining - time.delta_secs()).max(0.0);

    if !highlight_query.is_empty() && sight.remaining > 0.0 {
        // Already highlighted, just ticking
        return;
    }

    if highlight_query.is_empty() && sight.remaining > 0.0 {
        // First frame: highlight every bot rig cube.
        for (cube, owner, mut mat_handle) in &mut cube_query {
            if !bots.contains(owner.0) { continue; }
            commands.entity(cube).insert(ThermalHighlight { original: mat_handle.0.clone() });
            mat_handle.0 = assets.highlight_material.clone();
        }
        // One X-ray box per bot body part (not per cube) so blended overlays don't pile up.
        // Parented to the pivot so it follows the animated limb.
        if let Some(xa) = xray_assets.as_ref() {
            for (pivot_entity, pivot, pivot_parent) in &pivot_query {
                let Ok(root_parent) = rig_roots.get(pivot_parent.parent()) else { continue };
                if !bots.contains(root_parent.parent()) { continue; }
                let overlay = commands.spawn((
                    ThermalXRayOverlay,
                    Mesh3d(rig_mesh_cache.get(&mut meshes, pivot.0.size_px())),
                    MeshMaterial3d(xa.material.clone()),
                    Transform::from_translation(pivot.0.cube_offset_px() * PX).with_scale(Vec3::splat(1.05)),
                    Visibility::Inherited,
                )).id();
                commands.entity(pivot_entity).add_child(overlay);
            }
        }
        return;
    }

    // Expired: restore all bot cubes
    for (cube, _, mut mat_handle) in &mut cube_query {
        if let Ok(highlight) = highlight_query.get(cube) {
            mat_handle.0 = highlight.original.clone();
            commands.entity(cube).remove::<ThermalHighlight>();
        }
    }
    // Despawn all X-ray overlays
    for overlay_entity in xray_overlay_query.iter() {
        commands.entity(overlay_entity).despawn();
    }
    commands.entity(player_entity).remove::<ThermalSight>();
}
```

- [ ] **Step 5: Add the Thermal Sight regression test**

Append to the end of `src/heroes/abilities.rs`:

```rust
#[cfg(test)]
mod thermal_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use crate::character::rig::{BlockyMaterials, BlockyMeshes, PaletteMaterials, RigBuilder, RigMesh};
    use crate::heroes::roster::soldier::SOLDIER;

    #[test]
    fn thermal_highlights_every_bot_cube_then_restores() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<ThermalXRayMaterial>();
        app.init_resource::<BlockyMeshes>().init_resource::<BlockyMaterials>();
        let highlight = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let xray = app.world_mut().resource_mut::<Assets<ThermalXRayMaterial>>().add(ThermalXRayMaterial::default());
        app.insert_resource(ThermalSightAssets { highlight_material: highlight.clone() });
        app.insert_resource(ThermalXRayAssets { material: xray });

        let bot = app.world_mut()
            .spawn((crate::ai::bot::BotController { target: None }, Transform::default()))
            .id();
        app.world_mut()
            .run_system_once(move |mut commands: Commands,
                                   mut mesh_cache: ResMut<BlockyMeshes>,
                                   mut meshes: ResMut<Assets<Mesh>>,
                                   mut cache: ResMut<BlockyMaterials>,
                                   mut mats: ResMut<Assets<StandardMaterial>>| {
                RigBuilder::new(&mut mesh_cache, &mut meshes, PaletteMaterials::new(&mut cache, &mut mats))
                    .spawn_rig(&mut commands, bot, &SOLDIER.skins[0]);
            })
            .unwrap();
        let player = app.world_mut()
            .spawn((crate::player::controller::Player::default(), ThermalSight { remaining: 5.0 }))
            .id();

        let world = app.world_mut();
        let originals: Vec<_> = world
            .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<RigMesh>>()
            .iter(world).map(|m| m.0.clone()).collect();
        assert!(!originals.is_empty());

        // Activate: every bot cube highlighted, one overlay per body part.
        world.run_system_once(tick_thermal_sight).unwrap();
        let active: Vec<_> = world
            .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<RigMesh>>()
            .iter(world).map(|m| m.0.clone()).collect();
        assert!(active.iter().all(|h| *h == highlight), "every bot cube uses the highlight material");
        assert_eq!(world.query::<&ThermalXRayOverlay>().iter(world).count(), 6);

        // Expire: originals restored, overlays gone, ThermalSight removed.
        world.get_mut::<ThermalSight>(player).unwrap().remaining = 0.0;
        world.run_system_once(tick_thermal_sight).unwrap();
        let restored: Vec<_> = world
            .query_filtered::<&MeshMaterial3d<StandardMaterial>, With<RigMesh>>()
            .iter(world).map(|m| m.0.clone()).collect();
        assert!(restored.iter().all(|h| *h != highlight));
        assert_eq!(world.query::<&ThermalXRayOverlay>().iter(world).count(), 0);
        assert!(world.get::<ThermalSight>(player).is_none());
    }
}
```

- [ ] **Step 6: Build and test**

Run: `cargo test --quiet`
Expected: all pass (70). `thermal_highlights_every_bot_cube_then_restores` must pass. If the compiler reports `meshes`/`materials` as unused mut in `bot.rs`, they're still used by `rig`, so the bindings are fine.

- [ ] **Step 7: Commit (bots + thermal together)**

```bash
git add src/ai/bot.rs src/player/controller.rs src/heroes/abilities.rs
git commit -m "feat(bots): blocky rig instead of capsule; HeadZone at visual head; per-cube Thermal Sight"
```

---

### Task 8: Headshot test for the lowered head

**Files:**
- Modify: `src/weapons/projectile.rs`

- [ ] **Step 1: Write the failing tests**

Replace `use super::HEADSHOT_MULTIPLIER;` in the tests module with `use super::*;`, then add:

```rust
    use crate::character::rig::{HEAD_CENTER_Y, HEAD_RADIUS};

    const HEAD: Vec3 = Vec3::new(0.0, HEAD_CENTER_Y, 0.0);

    #[test]
    fn segment_through_center_hits() {
        assert!(segment_hits_sphere(Vec3::new(0.0, HEAD_CENTER_Y, -5.0), Vec3::new(0.0, HEAD_CENTER_Y, 5.0), 0.08, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn segment_just_outside_misses() {
        let y = HEAD_CENTER_Y + HEAD_RADIUS + 0.08 + 0.01;
        assert!(!segment_hits_sphere(Vec3::new(0.0, y, -5.0), Vec3::new(0.0, y, 5.0), 0.08, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn segment_ending_short_misses() {
        assert!(!segment_hits_sphere(Vec3::new(0.0, HEAD_CENTER_Y, -5.0), Vec3::new(0.0, HEAD_CENTER_Y, -1.0), 0.08, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn torso_height_shot_is_not_a_headshot() {
        assert!(!segment_hits_sphere(Vec3::new(0.0, 0.2, -5.0), Vec3::new(0.0, 0.2, 5.0), 0.0, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn upper_chest_shot_is_not_a_headshot() {
        // Head cube bottom is 0.45; y = 0.40 is chest.
        assert!(!segment_hits_sphere(Vec3::new(0.0, 0.40, -5.0), Vec3::new(0.0, 0.40, 5.0), 0.0, HEAD, HEAD_RADIUS));
    }
```

Run: `cargo test --quiet weapons::projectile`
Expected: compile error, because `segment_hits_sphere` isn't defined.

- [ ] **Step 2: Implement it and use it in the body-hit branch**

Add near `HEADSHOT_MULTIPLIER`:

```rust
/// Radius of the sphere swept along each projectile's path.
const PROJECTILE_RADIUS: f32 = 0.08;
/// Probe radius for the analytic head test. 0: HEAD_RADIUS (0.25) already exceeds the
/// head cube's half-size, and any probe would credit upper-chest hits as headshots.
const HEAD_PROBE_RADIUS: f32 = 0.0;
/// How far past a body hit to keep testing for the head (≈ capsule diameter).
const HEAD_TEST_REACH: f32 = 0.8;

/// True if the segment start→end, inflated by `probe_r`, intersects the sphere.
pub fn segment_hits_sphere(start: Vec3, end: Vec3, probe_r: f32, center: Vec3, radius: f32) -> bool {
    let seg = end - start;
    let len2 = seg.length_squared();
    let t = if len2 > 0.0 { ((center - start).dot(seg) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (start + seg * t).distance(center) <= radius + probe_r
}
```

In `move_projectiles`:
- Change the `head_zones` param to `Query<(Entity, &ChildOf, &GlobalTransform), With<crate::weapons::damage::HeadZone>>`.
- In the `source_hz` lookup, use `.find(|(_, child_of, _)| ...)` and `.map(|(e, _, _)| e)`.
- Replace `Collider::sphere(0.08)` with `Collider::sphere(PROJECTILE_RADIUS)`.
- Change `if let Ok((_, child_of)) = head_zones.get(hit.entity)` to `if let Ok((_, child_of, _)) = ...`.
- Replace the body-hit branch with:

```rust
            } else if has_health.contains(hit.entity) {
                // The head sphere sits mostly inside the body capsule, so a body hit
                // may still have crossed the head: test the path analytically.
                let head_hit = head_zones
                    .iter()
                    .find(|(_, child_of, _)| child_of.parent() == hit.entity)
                    .is_some_and(|(_, _, head_gt)| {
                        let start = transform.translation;
                        let end = start + *direction * (hit.distance + HEAD_TEST_REACH);
                        segment_hits_sphere(start, end, HEAD_PROBE_RADIUS, head_gt.translation(), crate::character::rig::HEAD_RADIUS)
                    });
                damage_writer.write(DamageEvent {
                    target: hit.entity,
                    amount: if head_hit { projectile.damage * HEADSHOT_MULTIPLIER } else { projectile.damage },
                    source: projectile.source,
                    is_headshot: head_hit,
                });
                commands.entity(entity).despawn();
```

- [ ] **Step 3: Run the tests**

Run: `cargo test --quiet`
Expected: all pass (75).

- [ ] **Step 4: Commit**

```bash
git add src/weapons/projectile.rs
git commit -m "fix(projectile): analytic headshot test for head sphere inside body capsule"
```

---

### Task 9: Scripted topple corpse

**Files:**
- Rewrite: `src/vfx/ragdoll.rs`
- Modify: `src/vfx/mod.rs:40-50`

- [ ] **Step 1: Rewrite `src/vfx/ragdoll.rs` with stubs and tests**

```rust
use bevy::ecs::message::MessageReader;
use bevy::prelude::*;

use crate::character::rig::{BlockyMaterials, BlockyMeshes, PaletteMaterials, RigBuilder, RigSkin};
use crate::game::{DespawnAfter, GameWorld};
use crate::heroes::abilities::Decoy;
use crate::player::controller::Player;
use crate::vfx::VfxEvent;

/// Seconds for a corpse to fall flat.
pub const TOPPLE_TIME: f32 = 0.45;
/// Rig origin is the capsule center; the feet are this far below it.
const BODY_HALF_HEIGHT: f32 = 0.9;

/// A falling body. `sign` picks forward (+1) or backward (−1).
#[derive(Component)]
pub struct Corpse {
    pub sign: f32,
    pub t: f32,
}

/// Child of the corpse at the feet; rotating it tips the body over.
#[derive(Component)]
pub struct CorpsePivot;

/// Topple angle about the corpse's local X: eases in like gravity, ends at ±90°.
pub fn topple_angle(t: f32, sign: f32) -> f32 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topple_starts_upright_and_ends_flat() {
        assert_eq!(topple_angle(0.0, 1.0), 0.0);
        assert!((topple_angle(TOPPLE_TIME, 1.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((topple_angle(5.0, -1.0) + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    }

    #[test]
    fn topple_is_monotonic() {
        let mut prev = 0.0;
        for i in 1..=20 {
            let a = topple_angle(i as f32 * TOPPLE_TIME / 20.0, 1.0);
            assert!(a >= prev);
            prev = a;
        }
    }
}
```

Run: `cargo test --quiet vfx::ragdoll`
Expected: compile error, because `handle_ragdoll` is referenced from `vfx/mod.rs` and isn't defined yet. That's acceptable; continue to Step 2.

- [ ] **Step 2: Implement it**

```rust
pub fn topple_angle(t: f32, sign: f32) -> f32 {
    let k = (t / TOPPLE_TIME).clamp(0.0, 1.0);
    sign * std::f32::consts::FRAC_PI_2 * k * k
}

/// On a non-player death, spawn a stiff blocky body that tips over its feet.
/// Never touches the dying entity; the respawn system owns it.
/// No physics: a collider here would overlap the dead bot's capsule for one frame.
pub fn handle_ragdoll(
    mut vfx_reader: MessageReader<VfxEvent>,
    player_check: Query<(), With<Player>>,
    dying: Query<(&GlobalTransform, &RigSkin), Without<Decoy>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mesh_cache: ResMut<BlockyMeshes>,
    mut rig_materials: ResMut<BlockyMaterials>,
    time: Res<Time>,
) {
    let mut rig = RigBuilder::new(&mut mesh_cache, &mut meshes, PaletteMaterials::new(&mut rig_materials, &mut materials));
    for event in vfx_reader.read() {
        let VfxEvent::Death { entity } = event else { continue };
        if player_check.contains(*entity) {
            continue;
        }
        let Ok((gt, skin)) = dying.get(*entity) else { continue };
        let (_, rotation, translation) = gt.to_scale_rotation_translation();
        // Cheap randomness without an RNG dependency (bots keep their entity across
        // respawns, so the entity index would make each bot always fall the same way).
        let sign = if time.elapsed().subsec_micros() % 2 == 0 { 1.0 } else { -1.0 };

        let corpse = commands
            .spawn((
                GameWorld,
                Corpse { sign, t: 0.0 },
                DespawnAfter(Timer::from_seconds(6.0, TimerMode::Once)),
                Transform { translation, rotation, ..default() },
                Visibility::Visible,
            ))
            .id();
        let pivot = commands
            .spawn((CorpsePivot, Transform::from_xyz(0.0, -BODY_HALF_HEIGHT, 0.0), Visibility::Inherited))
            .id();
        commands.entity(corpse).add_child(pivot);
        let root = rig.spawn_rig(&mut commands, pivot, skin.0);
        commands.entity(root).insert(Transform::from_xyz(0.0, BODY_HALF_HEIGHT, 0.0));
    }
}

/// Advance each corpse's topple.
pub fn tick_corpses(
    time: Res<Time>,
    mut corpses: Query<(&mut Corpse, &Children)>,
    mut pivots: Query<&mut Transform, With<CorpsePivot>>,
) {
    for (mut corpse, children) in &mut corpses {
        corpse.t += time.delta_secs();
        let angle = topple_angle(corpse.t, corpse.sign);
        for child in children.iter() {
            if let Ok(mut tf) = pivots.get_mut(child) {
                tf.rotation = Quat::from_rotation_x(angle);
            }
        }
    }
}
```

- [ ] **Step 3: Register `tick_corpses`**

In `src/vfx/mod.rs`, inside the `Update` tuple, add `ragdoll::tick_corpses,` after `ragdoll::handle_ragdoll.after(death_to_vfx),`.

- [ ] **Step 4: Run the tests**

Run: `cargo test --quiet`
Expected: all pass (77).

- [ ] **Step 5: Commit**

```bash
git add src/vfx
git commit -m "feat(vfx): blocky corpse that topples over its feet; tag corpses GameWorld"
```

---

### Task 10: Phase A manual check

- [ ] **Step 1:** Use the `run` skill to launch the game (`cargo run`), pick any hero and start a match. Check each of the following:
  - Bots are blocky Soldiers with helmet and brim.
  - Legs and arms swing while bots chase you and settle when they stop.
  - The right arm points at you while a bot is targeting, the head tilts when you're above or below it, and the arm kicks on each shot.
  - Shooting a bot in the head shows the gold headshot marker. Shooting it in the torso doesn't.
  - Killed bots tip over stiffly and vanish after about 6 s.
  - As Phantom, press Q (Thermal Sight). Every bot cube turns cyan, the X-ray boxes show through walls and follow the swinging limbs, and everything restores when it expires.
  - A respawned bot doesn't play a walk cycle while standing still.
- [ ] **Step 2:** Report anything that looks wrong before starting Chunk 2. There are no known regressions at this point.

---

## Chunk 2 — Phase B: decoy, first-person arms

### Task 11: Decoy uses the rig

**Files:**
- Modify: `src/heroes/abilities.rs:41-56` (`DecoyAssets`, `setup_decoy_assets`), `src/heroes/abilities.rs:427-443` (`use_abilities` params), `src/heroes/abilities.rs:646-680` (decoy spawn)

- [ ] **Step 1: Drop the capsule from `DecoyAssets`**

```rust
#[derive(Resource)]
pub struct DecoyAssets {
    pub material: Handle<HologramMaterial>,
}

pub fn setup_decoy_assets(
    mut commands: Commands,
    mut materials: ResMut<Assets<HologramMaterial>>,
) {
    commands.insert_resource(DecoyAssets {
        material: materials.add(HologramMaterial::default()),
    });
}
```

- [ ] **Step 2: Add rig access to `use_abilities`**

Append a tuple param (a tuple counts as one system param, which keeps us at 16):

```rust
    (mut rig_mesh_cache, mut rig_meshes): (ResMut<crate::character::rig::BlockyMeshes>, ResMut<Assets<Mesh>>),
```

- [ ] **Step 3: Replace the decoy spawn block**

This replaces the body of `if let (Ok(cam_tf), Some(decoy_assets)) = ...`:

```rust
                    let fwd = cam_tf.forward();
                    let dir = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
                    // Rig origin is the body center; the camera sits EYE_HEIGHT above it.
                    let pos = cam_tf.translation() - Vec3::Y * crate::player::controller::EYE_HEIGHT;
                    let skin = hero.skin();
                    hero.abilities.e.activate();
                    let vfx_assets_ref = vfx_assets.as_ref();
                    let decoy = commands.spawn((
                        GameWorld,
                        Decoy {
                            timer: Timer::from_seconds(decoy_duration, TimerMode::Once),
                            direction: dir,
                            speed: decoy_speed,
                        },
                        crate::game::Team(crate::game::TeamSide::Blue),
                        Health::new(1.0),
                        // Rig front is +Z; face the walk direction.
                        Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(f32::atan2(dir.x, dir.z))),
                        Visibility::Visible,
                        crate::character::animation::RigMotion::default(),
                    )).with_children(|parent| {
                        // Ghost trail particles
                        if let Some(va) = vfx_assets_ref {
                            parent.spawn((
                                ParticleEffect::new(va.decoy_trail.clone()),
                                Transform::default(),
                            ));
                        }
                    }).id();
                    crate::character::rig::RigBuilder::new(
                        &mut rig_mesh_cache,
                        &mut rig_meshes,
                        crate::character::rig::UniformMaterial(decoy_assets.material.clone()),
                    )
                    .spawn_rig(&mut commands, decoy, skin);
```

Keep any code that followed the old spawn inside this block, such as VFX writes, unchanged.

- [ ] **Step 4: Build and test**

Run: `cargo test --quiet`
Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add src/heroes/abilities.rs
git commit -m "feat(decoy): hologram blocky rig walking on the ground"
```

---

### Task 12: First-person arms

**Files:**
- Create: `src/character/viewmodel.rs`
- Modify: `src/character/mod.rs`, `src/player/controller.rs` (`spawn_player`), `src/ui/mod.rs:127-133`, `src/map/mod.rs:54-63`

- [ ] **Step 1: Write `viewmodel.rs` with pure-function tests**

```rust
//! First-person blocky arms, drawn by an overlay camera so they never clip into walls.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::view::Hdr;

use crate::character::animation::{shot_fired, RigMotion, FULL_SWING_SPEED, RECOIL_TIME};
use crate::character::rig::{RigBuilder, RigMaterials, RigRenderOptions};
use crate::character::skin::{BlockySkin, RigPart};
use crate::game::Respawning;
use crate::heroes::abilities::AimingDownSight;
use crate::player::camera::PlayerCamera;
use crate::player::controller::{Player, SprintAbility};
use crate::weapons::hitscan::Weapon;

/// Render layer used only by the viewmodel (15 is the egui camera's).
pub const VIEWMODEL_LAYER: usize = 1;

/// Shoulder pivot positions in camera space (camera looks −Z). Tune in the manual check.
const RIGHT_SHOULDER: Vec3 = Vec3::new(0.30, -0.38, -0.20);
const LEFT_SHOULDER: Vec3 = Vec3::new(-0.30, -0.38, -0.20);
/// Arm tilt from hanging down to pointing forward (+X rotation swings −Y toward −Z).
const ARM_PITCH: f32 = 1.35;
/// Inward yaw so the hands converge toward screen center.
const ARM_YAW_IN: f32 = 0.2;
const BOB_X: f32 = 0.02;
const BOB_Y: f32 = 0.015;
const KICK_Z: f32 = 0.06;
/// Positive X-rotation lifts the arms (rotates −Z toward +Y).
const KICK_PITCH: f32 = 10.0 * std::f32::consts::PI / 180.0;

#[derive(Component)]
pub struct ViewModelCamera;

/// Parent of the arms; bob and recoil move this.
#[derive(Component, Default)]
pub struct ViewModelRoot {
    pub recoil: f32,
    pub last_fire_timer: f32,
}

#[derive(Component)]
pub struct ViewModelArm {
    pub left: bool,
}

/// Root offset + pitch for a walk phase, swing amplitude (0–1) and recoil (0–1).
pub fn viewmodel_offset(phase: f32, amp: f32, recoil: f32) -> (Vec3, f32) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_offset_is_zero() {
        assert_eq!(viewmodel_offset(1.2, 0.0, 0.0), (Vec3::ZERO, 0.0));
    }

    #[test]
    fn recoil_pushes_back_and_lifts() {
        let (o, pitch) = viewmodel_offset(0.0, 0.0, 1.0);
        assert!((o.z - KICK_Z).abs() < 1e-6);
        assert!((pitch - KICK_PITCH).abs() < 1e-6);
    }

    #[test]
    fn bob_scales_with_amplitude() {
        let (o, _) = viewmodel_offset(std::f32::consts::FRAC_PI_2, 1.0, 0.0);
        assert!((o.x - BOB_X).abs() < 1e-6);
        let (half, _) = viewmodel_offset(std::f32::consts::FRAC_PI_2, 0.5, 0.0);
        assert!((half.x - BOB_X * 0.5).abs() < 1e-6);
    }
}
```

Add `pub mod viewmodel;` to `src/character/mod.rs`.
Run: `cargo test --quiet character::viewmodel`
Expected: 3 FAIL with `not yet implemented`.

- [ ] **Step 2: Implement the offset, spawning and systems**

```rust
pub fn viewmodel_offset(phase: f32, amp: f32, recoil: f32) -> (Vec3, f32) {
    (
        Vec3::new(phase.sin() * BOB_X * amp, phase.cos().abs() * BOB_Y * amp, recoil * KICK_Z),
        recoil * KICK_PITCH,
    )
}

/// Spawn the overlay camera and both arms as children of the player camera.
/// Called once from `spawn_player`; the player entity is reused across respawns.
pub fn spawn_viewmodel<R: RigMaterials>(
    commands: &mut Commands,
    player_camera: Entity,
    player: Entity,
    skin: &'static BlockySkin,
    mut rig: RigBuilder<'_, R>,
) {
    let camera = commands
        .spawn((
            ViewModelCamera,
            Camera3d::default(),
            // Order 1: after the world (0), before the egui HUD (2). No clear: draw over
            // the world. Camera3d's default depth load op clears depth, so arms never clip.
            Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
            // Match the main camera's HDR target; no Bloom (it would re-bloom the world).
            Hdr,
            RenderLayers::layer(VIEWMODEL_LAYER),
            Transform::default(),
        ))
        .id();
    commands.entity(player_camera).add_child(camera);

    let root = commands
        .spawn((ViewModelRoot::default(), Transform::default(), Visibility::Inherited))
        .id();
    commands.entity(player_camera).add_child(root);

    rig.render = RigRenderOptions { layers: RenderLayers::layer(VIEWMODEL_LAYER), no_shadows: true };
    for (part, left) in [(RigPart::ArmR, false), (RigPart::ArmL, true)] {
        let (shoulder, yaw) = if left { (LEFT_SHOULDER, -ARM_YAW_IN) } else { (RIGHT_SHOULDER, ARM_YAW_IN) };
        let pivot = rig.spawn_part(commands, player, part, skin);
        commands.entity(pivot).insert((
            ViewModelArm { left },
            Transform::from_translation(shoulder)
                .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(ARM_PITCH)),
            // Left arm only shows while sprinting.
            if left { Visibility::Hidden } else { Visibility::Inherited },
        ));
        commands.entity(root).add_child(pivot);
    }
}

/// Bob with walk phase, kick on each shot, hide in ADS / while dead, show left arm when sprinting.
pub fn update_viewmodel(
    time: Res<Time>,
    player: Query<(&RigMotion, &Weapon, &SprintAbility, Has<AimingDownSight>, Has<Respawning>), With<Player>>,
    mut roots: Query<(&mut ViewModelRoot, &mut Transform, &mut Visibility)>,
    mut arms: Query<(&ViewModelArm, &mut Visibility), Without<ViewModelRoot>>,
) {
    let Ok((motion, weapon, sprint, ads, respawning)) = player.single() else { return };
    let Ok((mut root, mut tf, mut vis)) = roots.single_mut() else { return };

    // set_if_neq: avoid re-triggering visibility propagation every frame.
    vis.set_if_neq(if ads || respawning { Visibility::Hidden } else { Visibility::Inherited });

    root.recoil = if shot_fired(root.last_fire_timer, weapon.fire_timer) {
        1.0
    } else {
        (root.recoil - time.delta_secs() / RECOIL_TIME).max(0.0)
    };
    root.last_fire_timer = weapon.fire_timer;

    let amp = (motion.speed / FULL_SWING_SPEED).clamp(0.0, 1.0);
    let (offset, pitch) = viewmodel_offset(motion.phase, amp, root.recoil);
    tf.translation = offset;
    tf.rotation = Quat::from_rotation_x(pitch);

    for (arm, mut arm_vis) in &mut arms {
        if arm.left {
            arm_vis.set_if_neq(if sprint.active { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// Keep the overlay camera's FOV identical to the (ADS-animated) main camera.
pub fn sync_viewmodel_fov(
    main: Query<&Projection, (With<PlayerCamera>, Without<ViewModelCamera>)>,
    mut overlay: Query<&mut Projection, With<ViewModelCamera>>,
) {
    let (Ok(src), Ok(mut dst)) = (main.single(), overlay.single_mut()) else { return };
    *dst = src.clone();
}
```

- [ ] **Step 3: Register the systems**

In `CharacterPlugin::build`, add after the existing `add_systems`:

```rust
            .add_systems(
                Update,
                (
                    viewmodel::update_viewmodel.after(animation::update_rig_motion),
                    viewmodel::sync_viewmodel_fov.after(crate::heroes::abilities::update_ads_fov),
                )
                    .run_if(in_state(AppState::InGame)),
            );
```

(Remove the `;` after the first `add_systems` so the calls chain.)

- [ ] **Step 4: Spawn the viewmodel from `spawn_player`**

In `src/player/controller.rs` `spawn_player`:
- Add these params:

```rust
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut mesh_cache: ResMut<crate::character::rig::BlockyMeshes>,
    mut rig_materials: ResMut<crate::character::rig::BlockyMaterials>,
```

- Before `let player_entity = commands`, add `let mut camera_entity = Entity::PLACEHOLDER;`.
- Inside `.with_children(|parent| {`, change `parent.spawn((Camera3d::default(), PlayerCamera::default(), ...));` to `camera_entity = parent.spawn((...)).id();`, keeping the same bundle.
- After the `.id();` that ends `player_entity`, add:

```rust
    // Viewmodel arms wear the hero's default skin (HeroInstance::skin is 0 at spawn).
    crate::character::viewmodel::spawn_viewmodel(
        &mut commands,
        camera_entity,
        player_entity,
        &def.skins[0],
        crate::character::rig::RigBuilder::new(
            &mut mesh_cache,
            &mut meshes,
            crate::character::rig::PaletteMaterials::new(&mut rig_materials, &mut materials),
        ),
    );
    commands.entity(player_entity).insert(crate::character::animation::RigMotion::default());
```

- [ ] **Step 5: Move the UI camera to order 2**

In `src/ui/mod.rs` `spawn_ui_camera`:
- Change `order: 1` to `order: 2`.
- Update the doc comment to: `It sits at order 2, after the player camera (0) and the viewmodel camera (1), and composites egui on top.`

- [ ] **Step 6: Light the viewmodel layer**

In `src/map/mod.rs`, add `RenderLayers::from_layers(&[0, crate::character::viewmodel::VIEWMODEL_LAYER]),` to the `DirectionalLight` spawn bundle, with `use bevy::camera::visibility::RenderLayers;` at the top of the file.

- [ ] **Step 7: Build and test**

Run: `cargo test --quiet`
Expected: all pass, including 3 new viewmodel tests.

- [ ] **Step 8: Commit**

```bash
git add src/character src/player/controller.rs src/ui/mod.rs src/map/mod.rs
git commit -m "feat(viewmodel): blocky first-person arms on an overlay camera"
```

---

### Task 13: Phase B manual check

- [ ] **Step 1:** Use the `run` skill to launch the game and check each of the following. Fix and commit anything that fails.
  - **Arms:** the right arm shows at the bottom right in the hero's colors. It bobs while walking and kicks back and up on each shot. The left arm appears only while sprinting. The arms never clip into walls when you press against one. The HUD draws over them. There's no doubled bloom glow.
  - **Arm tuning:** if the arm framing is off, tune `RIGHT_SHOULDER`, `LEFT_SHOULDER`, `ARM_PITCH` and `ARM_YAW_IN` in `viewmodel.rs`.
  - **Arm lighting:** if the arms look unlit or too dark, check that the light's `RenderLayers` took effect. Ambient comes from `GlobalAmbientLight`. The `AmbientLight` entity in `map/mod.rs` is a `#[require(Camera)]` component, so on its own entity it lights nothing. That's a pre-existing quirk; leave it unless the arms look wrong. Putting the light on layers [0,1] adds one shadow-cascade pass for the viewmodel view; check the frame time didn't regress noticeably.
  - **Tonemapping:** compare a screenshot with and without the arms (ADS hides them). The world's colors and brightness must not shift, because a third HDR camera on the same target must not re-tonemap the image.
  - **Phantom ADS:** as Phantom, right-click. The arms hide and the zoom looks consistent.
  - **Decoy:** as Phantom, press E. A translucent blocky Phantom walks on the ground facing its travel direction, with legs swinging.
- [ ] **Step 2:** Run `cargo test --quiet` a final time and report the pass count.
