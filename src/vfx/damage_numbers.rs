use bevy::prelude::*;
use std::collections::HashMap;

pub struct DmgEntry {
    pub total: f32,
    pub timer: f32,
    pub world_pos: Vec3,
    pub is_headshot: bool,
}

#[derive(Resource, Default)]
pub struct DmgAccumulator(pub HashMap<Entity, DmgEntry>);

pub const ACCUMULATE_WINDOW: f32 = 0.5;

/// Pure logic for upserting a damage hit into the accumulator.
/// Extracted for unit testing; called by `accumulate_damage` system.
pub fn upsert(
    acc: &mut DmgAccumulator,
    target: Entity,
    amount: f32,
    world_pos: Vec3,
    is_headshot: bool,
) {
    let entry = acc.0.entry(target).or_insert(DmgEntry {
        total: 0.0,
        timer: ACCUMULATE_WINDOW,
        world_pos,
        is_headshot: false,
    });
    entry.total += amount;
    entry.timer = ACCUMULATE_WINDOW;  // reset window on each hit
    entry.world_pos = world_pos;
    entry.is_headshot |= is_headshot;
}

/// Pure logic for ticking the accumulator. Extracted for unit testing.
pub fn tick_entries(acc: &mut DmgAccumulator, dt: f32) {
    for entry in acc.0.values_mut() {
        entry.timer -= dt;
    }
    acc.0.retain(|_, e| e.timer > 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_entity(index: u32) -> Entity {
        Entity::from_raw_u32(index).unwrap()
    }

    #[test]
    fn accumulate_adds_damage_and_resets_timer() {
        let mut acc = DmgAccumulator::default();
        let e = dummy_entity(1);
        let pos = Vec3::ZERO;

        // First hit
        upsert(&mut acc, e, 25.0, pos, false);
        assert_eq!(acc.0[&e].total, 25.0);
        assert!((acc.0[&e].timer - 0.5).abs() < f32::EPSILON);
        assert!(!acc.0[&e].is_headshot);

        // Second hit — accumulates, resets timer, ORs headshot
        upsert(&mut acc, e, 15.0, pos, true);
        assert_eq!(acc.0[&e].total, 40.0);
        assert!((acc.0[&e].timer - 0.5).abs() < f32::EPSILON);
        assert!(acc.0[&e].is_headshot);
    }

    #[test]
    fn tick_removes_expired_entries() {
        let mut acc = DmgAccumulator::default();
        let e = dummy_entity(2);
        upsert(&mut acc, e, 10.0, Vec3::ZERO, false);

        tick_entries(&mut acc, 0.3);
        assert!(acc.0.contains_key(&e));  // still alive at 0.2s remaining

        tick_entries(&mut acc, 0.3);
        assert!(!acc.0.contains_key(&e));  // expired
    }
}
