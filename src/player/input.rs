use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

/// Abstraction over all per-frame player intent.
/// Populated from local keyboard/mouse in singleplayer.
/// In multiplayer, the server will deserialize this from the network instead.
#[derive(Resource, Default, Clone)]
pub struct InputState {
    /// WASD movement in local space (not yet rotated by yaw). Normalized.
    pub move_dir: Vec2,
    /// Mouse delta X — drives character yaw (horizontal look).
    pub yaw_delta: f32,
    /// Mouse delta Y — drives camera pitch (vertical look).
    pub pitch_delta: f32,
    pub jump: bool,
    pub sprint: bool,
    pub fire_primary: bool,
    pub fire_secondary: bool,
    pub fire_reload: bool,
    pub ability_shift: bool,
    pub ability_e: bool,
    pub ability_q: bool,
}

/// Mouse sensitivity settings.
#[derive(Resource)]
pub struct MouseSettings {
    pub sensitivity: f32,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self { sensitivity: 0.0010 }
    }
}

/// Gather raw input into `InputState` each frame.
pub fn gather_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    settings: Res<MouseSettings>,
    mut input: ResMut<InputState>,
) {
    // Reset per-frame fields (jump is NOT reset here — consumed in move_player)
    input.fire_primary = false;
    input.fire_secondary = false;
    input.fire_reload = false;

    // Movement
    let mut move_dir = Vec2::ZERO;
    if keyboard.pressed(KeyCode::KeyW) { move_dir.y += 1.0; }
    if keyboard.pressed(KeyCode::KeyS) { move_dir.y -= 1.0; }
    if keyboard.pressed(KeyCode::KeyA) { move_dir.x -= 1.0; }
    if keyboard.pressed(KeyCode::KeyD) { move_dir.x += 1.0; }
    input.move_dir = move_dir.normalize_or_zero();

    input.sprint = keyboard.pressed(KeyCode::ShiftLeft);
    if keyboard.just_pressed(KeyCode::Space) {
        input.jump = true;
    }

    // Mouse look — AccumulatedMouseMotion sums all deltas for this frame
    input.yaw_delta = -mouse_motion.delta.x * settings.sensitivity;
    input.pitch_delta = -mouse_motion.delta.y * settings.sensitivity;

    // Fire
    input.fire_primary = mouse_buttons.pressed(MouseButton::Left);
    input.fire_secondary = mouse_buttons.pressed(MouseButton::Right);
    input.fire_reload = keyboard.just_pressed(KeyCode::KeyR);

    input.ability_shift = keyboard.just_pressed(KeyCode::ShiftLeft);
    input.ability_e = keyboard.just_pressed(KeyCode::KeyE);
    input.ability_q = keyboard.just_pressed(KeyCode::KeyQ);
}
