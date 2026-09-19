//! Procedural Minecraft-style character rig. See rfcs/012-blocky-characters.md.

pub mod skin;
pub mod rig;

use bevy::prelude::*;

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, _app: &mut App) {}
}
