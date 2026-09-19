//! Pure pose math + systems that rotate rig pivots.

use bevy::prelude::*;

use crate::character::skin::RigPart;

/// Max limb swing at full speed.
pub const MAX_SWING: f32 = std::f32::consts::FRAC_PI_4;
/// Horizontal speed (m/s) at which swing reaches MAX_SWING.
pub const FULL_SWING_SPEED: f32 = 6.0;
/// Walk phase advance per metre travelled (rad/m).
pub const STRIDE_RATE: f32 = 1.6;
/// A per-frame horizontal jump above this (m) is a teleport (respawn), not walking.
pub const TELEPORT_DISTANCE: f32 = 2.0;
/// Right arm angle while aiming (points along +Z).
pub const AIM_ARM: f32 = -std::f32::consts::FRAC_PI_2;
/// Extra arm lift at full recoil.
pub const RECOIL_KICK: f32 = 20.0 * std::f32::consts::PI / 180.0;
/// Seconds for recoil to decay from 1 to 0.
pub const RECOIL_TIME: f32 = 0.12;
pub const MAX_HEAD_PITCH: f32 = 60.0 * std::f32::consts::PI / 180.0;

/// Rotation angles about each pivot's local X (negative = limb forward / head up).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub head_pitch: f32,
    pub arm_l: f32,
    pub arm_r: f32,
    pub leg_l: f32,
    pub leg_r: f32,
}

impl Pose {
    pub fn angle(&self, part: RigPart) -> f32 {
        match part {
            RigPart::Head => self.head_pitch,
            RigPart::Torso => 0.0,
            RigPart::ArmL => self.arm_l,
            RigPart::ArmR => self.arm_r,
            RigPart::LegL => self.leg_l,
            RigPart::LegR => self.leg_r,
        }
    }
}

/// Walk state on a rig host, driven by how far it moved.
#[derive(Component, Default, Debug)]
pub struct RigMotion {
    pub last_pos: Option<Vec3>,
    pub phase: f32,
    pub speed: f32,
}

/// Aim state on a rig host (bots).
#[derive(Component, Default, Debug)]
pub struct RigAim {
    pub pitch: f32,
    pub aiming: bool,
    pub recoil: f32,
    pub last_fire_timer: f32,
}

pub fn walk_pose(phase: f32, speed: f32) -> Pose {
    let s = MAX_SWING * (speed / FULL_SWING_SPEED).clamp(0.0, 1.0) * phase.sin();
    Pose { head_pitch: 0.0, leg_l: s, leg_r: -s, arm_l: -s, arm_r: s }
}

pub fn apply_aim(base: Pose, aim: &RigAim) -> Pose {
    if !aim.aiming {
        return base;
    }
    Pose {
        head_pitch: aim.pitch.clamp(-MAX_HEAD_PITCH, MAX_HEAD_PITCH),
        arm_r: AIM_ARM - aim.recoil * RECOIL_KICK,
        ..base
    }
}

pub fn shot_fired(prev_timer: f32, timer: f32) -> bool {
    timer > prev_timer + 1e-4
}

/// Returns (speed, phase) after one frame given the measured horizontal speed `raw`.
pub fn advance_motion(speed: f32, phase: f32, raw: f32, dt: f32) -> (f32, f32) {
    let speed = speed + (raw - speed) * (1.0 - (-10.0 * dt).exp());
    (speed, phase + speed * STRIDE_RATE * dt)
}

/// Head pitch toward a target offset `d` (from the head center); negative = look up.
pub fn aim_pitch(d: Vec3) -> f32 {
    -f32::atan2(d.y, d.xz().length())
}

/// True if the host jumped too far in one frame to be walking.
pub fn is_teleport(last: Vec3, pos: Vec3) -> bool {
    (pos - last).xz().length() > TELEPORT_DISTANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool { (a - b).abs() < 1e-4 }

    #[test]
    fn idle_pose_is_neutral() {
        assert_eq!(walk_pose(1.3, 0.0), Pose::default());
    }

    #[test]
    fn limbs_oppose_and_are_clamped() {
        for phase in [0.3_f32, 1.57, 2.9, 4.4] {
            let p = walk_pose(phase, 100.0);
            assert!(close(p.leg_l, -p.leg_r));
            assert!(close(p.arm_l, -p.leg_l));
            assert!(close(p.arm_r, -p.leg_r));
            assert!(p.leg_l.abs() <= MAX_SWING + 1e-6);
        }
        assert!(close(walk_pose(std::f32::consts::FRAC_PI_2, FULL_SWING_SPEED).leg_l, MAX_SWING));
    }

    #[test]
    fn aim_only_applies_when_aiming() {
        let base = walk_pose(1.0, 3.0);
        let idle = RigAim { pitch: 0.5, ..default() };
        assert_eq!(apply_aim(base, &idle), base);

        let aiming = RigAim { pitch: -2.0, aiming: true, ..default() };
        let p = apply_aim(base, &aiming);
        assert!(close(p.arm_r, AIM_ARM));
        assert!(close(p.head_pitch, -MAX_HEAD_PITCH));
        assert!(close(p.leg_l, base.leg_l), "legs keep walking");

        let recoiling = RigAim { recoil: 1.0, aiming: true, ..default() };
        assert!(close(apply_aim(base, &recoiling).arm_r, AIM_ARM - RECOIL_KICK));
    }

    #[test]
    fn shot_detected_on_timer_reset() {
        assert!(shot_fired(0.0, 0.125));
        assert!(!shot_fired(0.125, 0.1));
        assert!(!shot_fired(0.0, 0.0));
    }

    #[test]
    fn motion_converges() {
        let (mut s, mut p) = (0.0, 0.0);
        for _ in 0..120 { (s, p) = advance_motion(s, p, 6.0, 1.0 / 60.0); }
        assert!((s - 6.0).abs() < 0.01, "speed {s}");
        assert!(p > 0.0);
    }

    #[test]
    fn teleport_detection_is_horizontal_distance() {
        assert!(!is_teleport(Vec3::ZERO, Vec3::new(0.3, 0.0, 0.0)), "one physics step of sprinting");
        assert!(!is_teleport(Vec3::ZERO, Vec3::new(0.0, -100.0, 0.0)), "vertical drop is not horizontal");
        assert!(is_teleport(Vec3::ZERO, Vec3::new(30.0, 0.0, 5.0)));
    }

    #[test]
    fn aim_pitch_sign() {
        assert!(aim_pitch(Vec3::new(0.0, 1.0, 1.0)) < 0.0, "target above → look up (negative)");
        assert!(aim_pitch(Vec3::new(0.0, -1.0, 1.0)) > 0.0);
        assert!(close(aim_pitch(Vec3::new(3.0, 0.0, 4.0)), 0.0));
    }
}
