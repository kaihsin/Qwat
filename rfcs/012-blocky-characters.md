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

Called with `start = transform.translation`, `end = start + movement`, `probe_r = 0.08` (the projectile's cast sphere), `radius = HEAD_RADIUS (0.25)`. If true → headshot (`HEADSHOT_MULTIPLIER`, `is_headshot: true`); else body hit. No change to the body collider, ground checks, or movement.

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

1. **`update_rig_motion`** — for hosts with `RigMotion` + `GlobalTransform`: horizontal speed = `|Δpos.xz| / dt` (so translation-driven decoys animate without `LinearVelocity`); smoothed toward target with `speed = lerp(speed, raw, 1 − e^(−10·dt))`; `phase += speed × STRIDE_RATE × dt`. First frame (`last_pos == None`) just records position. **Teleport guard:** if `raw > TELEPORT_SPEED` (20 m/s, well above sprint), treat it as a teleport (respawn) — set `speed = 0`, keep `phase`, and just record the new position.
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
- **Teleports (respawn):** ignored by the `TELEPORT_SPEED` guard, so respawned bots don't play a phantom walk cycle.
- **`dt == 0`** in `update_rig_motion`: skip the speed update for that frame.
- **Pitch at vertical targets:** clamped to ±60°.

---

## Testing

Unit tests (pure, no `App`):

- `walk_pose`: speed 0 → all angles 0; `leg_l == -leg_r`; `arm_l == -leg_l`; amplitude never exceeds 45°.
- `apply_aim`: not aiming → pose unchanged; aiming → `arm_r ≈ -90°`, head pitch clamped at ±60°.
- `shot_fired`: timer reset upward → true; decreasing → false.
- `segment_hits_sphere`: segment through center → true; segment passing at distance `radius + probe_r + ε` → false; segment ending just short of the sphere → false; horizontal segment at `HEAD_CENTER_Y` through a body-origin at 0 → true (the case the body capsule used to swallow).
- Speed guard: a raw speed above `TELEPORT_SPEED` yields `speed == 0`.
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

1. **Phase A — rig core:** `character` module (skins, rig, animation), hero skin data, bots, headshot fix, corpse.
2. **Phase B — consumers:** decoy, thermal sight, first-person arms + camera order change.

Each phase leaves the game compiling and playable.
- No networking considerations.
