use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::ecs::message::MessageWriter;
use bevy::scene::SceneRoot;

use crate::character::animation::{RigAim, RigMotion};
use crate::character::rig::{BlockyMaterials, BlockyMeshes, PaletteMaterials, RigBuilder, HEAD_CENTER_Y};
use crate::game::{DisplayName, GameWorld, Respawning, SpawnPoint, Team, TeamSide};
use crate::heroes::roster::soldier::SOLDIER;
use crate::weapons::damage::{Health, HeadZone};
use crate::weapons::hitscan::{Weapon, WeaponType};

const BOT_SPEED: f32 = 4.5;
const ATTACK_RANGE: f32 = 14.0;
const VISION_RANGE: f32 = 40.0;
const EYE_OFFSET: Vec3 = Vec3::new(0.0, 0.6, 0.0);

#[derive(Component)]
pub struct BotController {
    pub target: Option<Entity>,
}

/// Spawn all bots.
pub fn spawn_bots(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    spawn_points: Query<(&SpawnPoint, &Transform)>,
    existing: Query<(), (With<GameWorld>, With<BotController>)>,
    hero_model_assets: Res<crate::heroes::HeroModelAssets>,
    mut mesh_cache: ResMut<BlockyMeshes>,
    mut rig_materials: ResMut<BlockyMaterials>,
) {
    if !existing.is_empty() { return; }

    let names = ["Bot Alpha", "Bot Bravo", "Bot Charlie", "Bot Delta"];

    // Collect red spawn positions
    let red_spawns: Vec<Vec3> = spawn_points
        .iter()
        .filter(|(sp, _)| sp.team == TeamSide::Red)
        .map(|(_, t)| t.translation)
        .collect();

    let mut rig = RigBuilder::new(&mut mesh_cache, &mut meshes, PaletteMaterials::new(&mut rig_materials, &mut materials));

    for (i, name) in names.iter().enumerate() {
        let pos = red_spawns
            .get(i % red_spawns.len().max(1))
            .copied()
            .unwrap_or(Vec3::new(0.0, 2.0, -15.0 - i as f32 * 3.0));

        let bot_entity = commands.spawn((
                (
                    GameWorld,
                    BotController { target: None },
                    crate::audio::footsteps::Footsteps::default(),
                    Team(TeamSide::Red),
                    DisplayName(name.to_string()),
                    RigidBody::Dynamic,
                    Collider::capsule(0.4, 1.0),
                    LockedAxes::ROTATION_LOCKED,
                    LinearDamping(0.0),
                    GravityScale(2.0),
                    Transform::from_translation(pos),
                ),
                (
                    GlobalTransform::default(),
                    Visibility::Visible,
                    InheritedVisibility::default(),
                    ViewVisibility::default(),
                    Health::new(SOLDIER.max_hp),
                    Weapon {
                        weapon_type: WeaponType::Hitscan {
                            damage: 8.0,
                            range: ATTACK_RANGE,
                        },
                        fire_rate: 1.5,
                        fire_timer: 0.0,
                        ammo: 30,
                        max_ammo: 30,
                        reload_time: 2.0,
                        reload_timer: 0.0,
                        reloading: false,
                    },
                ),
            ))
            .with_child((
                Collider::sphere(0.25),
                Transform::from_xyz(0.0, HEAD_CENTER_Y, 0.0),
                GlobalTransform::default(),
                HeadZone,
                GameWorld,
            ))
            .id();

        // Bots use Soldier stats, so they wear Soldier's default skin.
        rig.spawn_rig(&mut commands, bot_entity, &SOLDIER.skins[0]);
        commands.entity(bot_entity).insert((RigMotion::default(), RigAim::default()));

        // Attach hero model if available (currently None for all heroes)
        if let Some(path) = crate::heroes::roster::soldier::SOLDIER.model_path {
            if let Some(handle) = hero_model_assets.0.get(path) {
                commands.entity(bot_entity).with_child((
                    SceneRoot(handle.clone()),
                    Transform::IDENTITY,
                    GameWorld,
                ));
            }
        }
    }
}

/// Each frame: find nearest living enemy within vision range.
pub fn bot_update_targets(
    mut bot_query: Query<(Entity, &mut BotController, &Transform, &Team), Without<Respawning>>,
    target_query: Query<
        (Entity, &Transform, &Team),
        (With<Health>, Without<Respawning>, Without<BotController>),
    >,
    // Also bots vs bots on opposite team
    bot_target_query: Query<
        (Entity, &Transform, &Team),
        (With<Health>, Without<Respawning>, With<BotController>),
    >,
) {
    for (bot_entity, mut controller, bot_tf, bot_team) in &mut bot_query {
        let mut best_dist = VISION_RANGE;
        let mut best = None;

        // Check players
        for (e, tf, team) in &target_query {
            if team.0 == bot_team.0 { continue; }
            let d = bot_tf.translation.distance(tf.translation);
            if d < best_dist {
                best_dist = d;
                best = Some(e);
            }
        }
        // Check enemy bots
        for (e, tf, team) in &bot_target_query {
            if e == bot_entity || team.0 == bot_team.0 { continue; }
            let d = bot_tf.translation.distance(tf.translation);
            if d < best_dist {
                best_dist = d;
                best = Some(e);
            }
        }

        controller.target = best;
    }
}

/// Move toward target; strafe slightly off-axis to avoid pile-ups.
pub fn bot_move(
    mut bot_query: Query<
        (Entity, &BotController, &mut Transform, &mut LinearVelocity),
        Without<Respawning>,
    >,
    target_query: Query<&Transform, Without<BotController>>,
    time: Res<Time>,
) {
    for (_, controller, mut tf, mut vel) in &mut bot_query {
        let Some(target_entity) = controller.target else {
            vel.x = 0.0;
            vel.z = 0.0;
            continue;
        };
        let Ok(target_tf) = target_query.get(target_entity) else {
            vel.x = 0.0;
            vel.z = 0.0;
            continue;
        };

        let to = target_tf.translation - tf.translation;
        let dist = to.xz().length();

        // Always face the target
        let angle = f32::atan2(to.x, to.z);
        tf.rotation = Quat::from_rotation_y(angle);

        if dist > ATTACK_RANGE * 0.65 {
            let dir = to.xz().normalize_or_zero();
            vel.x = dir.x * BOT_SPEED;
            vel.z = dir.y * BOT_SPEED;
        } else {
            // In range — strafe sideways to avoid standing still
            let strafe = Vec2::new(-to.z, to.x).normalize_or_zero();
            let straf_sign = if (time.elapsed_secs() * 0.5).sin() > 0.0 { 1.0 } else { -1.0 };
            vel.x = strafe.x * BOT_SPEED * 0.4 * straf_sign;
            vel.z = strafe.y * BOT_SPEED * 0.4 * straf_sign;
        }
    }
}

/// Bots spawn visible projectiles when target is in range, handle weapon timer + reload.
pub fn bot_attack(
    mut bot_query: Query<
        (Entity, &BotController, &Transform, &mut Weapon),
        Without<Respawning>,
    >,
    target_query: Query<&Transform>,
    assets: Option<Res<crate::weapons::projectile::ProjectileAssets>>,
    mut commands: Commands,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
    mut sfx_writer: MessageWriter<crate::audio::SfxEvent>,
    time: Res<Time>,
) {
    let Some(assets) = assets else { return };

    for (bot_entity, controller, bot_tf, mut weapon) in &mut bot_query {
        weapon.fire_timer = (weapon.fire_timer - time.delta_secs()).max(0.0);

        if weapon.reloading {
            weapon.reload_timer -= time.delta_secs();
            if weapon.reload_timer <= 0.0 {
                weapon.ammo = weapon.max_ammo;
                weapon.reloading = false;
            }
            continue;
        }
        if weapon.ammo == 0 {
            weapon.reloading = true;
            weapon.reload_timer = weapon.reload_time;
            continue;
        }

        let Some(target_entity) = controller.target else { continue };
        let Ok(target_tf) = target_query.get(target_entity) else { continue };

        let to = target_tf.translation - bot_tf.translation;
        let dist = to.length();

        if dist > ATTACK_RANGE || !weapon.can_fire() {
            continue;
        }

        let eye = bot_tf.translation + EYE_OFFSET;
        let Ok(dir) = Dir3::new(to.normalize_or_zero()) else { continue };
        let damage = match weapon.weapon_type {
            WeaponType::Hitscan { damage, .. } => damage,
            _ => 8.0,
        };

        let projectile_entity = commands.spawn((
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.bot_material.clone()),
            Transform::from_translation(eye),
            crate::weapons::projectile::Projectile {
                damage,
                source: bot_entity,
                velocity: *dir * 170.0,
                lifetime: Timer::from_seconds(1.5, TimerMode::Once),
            },
        )).id();

        vfx_writer.write(crate::vfx::VfxEvent::ProjectileTrail {
            entity: projectile_entity,
        });
        sfx_writer.write(crate::audio::SfxEvent {
            kind: crate::audio::SfxKind::Gunshot,
            position: eye,
        });

        weapon.ammo -= 1;
        weapon.fire_timer = 1.0 / weapon.fire_rate;
    }
}

#[cfg(test)]
mod tests {
    use crate::weapons::damage::HeadZone;
    use crate::game::GameWorld;

    #[test]
    fn head_zone_component_is_defined() {
        // Compile-time proof that HeadZone is importable and is a Component.
        fn _assert_component<T: bevy::prelude::Component>() {}
        _assert_component::<HeadZone>();
        _assert_component::<GameWorld>();
    }
}
