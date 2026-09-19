//! Procedural Minecraft-style character rig. See rfcs/012-blocky-characters.md.

pub mod skin;
pub mod rig;
pub mod animation;

use bevy::prelude::*;

use crate::AppState;

pub struct CharacterPlugin;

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
