use avian3d::prelude::*;
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;

use crate::weapons::damage::DamageEvent;

/// Pre-built mesh + materials for projectiles — created once at startup.
#[derive(Resource)]
pub struct ProjectileAssets {
    pub mesh: Handle<Mesh>,
    /// Player bullet: bright yellow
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
        mesh: meshes.add(Sphere::new(0.02)),
        player_material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.9, 0.3),
            emissive: LinearRgba::new(5.0, 3.5, 0.5, 1.0),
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
    time: Res<Time>,
    mut damage_writer: MessageWriter<DamageEvent>,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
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
        let filter = SpatialQueryFilter::from_excluded_entities([projectile.source, entity]);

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
            // Only deal damage (and trigger hit marker) if the target can take damage
            if has_health.contains(hit.entity) {
                damage_writer.write(DamageEvent {
                    target: hit.entity,
                    amount: projectile.damage,
                    source: projectile.source,
                });
            }
            commands.entity(entity).despawn();
            let hit_position = transform.translation + *direction * hit.distance;
            vfx_writer.write(crate::vfx::VfxEvent::HitImpact { position: hit_position });
        } else {
            transform.translation += movement;
        }
    }
}
