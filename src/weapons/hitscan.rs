use bevy::prelude::*;
use bevy::ecs::message::MessageWriter;

use crate::game::Respawning;
use crate::heroes::HeroInstance;
use crate::heroes::definition::HeroAbilityKit;
use crate::player::camera::PlayerCamera;
use crate::player::controller::Player;
use crate::player::InputState;
use crate::weapons::damage::{Friendly, Health};
use crate::weapons::projectile::{Projectile, ProjectileAssets};

/// Configuration for how a weapon fires.
#[derive(Clone)]
pub enum WeaponType {
    Hitscan { damage: f32, range: f32 },
    Projectile { damage: f32, speed: f32, lifetime: f32 },
    Shotgun { damage_per_pellet: f32, pellets: u8, spread_degrees: f32 },
}

/// Weapon state attached to the player entity.
#[derive(Component)]
pub struct Weapon {
    pub weapon_type: WeaponType,
    /// Shots per second.
    pub fire_rate: f32,
    /// Seconds until the next shot is allowed.
    pub fire_timer: f32,
    pub ammo: u32,
    pub max_ammo: u32,
    pub reload_time: f32,
    pub reload_timer: f32,
    pub reloading: bool,
}

impl Weapon {
    pub fn default_hitscan() -> Self {
        Self {
            weapon_type: WeaponType::Hitscan { damage: 20.0, range: 100.0 },
            fire_rate: 8.0,
            fire_timer: 0.0,
            ammo: 30,
            max_ammo: 30,
            reload_time: 1.5,
            reload_timer: 0.0,
            reloading: false,
        }
    }

    pub fn can_fire(&self) -> bool {
        !self.reloading && self.ammo > 0 && self.fire_timer <= 0.0
    }

    /// Like can_fire but ignores ammo — used during Tactical Visor.
    pub fn can_fire_ult(&self) -> bool {
        !self.reloading && self.fire_timer <= 0.0
    }
}

/// Tick fire timer, handle reload input.
pub fn tick_weapon(
    input: Res<InputState>,
    time: Res<Time>,
    mut weapon_query: Query<&mut Weapon, With<crate::player::controller::Player>>,
    player_tf: Query<&GlobalTransform, With<crate::player::controller::Player>>,
    mut sfx_writer: MessageWriter<crate::audio::SfxEvent>,
) {
    let Ok(mut weapon) = weapon_query.single_mut() else { return };

    weapon.fire_timer = (weapon.fire_timer - time.delta_secs()).max(0.0);

    if weapon.reloading {
        weapon.reload_timer -= time.delta_secs();
        if weapon.reload_timer <= 0.0 {
            weapon.ammo = weapon.max_ammo;
            weapon.reloading = false;
        }
        return;
    }

    let wants_reload = input.fire_reload || weapon.ammo == 0;
    if wants_reload && weapon.ammo < weapon.max_ammo {
        weapon.reloading = true;
        weapon.reload_timer = weapon.reload_time;
        // Inside the `if`, so this fires on the transition into reloading
        // rather than on every frame of it.
        if let Ok(tf) = player_tf.single() {
            sfx_writer.write(crate::audio::SfxEvent {
                kind: crate::audio::SfxKind::Reload,
                position: tf.translation(),
            });
        }
    }
}

/// Spawn a visible projectile from the camera position on primary fire input.
/// During Tactical Visor: infinite ammo + auto-aim toward nearest enemy in range.
pub fn fire_hitscan(
    input: Res<InputState>,
    mut player_query: Query<(Entity, &mut Weapon, Has<Respawning>), With<crate::player::controller::Player>>,
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    hero_query: Query<&HeroInstance, With<Player>>,
    enemy_query: Query<(Entity, &GlobalTransform), (With<Health>, Without<Player>, Without<Friendly>)>,
    assets: Option<Res<ProjectileAssets>>,
    mut commands: Commands,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
    mut sfx_writer: MessageWriter<crate::audio::SfxEvent>,
    mut prev_fire: Local<bool>,
) {
    let Some(assets) = assets else { return };
    let Ok((player_entity, mut weapon, is_respawning)) = player_query.single_mut() else { return };
    if is_respawning { return; }
    let Ok(cam_transform) = camera_query.single() else { return };

    // Extract per-pellet damage, pellet count, and spread
    let (pellet_damage, pellet_count, spread_rad) = match weapon.weapon_type {
        WeaponType::Hitscan { damage, .. }    => (damage, 1u8, 0.0f32),
        WeaponType::Projectile { damage, .. } => (damage, 1u8, 0.0f32),
        WeaponType::Shotgun { damage_per_pellet, pellets, spread_degrees } =>
            (damage_per_pellet, pellets, spread_degrees.to_radians()),
    };

    let (ult_active, ult_range) = hero_query.single()
        .map(|h| {
            let active = h.abilities.ult.is_active();
            let range = if let HeroAbilityKit::Soldier { ult_aim_range, .. } = &h.def.kit {
                *ult_aim_range
            } else {
                10.0
            };
            (active, range)
        })
        .unwrap_or((false, 10.0));

    // Dry fire. Note the obvious condition (ammo == 0) is unreachable:
    // tick_weapon auto-reloads the instant ammo hits zero, so `ammo == 0 &&
    // !reloading` never holds. The useful cue is pressing fire *during* a
    // reload. Rising edge only, so a held button clicks once, not every frame.
    let fire_pressed_now = input.fire_primary && !*prev_fire;
    *prev_fire = input.fire_primary;
    if fire_pressed_now && weapon.reloading {
        if let Ok(tf) = camera_query.single() {
            sfx_writer.write(crate::audio::SfxEvent {
                kind: crate::audio::SfxKind::DryFire,
                position: tf.translation(),
            });
        }
    }

    let can_fire = if ult_active { weapon.can_fire_ult() } else { weapon.can_fire() };
    if !input.fire_primary || !can_fire {
        return;
    }

    let origin = cam_transform.translation();
    let cam_forward: Dir3 = cam_transform.forward();

    // During Tactical Visor: redirect toward nearest enemy
    let base_dir: Vec3 = if ult_active {
        find_auto_aim_dir(origin, *cam_forward, ult_range, &enemy_query)
            .map(|d| *d)
            .unwrap_or(*cam_forward)
    } else {
        *cam_forward
    };

    // Spawn one projectile per pellet with spread
    for i in 0..pellet_count {
        let dir = if spread_rad > 0.0 && pellet_count > 1 {
            // Fan spread: evenly distribute pellets across the spread cone
            let t = i as f32 / (pellet_count - 1) as f32 * 2.0 - 1.0; // -1.0 to 1.0
            let angle = t * spread_rad;
            // Use horizontal (yaw) spread for a shotgun
            let rot = Quat::from_axis_angle(Vec3::Y, angle);
            (rot * base_dir).normalize()
        } else {
            base_dir
        };

        let projectile_entity = commands.spawn((
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.player_material.clone()),
            Transform::from_translation(origin),
            Projectile {
                damage: pellet_damage,
                source: player_entity,
                velocity: dir * 170.0,
                lifetime: Timer::from_seconds(2.0, TimerMode::Once),
            },
        )).id();

        // Only emit VFX events for the first pellet
        if i == 0 {
            vfx_writer.write(crate::vfx::VfxEvent::MuzzleFlash { origin, direction: base_dir });
            vfx_writer.write(crate::vfx::VfxEvent::ProjectileTrail { entity: projectile_entity });
            sfx_writer.write(crate::audio::SfxEvent {
                kind: crate::audio::SfxKind::Gunshot,
                position: origin,
            });
        }
    }

    if !ult_active {
        weapon.ammo -= 1;
    }
    weapon.fire_timer = 1.0 / weapon.fire_rate;
}

/// Find the nearest enemy within `range` that is roughly in front of the camera.
/// Returns a direction toward that enemy, or `None` if none found.
fn find_auto_aim_dir(
    origin: Vec3,
    forward: Vec3,
    range: f32,
    enemies: &Query<(Entity, &GlobalTransform), (With<Health>, Without<Player>, Without<Friendly>)>,
) -> Option<Dir3> {
    let mut best_dot = 0.5_f32; // require at least ~60° cone
    let mut best_dir: Option<Vec3> = None;

    for (_entity, transform) in enemies {
        let to_enemy = transform.translation() - origin;
        let dist = to_enemy.length();
        if dist > range {
            continue;
        }
        let dir = to_enemy / dist;
        let dot = dir.dot(forward);
        if dot > best_dot {
            best_dot = dot;
            best_dir = Some(dir);
        }
    }

    best_dir.and_then(|d| Dir3::new(d).ok())
}
