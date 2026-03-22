use bevy::ecs::message::MessageReader;
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use std::collections::HashMap;
use crate::player::camera::PlayerCamera;
use crate::weapons::damage::DamageEvent;
use crate::weapons::damage::Health;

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

/// Clear stale entries when starting a new match.
/// Prevents phantom numbers from dead-entity ID reuse across sessions.
pub fn reset_dmg_accumulator(mut acc: ResMut<DmgAccumulator>) {
    acc.0.clear();
}

/// Read DamageEvents and upsert into DmgAccumulator.
pub fn accumulate_damage(
    mut damage_reader: MessageReader<DamageEvent>,
    mut acc: ResMut<DmgAccumulator>,
    transforms: Query<&GlobalTransform, With<Health>>,
) {
    for event in damage_reader.read() {
        // Use target's world position for the pop-up origin.
        // Fall back to ZERO if the entity no longer exists (edge case).
        let world_pos = transforms
            .get(event.target)
            .map(|t| t.translation() + Vec3::Y * 1.2)  // offset above head
            .unwrap_or(Vec3::ZERO);

        upsert(&mut acc, event.target, event.amount, world_pos, event.is_headshot);
    }
}

/// Tick down timers; remove expired entries.
pub fn tick_damage_numbers(mut acc: ResMut<DmgAccumulator>, time: Res<Time>) {
    tick_entries(&mut acc, time.delta_secs());
}

pub fn draw_damage_numbers(
    mut contexts: EguiContexts,
    acc: Res<DmgAccumulator>,
    camera_query: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
) -> bevy::prelude::Result {
    let ctx = contexts.ctx_mut()?;
    let Ok((camera, cam_transform)) = camera_query.single() else {
        return Ok(());
    };

    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        "damage_numbers".into(),
    ));

    for entry in acc.0.values() {
        // World to viewport
        let Ok(viewport_pos) = camera.world_to_viewport(cam_transform, entry.world_pos) else {
            continue;
        };

        // Float upward as window ages: max 40px at expiry
        let age = ACCUMULATE_WINDOW - entry.timer;           // 0 → 0.5
        let y_offset = age * 80.0;                           // 0 → 40 px

        // Fade out in the last 0.2 s
        let alpha = ((entry.timer / 0.2).min(1.0) * 255.0) as u8;

        let color = if entry.is_headshot {
            egui::Color32::from_rgba_unmultiplied(255, 215, 0, alpha)  // gold
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha) // white
        };

        let text = format!("{}", entry.total.round() as i32);
        let screen_pos = egui::pos2(viewport_pos.x, viewport_pos.y - y_offset);

        painter.text(
            screen_pos,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(22.0),
            color,
        );
    }

    Ok(())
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
