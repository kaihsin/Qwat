use bevy::prelude::*;
use crate::game::GameWorld;
use crate::map::palette::SciFiPalette;
use crate::map::builders::{spawn_wall, spawn_staircase, spawn_trim_strip, Axis};

const PLATFORM_H: f32 = 3.0;
const PLATFORM_CY: f32 = PLATFORM_H / 2.0;        // 1.5
const PARAPET_H: f32 = 1.0;
const PARAPET_CY: f32 = PLATFORM_H + PARAPET_H / 2.0; // 3.5
const HALF_SIZE: f32 = 5.0;                        // half of 10m footprint
const RAMP_STEPS: u32 = 10;
const RAMP_WIDTH: f32 = 2.0;
const RAMP_RUN: f32 = RAMP_STEPS as f32 * 0.6;    // 6.0
const RAMP_BASE_OFFSET: f32 = HALF_SIZE + RAMP_RUN; // 11.0

pub fn spawn_central_platform(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    palette: &SciFiPalette,
) {
    // ── Main platform block ───────────────────────────────────────────────────
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, PLATFORM_CY, 0.0),
        Vec3::new(10.0, PLATFORM_H, 10.0),
    );

    // ── Parapet walls ─────────────────────────────────────────────────────────
    // North
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, PARAPET_CY, HALF_SIZE),
        Vec3::new(10.0, PARAPET_H, 0.4),
    );
    // South
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, PARAPET_CY, -HALF_SIZE),
        Vec3::new(10.0, PARAPET_H, 0.4),
    );
    // East
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(HALF_SIZE, PARAPET_CY, 0.0),
        Vec3::new(0.4, PARAPET_H, 10.0),
    );
    // West
    spawn_wall(
        commands, meshes, palette.wall.clone(),
        Vec3::new(-HALF_SIZE, PARAPET_CY, 0.0),
        Vec3::new(0.4, PARAPET_H, 10.0),
    );

    // ── Four ramp access points ───────────────────────────────────────────────
    // North ramp: base at (0, 0, 11), climbs toward Z=5
    spawn_staircase(
        commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, 0.0, RAMP_BASE_OFFSET),
        RAMP_STEPS, RAMP_WIDTH, Vec3::NEG_Z,
    );
    // South ramp: base at (0, 0, -11), climbs toward Z=-5
    spawn_staircase(
        commands, meshes, palette.wall.clone(),
        Vec3::new(0.0, 0.0, -RAMP_BASE_OFFSET),
        RAMP_STEPS, RAMP_WIDTH, Vec3::Z,
    );
    // East ramp: base at (11, 0, 0), climbs toward X=5
    spawn_staircase(
        commands, meshes, palette.wall.clone(),
        Vec3::new(RAMP_BASE_OFFSET, 0.0, 0.0),
        RAMP_STEPS, RAMP_WIDTH, Vec3::NEG_X,
    );
    // West ramp: base at (-11, 0, 0), climbs toward X=-5
    spawn_staircase(
        commands, meshes, palette.wall.clone(),
        Vec3::new(-RAMP_BASE_OFFSET, 0.0, 0.0),
        RAMP_STEPS, RAMP_WIDTH, Vec3::X,
    );

    // ── Emissive trim strips (full perimeter along the base at Y=0) ───────────
    // North face (along X axis)
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(0.0, 0.0, HALF_SIZE),
        10.0, Axis::X,
    );
    // South face (along X axis)
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(0.0, 0.0, -HALF_SIZE),
        10.0, Axis::X,
    );
    // East face (along Z axis)
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(HALF_SIZE, 0.0, 0.0),
        10.0, Axis::Z,
    );
    // West face (along Z axis)
    spawn_trim_strip(
        commands, meshes, palette.trim.clone(),
        Vec3::new(-HALF_SIZE, 0.0, 0.0),
        10.0, Axis::Z,
    );

    // ── Corner point lights (blue tint) ──────────────────────────────────────
    let light_positions = [
        Vec3::new(4.5, 4.0, 4.5),
        Vec3::new(-4.5, 4.0, 4.5),
        Vec3::new(4.5, 4.0, -4.5),
        Vec3::new(-4.5, 4.0, -4.5),
    ];
    for pos in light_positions {
        commands.spawn((
            PointLight {
                color: Color::srgb(0.3, 0.5, 1.0),
                intensity: 800.0,
                radius: 6.0,
                ..default()
            },
            Transform::from_translation(pos),
            GameWorld,
        ));
    }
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
    fn central_platform_has_4_ramp_colliders() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_central_platform(&mut commands, &mut meshes, &palette);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<(&GameWorld, &Collider)>()
            .iter(app.world())
            .count();
        // main block (1) + 4 ramp colliders (4) = 5 minimum
        assert!(count >= 5, "expected at least 5 Collider entities, got {count}");
    }

    #[test]
    fn central_platform_entity_count() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_central_platform(&mut commands, &mut meshes, &palette);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<&GameWorld>()
            .iter(app.world())
            .count();
        // 1 main block + 4 parapets + 4×(1 ramp collider + 10 step meshes) + 4 trim strips + 4 point lights
        // = 1 + 4 + 44 + 4 + 4 = 57
        assert_eq!(count, 57, "expected 57 entities, got {count}");
    }

    #[test]
    fn central_platform_has_point_lights() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            let palette = fake_palette();
            spawn_central_platform(&mut commands, &mut meshes, &palette);
        });
        app.update();
        let count = app
            .world_mut()
            .query::<(&GameWorld, &PointLight)>()
            .iter(app.world())
            .count();
        assert_eq!(count, 4, "expected 4 PointLight entities, got {count}");
    }
}
