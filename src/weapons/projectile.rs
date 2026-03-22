use avian3d::prelude::*;
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;

use crate::weapons::damage::DamageEvent;

const HEADSHOT_MULTIPLIER: f32 = 1.5;

/// Pre-built mesh + materials for projectiles — created once at startup.
#[derive(Resource)]
pub struct ProjectileAssets {
    pub mesh: Handle<Mesh>,
    /// Player bullet: muted brown
    pub player_material: Handle<StandardMaterial>,
    /// Bot bullet: bright red-orange
    pub bot_material: Handle<StandardMaterial>,
}

pub fn setup_projectile_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ProjectileAssets {
        mesh: meshes.add(Sphere::new(0.01)),
        player_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.4, 0.25),
            emissive: LinearRgba::new(1.2, 0.8, 0.4, 1.0),
            unlit: true,
            ..default()
        }),
        bot_material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.3, 0.1),
            emissive: LinearRgba::new(5.0, 1.0, 0.2, 1.0),
            unlit: true,
            ..default()
        }),
    });
}

/// Marker for in-flight projectiles.
#[derive(Component)]
pub struct Projectile {
    pub damage: f32,
    pub source: Entity,
    pub velocity: Vec3,
    pub lifetime: Timer,
}

/// Advance projectiles and detect hits via shape-cast each frame.
pub fn move_projectiles(
    mut commands: Commands,
    mut projectile_query: Query<(Entity, &mut Projectile, &mut Transform)>,
    spatial_query: SpatialQuery,
    has_health: Query<(), With<crate::weapons::damage::Health>>,
    head_zones: Query<(Entity, &ChildOf), With<crate::weapons::damage::HeadZone>>,
    time: Res<Time>,
    mut damage_writer: MessageWriter<DamageEvent>,
) {
    let dt = time.delta_secs();

    for (entity, mut projectile, mut transform) in &mut projectile_query {
        projectile.lifetime.tick(time.delta());

        if projectile.lifetime.just_finished() {
            commands.entity(entity).despawn();
            continue;
        }

        let movement = projectile.velocity * dt;
        let distance = movement.length();

        if distance < f32::EPSILON {
            continue;
        }

        let direction = Dir3::new(movement.normalize()).unwrap_or(Dir3::NEG_Z);

        // Also exclude the source entity's own HeadZone child collider.
        // Child colliders are independent physics entities in avian3d and are NOT
        // automatically excluded by filtering on the parent entity alone.
        let source_hz = head_zones.iter()
            .find(|(_, child_of)| child_of.parent() == projectile.source)
            .map(|(e, _)| e);
        let filter = match source_hz {
            Some(hz) => SpatialQueryFilter::from_excluded_entities([projectile.source, entity, hz]),
            None     => SpatialQueryFilter::from_excluded_entities([projectile.source, entity]),
        };

        if let Some(hit) = spatial_query.cast_shape(
            &Collider::sphere(0.08),
            transform.translation,
            Quat::IDENTITY,
            direction,
            &ShapeCastConfig {
                max_distance: distance,
                ..default()
            },
            &filter,
        ) {
            if let Ok((_, child_of)) = head_zones.get(hit.entity) {
                // Hit the head zone child — resolve to parent, apply multiplier
                damage_writer.write(DamageEvent {
                    target: child_of.parent(),
                    amount: projectile.damage * HEADSHOT_MULTIPLIER,
                    source: projectile.source,
                    is_headshot: true,
                });
                commands.entity(entity).despawn();
            } else if has_health.contains(hit.entity) {
                // Hit body directly
                damage_writer.write(DamageEvent {
                    target: hit.entity,
                    amount: projectile.damage,
                    source: projectile.source,
                    is_headshot: false,
                });
                commands.entity(entity).despawn();
            } else {
                // Geometry hit — no damage, just despawn
                commands.entity(entity).despawn();
            }
        } else {
            transform.translation += movement;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HEADSHOT_MULTIPLIER;

    #[test]
    fn headshot_multiplier_constant_is_correct() {
        // 1.5× headshot multiplier — spec requirement
        assert!((HEADSHOT_MULTIPLIER - 1.5).abs() < f32::EPSILON);
    }
}
