pub mod bot;

use bevy::prelude::*;

use bot::{bot_attack, bot_move, bot_update_targets};
use crate::AppState;

pub use bot::spawn_bots;

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
                Update,
                (bot_update_targets, bot_move, bot_attack)
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}
