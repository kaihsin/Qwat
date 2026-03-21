use bevy::ecs::message::{Message, MessageReader};
use bevy::prelude::*;
use crate::game::Respawning;
use crate::player::controller::Player;
use crate::player::input::InputState;

/// Written by ability casts and damage events; read by tick_camera_shake.
#[derive(Message, Clone)]
pub struct ShakeEvent {
    pub magnitude: f32,
}

/// Marker for the first-person camera entity (child of player).
#[derive(Component)]
pub struct PlayerCamera {
    /// Current pitch in radians. Clamped to [-89°, +89°].
    pub pitch: f32,
}

impl Default for PlayerCamera {
    fn default() -> Self {
        Self { pitch: 0.0 }
    }
}

/// Attached to the player camera; drives time-decaying positional shake.
#[derive(Component, Default)]
pub struct CameraShake {
    pub trauma: f32,      // 0.0–1.0; accumulated from ShakeEvents
    last_offset: Vec2,    // shake offset applied last frame, subtracted next frame
}

/// Update camera pitch from mouse input each frame.
/// Yaw is applied to the parent player body in controller.rs.
pub fn update_camera_pitch(
    input: Res<InputState>,
    mut camera_query: Query<(&mut PlayerCamera, &mut Transform)>,
) {
    let Ok((mut cam, mut transform)) = camera_query.single_mut() else { return };

    cam.pitch = (cam.pitch + input.pitch_delta)
        .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());

    transform.rotation = Quat::from_rotation_x(cam.pitch);
}

/// Applies quadratic camera trauma shake in Update (after FixedUpdate tick_slide).
/// Uses last_offset to additively remove the previous frame's offset before applying
/// a new one — preserves any Y base set by tick_slide (crouch position).
pub fn tick_camera_shake(
    mut shake_reader: MessageReader<ShakeEvent>,
    mut shake_query: Query<(&mut CameraShake, &mut Transform), With<PlayerCamera>>,
    player_query: Query<Has<Respawning>, With<Player>>,
    time: Res<Time>,
) {
    let Ok((mut shake, mut tf)) = shake_query.single_mut() else { return };
    let is_respawning = player_query.single().unwrap_or(false);

    // Always drain the reader to prevent message buildup
    for ev in shake_reader.read() {
        if !is_respawning {
            shake.trauma = (shake.trauma + ev.magnitude).min(1.0);
        }
    }

    // Remove last frame's offset (restores whatever tick_slide / other systems wrote)
    tf.translation.x -= shake.last_offset.x;
    tf.translation.y -= shake.last_offset.y;

    if is_respawning {
        shake.trauma = 0.0;
        shake.last_offset = Vec2::ZERO;
        return;
    }

    // Decay trauma (~0.25s full recovery from magnitude 1.0)
    shake.trauma = (shake.trauma - 4.0 * time.delta_secs()).max(0.0);

    // Quadratic feel: small trauma = barely visible, high trauma = dramatic
    let t = shake.trauma * shake.trauma;
    let max_offset = 0.04_f32;
    let ox = (time.elapsed_secs() * 37.1).sin() * max_offset * t;
    let oy = (time.elapsed_secs() * 29.3).cos() * max_offset * t;

    tf.translation.x += ox;
    tf.translation.y += oy;
    shake.last_offset = Vec2::new(ox, oy);
}
