# Map Rework — Sci-Fi 5-Lane with Vertical Buildings

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the flat placeholder arena with a 45×63m sci-fi themed map featuring 5 lanes, multi-floor traversable buildings, and emissive blue accent materials.

**Architecture:** Modular zone functions (`outer_lane`, `inner_lane`, `central`, `spawn_zone`) each receive a `side: f32` multiplier for symmetric mirroring. A `SciFiPalette` resource holds all material handles, initialised in `OnEnter(AppState::InGame)` before geometry spawns. All geometry stays procedural — no GLTF assets.

**Tech Stack:** Bevy 0.18, Avian3D (physics), Rust. Tests use `bevy::app::App` with `MinimalPlugins`. Material handles in tests use `Handle::default()` (null handle) — avoids needing `PbrPlugin`/`RenderPlugin` in test contexts. `Mesh` assets use `app.add_plugins(bevy::asset::AssetPlugin::default())` in test setup.

**Spec:** `docs/superpowers/specs/2026-03-21-map-rework-design.md`

---

## Chunk 1: Foundation — Palette, Builders, Plugin Wiring

### Files
- Create: `src/map/palette.rs`
- Create: `src/map/builders.rs`
- Modify: `src/map/mod.rs`
- Modify: `src/game/mod.rs`

---

### Task 1: SciFiPalette resource

**Files:**
- Create: `src/map/palette.rs`

- [ ] **Step 1: Write the failing test**

In `src/map/palette.rs`, add at the bottom:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;

    // NOTE: StandardMaterial requires PbrPlugin/RenderPlugin which is too heavy for unit tests.
    // Use a stub init_palette that inserts a palette built from weak handles instead.
    fn insert_test_palette(mut commands: Commands) {
        commands.insert_resource(SciFiPalette {
            floor:      Handle::default(),
            wall:       Handle::default(),
            trim:       Handle::default(),
            boundary:   Handle::default(),
            spawn_blue: Handle::default(),
            spawn_red:  Handle::default(),
        });
    }

    #[test]
    fn init_palette_inserts_resource() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(bevy::app::Startup, insert_test_palette);
        app.update();
        assert!(app.world().get_resource::<SciFiPalette>().is_some());
    }
}
```

- [ ] **Step 2: Run to confirm it fails**

```bash
cargo test palette -- --nocapture
```

Expected: compile error (types don't exist yet).

- [ ] **Step 3: Implement `palette.rs`**

```rust
use bevy::prelude::*;

#[derive(Resource)]
pub struct SciFiPalette {
    pub floor:        Handle<StandardMaterial>,
    pub wall:         Handle<StandardMaterial>,
    pub trim:         Handle<StandardMaterial>,
    pub boundary:     Handle<StandardMaterial>,
    pub spawn_blue:   Handle<StandardMaterial>,
    pub spawn_red:    Handle<StandardMaterial>,
}

pub fn init_palette(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let trim_color = Color::srgb(0.1, 0.4, 1.0);
    let palette = SciFiPalette {
        floor: materials.add(StandardMaterial {
            base_color: Color::srgb(0.75, 0.78, 0.82),
            ..default()
        }),
        wall: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.58, 0.62),
            ..default()
        }),
        trim: materials.add(StandardMaterial {
            base_color: trim_color,
            emissive: LinearRgba::from(trim_color) * 3.0,
            ..default()
        }),
        boundary: materials.add(StandardMaterial {
            base_color: Color::srgb(0.35, 0.38, 0.42),
            ..default()
        }),
        spawn_blue: materials.add(StandardMaterial {
            base_color: Color::srgb(0.15, 0.25, 0.55),
            ..default()
        }),
        spawn_red: materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 0.15, 0.15),
            ..default()
        }),
    };
    commands.insert_resource(palette);
}
```

- [ ] **Step 4: Run test**

```bash
cargo test palette -- --nocapture
```

Expected: `test palette::tests::init_palette_inserts_resource ... ok`

- [ ] **Step 5: Commit**

```bash
git add src/map/palette.rs
git commit -m "feat(map): SciFiPalette resource with init system"
```

---

### Task 2: Shared builder helpers

**Files:**
- Create: `src/map/builders.rs`

The builders take `&mut Commands`, `&mut ResMut<Assets<Mesh>>`, a material handle, and geometry parameters. They spawn `GameWorld`-marked entities.

- [ ] **Step 1: Write failing tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;
    use bevy::prelude::*;

    // Use weak handles — avoids needing PbrPlugin/RenderPlugin in tests.
    fn fake_mat() -> Handle<StandardMaterial> { Handle::default() }

    fn make_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        app
    }

    #[test]
    fn spawn_wall_creates_gameworld_entity() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            spawn_wall(&mut commands, &mut meshes, fake_mat(), Vec3::ZERO, Vec3::ONE);
        });
        app.update();
        let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert_eq!(count, 1);
    }

    #[test]
    fn spawn_trim_strip_creates_gameworld_entity() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            spawn_trim_strip(&mut commands, &mut meshes, fake_mat(), Vec3::ZERO, 4.0, Axis::X);
        });
        app.update();
        let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert_eq!(count, 1);
    }

    #[test]
    fn spawn_staircase_positive_facing_has_correct_step_count() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            spawn_staircase(&mut commands, &mut meshes, fake_mat(), Vec3::ZERO, 5, 2.0, Vec3::Z);
        });
        app.update();
        // 5 visible step meshes + 1 invisible ramp collider entity = 6 GameWorld entities
        let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert_eq!(count, 6);
    }

    #[test]
    fn spawn_staircase_negative_facing_has_correct_step_count() {
        // Same as positive — verifies facing=-1.0 doesn't panic or skip steps
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            spawn_staircase(&mut commands, &mut meshes, fake_mat(), Vec3::ZERO, 5, 2.0, Vec3::NEG_Z);
        });
        app.update();
        let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert_eq!(count, 6);
    }
}
```

- [ ] **Step 2: Run to confirm failure**

```bash
cargo test builders -- --nocapture
```

Expected: compile error.

- [ ] **Step 3: Implement `builders.rs`**

```rust
use avian3d::prelude::*;
use bevy::prelude::*;
use crate::game::GameWorld;

pub enum Axis { X, Z }

/// Solid box: visible mesh + physics collider.
pub fn spawn_wall(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    material: Handle<StandardMaterial>,
    pos: Vec3,
    size: Vec3,
) {
    commands.spawn((
        GameWorld,
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(material),
        Transform::from_translation(pos),
        RigidBody::Static,
        Collider::cuboid(size.x, size.y, size.z),
    ));
}

/// Flat ground plane (no collider — relies on the half-space in layout.rs).
pub fn spawn_floor(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    material: Handle<StandardMaterial>,
    pos: Vec3,
    size_x: f32,
    size_z: f32,
) {
    commands.spawn((
        GameWorld,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size_x, size_z))),
        MeshMaterial3d(material),
        Transform::from_translation(pos),
    ));
}

/// Thin emissive strip along X or Z axis.
pub fn spawn_trim_strip(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    material: Handle<StandardMaterial>,
    pos: Vec3,
    length: f32,
    axis: Axis,
) {
    let size = match axis {
        Axis::X => Vec3::new(length, 0.1, 0.15),
        Axis::Z => Vec3::new(0.15, 0.1, length),
    };
    commands.spawn((
        GameWorld,
        Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
        MeshMaterial3d(material),
        Transform::from_translation(pos),
    ));
}

/// Staircase: single invisible ramp collider + visible stepped mesh.
/// `steps` — number of steps. Each step: 0.3m rise, 0.6m run.
/// `width` — stair width in metres.
/// `base_pos` — position of the bottom-front corner of the stair block.
/// `facing` — 1.0 = stairs climb toward +Z, -1.0 = toward -Z.
pub fn spawn_staircase(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    material: Handle<StandardMaterial>,
    base_pos: Vec3,
    steps: u32,
    width: f32,
    climb_dir: Vec3,  // XZ-plane unit vector: direction stairs climb (toward platform)
) {
    let rise = 0.3_f32;
    let run  = 0.6_f32;
    let total_height = steps as f32 * rise;
    let total_run    = steps as f32 * run;

    let ramp_length  = (total_run * total_run + total_height * total_height).sqrt();
    // Slope direction: combine horizontal climb and vertical rise
    let slope_dir = (climb_dir + Vec3::Y * (rise / run)).normalize();
    // Ramp collider aligned with slope via rotation_arc (Z -> slope)
    let ramp_center = base_pos
        + Vec3::new(0.0, total_height * 0.5, 0.0)
        + climb_dir * total_run * 0.5;
    commands.spawn((
        GameWorld,
        Transform::from_translation(ramp_center)
            .with_rotation(Quat::from_rotation_arc(Vec3::Z, slope_dir)),
        RigidBody::Static,
        Collider::cuboid(width, 0.05, ramp_length),
    ));

    // Visible stepped mesh — step depth aligns with climb direction
    let (sw, sd) = if climb_dir.z.abs() > climb_dir.x.abs() {
        (width, run)  // Z-climbing: width along X, depth along Z
    } else {
        (run, width)  // X-climbing: depth along X, width along Z
    };
    for i in 0..steps {
        let step_pos = base_pos
            + Vec3::new(0.0, rise * (i as f32 + 0.5), 0.0)
            + climb_dir * run * (i as f32 + 0.5);
        commands.spawn((
            GameWorld,
            Mesh3d(meshes.add(Cuboid::new(sw, rise, sd))),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(step_pos),
        ));
    }
}
```

- [ ] **Step 4: Run tests**

```bash
cargo test builders -- --nocapture
```

Expected: both tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/map/builders.rs
git commit -m "feat(map): shared builder helpers — wall, floor, trim, staircase"
```

---

### Task 3: MapPlugin wiring + fix spawn_lights guard

**Files:**
- Modify: `src/map/mod.rs`

The `MapLight` marker prevents `spawn_lights` from running twice. `mod.rs` owns the plugin and re-exports the public API.

- [ ] **Step 1: Write failing test for MapLight guard**

Add to `src/map/mod.rs` temporarily (will move to tests module):

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;

    #[test]
    fn spawn_lights_is_idempotent() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        // Pre-insert a MapLight to simulate lights already spawned
        app.world_mut().spawn(MapLight);
        app.add_systems(Startup, spawn_lights);
        app.update();
        // Still only one MapLight entity (the one we pre-inserted)
        let count = app.world().query::<&MapLight>().iter(app.world()).count();
        assert_eq!(count, 1);
    }
}
```

- [ ] **Step 2: Run to confirm failure**

```bash
cargo test map::tests -- --nocapture
```

Expected: compile error (`MapLight` not defined).

- [ ] **Step 3: Rewrite `src/map/mod.rs`**

> **Important:** After writing this file `spawn_test_map` disappears from the public API. Task 4 (updating `game/mod.rs`) **must be completed in the same compile pass** — do not `cargo check` or commit between Tasks 3 and 4 or the build will fail.

```rust
use bevy::prelude::*;
use crate::AppState;

mod palette;
mod builders;
mod layout;
mod zones;

pub use layout::spawn_map;
pub use palette::{SciFiPalette, init_palette};

pub struct MapPlugin;

/// System set used for cross-plugin ordering.
/// `GamePlugin` constrains `register_entities` to run after `MapSet::Spawned`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum MapSet {
    Spawned,
}

/// Marker placed on the directional light entity.
/// Used by spawn_lights idempotency guard.
#[derive(Component)]
pub struct MapLight;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(OnEnter(AppState::InGame), MapSet::Spawned);
        app.add_systems(
            OnEnter(AppState::InGame),
            (
                init_palette,
                spawn_map.after(init_palette).in_set(MapSet::Spawned),
                spawn_lights.after(init_palette),
            ),
        );
    }
}

pub fn spawn_lights(
    mut commands: Commands,
    lights: Query<(), With<MapLight>>,
) {
    if !lights.is_empty() { return; }

    use crate::game::GameWorld;

    // Directional light — also carries MapLight sentinel for idempotency
    commands.spawn((
        GameWorld,
        MapLight,
        DirectionalLight {
            illuminance: 8_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, -0.4, 0.0)),
    ));

    // Ambient light (no MapLight needed — sentinel is on DirectionalLight only)
    commands.spawn((
        GameWorld,
        AmbientLight {
            color: Color::WHITE,
            brightness: 150.0,
            affects_lightmapped_meshes: false,
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_lights_is_idempotent() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        // Pre-insert MapLight sentinel — simulates lights already spawned
        app.world_mut().spawn(MapLight);
        app.add_systems(bevy::app::Startup, spawn_lights);
        app.update();
        // Guard fired: still only 1 MapLight (no new DirectionalLight spawned)
        let count = app.world().query::<&MapLight>().iter(app.world()).count();
        assert_eq!(count, 1, "idempotency guard should prevent second spawn");
    }

    #[test]
    fn spawn_lights_spawns_on_first_call() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        // No pre-existing MapLight — first call should spawn lights
        app.add_systems(bevy::app::Startup, spawn_lights);
        app.update();
        let count = app.world().query::<&MapLight>().iter(app.world()).count();
        assert_eq!(count, 1, "first call should spawn exactly one MapLight entity");
    }
}
```

- [ ] **Step 4: Run test**

```bash
cargo test map::tests -- --nocapture
```

Expected: `test map::tests::spawn_lights_is_idempotent ... ok`

- [ ] **Step 5: Commit**

```bash
git add src/map/mod.rs
git commit -m "feat(map): MapPlugin wiring, MapLight marker, fix spawn_lights idempotency guard"
```

---

### Task 4: Remove map systems from GamePlugin

**Files:**
- Modify: `src/game/mod.rs`

- [ ] **Step 1: Update imports and system registrations**

In `src/game/mod.rs`, change line 7–8:
```rust
// Before:
use crate::map::spawn_test_map;
use crate::map::spawn_lights;

// After:
use crate::map::MapSet;
```

In `src/game/mod.rs`, replace the `OnEnter(AppState::InGame)` system set (lines 158–171):
```rust
// Before:
(
    reset_match_state,
    register_entities
        .after(spawn_player)
        .after(spawn_test_map)
        .after(spawn_bots),
    spawn_player.after(reset_match_state),
    spawn_test_map.after(reset_match_state),
    spawn_lights.after(reset_match_state),
    spawn_bots.after(reset_match_state),
)

// After:
(
    reset_match_state,
    register_entities
        .after(spawn_player)
        .after(MapSet::Spawned)   // cross-plugin ordering via SystemSet
        .after(spawn_bots),
    spawn_player.after(reset_match_state),
    spawn_bots.after(reset_match_state),
)
```

> `MapSet::Spawned` is a `SystemSet` defined in `src/map/mod.rs` and assigned to `spawn_map`. Cross-plugin ordering via a bare function pointer (`.after(spawn_map)`) is unreliable in Bevy — `SystemSet` is the correct mechanism.

- [ ] **Step 2: Verify it compiles**

```bash
cargo check
```

Expected: no errors. If `spawn_test_map` is still referenced anywhere else, remove those references too.

- [ ] **Step 3: Commit**

```bash
git add src/game/mod.rs
git commit -m "refactor(game): remove spawn_test_map and spawn_lights from GamePlugin — now owned by MapPlugin"
```

---

## Chunk 2: Zone Functions

### Files
- Create: `src/map/zones/mod.rs`
- Create: `src/map/zones/spawn_zone.rs`
- Create: `src/map/zones/outer_lane.rs`
- Create: `src/map/zones/inner_lane.rs`
- Create: `src/map/zones/central.rs`

---

### Task 5: Spawn zone (team tiles + divider walls + spawn points)

**Files:**
- Create: `src/map/zones/mod.rs`
- Create: `src/map/zones/spawn_zone.rs`

- [ ] **Step 1: Write failing test**

```rust
// In src/map/zones/spawn_zone.rs tests module:
#[test]
fn blue_spawn_zone_has_5_spawn_points() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), PhysicsPlugins::default()));
    app.init_asset::<Mesh>();
    app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                         mut meshes: ResMut<Assets<Mesh>>| {
        let palette = make_test_palette();
        spawn_zone(&mut commands, &mut meshes, &palette, crate::game::TeamSide::Blue);
    });
    app.update();
    let count = app.world()
        .query::<&crate::game::SpawnPoint>()
        .iter(app.world())
        .filter(|sp| sp.team == crate::game::TeamSide::Blue)
        .count();
    assert_eq!(count, 5);
}

#[test]
fn blue_spawn_points_are_at_positive_z() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), PhysicsPlugins::default()));
    app.init_asset::<Mesh>();
    app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                         mut meshes: ResMut<Assets<Mesh>>| {
        let palette = make_test_palette();
        spawn_zone(&mut commands, &mut meshes, &palette, crate::game::TeamSide::Blue);
    });
    app.update();
    let all_positive = app.world()
        .query::<(&crate::game::SpawnPoint, &Transform)>()
        .iter(app.world())
        .filter(|(sp, _)| sp.team == crate::game::TeamSide::Blue)
        .all(|(_, t)| t.translation.z > 0.0);
    assert!(all_positive);
}
```

- [ ] **Step 2: Run to confirm failure**

```bash
cargo test spawn_zone -- --nocapture
```

Expected: compile error.

- [ ] **Step 3: Create `src/map/zones/mod.rs`**

```rust
pub mod spawn_zone;
pub mod outer_lane;
pub mod inner_lane;
pub mod central;

pub use spawn_zone::spawn_zone;
pub use outer_lane::spawn_outer_lane;
pub use inner_lane::spawn_inner_lane;
pub use central::spawn_central_platform;
```

- [ ] **Step 4: Implement `spawn_zone.rs`**

```rust
use bevy::prelude::*;
use crate::game::{GameWorld, SpawnPoint, TeamSide};
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_floor, spawn_trim_strip, Axis};

/// Spawns one team's spawn zone: tile, back wall, divider walls, spawn points.
/// `team` determines which side (+Z = Blue, -Z = Red) and which colour tile.
pub fn spawn_zone(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    team: TeamSide,
) {
    let side = match team { TeamSide::Blue => 1.0_f32, TeamSide::Red => -1.0_f32 };
    let tile_mat = match team {
        TeamSide::Blue => palette.spawn_blue.clone(),
        TeamSide::Red  => palette.spawn_red.clone(),
    };

    // Spawn tile: 45m wide × 13.5m deep, centred at z=38.25 (from z=31.5 to z=45)
    spawn_floor(commands, meshes, tile_mat, Vec3::new(0.0, 0.01, 38.25 * side), 45.0, 13.5);

    // Back boundary wall: z=±45
    spawn_wall(commands, meshes, palette.boundary.clone(),
        Vec3::new(0.0, 2.0, 45.0 * side), Vec3::new(45.0, 4.0, 1.0));

    // Divider walls at z=±31.5 — two 19.5m segments with a 6m centre gap
    // Left segment: x = -22.5 to -3  → centre x = -12.75, width = 19.5
    spawn_wall(commands, meshes, palette.boundary.clone(),
        Vec3::new(-12.75, 1.5, 31.5 * side), Vec3::new(19.5, 3.0, 0.8));
    // Right segment: x = +3 to +22.5 → centre x = +12.75, width = 19.5
    spawn_wall(commands, meshes, palette.boundary.clone(),
        Vec3::new(12.75, 1.5, 31.5 * side), Vec3::new(19.5, 3.0, 0.8));

    // Emissive trim on top of divider walls
    spawn_trim_strip(commands, meshes, palette.trim.clone(),
        Vec3::new(-12.75, 3.05, 31.5 * side), 19.5, Axis::X);
    spawn_trim_strip(commands, meshes, palette.trim.clone(),
        Vec3::new(12.75, 3.05, 31.5 * side), 19.5, Axis::X);

    // 5 spawn points at x = -18, -9, 0, +9, +18
    for &x in &[-18.0_f32, -9.0, 0.0, 9.0, 18.0] {
        commands.spawn((
            GameWorld,
            SpawnPoint { team },
            Transform::from_xyz(x, 2.0, 38.0 * side),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;

    fn make_test_palette() -> SciFiPalette {
        let m: Handle<StandardMaterial> = Handle::default();
        SciFiPalette {
            floor: m.clone(), wall: m.clone(), trim: m.clone(),
            boundary: m.clone(), spawn_blue: m.clone(), spawn_red: m.clone(),
        }
    }

    #[test]
    fn blue_spawn_zone_has_5_spawn_points() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        app.add_systems(bevy::app::Startup,
            |mut commands: Commands,
             mut meshes: ResMut<Assets<Mesh>>| {
            let palette = make_test_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Blue);
        });
        app.update();
        let count = app.world()
            .query::<&SpawnPoint>()
            .iter(app.world())
            .filter(|sp| sp.team == TeamSide::Blue)
            .count();
        assert_eq!(count, 5);
    }

    #[test]
    fn blue_spawn_points_are_at_positive_z() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        app.add_systems(bevy::app::Startup,
            |mut commands: Commands,
             mut meshes: ResMut<Assets<Mesh>>| {
            let palette = make_test_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Blue);
        });
        app.update();
        let all_positive = app.world()
            .query::<(&SpawnPoint, &Transform)>()
            .iter(app.world())
            .filter(|(sp, _)| sp.team == TeamSide::Blue)
            .all(|(_, t)| t.translation.z > 0.0);
        assert!(all_positive);
    }

    #[test]
    fn red_spawn_points_are_at_negative_z() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        app.add_systems(bevy::app::Startup,
            |mut commands: Commands,
             mut meshes: ResMut<Assets<Mesh>>| {
            let palette = make_test_palette();
            spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Red);
        });
        app.update();
        let all_negative = app.world()
            .query::<(&SpawnPoint, &Transform)>()
            .iter(app.world())
            .filter(|(sp, _)| sp.team == TeamSide::Red)
            .all(|(_, t)| t.translation.z < 0.0);
        assert!(all_negative);
    }
}
```

Note: `TeamSide` needs `PartialEq` to compile. Add `#[derive(PartialEq)]` to `TeamSide` in `src/game/mod.rs` if not already present.

- [ ] **Step 5: Run tests**

```bash
cargo test spawn_zone -- --nocapture
```

Expected: all 3 tests pass.

- [ ] **Step 6: Commit**

```bash
git add src/map/zones/mod.rs src/map/zones/spawn_zone.rs
git commit -m "feat(map): spawn_zone — team tiles, divider walls, 5 spawn points per team"
```

---

### Task 6: Outer lane buildings (2-floor with staircase)

**Files:**
- Create: `src/map/zones/outer_lane.rs`

The outer lane building has:
- A solid 6×8×6m shell (walls on 3 sides, open on +X inner face)
- An archway cut into the outer wall (ground floor passthrough) — modelled as two tall blocks flanking a gap
- A floor slab at y=3m (ceiling/floor between floors)
- An external staircase on the inner face rising to floor 2
- A 1m parapet around the roof edge

- [ ] **Step 1: Write failing test**

```rust
#[test]
fn outer_lane_spawns_gameworld_entities() {
    // just check it compiles and spawns >0 GameWorld entities
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), PhysicsPlugins::default()));
    app.init_asset::<Mesh>();
    app.add_systems(bevy::app::Startup,
        |mut commands: Commands,
         mut meshes: ResMut<Assets<Mesh>>| {
        let palette = make_test_palette();
        spawn_outer_lane(&mut commands, &mut meshes, &palette, 1.0);
    });
    app.update();
    let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
    assert!(count > 0, "expected GameWorld entities, got 0");
}
```

- [ ] **Step 2: Run to confirm failure**

```bash
cargo test outer_lane -- --nocapture
```

- [ ] **Step 3: Implement `outer_lane.rs`**

```rust
use bevy::prelude::*;
use crate::game::GameWorld;
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_floor, spawn_trim_strip, spawn_staircase, Axis};

/// Spawns the outer lane for one team half.
/// `side`: 1.0 = Blue (+Z), -1.0 = Red (-Z).
pub fn spawn_outer_lane(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    side: f32,
) {
    // Mirror X for right side too — called once per side (left building at x=-19, right at x=+19)
    for &x_sign in &[-1.0_f32, 1.0_f32] {
        spawn_outer_building(commands, meshes, palette, x_sign * 19.0, side * 20.0);
    }
    // NOTE: Boundary walls (x=±22.5) are spawned ONCE in layout.rs, not here.
}

fn spawn_outer_building(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    cx: f32,
    cz: f32,
) {
    // Building dimensions
    let w = 6.0_f32;  // x width
    let d = 8.0_f32;  // z depth
    let h = 6.0_f32;  // total height
    let wall_t = 0.4_f32;

    // Back wall (outer boundary side)
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(cx, h * 0.5, cz - d * 0.5 * cz.signum()),
        Vec3::new(w, h, wall_t));

    // Two end walls (flush with z extent)
    for &z_end in &[-1.0_f32, 1.0_f32] {
        spawn_wall(commands, meshes, palette.wall.clone(),
            Vec3::new(cx, h * 0.5, cz + z_end * d * 0.5),
            Vec3::new(wall_t, h, d));
    }

    // Ground floor archway (inner face open): two wall segments above arch
    // Arch is 3m wide centred on cx, 2.5m tall. Walls above from y=2.5 to y=3.0
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(cx, 2.75, cz + d * 0.5 * cx.signum()),
        Vec3::new(w, 0.5, wall_t));

    // Mid-floor slab (ceiling of floor 1 / floor of floor 2) at y=3.0
    spawn_floor(commands, meshes, palette.floor.clone(),
        Vec3::new(cx, 3.01, cz), w, d);

    // Floor 2 parapet walls (1m tall, around roof perimeter)
    // Back parapet
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(cx, 6.5, cz - d * 0.5 * cz.signum()),
        Vec3::new(w, 1.0, wall_t));
    // Side parapets
    for &z_end in &[-1.0_f32, 1.0_f32] {
        spawn_wall(commands, meshes, palette.wall.clone(),
            Vec3::new(cx, 6.5, cz + z_end * d * 0.5),
            Vec3::new(wall_t, 1.0, d));
    }

    // External staircase on inner face (toward transition alley).
    // 10 steps: 10*0.3=3.0m rise, 10*0.6=6.0m run.
    // Base is 6m from the building on the inner (transition alley) side.
    // Stairs climb toward building (toward own spawn side).
    let stair_x = cx + cx.signum() * (w * 0.5 + 0.05);
    let stair_z_base = cz - cz.signum() * (d * 0.25 + 6.0);
    let climb = Vec3::new(0.0, 0.0, cz.signum()); // climb toward own spawn
    spawn_staircase(commands, meshes, palette.wall.clone(),
        Vec3::new(stair_x - 1.0, 0.0, stair_z_base),
        10, 2.0, climb);

    // Emissive trim strips on building facade, every 2m vertically
    for &y in &[2.0_f32, 4.0_f32] {
        spawn_trim_strip(commands, meshes, palette.trim.clone(),
            Vec3::new(cx, y, cz - d * 0.5 * cz.signum() + 0.05),
            w, Axis::X);
    }

    // Roof point light
    commands.spawn((
        GameWorld,
        PointLight {
            color: Color::srgb(0.3, 0.5, 1.0),
            intensity: 800.0,
            radius: 6.0,
            ..default()
        },
        Transform::from_xyz(cx, h + 1.0, cz),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;
    use crate::map::palette::SciFiPalette;

    fn make_test_palette() -> SciFiPalette {
        let m: Handle<StandardMaterial> = Handle::default();
        SciFiPalette {
            floor: m.clone(), wall: m.clone(), trim: m.clone(),
            boundary: m.clone(), spawn_blue: m.clone(), spawn_red: m.clone(),
        }
    }

    #[test]
    fn outer_lane_spawns_gameworld_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        app.add_systems(bevy::app::Startup,
            |mut commands: Commands,
             mut meshes: ResMut<Assets<Mesh>>| {
            let palette = make_test_palette();
            spawn_outer_lane(&mut commands, &mut meshes, &palette, 1.0);
        });
        app.update();
        let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert!(count > 0, "expected GameWorld entities, got 0");
    }
}
```

- [ ] **Step 4: Run test**

```bash
cargo test outer_lane -- --nocapture
```

Expected: `ok`

- [ ] **Step 5: Commit**

```bash
git add src/map/zones/outer_lane.rs
git commit -m "feat(map): outer lane buildings — 2-floor with staircase, parapet, emissive trim"
```

---

### Task 7: Inner lane buildings (solid block + ramp)

**Files:**
- Create: `src/map/zones/inner_lane.rs`

Inner building: solid 5×6×4m block. Ramp on the side facing own spawn. 1–2 cover boxes on roof.

- [ ] **Step 1: Write failing test**

```rust
#[test]
fn inner_lane_spawns_gameworld_entities() { /* same pattern as outer_lane test */ }
```

- [ ] **Step 2: Run to confirm failure**

```bash
cargo test inner_lane -- --nocapture
```

- [ ] **Step 3: Implement `inner_lane.rs`**

```rust
use bevy::prelude::*;
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_staircase, spawn_trim_strip, Axis};

/// Spawns inner lane buildings for one team half.
/// `side`: 1.0 = Blue, -1.0 = Red.
pub fn spawn_inner_lane(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    side: f32,
) {
    for &x_sign in &[-1.0_f32, 1.0_f32] {
        spawn_inner_building(commands, meshes, palette, x_sign * 7.5, side * 16.0, side);
    }
}

fn spawn_inner_building(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    cx: f32,
    cz: f32,
    side: f32,
) {
    let w = 5.0_f32;
    let d = 6.0_f32;
    let h = 4.0_f32;

    // Main solid block
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(cx, h * 0.5, cz), Vec3::new(w, h, d));

    // Emissive trim at mid-height
    spawn_trim_strip(commands, meshes, palette.trim.clone(),
        Vec3::new(cx, h * 0.5, cz - d * 0.5 * side + 0.05), w, Axis::X);
    spawn_trim_strip(commands, meshes, palette.trim.clone(),
        Vec3::new(cx, h * 0.5, cz + d * 0.5 * side + 0.05), w, Axis::X);

    // Ramp on spawn-facing side (toward own spawn = +side direction)
    // 14 steps: 14 * 0.3 = 4.2m rise (slightly over 4m — ramp starts at ground, ends above roof)
    // Clamp to 13 steps for 3.9m ≈ 4m
    // Ramp faces own spawn: base is 13*0.6=7.8m beyond the spawn-facing wall of the building
    let ramp_base_z = cz + (d * 0.5 + 0.05 + 13.0 * 0.6) * side;
    let climb = Vec3::new(0.0, 0.0, -side); // climb toward center (toward enemy side)
    spawn_staircase(commands, meshes, palette.wall.clone(),
        Vec3::new(cx - 1.0, 0.0, ramp_base_z),
        13, 2.0, climb);

    // Two cover boxes on roof
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(cx - 1.5, h + 0.5, cz), Vec3::new(1.5, 1.0, 0.6));
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(cx + 1.5, h + 0.5, cz), Vec3::new(1.5, 1.0, 0.6));
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;
    use crate::map::palette::SciFiPalette;

    fn make_test_palette() -> SciFiPalette {
        let m: Handle<StandardMaterial> = Handle::default();
        SciFiPalette {
            floor: m.clone(), wall: m.clone(), trim: m.clone(),
            boundary: m.clone(), spawn_blue: m.clone(), spawn_red: m.clone(),
        }
    }

    #[test]
    fn inner_lane_spawns_gameworld_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        app.add_systems(bevy::app::Startup,
            |mut commands: Commands,
             mut meshes: ResMut<Assets<Mesh>>| {
            let palette = make_test_palette();
            spawn_inner_lane(&mut commands, &mut meshes, &palette, 1.0);
        });
        app.update();
        let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert!(count > 0);
    }
}
```

- [ ] **Step 4: Run test**

```bash
cargo test inner_lane -- --nocapture
```

- [ ] **Step 5: Commit**

```bash
git add src/map/zones/inner_lane.rs
git commit -m "feat(map): inner lane buildings — solid block, ramp, roof cover boxes"
```

---

### Task 8: Central platform

**Files:**
- Create: `src/map/zones/central.rs`

10×10m platform, 3m tall, four ramps (N/S/E/W), parapet walls on all edges, emissive trim on perimeter, point lights on corners.

- [ ] **Step 1: Write failing test**

```rust
// In src/map/zones/central.rs tests module (before implementation):
#[test]
fn central_platform_spawns_gameworld_entities() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default(), PhysicsPlugins::default()));
    app.init_asset::<Mesh>();
    app.add_systems(bevy::app::Startup,
        |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>| {
        let palette = make_test_palette();
        spawn_central_platform(&mut commands, &mut meshes, &palette);
    });
    app.update();
    let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
    assert!(count > 0, "expected GameWorld entities from central platform");
}
```

- [ ] **Step 2: Run to confirm failure**

```bash
cargo test central -- --nocapture
```

- [ ] **Step 3: Implement `central.rs`**

```rust
use bevy::prelude::*;
use crate::game::GameWorld;
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_staircase, spawn_trim_strip, Axis};

pub fn spawn_central_platform(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
) {
    let w = 10.0_f32;
    let h = 3.0_f32;
    let parapet = 1.0_f32;

    // Platform base
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, h * 0.5, 0.0), Vec3::new(w, h, w));

    // Emissive trim strip along base perimeter (4 strips)
    for &(pos, len, axis) in &[
        (Vec3::new(0.0,  0.1,  w * 0.5 + 0.08), w, Axis::X),  // +Z face
        (Vec3::new(0.0,  0.1, -w * 0.5 - 0.08), w, Axis::X),  // -Z face
        (Vec3::new( w * 0.5 + 0.08, 0.1, 0.0),  w, Axis::Z),  // +X face
        (Vec3::new(-w * 0.5 - 0.08, 0.1, 0.0),  w, Axis::Z),  // -X face
    ] {
        spawn_trim_strip(commands, meshes, palette.trim.clone(), pos, len, axis);
    }

    // Parapet walls on roof perimeter (1m tall)
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, h + parapet * 0.5,  w * 0.5), Vec3::new(w, parapet, 0.3));
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, h + parapet * 0.5, -w * 0.5), Vec3::new(w, parapet, 0.3));
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new( w * 0.5, h + parapet * 0.5, 0.0), Vec3::new(0.3, parapet, w));
    spawn_wall(commands, meshes, palette.wall.clone(),
        Vec3::new(-w * 0.5, h + parapet * 0.5, 0.0), Vec3::new(0.3, parapet, w));

    // Four ramps: N (+Z face), S (-Z face), E (+X face), W (-X face).
    // Base at ground level, 6m (10*0.6) from platform edge; climbs toward platform center.
    let run_total = 10.0_f32 * 0.6;
    for &(base, climb_dir) in &[
        (Vec3::new(-1.0, 0.0,  w * 0.5 + run_total), Vec3::NEG_Z),  // N: approach from +Z
        (Vec3::new(-1.0, 0.0, -w * 0.5 - run_total), Vec3::Z),      // S: approach from -Z
        (Vec3::new( w * 0.5 + run_total, 0.0, -1.0),  Vec3::NEG_X), // E: approach from +X
        (Vec3::new(-w * 0.5 - run_total, 0.0, -1.0),  Vec3::X),     // W: approach from -X
    ] {
        spawn_staircase(commands, meshes, palette.wall.clone(),
            base, 10, 2.0, climb_dir);
    }

    // Point lights on platform corners
    for &(x, z) in &[
        ( w * 0.5,  w * 0.5),
        (-w * 0.5,  w * 0.5),
        ( w * 0.5, -w * 0.5),
        (-w * 0.5, -w * 0.5),
    ] {
        commands.spawn((
            GameWorld,
            PointLight {
                color: Color::srgb(0.3, 0.5, 1.0),
                intensity: 800.0,
                radius: 6.0,
                ..default()
            },
            Transform::from_xyz(x, h + 1.5, z),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;
    use crate::map::palette::SciFiPalette;

    fn make_test_palette() -> SciFiPalette {
        let m: Handle<StandardMaterial> = Handle::default();
        SciFiPalette {
            floor: m.clone(), wall: m.clone(), trim: m.clone(),
            boundary: m.clone(), spawn_blue: m.clone(), spawn_red: m.clone(),
        }
    }

    #[test]
    fn central_platform_spawns_gameworld_entities() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        app.add_systems(bevy::app::Startup,
            |mut commands: Commands,
             mut meshes: ResMut<Assets<Mesh>>| {
            let palette = make_test_palette();
            spawn_central_platform(&mut commands, &mut meshes, &palette);
        });
        app.update();
        let count = app.world().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert!(count > 0);
    }
}
```

- [ ] **Step 4: Run test**

```bash
cargo test central -- --nocapture
```

- [ ] **Step 5: Commit**

```bash
git add src/map/zones/central.rs
git commit -m "feat(map): central platform — 3m raised, 4 ramps, parapet, point lights"
```

---

## Chunk 3: Layout Orchestrator + Integration

### Files
- Create: `src/map/layout.rs`

---

### Task 9: spawn_map — top-level orchestrator

**Files:**
- Create: `src/map/layout.rs`

`spawn_map` ties all zones together and spawns the play area floor and physics ground.

- [ ] **Step 1: Write failing test**

```rust
#[test]
fn spawn_map_is_idempotent() {
    // Calling spawn_map a second time when GameWorld entities exist should be a no-op
    let mut app = App::new();
    // ... setup with palette resource, call spawn_map twice, count entities both times
}
```

- [ ] **Step 2: Run to confirm failure**

```bash
cargo test layout -- --nocapture
```

- [ ] **Step 3: Implement `layout.rs`**

```rust
use avian3d::prelude::*;
use bevy::prelude::*;
use crate::game::{GameWorld, TeamSide};
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_floor, spawn_wall};
use crate::map::zones::{
    spawn_outer_lane, spawn_inner_lane, spawn_central_platform, spawn_zone,
};

pub fn spawn_map(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    palette: Res<SciFiPalette>,
    existing: Query<(), With<GameWorld>>,
) {
    if !existing.is_empty() { return; }

    // ── Infinite physics ground ─────────────────────────────────────────────
    commands.spawn((GameWorld, RigidBody::Static, Collider::half_space(Vec3::Y), Transform::default()));

    // ── Play area floor (45 × 63) ───────────────────────────────────────────
    spawn_floor(&mut commands, &mut meshes, palette.floor.clone(),
        Vec3::ZERO, 45.0, 63.0);

    // ── Spawn zones (team tiles, divider walls, spawn points) ───────────────
    spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Blue);
    spawn_zone(&mut commands, &mut meshes, &palette, TeamSide::Red);

    // ── Side boundary walls (x=±22.5, full map length) — spawned ONCE here ───
    spawn_wall(&mut commands, &mut meshes, palette.boundary.clone(),
        Vec3::new(-22.5, 3.0, 0.0), Vec3::new(1.0, 6.0, 90.0));
    spawn_wall(&mut commands, &mut meshes, palette.boundary.clone(),
        Vec3::new(22.5, 3.0, 0.0), Vec3::new(1.0, 6.0, 90.0));

    // ── Outer lane buildings ────────────────────────────────────────────────
    spawn_outer_lane(&mut commands, &mut meshes, &palette,  1.0);
    spawn_outer_lane(&mut commands, &mut meshes, &palette, -1.0);

    // ── Inner lane buildings ────────────────────────────────────────────────
    spawn_inner_lane(&mut commands, &mut meshes, &palette,  1.0);
    spawn_inner_lane(&mut commands, &mut meshes, &palette, -1.0);

    // ── Central platform ────────────────────────────────────────────────────
    spawn_central_platform(&mut commands, &mut meshes, &palette);
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;

    fn setup_app_with_palette() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins::default()));
        app.init_asset::<Mesh>();
        // Insert a minimal palette
        app.add_systems(bevy::app::Startup, |mut commands: Commands| {
            let m: Handle<StandardMaterial> = Handle::default();
            commands.insert_resource(SciFiPalette {
                floor: m.clone(), wall: m.clone(), trim: m.clone(),
                boundary: m.clone(), spawn_blue: m.clone(), spawn_red: m.clone(),
            });
        });
        app
    }

    #[test]
    fn spawn_map_is_idempotent() {
        let mut app = setup_app_with_palette();
        app.add_systems(bevy::app::Update, spawn_map);
        app.update(); // first call — spawns everything
        let count_first = app.world().query::<&GameWorld>().iter(app.world()).count();
        app.update(); // second call — should be a no-op
        let count_second = app.world().query::<&GameWorld>().iter(app.world()).count();
        assert_eq!(count_first, count_second, "spawn_map must be idempotent");
    }

    #[test]
    fn spawn_map_creates_spawn_points_for_both_teams() {
        let mut app = setup_app_with_palette();
        app.add_systems(bevy::app::Update, spawn_map);
        app.update();
        use crate::game::{SpawnPoint, TeamSide};
        let blue = app.world().query::<&SpawnPoint>().iter(app.world())
            .filter(|sp| sp.team == TeamSide::Blue).count();
        let red = app.world().query::<&SpawnPoint>().iter(app.world())
            .filter(|sp| sp.team == TeamSide::Red).count();
        assert_eq!(blue, 5);
        assert_eq!(red, 5);
    }
}
```

- [ ] **Step 4: Run tests**

```bash
cargo test layout -- --nocapture
```

Expected: both pass.

- [ ] **Step 5: Compile the full project**

```bash
cargo check
```

Fix any remaining compile errors (missing `pub use` in `zones/mod.rs`, missing imports, etc.).

- [ ] **Step 6: Commit**

```bash
git add src/map/layout.rs
git commit -m "feat(map): spawn_map layout orchestrator — ties all zones together"
```

---

### Task 10: Delete spawn_test_map and verify game runs

**Files:**
- Modify: `src/map/mod.rs` (remove `spawn_test_map` if still present as dead code)

- [ ] **Step 1: Check for remaining references**

```bash
grep -r "spawn_test_map" src/
```

Expected: no output. If any remain, delete them.

- [ ] **Step 2: Run the full test suite**

```bash
cargo test
```

Expected: all tests pass, no compile errors.

- [ ] **Step 3: Run the game and verify map loads**

```bash
cargo run
```

Start a match and confirm:
- Map is visible with grey sci-fi materials
- Emissive blue trim strips glow on buildings
- Central platform is raised with 4 ramps
- Side buildings are 2-story with accessible rooftops
- No crashes on round restart (idempotency)

- [ ] **Step 4: Commit**

```bash
git add -A
git commit -m "feat(map): RFC 013 complete — sci-fi 5-lane map with vertical buildings"
```
