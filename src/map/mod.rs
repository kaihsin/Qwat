use avian3d::prelude::*;
use bevy::prelude::*;
use crate::game::{GameWorld, SpawnPoint, TeamSide};

pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, _app: &mut App) {}
}

pub fn spawn_test_map(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    existing: Query<(), With<GameWorld>>,
) {
    if !existing.is_empty() { return; }
    let grass_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.48, 0.18),
        ..default()
    });
    let spawn_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.38, 0.55), // blue tinted spawn area
        ..default()
    });
    let spawn_red_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.50, 0.18, 0.18), // red tinted spawn area
        ..default()
    });
    let wall_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.57, 0.48),
        ..default()
    });

    // ── Infinite physics ground ──────────────────────────────────────────────
    commands.spawn((GameWorld, RigidBody::Static, Collider::half_space(Vec3::Y), Transform::default()));

    // ── Visible field (grass + spawn zone tiles) ─────────────────────────────
    // Main play area: 30 wide × 42 long  (z = -21 to +21)
    commands.spawn((
        GameWorld,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(30.0, 42.0))),
        MeshMaterial3d(grass_mat),
        Transform::default(),
    ));
    // Blue spawn tile (z = +21 to +30)
    commands.spawn((
        GameWorld,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(30.0, 9.0))),
        MeshMaterial3d(spawn_mat),
        Transform::from_xyz(0.0, 0.01, 25.5),
    ));
    // Red spawn tile (z = -21 to -30)
    commands.spawn((
        GameWorld,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(30.0, 9.0))),
        MeshMaterial3d(spawn_red_mat),
        Transform::from_xyz(0.0, 0.01, -25.5),
    ));

    // ── Back walls (enclose each spawn zone) ────────────────────────────────
    for z in [30.0_f32, -30.0_f32] {
        spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
            Vec3::new(0.0, 2.0, z), Vec3::new(30.0, 4.0, 1.0));
    }

    // ── Spawn divider walls: full width with a 6 m center gap ────────────────
    // Each side: x = -15 to -3  and  x = +3 to +15  →  two 12 m segments
    for z in [21.0_f32, -21.0_f32] {
        // left segment (center x = -9)
        spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
            Vec3::new(-9.0, 1.5, z), Vec3::new(12.0, 3.0, 0.8));
        // right segment (center x = +9)
        spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
            Vec3::new( 9.0, 1.5, z), Vec3::new(12.0, 3.0, 0.8));
    }

    // ── Side walls (boundary — tall enough to never shoot over) ─────────────
    for x in [14.6_f32, -14.6_f32] {
        spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
            Vec3::new(x, 2.25, 0.0), Vec3::new(1.0, 4.5, 42.0));
    }

    // ── Cover boxes ──────────────────────────────────────────────────────────
    // Centre cluster — tall: fully blocks line of sight
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new(-4.5, 1.25, 0.0), Vec3::new(2.5, 2.5, 1.0));
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new( 4.5, 1.25, 0.0), Vec3::new(2.5, 2.5, 1.0));
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new( 0.0, 1.25, 0.0), Vec3::new(1.0, 2.5, 3.0));

    // Mid-field flanks (blue side) — tall pillars + shorter cross wall
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new(-10.0, 1.75, 9.0), Vec3::new(1.5, 3.5, 4.0));
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new( 10.0, 1.75, 9.0), Vec3::new(1.5, 3.5, 4.0));
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new(  0.0, 1.0, 12.0), Vec3::new(4.0, 2.0, 1.0));

    // Mid-field flanks (red side) — tall pillars + shorter cross wall
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new(-10.0, 1.75, -9.0), Vec3::new(1.5, 3.5, 4.0));
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new( 10.0, 1.75, -9.0), Vec3::new(1.5, 3.5, 4.0));
    spawn_wall(&mut commands, &mut meshes, wall_mat.clone(),
        Vec3::new(  0.0, 1.0, -12.0), Vec3::new(4.0, 2.0, 1.0));

    // ── Spawn points ────────────────────────────────────────────────────────
    // Blue team (behind z = +21 divider)
    for pos in [
        Vec3::new(-5.0, 2.0, 25.0),
        Vec3::new( 0.0, 2.0, 25.0),
        Vec3::new( 5.0, 2.0, 25.0),
    ] {
        commands.spawn((GameWorld, SpawnPoint { team: TeamSide::Blue }, Transform::from_translation(pos)));
    }
    // Red team (behind z = -21 divider)
    for pos in [
        Vec3::new(-5.0, 2.0, -25.0),
        Vec3::new( 0.0, 2.0, -25.0),
        Vec3::new( 5.0, 2.0, -25.0),
        Vec3::new( 0.0, 2.0, -23.0),
    ] {
        commands.spawn((GameWorld, SpawnPoint { team: TeamSide::Red }, Transform::from_translation(pos)));
    }
}

fn spawn_wall(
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

pub fn spawn_lights(mut commands: Commands, existing: Query<(), With<GameWorld>>) {
    if !existing.is_empty() { return; }
    commands.spawn((
        GameWorld,
        DirectionalLight {
            illuminance: 10_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.8, -0.4, 0.0)),
    ));
    commands.spawn((
        GameWorld,
        AmbientLight {
            color: Color::WHITE,
            brightness: 200.0,
            affects_lightmapped_meshes: false,
        },
    ));
}
