use avian3d::prelude::*;
use bevy::prelude::*;
use crate::game::GameWorld;

#[derive(Clone, Copy)]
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

/// Flat ground plane (no collider — a single Collider::half_space in layout.rs covers the entire floor).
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
/// `base_pos` — bottom-far corner (ground level, farthest from platform).
/// `climb_dir` — XZ-plane unit vector pointing toward the platform (direction stairs climb).
///   Use Vec3::Z, Vec3::NEG_Z, Vec3::X, or Vec3::NEG_X.
pub fn spawn_staircase(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    material: Handle<StandardMaterial>,
    base_pos: Vec3,
    steps: u32,
    width: f32,
    climb_dir: Vec3,
) {
    let rise = 0.3_f32;
    let run  = 0.6_f32;
    let total_height = steps as f32 * rise;
    let total_run    = steps as f32 * run;
    let ramp_length  = (total_run * total_run + total_height * total_height).sqrt();

    let slope_dir = (climb_dir + Vec3::Y * (rise / run)).normalize();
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

    let (sw, sd) = if climb_dir.z.abs() > climb_dir.x.abs() {
        (width, run)
    } else {
        (run, width)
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

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::*;

    fn fake_mat() -> Handle<StandardMaterial> { Handle::default() }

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

    #[test]
    fn spawn_wall_creates_gameworld_entity() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            spawn_wall(&mut commands, &mut meshes, fake_mat(), Vec3::ZERO, Vec3::ONE);
        });
        app.update();
        let count = app.world_mut().query::<&crate::game::GameWorld>().iter(app.world()).count();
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
        let count = app.world_mut().query::<&crate::game::GameWorld>().iter(app.world()).count();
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
        let count = app.world_mut().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert_eq!(count, 6);
    }

    #[test]
    fn spawn_staircase_negative_facing_has_correct_step_count() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            spawn_staircase(&mut commands, &mut meshes, fake_mat(), Vec3::ZERO, 5, 2.0, Vec3::NEG_Z);
        });
        app.update();
        let count = app.world_mut().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert_eq!(count, 6);
    }

    #[test]
    fn spawn_floor_creates_gameworld_entity() {
        let mut app = make_app();
        app.add_systems(bevy::app::Startup, |mut commands: Commands,
                                              mut meshes: ResMut<Assets<Mesh>>| {
            spawn_floor(&mut commands, &mut meshes, fake_mat(), Vec3::ZERO, 4.0, 4.0);
        });
        app.update();
        let count = app.world_mut().query::<&crate::game::GameWorld>().iter(app.world()).count();
        assert_eq!(count, 1);
    }
}
