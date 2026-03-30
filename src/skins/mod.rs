use bevy::prelude::*;
use crate::AppState;

pub mod registry;
pub mod swap;

pub struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        app
            .add_message::<swap::ChangeSkin>()
            .add_systems(
                OnEnter(AppState::MainMenu),
                registry::build_skin_registry,
            );
    }
}
