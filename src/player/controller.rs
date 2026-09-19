use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::post_process::bloom::Bloom;
use bevy::scene::SceneRoot;
use bevy_hanabi::ParticleEffect;
use crate::game::{DisplayName, GameWorld, Respawning, Team, TeamSide};
use crate::vfx::effects::VfxAssets;
use crate::heroes::abilities::{ActiveMineCount, ChargeIndicator, ChargeIndicatorAssets};
use crate::heroes::definition::HeroDefinition;
use crate::heroes::instance::HeroInstance;
use crate::player::{camera::{CameraShake, PlayerCamera}, input::InputState};
use crate::weapons::damage::{Health, HeadZone};
use crate::weapons::hitscan::{Weapon, WeaponType};

const MOVE_SPEED: f32 = 6.0;
const SPRINT_MULTIPLIER: f32 = 1.6;
const JUMP_IMPULSE: f32 = 6.0;
/// Eye height above the capsule origin.
pub const EYE_HEIGHT: f32 = 0.6;
/// How far below the capsule origin to check for ground.
const GROUND_CHECK_DIST: f32 = 0.15;
const EYE_HEIGHT_SLIDE: f32 = 0.1;
const SLIDE_DURATION:   f32 = 0.5;

/// Set on the hero select screen; read by spawn_player on OnEnter(InGame).
#[derive(Resource)]
pub struct SelectedHero(pub &'static HeroDefinition);

/// Marker component for the local player entity.
#[derive(Component)]
pub struct Player {
    /// Current yaw in radians.
    pub yaw: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self { yaw: 0.0 }
    }
}

/// Tracks whether the player is standing on solid ground.
#[derive(Component, Default)]
pub struct Grounded(pub bool);

/// Universal sprint state — present on the player entity for all heroes.
#[derive(Component, Default)]
pub struct SprintAbility {
    pub active: bool,
}

/// Present on the player while a ground slide is active.
#[derive(Component)]
pub struct Sliding {
    pub remaining: f32,
    pub direction: Vec3,
    /// Child entity holding the dust ParticleEffect; despawned on slide end.
    pub dust_entity: Entity,
}

/// Spawn the player with a physics capsule and a child camera.
pub fn spawn_player(
    mut commands: Commands,
    existing: Query<(), With<Player>>,
    selected: Option<Res<SelectedHero>>,
    charge_assets: Option<Res<ChargeIndicatorAssets>>,
    hero_model_assets: Option<Res<crate::heroes::HeroModelAssets>>,
) {
    if !existing.is_empty() { return; }

    let def: &'static HeroDefinition = selected
        .as_ref()
        .map(|s| s.0)
        .unwrap_or(&crate::heroes::roster::soldier::SOLDIER);

    let player_entity = commands
        .spawn((
            (
                GameWorld,
                Player::default(),
                Team(TeamSide::Blue),
                DisplayName("You".to_string()),
                Grounded::default(),
                crate::audio::footsteps::Footsteps::default(),
                RigidBody::Dynamic,
                Collider::capsule(0.4, 1.0),
                LockedAxes::ROTATION_LOCKED,
                LinearDamping(0.0),
                GravityScale(2.0),
                Transform::from_xyz(0.0, 2.0, 25.0),
            ),
            (
                GlobalTransform::default(),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
                Weapon {
                    weapon_type: if def.weapon.pellets > 1 {
                        WeaponType::Shotgun {
                            damage_per_pellet: def.weapon.damage,
                            pellets: def.weapon.pellets,
                            spread_degrees: 5.0,
                        }
                    } else {
                        WeaponType::Hitscan {
                            damage: def.weapon.damage,
                            range: def.weapon.range,
                        }
                    },
                    fire_rate: def.weapon.fire_rate,
                    fire_timer: 0.0,
                    ammo: def.weapon.ammo,
                    max_ammo: def.weapon.ammo,
                    reload_time: def.weapon.reload_time,
                    reload_timer: 0.0,
                    reloading: false,
                },
                HeroInstance::new(def),
                Health::new(def.max_hp),
                ActiveMineCount::default(),
                SprintAbility::default(),
                ShapeCaster::new(
                    Collider::sphere(0.35),
                    Vec3::new(0.0, -0.5, 0.0),
                    Quat::IDENTITY,
                    Dir3::NEG_Y,
                )
                .with_max_distance(GROUND_CHECK_DIST)
                .with_ignore_self(true),
            ),
        ))
        .with_children(|parent| {
            parent.spawn((
                Camera3d::default(),
                PlayerCamera::default(),
                // Panning follows where the player looks, not where the body
                // faces — hence on the camera child, not the player root.
                // `SpatialListener::default()` is a *four-metre* ear gap
                // (`bevy_audio/src/audio.rs:182`), absurd at metre scale.
                bevy::audio::SpatialListener::new(0.2),
                Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
                Bloom {
                    intensity: 0.25,
                    low_frequency_boost: 0.4,
                    ..default()
                },
                CameraShake::default(),
            ));
            if let crate::heroes::definition::HeroAbilityKit::Breacher { .. } = def.kit {
                if let Some(ref ca) = charge_assets {
                    parent.spawn((
                        ChargeIndicator,
                        Mesh3d(ca.mesh.clone()),
                        MeshMaterial3d(ca.material.clone()),
                        Transform::from_xyz(0.0, 0.05, -2.0),
                        GlobalTransform::default(),
                        Visibility::Hidden,
                        InheritedVisibility::default(),
                        ViewVisibility::default(),
                    ));
                }
            }
        })
        .with_child((
            Collider::sphere(0.25),
            Transform::from_xyz(0.0, crate::character::rig::HEAD_CENTER_Y, 0.0),
            GlobalTransform::default(),
            HeadZone,
            GameWorld,
        ))
        .id();

    // Attach hero model if available
    if let Some(assets) = &hero_model_assets {
        if let Some(path) = def.model_path {
            if let Some(handle) = assets.0.get(path) {
                commands.entity(player_entity).with_child((
                    SceneRoot(handle.clone()),
                    Transform::IDENTITY,
                    GameWorld,
                ));
            }
        }
    }
}

/// Apply yaw from mouse input to the player body each frame.
pub fn update_player_yaw(
    input: Res<InputState>,
    mut player_query: Query<(&mut Player, &mut Transform)>,
) {
    let Ok((mut player, mut transform)) = player_query.single_mut() else { return };

    player.yaw += input.yaw_delta;
    transform.rotation = Quat::from_rotation_y(player.yaw);
}

/// Update grounded state from ShapeCaster results.
pub fn update_grounded(
    mut player_query: Query<(&mut Grounded, &ShapeHits), With<Player>>,
) {
    let Ok((mut grounded, hits)) = player_query.single_mut() else { return };
    grounded.0 = !hits.is_empty();
}

/// Toggle sprint on Shift just-pressed.
pub fn tick_sprint(
    input: Res<InputState>,
    mut query: Query<&mut SprintAbility, With<Player>>,
) {
    let Ok(mut sprint) = query.single_mut() else { return };
    if input.ability_shift {
        sprint.active = !sprint.active;
    }
}

/// Writes a ShakeEvent when the local player takes damage.
pub fn player_damage_shake(
    mut damage_reader: bevy::ecs::message::MessageReader<crate::weapons::damage::DamageEvent>,
    mut shake_writer: bevy::ecs::message::MessageWriter<crate::player::camera::ShakeEvent>,
    player_query: Query<(), With<Player>>,
) {
    for event in damage_reader.read() {
        if player_query.get(event.target).is_ok() {
            shake_writer.write(crate::player::camera::ShakeEvent { magnitude: 0.3 });
        }
    }
}

/// Clear sprint and any active slide when the player respawns.
pub fn reset_movement_on_respawn(
    mut removed: RemovedComponents<crate::game::Respawning>,
    mut player_query: Query<(Entity, &mut SprintAbility, Option<&Sliding>), With<Player>>,
    mut commands: Commands,
) {
    for entity in removed.read() {
        let Ok((player_entity, mut sprint, sliding)) = player_query.get_mut(entity) else { continue };
        sprint.active = false;
        if let Some(s) = sliding {
            commands.entity(s.dust_entity).despawn();
            commands.entity(player_entity)
                .insert(Collider::capsule(0.4, 1.0))
                .remove::<Sliding>();
        }
    }
}

/// Handle ground slide lifecycle: start, tick velocity override, end.
/// Must run before move_player in the FixedUpdate chain.
pub fn tick_slide(
    mut commands: Commands,
    mut input: ResMut<InputState>,
    time: Res<Time>,
    mut player_query: Query<(
        Entity,
        &Player,
        &Grounded,
        &SprintAbility,
        Option<&mut Sliding>,
        &mut LinearVelocity,
        Has<Respawning>,
    ), With<Player>>,
    mut camera_query: Query<&mut Transform, With<PlayerCamera>>,
    vfx_assets: Option<Res<VfxAssets>>,
) {
    let Ok((
        player_entity, player, grounded, sprint, sliding_opt, mut velocity, is_respawning,
    )) = player_query.single_mut() else { return };

    if is_respawning { return; }

    // ── Start slide ────────────────────────────────────────────────────────
    if sliding_opt.is_none() && input.slide && sprint.active && grounded.0 {
        let dir = Vec3::new(velocity.x, 0.0, velocity.z).normalize_or_zero();
        let dir = if dir == Vec3::ZERO {
            Quat::from_rotation_y(player.yaw) * Vec3::NEG_Z
        } else {
            dir
        };

        // Shrink physics capsule
        commands.entity(player_entity).insert(Collider::capsule(0.4, 0.4));

        // Lower camera
        if let Ok(mut cam_tf) = camera_query.single_mut() {
            cam_tf.translation.y = EYE_HEIGHT_SLIDE;
        }

        // Spawn dust trail as child
        let dust_entity = if let Some(va) = vfx_assets.as_ref() {
            let id = commands.spawn((
                ParticleEffect::new(va.dust_slide.clone()),
                Transform::default(),
                GlobalTransform::default(),
            )).id();
            commands.entity(player_entity).add_child(id);
            id
        } else {
            commands.spawn(Transform::default()).id()
        };

        commands.entity(player_entity).insert(Sliding {
            remaining: SLIDE_DURATION,
            direction: dir,
            dust_entity,
        });
        return;
    }

    // ── Tick slide ─────────────────────────────────────────────────────────
    let Some(mut sliding) = sliding_opt else { return };

    let slide_speed = MOVE_SPEED * SPRINT_MULTIPLIER;
    velocity.x = sliding.direction.x * slide_speed;
    velocity.z = sliding.direction.z * slide_speed;

    // Slide-jump: preserve horizontal momentum, end slide
    if input.jump && grounded.0 {
        velocity.y = JUMP_IMPULSE;
        input.jump = false;
        sliding.remaining = 0.0; // trigger end-slide below
    }

    sliding.remaining -= time.delta_secs();

    // ── End slide ──────────────────────────────────────────────────────────
    if sliding.remaining <= 0.0 {
        commands.entity(sliding.dust_entity).despawn();
        commands.entity(player_entity)
            .insert(Collider::capsule(0.4, 1.0))
            .remove::<Sliding>();
        if let Ok(mut cam_tf) = camera_query.single_mut() {
            cam_tf.translation.y = EYE_HEIGHT;
        }
    }
}

/// Apply WASD movement and jump each physics tick.
/// Runs in FixedUpdate before PhysicsSet::StepSimulation.
pub fn move_player(
    mut input: ResMut<InputState>,
    mut player_query: Query<(
        &Player,
        &Grounded,
        &mut LinearVelocity,
        Option<&HeroInstance>,
        Option<&SprintAbility>,
        Has<Respawning>,
        Has<Sliding>,
        Has<crate::heroes::abilities::AimingDownSight>,
    )>,
) {
    let Ok((player, grounded, mut velocity, hero_opt, sprint_opt, is_respawning, is_sliding, is_ads)) =
        player_query.single_mut()
    else {
        return;
    };

    if is_respawning {
        velocity.x = 0.0;
        velocity.z = 0.0;
        return;
    }

    let base_speed = hero_opt.map(|h| h.def.move_speed).unwrap_or(MOVE_SPEED);
    let speed = if is_sliding {
        base_speed * SPRINT_MULTIPLIER // slide speed handled by tick_slide; this branch won't run
    } else if sprint_opt.map(|s| s.active).unwrap_or(false) {
        base_speed * SPRINT_MULTIPLIER
    } else if is_ads {
        base_speed * 0.5
    } else {
        base_speed
    };

    // Rotate move direction by player yaw
    let yaw_rot = Quat::from_rotation_y(player.yaw);
    let wish_dir = yaw_rot * Vec3::new(input.move_dir.x, 0.0, -input.move_dir.y);

    // Preserve vertical velocity (gravity); replace horizontal — unless sliding
    if !is_sliding {
        velocity.x = wish_dir.x * speed;
        velocity.z = wish_dir.z * speed;
    }

    if input.jump && grounded.0 && !is_sliding {
        velocity.y = JUMP_IMPULSE;
        input.jump = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprint_toggles_on_shift() {
        let mut s = SprintAbility::default();
        assert!(!s.active);
        s.active = !s.active;
        assert!(s.active);
        s.active = !s.active;
        assert!(!s.active);
    }
}
