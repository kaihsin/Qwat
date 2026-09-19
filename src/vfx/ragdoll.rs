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
