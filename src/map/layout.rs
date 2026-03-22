use bevy::prelude::*;
use crate::game::GameWorld;
use crate::map::palette::SciFiPalette;

pub fn spawn_map(
    _commands: Commands,
    _meshes: ResMut<Assets<Mesh>>,
    _palette: Option<Res<SciFiPalette>>,
    _existing: Query<(), With<GameWorld>>,
) {}
