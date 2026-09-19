//! Footstep cadence for the player and bots.
//!
//! Decides *when* a foot lands and writes an `SfxEvent`. Knows nothing about
//! what a footstep sounds like.

use avian3d::prelude::LinearVelocity;
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;

use super::{SfxEvent, SfxKind};
use crate::player::controller::{Grounded, Sliding};

/// Metres between footfalls.
const STRIDE_LENGTH: f32 = 2.0;
/// Below this, movement does not count as walking. Exists so that physics
/// jitter against a wall cannot accumulate into phantom steps.
const MIN_STEP_SPEED: f32 = 0.5;

#[derive(Component, Default)]
pub struct Footsteps {
    pub distance_accum: f32,
    pub was_grounded: bool,
}

/// Advance the stride accumulator, returning the new value and how many
/// footfalls were crossed.
///
/// Distance-based rather than timed: cadence then tracks speed automatically,
/// so sprinting speeds the steps up and walking slows them down with no
/// sprint-aware branch. It also keeps step spacing physically consistent,
/// which is what makes footsteps useful for judging an opponent's distance.
///
/// Returns a count, not a bool: one long frame can span several strides, and a
/// bool would silently drop the extras.
pub fn advance_stride(accum: f32, speed: f32, dt: f32) -> (f32, u32) {
    if speed < MIN_STEP_SPEED {
        return (accum, 0);
    }
    let mut accum = accum + speed * dt;
    let mut steps = 0;
    while accum >= STRIDE_LENGTH {
        accum -= STRIDE_LENGTH; // subtract, not reset: the remainder carries
        steps += 1;
    }
    (accum, steps)
}

pub fn tick_footsteps(
    time: Res<Time>,
    mut query: Query<(
        &Transform,
        &LinearVelocity,
        Option<&Grounded>,
        Has<Sliding>,
        &mut Footsteps,
    )>,
    mut writer: MessageWriter<SfxEvent>,
) {
    let dt = time.delta_secs();

    for (transform, velocity, grounded, sliding, mut steps) in &mut query {
        let position = transform.translation;

        // Bots have no `Grounded` component — they are held on the ground by
        // their mover and never jump, so absent means grounded.
        let grounded = grounded.map_or(true, |g| g.0);

        if grounded != steps.was_grounded {
            let kind = if grounded { SfxKind::Land } else { SfxKind::Jump };
            if grounded {
                steps.distance_accum = 0.0;
            }
            writer.write(SfxEvent { kind, position });
            steps.was_grounded = grounded;
        }

        // A slide is not a walk.
        if sliding || !grounded {
            continue;
        }

        let speed = Vec2::new(velocity.x, velocity.z).length();
        let (accum, count) = advance_stride(steps.distance_accum, speed, dt);
        steps.distance_accum = accum;

        for _ in 0..count {
            writer.write(SfxEvent { kind: SfxKind::Footstep, position });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Walking 10 m at 5 m/s with a 2 m stride is 5 steps.
    #[test]
    fn walking_produces_expected_step_count() {
        let (mut accum, mut steps) = (0.0, 0);
        for _ in 0..120 {
            let (a, s) = advance_stride(accum, 5.0, 2.0 / 120.0);
            accum = a;
            steps += s;
        }
        assert_eq!(steps, 5);
    }

    #[test]
    fn faster_movement_produces_more_steps() {
        let count = |speed: f32| {
            let (mut accum, mut steps) = (0.0, 0);
            for _ in 0..120 {
                let (a, s) = advance_stride(accum, speed, 1.0 / 120.0);
                accum = a;
                steps += s;
            }
            steps
        };
        assert!(count(9.0) > count(4.0));
    }

    #[test]
    fn creeping_below_the_floor_produces_nothing() {
        let (mut accum, mut steps) = (0.0, 0);
        for _ in 0..600 {
            let (a, s) = advance_stride(accum, MIN_STEP_SPEED - 0.1, 1.0 / 60.0);
            accum = a;
            steps += s;
        }
        assert_eq!(steps, 0);
    }

    /// A single long frame must not silently drop strides it spanned, and the
    /// remainder must carry, so cadence does not drift with frame rate.
    ///
    /// 11 m at a 2 m stride is 5 steps with 1 m left over. The distance is
    /// deliberately *not* a whole number of strides: summing 1100 small floats
    /// lands a hair under the exact total, so a boundary-aligned distance would
    /// make this knife-edge on rounding rather than on the logic under test.
    #[test]
    fn one_long_frame_equals_many_short_ones() {
        let (_, big) = advance_stride(0.0, 10.0, 1.1);
        assert_eq!(big, 5, "long frame dropped strides");

        let (mut accum, mut small) = (0.0, 0);
        for _ in 0..1100 {
            let (a, s) = advance_stride(accum, 10.0, 0.001);
            accum = a;
            small += s;
        }
        assert_eq!(big, small, "frame rate changed the step count");
    }
}
