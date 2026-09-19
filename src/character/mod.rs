//! Procedural Minecraft-style character rig. See rfcs/012-blocky-characters.md.

pub mod skin;
pub mod rig;
pub mod animation;

use bevy::prelude::*;

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<rig::BlockyMeshes>()
            .init_resource::<rig::BlockyMaterials>();
    }
}
