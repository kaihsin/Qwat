use bevy::prelude::*;

pub mod damage;
pub mod hitscan;
pub mod projectile;

use damage::{apply_damage_system, DamageEvent, DeathEvent};
use hitscan::{fire_hitscan, tick_weapon};
use projectile::{move_projectiles, setup_projectile_assets};
use crate::AppState;

pub struct WeaponsPlugin;

impl Plugin for WeaponsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<DamageEvent>()
            .add_message::<DeathEvent>()
            .add_systems(Startup, setup_projectile_assets)
            .add_systems(Update, (
                tick_weapon,
                fire_hitscan,
                apply_damage_system,
            ).chain().run_if(in_state(AppState::InGame)))
            .add_systems(Update, move_projectiles.run_if(in_state(AppState::InGame)));
    }
}
