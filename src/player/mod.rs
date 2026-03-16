use avian3d::prelude::*;
use bevy::prelude::*;

pub mod camera;
pub mod controller;
pub mod input;

use camera::{update_camera_pitch, PlayerCamera};
use controller::{move_player, spawn_player, update_grounded, update_player_yaw, Player};
use input::{gather_input, MouseSettings};
use crate::game::Respawning;

pub use input::InputState;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputState>()
            .init_resource::<MouseSettings>()
            .add_systems(Startup, (spawn_player, setup_cursor))
            .add_systems(PreUpdate, gather_input)
            .add_systems(Update, toggle_cursor_lock)
            // Yaw and pitch are frame-rate-driven for smooth look
            .add_systems(Update, (update_player_yaw, update_camera_pitch))
            .add_systems(Update, reset_camera_on_respawn)
            // Movement runs on the fixed physics tick
            .add_systems(
                FixedUpdate,
                (update_grounded, move_player)
                    .chain()
                    .before(PhysicsSystems::StepSimulation),
            );
    }
}

fn setup_cursor(mut cursor_options: Query<&mut bevy::window::CursorOptions>) {
    let Ok(mut options) = cursor_options.single_mut() else { return };
    options.grab_mode = bevy::window::CursorGrabMode::Locked;
    options.visible = false;
}

/// When the player's Respawning component is removed (respawn complete), reset camera pitch.
fn reset_camera_on_respawn(
    mut removed: RemovedComponents<Respawning>,
    player_query: Query<&Children, With<Player>>,
    mut camera_query: Query<(&mut PlayerCamera, &mut Transform)>,
) {
    for entity in removed.read() {
        let Ok(children) = player_query.get(entity) else { continue };
        for child in children.iter() {
            if let Ok((mut cam, mut tf)) = camera_query.get_mut(child) {
                cam.pitch = 0.0;
                tf.rotation = Quat::IDENTITY;
            }
        }
    }
}

fn toggle_cursor_lock(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut cursor_options: Query<&mut bevy::window::CursorOptions>,
) {
    if keyboard.just_pressed(KeyCode::SuperLeft) || keyboard.just_pressed(KeyCode::SuperRight) {
        let Ok(mut options) = cursor_options.single_mut() else { return };
        let locked = options.grab_mode == bevy::window::CursorGrabMode::Locked;
        options.grab_mode = if locked {
            bevy::window::CursorGrabMode::None
        } else {
            bevy::window::CursorGrabMode::Locked
        };
        options.visible = locked;
    }
}
