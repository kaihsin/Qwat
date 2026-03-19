use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use crate::settings::Binding;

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
    pub fire_primary: bool,
    pub fire_secondary: bool,
    pub fire_reload: bool,
    pub ability_shift: bool,
    pub ability_e: bool,
    pub ability_q: bool,
    pub slide: bool,
}

/// Reset input state when entering InGame (clears any stale held-key state).
pub fn reset_input_state(mut input: ResMut<InputState>) {
    *input = InputState::default();
}

pub fn binding_pressed(
    b: &Binding,
    kb: &ButtonInput<KeyCode>,
    mb: &ButtonInput<MouseButton>,
) -> bool {
    match b {
        Binding::Key(k)   => kb.pressed(*k),
        Binding::Mouse(m) => mb.pressed(*m),
    }
}

pub fn binding_just_pressed(
    b: &Binding,
    kb: &ButtonInput<KeyCode>,
    mb: &ButtonInput<MouseButton>,
) -> bool {
    match b {
        Binding::Key(k)   => kb.just_pressed(*k),
        Binding::Mouse(m) => mb.just_pressed(*m),
    }
}

/// Gather raw input into `InputState` each frame.
pub fn gather_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    settings: Res<crate::settings::GameSettings>,
    mut input: ResMut<InputState>,
) {
    let b = &settings.bindings;

    // Reset per-frame fields (jump is NOT reset here — consumed in move_player)
    input.fire_primary = false;
    input.fire_secondary = false;
    input.fire_reload = false;

    // Movement
    let mut move_dir = Vec2::ZERO;
    if binding_pressed(&b.forward,  &keyboard, &mouse_buttons) { move_dir.y += 1.0; }
    if binding_pressed(&b.backward, &keyboard, &mouse_buttons) { move_dir.y -= 1.0; }
    if binding_pressed(&b.left,     &keyboard, &mouse_buttons) { move_dir.x -= 1.0; }
    if binding_pressed(&b.right,    &keyboard, &mouse_buttons) { move_dir.x += 1.0; }
    input.move_dir = move_dir.normalize_or_zero();

    if binding_just_pressed(&b.jump, &keyboard, &mouse_buttons) {
        input.jump = true;
    }

    // Mouse look — AccumulatedMouseMotion sums all deltas for this frame
    input.yaw_delta   = -mouse_motion.delta.x * settings.mouse_sensitivity;
    input.pitch_delta = -mouse_motion.delta.y * settings.mouse_sensitivity;

    // Fire
    input.fire_primary  = binding_pressed(&b.fire, &keyboard, &mouse_buttons);
    input.fire_secondary = mouse_buttons.pressed(MouseButton::Right); // not rebindable
    input.fire_reload   = binding_just_pressed(&b.reload, &keyboard, &mouse_buttons);

    // Slide
    input.slide = keyboard.just_pressed(KeyCode::ControlLeft)
        || keyboard.just_pressed(KeyCode::ControlRight);

    // Abilities
    input.ability_shift = binding_just_pressed(&b.ability_shift, &keyboard, &mouse_buttons);
    input.ability_e     = binding_just_pressed(&b.ability_e,     &keyboard, &mouse_buttons);
    input.ability_q     = binding_just_pressed(&b.ultimate,      &keyboard, &mouse_buttons);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;
    use crate::settings::Binding;

    fn pressed_kb(key: KeyCode) -> ButtonInput<KeyCode> {
        let mut kb = ButtonInput::<KeyCode>::default();
        kb.press(key);
        kb
    }

    fn pressed_mb(btn: MouseButton) -> ButtonInput<MouseButton> {
        let mut mb = ButtonInput::<MouseButton>::default();
        mb.press(btn);
        mb
    }

    #[test]
    fn binding_pressed_key_match() {
        let kb = pressed_kb(KeyCode::KeyW);
        let mb = ButtonInput::<MouseButton>::default();
        assert!(binding_pressed(&Binding::Key(KeyCode::KeyW), &kb, &mb));
        assert!(!binding_pressed(&Binding::Key(KeyCode::KeyS), &kb, &mb));
    }

    #[test]
    fn binding_pressed_mouse_match() {
        let kb = ButtonInput::<KeyCode>::default();
        let mb = pressed_mb(MouseButton::Left);
        assert!(binding_pressed(&Binding::Mouse(MouseButton::Left), &kb, &mb));
        assert!(!binding_pressed(&Binding::Mouse(MouseButton::Right), &kb, &mb));
    }

    #[test]
    fn binding_just_pressed_key_match() {
        let kb = pressed_kb(KeyCode::Space);  // press() sets just_pressed too
        let mb = ButtonInput::<MouseButton>::default();
        assert!(binding_just_pressed(&Binding::Key(KeyCode::Space), &kb, &mb));
        assert!(!binding_just_pressed(&Binding::Key(KeyCode::KeyW), &kb, &mb));
    }

    #[test]
    fn binding_just_pressed_mouse_match() {
        let kb = ButtonInput::<KeyCode>::default();
        let mb = pressed_mb(MouseButton::Left);
        assert!(binding_just_pressed(&Binding::Mouse(MouseButton::Left), &kb, &mb));
        assert!(!binding_just_pressed(&Binding::Mouse(MouseButton::Right), &kb, &mb));
    }
}
