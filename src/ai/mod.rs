pub mod bot;

use bevy::prelude::*;

use bot::{bot_attack, bot_move, bot_update_targets, spawn_bots};
use crate::AppState;

pub struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_bots)
            .add_systems(
                Update,
                (bot_update_targets, bot_move, bot_attack)
                    .chain()
                    .run_if(in_state(AppState::InGame)),
            );
    }
}
