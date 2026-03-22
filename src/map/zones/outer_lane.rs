use bevy::prelude::*;
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_floor, spawn_trim_strip, spawn_staircase, Axis};

const FLOOR1_WALL_H: f32 = 3.0;
const FLOOR2_WALL_H: f32 = 2.6;
const PARAPET_H: f32 = 1.0;
const F1_WALL_CY: f32 = FLOOR1_WALL_H / 2.0;                           // 1.5
const F2_SLAB_Y: f32 = FLOOR1_WALL_H;                                   // 3.0
const F2_WALL_CY: f32 = F2_SLAB_Y + FLOOR2_WALL_H / 2.0;              // 4.3
const PARAPET_CY: f32 = F2_SLAB_Y + FLOOR2_WALL_H + PARAPET_H / 2.0;  // 6.1

pub fn spawn_outer_lane(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    x_center: f32,
    side: f32,
) {
    // ── Floor 1 ──────────────────────────────────────────────────────────────

    // Ground-level floor slab
    spawn_floor(
        commands, meshes, palette.floor.clone(),
        Vec3::new(x_center, 0.0, side * 20.0),
        6.0, 8.0,
    );

    // Left wall (outer X side, full 8m depth, solid)
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center - 3.0, F1_WALL_CY, side * 20.0),
        Vec3::new(0.4, FLOOR1_WALL_H, 8.0),
    );

    // Right wall (inner X side, full 8m depth, solid)
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center + 3.0, F1_WALL_CY, side * 20.0),
        Vec3::new(0.4, FLOOR1_WALL_H, 8.0),
    );

    // Front face (toward map center, Z = side*16): two 1.5m segments leaving 3m arch gap
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center - 2.25, F1_WALL_CY, side * 16.0),
        Vec3::new(1.5, FLOOR1_WALL_H, 0.4),
    );
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center + 2.25, F1_WALL_CY, side * 16.0),
        Vec3::new(1.5, FLOOR1_WALL_H, 0.4),
    );

    // Back face (away from map center, Z = side*24): two 1.5m segments leaving 3m arch gap
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center - 2.25, F1_WALL_CY, side * 24.0),
        Vec3::new(1.5, FLOOR1_WALL_H, 0.4),
    );
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center + 2.25, F1_WALL_CY, side * 24.0),
        Vec3::new(1.5, FLOOR1_WALL_H, 0.4),
    );

    // ── Floor 2 ──────────────────────────────────────────────────────────────

    // Floor 2 slab (top surface ~Y=3.2 with the Plane3d mesh)
    spawn_floor(
        commands, meshes, palette.floor.clone(),
        Vec3::new(x_center, F2_SLAB_Y, side * 20.0),
        6.0, 8.0,
    );

    // Floor 2 walls, 2.6m tall, Y center = 3.0 + 1.3 = 4.3
    // Back
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center, F2_WALL_CY, side * 24.0),
        Vec3::new(6.0, FLOOR2_WALL_H, 0.4),
    );
    // Front
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center, F2_WALL_CY, side * 16.0),
        Vec3::new(6.0, FLOOR2_WALL_H, 0.4),
    );
    // Left
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center - 3.0, F2_WALL_CY, side * 20.0),
        Vec3::new(0.4, FLOOR2_WALL_H, 8.0),
    );
    // Right
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center + 3.0, F2_WALL_CY, side * 20.0),
        Vec3::new(0.4, FLOOR2_WALL_H, 8.0),
    );

    // ── Roof parapet ─────────────────────────────────────────────────────────
    // Top of floor2 walls = 3.0 + 2.6 = 5.6; parapet 1m tall → center Y = 6.1
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center, PARAPET_CY, side * 24.0),
        Vec3::new(6.0, PARAPET_H, 0.2),
    );
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center, PARAPET_CY, side * 16.0),
        Vec3::new(6.0, PARAPET_H, 0.2),
    );
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center - 3.0, PARAPET_CY, side * 20.0),
        Vec3::new(0.2, PARAPET_H, 8.0),
    );
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center + 3.0, PARAPET_CY, side * 20.0),
        Vec3::new(0.2, PARAPET_H, 8.0),
    );

    // ── Emissive trim strips ──────────────────────────────────────────────────
    // Front face at Y=F1_WALL_CY and Y=F2_SLAB_Y
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(x_center, F1_WALL_CY, side * 16.0),
        6.0, Axis::X,
    );
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(x_center, F2_SLAB_Y, side * 16.0),
        6.0, Axis::X,
    );
    // Back face at Y=F1_WALL_CY and Y=F2_SLAB_Y
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(x_center, F1_WALL_CY, side * 24.0),
        6.0, Axis::X,
    );
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(x_center, F2_SLAB_Y, side * 24.0),
        6.0, Axis::X,
    );

    // ── External staircase ───────────────────────────────────────────────────
    // Staircase climbs up the inner X face (x_center+3.0) from the transition alley side.
    // 10 steps × 0.3m rise = 3.0m, 10 steps × 0.6m run = 6.0m total run.
    // The staircase base is placed 6m away from the inner wall, climbing toward it.
    // Staircase on inner-facing wall (facing the transition alley)
    // For x_center > 0: inner wall at x_center - 3.0 (toward map center)
    // Staircase base is 6m further inward (10 steps × 0.6m run = 6m), climbing outward toward the building
    // 3.0 = half building width (inner wall edge), 6.0 = staircase run (10 steps × 0.6m)
    // Staircase base is 6m outside the inner-facing wall, climbing toward the building
    let stair_offset = if x_center > 0.0 { -9.0_f32 } else { 9.0_f32 };
    let stair_climb  = if x_center > 0.0 { Vec3::X } else { Vec3::NEG_X };
    let stair_base   = Vec3::new(x_center + stair_offset, 0.0, side * 20.0);
    spawn_staircase(
        commands, meshes, palette.wall.clone(),
        stair_base, 10, 1.5, stair_climb,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;
    use crate::game::GameWorld;

    fn make_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
            bevy::scene::ScenePlugin,
            PhysicsPlugins::default(),
        ));
        app.init_asset::<Mesh>();
        app
    }

    fn fake_palette() -> SciFiPalette {
        SciFiPalette {
            floor:      Handle::default(),
            wall:       Handle::default(),
            trim:       Handle::default(),
            boundary:   Handle::default(),
            spawn_blue: Handle::default(),
            spawn_red:  Handle::default(),
        }
    }

    #[test]
    fn outer_lane_building_spawns_entities() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_outer_lane(&mut commands, &mut meshes, &palette, 19.0, 1.0);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<&GameWorld>()
            .iter(app.world())
            .count();
        assert_eq!(count, 31, "expected 31 entities, got {count}");
    }

    #[test]
    fn outer_lane_negative_x_center_spawns_entities() {
        let mut app_pos = make_app();
        app_pos.add_systems(bevy::app::Startup, |mut commands: Commands,
                                                  mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_outer_lane(&mut commands, &mut meshes, &palette, 19.0, 1.0);
        });
        app_pos.update();
        let count_pos = app_pos
            .world_mut()
            .query::<&GameWorld>()
            .iter(app_pos.world())
            .count();

        let mut app_neg = make_app();
        app_neg.add_systems(bevy::app::Startup, |mut commands: Commands,
                                                  mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_outer_lane(&mut commands, &mut meshes, &palette, -19.0, 1.0);
        });
        app_neg.update();
        let count_neg = app_neg
            .world_mut()
            .query::<&GameWorld>()
            .iter(app_neg.world())
            .count();

        assert_eq!(
            count_neg, count_pos,
            "x_center=-19.0 spawned {count_neg} entities but x_center=19.0 spawned {count_pos}"
        );
    }

    #[test]
    fn outer_lane_building_staircase_exists() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_outer_lane(&mut commands, &mut meshes, &palette, 19.0, 1.0);
        });
        app.update();
        // The ramp collider entity has a Collider but no Mesh3d (invisible ramp).
        // Count all GameWorld entities that carry a Collider.
        let count = app
            .world_mut()
            .query::<(&GameWorld, &Collider)>()
            .iter(app.world())
            .count();
        assert!(count >= 1, "expected at least 1 Collider entity (staircase ramp), got {count}");
    }

    #[test]
    fn outer_lane_mirror_symmetry() {
        // Both calls should produce the same total entity count.
        let mut app_blue = make_app();
        app_blue.add_systems(bevy::app::Startup, |mut commands: Commands,
                                                   mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_outer_lane(&mut commands, &mut meshes, &palette, 19.0, 1.0);
        });
        app_blue.update();
        let count_blue = app_blue
            .world_mut()
            .query::<&GameWorld>()
            .iter(app_blue.world())
            .count();

        let mut app_red = make_app();
        app_red.add_systems(bevy::app::Startup, |mut commands: Commands,
                                                  mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_outer_lane(&mut commands, &mut meshes, &palette, 19.0, -1.0);
        });
        app_red.update();
        let count_red = app_red
            .world_mut()
            .query::<&GameWorld>()
            .iter(app_red.world())
            .count();

        assert_eq!(
            count_blue, count_red,
            "side=1.0 spawned {count_blue} entities but side=-1.0 spawned {count_red}"
        );
    }
}
