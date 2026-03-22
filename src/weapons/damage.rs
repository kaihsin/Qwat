use bevy::ecs::message::{Message, MessageReader, MessageWriter};
use bevy::prelude::*;

/// Sent whenever an entity takes damage from any source.
/// Plain data — serializable for Phase 5 network replication.
#[derive(Message, Clone)]
pub struct DamageEvent {
    pub target: Entity,
    pub amount: f32,
    pub source: Entity,
    pub is_headshot: bool,
}

/// Sent when an entity's HP reaches zero.
#[derive(Message, Clone)]
pub struct DeathEvent {
    pub entity: Entity,
    pub killed_by: Entity,
}

/// Entities with this marker are treated as friendly — immune to player damage.
#[derive(Component)]
pub struct Friendly;

/// Temporary invincibility granted after respawn (prevents instant re-death).
#[derive(Component)]
pub struct SpawnShield {
    pub timer: f32,
}

/// Marker for the head hitbox child entity on characters.
/// No Health, no mesh — purely a physics trigger for headshot classification.
#[derive(Component)]
pub struct HeadZone;

/// Health component on all damageable entities.
#[derive(Component)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn new(max: f32) -> Self {
        Self { current: max, max }
    }
    pub fn is_dead(&self) -> bool {
        self.current <= 0.0
    }
}

/// Consume `DamageEvent`s, mutate `Health`, emit `DeathEvent` on death.
pub fn apply_damage_system(
    mut damage_reader: MessageReader<DamageEvent>,
    mut death_writer: MessageWriter<DeathEvent>,
    mut health_query: Query<&mut Health, (Without<Friendly>, Without<SpawnShield>)>,
) {
    for event in damage_reader.read() {
        let Ok(mut health) = health_query.get_mut(event.target) else { continue };
        if health.is_dead() { continue }

        health.current = (health.current - event.amount).max(0.0);

        if health.is_dead() {
            death_writer.write(DeathEvent {
                entity: event.target,
                killed_by: event.source,
            });
        }
    }
}
