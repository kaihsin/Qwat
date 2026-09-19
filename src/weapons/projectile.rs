use avian3d::prelude::*;
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;

use crate::weapons::damage::DamageEvent;

const HEADSHOT_MULTIPLIER: f32 = 1.5;
/// Radius of the sphere swept along each projectile's path.
const PROJECTILE_RADIUS: f32 = 0.08;
/// Probe radius for the analytic head test. 0: HEAD_RADIUS (0.25) already exceeds the
/// head cube's half-size, and any probe would credit upper-chest hits as headshots.
const HEAD_PROBE_RADIUS: f32 = 0.0;
/// How far past a body hit to keep testing for the head (≈ capsule diameter).
const HEAD_TEST_REACH: f32 = 0.8;
/// Half-height of the head cube (8 px tall) centered on the head sphere.
const HEAD_HALF_HEIGHT: f32 = 4.0 * crate::character::rig::PX;

/// True if a projectile entering the body at `entry` could have reached the head without passing through the torso.
pub fn enters_at_head_height(entry: Vec3, head_center: Vec3) -> bool {
    entry.y >= head_center.y - HEAD_HALF_HEIGHT
}

/// True if the segment start→end, inflated by `probe_r`, intersects the sphere.
pub fn segment_hits_sphere(start: Vec3, end: Vec3, probe_r: f32, center: Vec3, radius: f32) -> bool {
    let seg = end - start;
    let len2 = seg.length_squared();
    let t = if len2 > 0.0 { ((center - start).dot(seg) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (start + seg * t).distance(center) <= radius + probe_r
}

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
    head_zones: Query<(Entity, &ChildOf, &GlobalTransform), With<crate::weapons::damage::HeadZone>>,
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
            .find(|(_, child_of, _)| child_of.parent() == projectile.source)
            .map(|(e, _, _)| e);
        let filter = match source_hz {
            Some(hz) => SpatialQueryFilter::from_excluded_entities([projectile.source, entity, hz]),
            None     => SpatialQueryFilter::from_excluded_entities([projectile.source, entity]),
        };

        if let Some(hit) = spatial_query.cast_shape(
            &Collider::sphere(PROJECTILE_RADIUS),
            transform.translation,
            Quat::IDENTITY,
            direction,
            &ShapeCastConfig {
                max_distance: distance,
                ..default()
            },
            &filter,
        ) {
            if let Ok((_, child_of, _)) = head_zones.get(hit.entity) {
                // Hit the head zone child — resolve to parent, apply multiplier
                damage_writer.write(DamageEvent {
                    target: child_of.parent(),
                    amount: projectile.damage * HEADSHOT_MULTIPLIER,
                    source: projectile.source,
                    is_headshot: true,
                });
                commands.entity(entity).despawn();
            } else if has_health.contains(hit.entity) {
                // The head sphere sits mostly inside the body capsule, so a body hit
                // may still have crossed the head: test the path analytically.
                let head_hit = head_zones
                    .iter()
                    .find(|(_, child_of, _)| child_of.parent() == hit.entity)
                    .is_some_and(|(_, _, head_gt)| {
                        let start = transform.translation;
                        let head_center = head_gt.translation();
                        let entry = start + *direction * hit.distance;
                        let end = start + *direction * (hit.distance + HEAD_TEST_REACH);
                        segment_hits_sphere(start, end, HEAD_PROBE_RADIUS, head_center, crate::character::rig::HEAD_RADIUS)
                            && enters_at_head_height(entry, head_center)
                    });
                damage_writer.write(DamageEvent {
                    target: hit.entity,
                    amount: if head_hit { projectile.damage * HEADSHOT_MULTIPLIER } else { projectile.damage },
                    source: projectile.source,
                    is_headshot: head_hit,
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
    use super::*;

    #[test]
    fn headshot_multiplier_constant_is_correct() {
        // 1.5× headshot multiplier — spec requirement
        assert!((HEADSHOT_MULTIPLIER - 1.5).abs() < f32::EPSILON);
    }

    use crate::character::rig::{HEAD_CENTER_Y, HEAD_RADIUS};

    const HEAD: Vec3 = Vec3::new(0.0, HEAD_CENTER_Y, 0.0);

    #[test]
    fn segment_through_center_hits() {
        assert!(segment_hits_sphere(Vec3::new(0.0, HEAD_CENTER_Y, -5.0), Vec3::new(0.0, HEAD_CENTER_Y, 5.0), 0.08, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn segment_just_outside_misses() {
        let y = HEAD_CENTER_Y + HEAD_RADIUS + 0.08 + 0.01;
        assert!(!segment_hits_sphere(Vec3::new(0.0, y, -5.0), Vec3::new(0.0, y, 5.0), 0.08, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn segment_ending_short_misses() {
        assert!(!segment_hits_sphere(Vec3::new(0.0, HEAD_CENTER_Y, -5.0), Vec3::new(0.0, HEAD_CENTER_Y, -1.0), 0.08, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn torso_height_shot_is_not_a_headshot() {
        assert!(!segment_hits_sphere(Vec3::new(0.0, 0.2, -5.0), Vec3::new(0.0, 0.2, 5.0), 0.0, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn upper_chest_shot_is_not_a_headshot() {
        // Head cube bottom is 0.45; y = 0.40 is chest.
        assert!(!segment_hits_sphere(Vec3::new(0.0, 0.40, -5.0), Vec3::new(0.0, 0.40, 5.0), 0.0, HEAD, HEAD_RADIUS));
    }

    #[test]
    fn upward_chest_entry_is_not_a_headshot() {
        assert!(!enters_at_head_height(Vec3::new(0.0, 0.35, 0.0), HEAD));
    }

    #[test]
    fn level_head_entry_counts() {
        assert!(enters_at_head_height(Vec3::new(0.0, HEAD_CENTER_Y, 0.0), HEAD));
    }

    #[test]
    fn top_down_entry_counts() {
        assert!(enters_at_head_height(Vec3::new(0.0, 0.95, 0.0), HEAD));
    }

    #[test]
    fn entry_just_below_head_cube_is_body() {
        let y = HEAD_CENTER_Y - 0.225 - 0.01;
        assert!(!enters_at_head_height(Vec3::new(0.0, y, 0.0), HEAD));
    }
}
