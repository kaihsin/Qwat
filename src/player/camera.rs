use bevy::prelude::*;
use crate::player::input::InputState;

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
