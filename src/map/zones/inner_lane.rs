use bevy::prelude::*;
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_staircase, spawn_trim_strip, Axis};

const BLOCK_H: f32 = 4.0;
const BLOCK_CY: f32 = BLOCK_H / 2.0;   // 2.0
const ROOF_Y: f32 = BLOCK_H;            // 4.0
const COVER_CY: f32 = ROOF_Y + 0.5;    // 4.5
const RAMP_STEPS: u32 = 13;
const RAMP_WIDTH: f32 = 2.0;

pub fn spawn_inner_lane(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
    x_center: f32,   // +7.5 or -7.5
    side: f32,       // 1.0 = Blue/+Z half, -1.0 = Red/-Z half
) {
    // ── Main solid block ─────────────────────────────────────────────────────
    // 5m wide × 6m deep × 4m tall, sitting on Y=0, center at Y=2.0
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center, BLOCK_CY, side * 16.0),
        Vec3::new(5.0, BLOCK_H, 6.0),
    );

    // ── Ramp (staircase) ─────────────────────────────────────────────────────
    // Block back face (toward spawn) is at side*19.0.
    // Ramp run: 13 steps × 0.6m = 7.8m, so base is at side*(19.0 + 7.8) = side*26.8.
    // climb_dir points from the base toward the block top face.
    let ramp_base = Vec3::new(x_center, 0.0, side * 26.8);
    let climb_dir = if side > 0.0 { Vec3::NEG_Z } else { Vec3::Z };
    spawn_staircase(
        commands, meshes, palette.wall.clone(),
        ramp_base, RAMP_STEPS, RAMP_WIDTH, climb_dir,
    );

    // ── Roof cover boxes ─────────────────────────────────────────────────────
    // Two cover boxes on top of the 4m block to break upper sightlines.
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center - 1.0, COVER_CY, side * 16.0 - 1.5),
        Vec3::new(2.0, 1.0, 1.5),
    );
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(x_center + 1.0, COVER_CY, side * 16.0 + 1.5),
        Vec3::new(2.0, 1.0, 1.5),
    );

    // ── Emissive trim strip ──────────────────────────────────────────────────
    // One strip along the top edge of the block (along X axis).
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(x_center, ROOF_Y, side * 16.0),
        5.0, Axis::X,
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
    fn inner_lane_block_has_collider() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_inner_lane(&mut commands, &mut meshes, &palette, 7.5, 1.0);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<(&GameWorld, &Collider)>()
            .iter(app.world())
            .count();
        assert!(count >= 2, "expected at least 2 Collider entities (main block + ramp), got {count}");
    }

    #[test]
    fn inner_lane_blue_half_entity_count() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_inner_lane(&mut commands, &mut meshes, &palette, 7.5, 1.0);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<&GameWorld>()
            .iter(app.world())
            .count();
        // main block (1) + staircase: 1 ramp collider + 13 step meshes (14) + 2 cover boxes (2) + 1 trim strip (1) = 18
        assert_eq!(count, 18, "expected 18 entities, got {count}");
    }

    #[test]
    fn inner_lane_red_half_mirrors_blue() {
        let mut app_blue = make_app();
        app_blue.add_systems(bevy::app::Startup, |mut commands: Commands,
                                                   mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_inner_lane(&mut commands, &mut meshes, &palette, 7.5, 1.0);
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
            spawn_inner_lane(&mut commands, &mut meshes, &palette, 7.5, -1.0);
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

    #[test]
    fn inner_lane_negative_x_spawns_entities() {
        let mut app_pos = make_app();
        app_pos.add_systems(bevy::app::Startup, |mut commands: Commands,
                                                  mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_inner_lane(&mut commands, &mut meshes, &palette, 7.5, 1.0);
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
            spawn_inner_lane(&mut commands, &mut meshes, &palette, -7.5, 1.0);
        });
        app_neg.update();
        let count_neg = app_neg
            .world_mut()
            .query::<&GameWorld>()
            .iter(app_neg.world())
            .count();

        assert_eq!(
            count_neg, count_pos,
            "x_center=-7.5 spawned {count_neg} entities but x_center=7.5 spawned {count_pos}"
        );
    }
}
