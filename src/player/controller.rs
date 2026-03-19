use avian3d::prelude::*;
use bevy::prelude::*;
use crate::game::{DisplayName, GameWorld, Respawning, Team, TeamSide};
use crate::heroes::abilities::{ActiveMineCount, ChargeIndicator, ChargeIndicatorAssets};
use crate::heroes::definition::HeroDefinition;
use crate::heroes::instance::HeroInstance;
use crate::player::{camera::PlayerCamera, input::InputState};
use crate::weapons::damage::Health;
use crate::weapons::hitscan::{Weapon, WeaponType};

const MOVE_SPEED: f32 = 6.0;
const SPRINT_MULTIPLIER: f32 = 1.6;
const JUMP_IMPULSE: f32 = 6.0;
/// Eye height above the capsule origin.
const EYE_HEIGHT: f32 = 0.6;
/// How far below the capsule origin to check for ground.
const GROUND_CHECK_DIST: f32 = 0.15;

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

/// Spawn the player with a physics capsule and a child camera.
pub fn spawn_player(
    mut commands: Commands,
    existing: Query<(), With<Player>>,
    selected: Option<Res<SelectedHero>>,
    charge_assets: Option<Res<ChargeIndicatorAssets>>,
) {
    if !existing.is_empty() { return; }

    let def: &'static HeroDefinition = selected
        .as_ref()
        .map(|s| s.0)
        .unwrap_or(&crate::heroes::roster::soldier::SOLDIER);

    commands
        .spawn((
            (
                GameWorld,
                Player::default(),
                Team(TeamSide::Blue),
                DisplayName("You".to_string()),
                Grounded::default(),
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
                Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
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
        });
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
    )>,
) {
    let Ok((player, grounded, mut velocity, hero_opt, sprint_opt, is_respawning)) =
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
    let speed = if sprint_opt.map(|s| s.active).unwrap_or(false) {
        base_speed * SPRINT_MULTIPLIER
    } else {
        base_speed
    };

    // Rotate move direction by player yaw
    let yaw_rot = Quat::from_rotation_y(player.yaw);
    let wish_dir = yaw_rot * Vec3::new(input.move_dir.x, 0.0, -input.move_dir.y);

    // Preserve vertical velocity (gravity); replace horizontal
    velocity.x = wish_dir.x * speed;
    velocity.z = wish_dir.z * speed;

    if input.jump && grounded.0 {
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
