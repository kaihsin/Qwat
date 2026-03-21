use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};

pub mod camera;
pub mod controller;
pub mod input;

use camera::{tick_camera_shake, update_camera_pitch, CameraShake, PlayerCamera};
pub use camera::ShakeEvent;
use controller::{move_player, player_damage_shake, reset_movement_on_respawn, tick_slide, tick_sprint, update_grounded, update_player_yaw, Player};
use input::{gather_input, reset_input_state};
use crate::game::Respawning;
use crate::AppState;

pub use input::InputState;
pub use controller::SprintAbility;
pub use controller::SelectedHero;

/// Whether the game intends the cursor to be locked (independent of OS state).
#[derive(Resource)]
pub struct CursorLocked(pub bool);

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<InputState>()
            .add_message::<ShakeEvent>()
            .insert_resource(CursorLocked(false))
            .add_systems(Startup, setup_cursor)
            .add_systems(OnEnter(AppState::InGame), (reset_input_state, lock_cursor_on_enter))
            .add_systems(OnEnter(AppState::Paused), (reset_input_state, unlock_cursor_on_pause))
            .add_systems(OnEnter(AppState::MainMenu), unlock_cursor_on_menu)
            .add_systems(OnEnter(AppState::HeroSelect), unlock_cursor_on_menu)
            .add_systems(PreUpdate, gather_input.run_if(in_state(AppState::InGame)))
            .add_systems(Update, toggle_cursor_lock.run_if(in_state(AppState::InGame)))
            .add_systems(Update, enforce_cursor_state)
            // Yaw and pitch are frame-rate-driven for smooth look
            .add_systems(Update, (update_player_yaw, update_camera_pitch, tick_camera_shake, player_damage_shake).run_if(in_state(AppState::InGame)))
            .add_systems(Update, (reset_camera_on_respawn, reset_movement_on_respawn).run_if(in_state(AppState::InGame)))
            // Movement runs on the fixed physics tick
            .add_systems(
                FixedUpdate,
                (update_grounded, tick_sprint, tick_slide, move_player)
                    .chain()
                    .before(PhysicsSystems::StepSimulation)
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

fn apply_cursor(options: &mut CursorOptions, locked: bool) {
    options.grab_mode = if locked { CursorGrabMode::Locked } else { CursorGrabMode::None };
    options.visible = !locked;
}

fn setup_cursor(
    mut cursor_options: Query<&mut CursorOptions>,
    locked: Res<CursorLocked>,
) {
    let Ok(mut options) = cursor_options.single_mut() else { return };
    apply_cursor(&mut options, locked.0);
}

fn toggle_cursor_lock(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut cursor_options: Query<&mut CursorOptions>,
    mut locked: ResMut<CursorLocked>,
) {
    if keyboard.just_pressed(KeyCode::SuperLeft) || keyboard.just_pressed(KeyCode::SuperRight) {
        locked.0 = !locked.0;
        let Ok(mut options) = cursor_options.single_mut() else { return };
        apply_cursor(&mut options, locked.0);
    }
}

/// Every frame, ensure the actual OS cursor state matches the intended CursorLocked state.
/// This recovers automatically if the OS force-releases the grab (Win key, Alt-Tab, etc.).
fn enforce_cursor_state(
    mut cursor_options: Query<&mut CursorOptions>,
    locked: Res<CursorLocked>,
) {
    let Ok(mut options) = cursor_options.single_mut() else { return };
    let expected_grab = if locked.0 { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if options.grab_mode != expected_grab || options.visible == locked.0 {
        apply_cursor(&mut options, locked.0);
    }
}

fn lock_cursor_on_enter(mut locked: ResMut<CursorLocked>, mut opts: Query<&mut CursorOptions>) {
    locked.0 = true;
    if let Ok(mut o) = opts.single_mut() { apply_cursor(&mut o, true); }
}

fn unlock_cursor_on_pause(mut locked: ResMut<CursorLocked>, mut opts: Query<&mut CursorOptions>) {
    locked.0 = false;
    if let Ok(mut o) = opts.single_mut() { apply_cursor(&mut o, false); }
}

fn unlock_cursor_on_menu(mut locked: ResMut<CursorLocked>, mut opts: Query<&mut CursorOptions>) {
    locked.0 = false;
    if let Ok(mut o) = opts.single_mut() { apply_cursor(&mut o, false); }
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
