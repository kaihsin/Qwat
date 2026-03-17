use avian3d::prelude::*;
use bevy::ecs::message::MessageReader;
use bevy::prelude::*;

use crate::game::DespawnAfter;
use crate::player::controller::Player;
use crate::vfx::VfxEvent;

/// On death of a non-player entity: spawn a capsule corpse with ragdoll physics.
/// Never touches the dying entity — avoids conflicts with the respawn system.
pub fn handle_ragdoll(
    mut vfx_reader: MessageReader<VfxEvent>,
    player_check: Query<(), With<Player>>,
    transforms: Query<&GlobalTransform>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for event in vfx_reader.read() {
        let VfxEvent::Death { entity } = event else { continue };

        // Skip player — respawn system owns its lifecycle
        if player_check.contains(*entity) {
            continue;
        }

        // Get death position from the dying entity
        let Ok(tf) = transforms.get(*entity) else { continue };
        let pos = tf.translation();

        // Spawn a capsule corpse at the death position with ragdoll physics
        commands.spawn((
            Mesh3d(meshes.add(Capsule3d::new(0.3, 0.5))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.35, 0.25, 0.2),
                ..default()
            })),
            Transform::from_translation(pos),
            RigidBody::Dynamic,
            Collider::capsule(0.3, 1.0),
            AngularVelocity(Vec3::new(3.0, 1.5, -2.5)),
            DespawnAfter(Timer::from_seconds(6.0, TimerMode::Once)),
        ));
    }
}
