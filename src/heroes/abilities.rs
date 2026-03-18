use avian3d::prelude::*;
use bevy::ecs::message::{MessageReader, MessageWriter};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use crate::game::Respawning;
use crate::heroes::definition::HeroAbilityKit;
use crate::heroes::instance::HeroInstance;
use crate::player::camera::PlayerCamera;
use crate::player::controller::Player;
use crate::player::InputState;
use crate::weapons::damage::{DamageEvent, Health};

/// In-world heal zone spawned by Biotic Field (E ability).
#[derive(Component)]
pub struct BioticField {
    pub heal_per_sec: f32,
    pub radius: f32,
    pub timer: Timer,
}

/// Custom shader material for the biotic field disc.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct BioticFieldMaterial {}

impl Material for BioticFieldMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/biotic_field.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// Pre-built mesh + material for the biotic field ground disc.
#[derive(Resource)]
pub struct BioticFieldAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<BioticFieldMaterial>,
}

pub fn setup_biotic_field_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BioticFieldMaterial>>,
) {
    commands.insert_resource(BioticFieldAssets {
        // Very thin cylinder — sides are invisible, top cap gets the shader
        mesh: meshes.add(Cylinder::new(1.0, 0.002)),
        material: materials.add(BioticFieldMaterial {}),
    });
}


/// Tick cooldown and active timers on all hero instances.
pub fn tick_abilities(mut query: Query<&mut HeroInstance>, time: Res<Time>) {
    let dt = time.delta_secs();
    for mut hero in &mut query {
        hero.abilities.e.tick(dt);
        hero.abilities.ult.tick(dt);
    }
}

/// Read ability inputs and activate slots when ready.
pub fn use_abilities(
    input: Res<InputState>,
    mut query: Query<(Entity, &mut HeroInstance, Has<Respawning>), With<Player>>,
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    spatial_query: SpatialQuery,
    assets: Option<Res<BioticFieldAssets>>,
    mut commands: Commands,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
) {
    let Ok((player_entity, mut hero, is_respawning)) = query.single_mut() else { return };
    if is_respawning { return; }

    // Copy the 'static def pointer to avoid borrow conflicts with hero.abilities
    let def = hero.def;

    match &def.kit {
        HeroAbilityKit::Soldier {
            biotic_field_radius, biotic_field_heal_per_sec,
            biotic_field_duration, ult_aim_range: _, ult_duration: _, ..
        } => {
            let radius = *biotic_field_radius;
            let hps    = *biotic_field_heal_per_sec;
            let dur    = *biotic_field_duration;

            // E — Biotic Field
            if input.ability_e && hero.abilities.e.is_ready() {
                if let (Some(assets), Ok(cam_tf)) = (assets.as_ref(), camera_query.single()) {
                    let cam_pos = cam_tf.translation();
                    let cam_fwd: Dir3 = cam_tf.forward();
                    let throw_range = 15.0_f32;
                    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
                    let land = if let Some(hit) = spatial_query.cast_ray(cam_pos, cam_fwd, throw_range, true, &filter) {
                        let p = cam_pos + *cam_fwd * hit.distance;
                        Vec3::new(p.x, p.y + 0.06, p.z)
                    } else {
                        let fwd_flat = Vec3::new(cam_fwd.x, 0.0, cam_fwd.z).normalize_or_zero();
                        let p = cam_pos + fwd_flat * throw_range.min(10.0);
                        Vec3::new(p.x, 0.06, p.z)
                    };
                    hero.abilities.e.activate();
                    commands.spawn((
                        BioticField {
                            heal_per_sec: hps,
                            radius,
                            timer: Timer::from_seconds(dur, TimerMode::Once),
                        },
                        Mesh3d(assets.mesh.clone()),
                        MeshMaterial3d(assets.material.clone()),
                        Transform {
                            translation: land,
                            scale: Vec3::new(radius, 1.0, radius),
                            ..default()
                        },
                        GlobalTransform::default(),
                    ));
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::BioticField { duration_secs: dur },
                        position: land,
                    });
                }
            }

            // Q — Tactical Visor
            if input.ability_q && hero.ultimate_charge >= 100.0 && hero.abilities.ult.is_ready() {
                hero.abilities.ult.activate();
                hero.ultimate_charge = 0.0;
                if let Ok(cam_tf) = camera_query.single() {
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::TacticalVisor,
                        position: cam_tf.translation(),
                    });
                }
            }
        }

        HeroAbilityKit::Breacher { .. } => {
            // E and Q implemented in later tasks
        }

        HeroAbilityKit::Phantom { .. } => {
            // E and Q implemented in later tasks
        }
    }
}

/// Advance biotic field timers; heal nearby players; despawn when expired.
pub fn tick_biotic_fields(
    mut commands: Commands,
    mut field_query: Query<(Entity, &mut BioticField, &GlobalTransform)>,
    mut player_query: Query<(&GlobalTransform, &mut Health), With<Player>>,
    time: Res<Time>,
) {
    for (entity, mut field, field_pos) in &mut field_query {
        field.timer.tick(time.delta());
        if field.timer.just_finished() {
            commands.entity(entity).despawn();
            continue;
        }
        for (player_pos, mut health) in &mut player_query {
            let dist = field_pos.translation().distance(player_pos.translation());
            if dist <= field.radius && health.current < health.max {
                health.current =
                    (health.current + field.heal_per_sec * time.delta_secs()).min(health.max);
            }
        }
    }
}

/// Fill ultimate charge (0–100) at 0.5 per damage point the player deals.
pub fn charge_ultimate(
    mut damage_reader: MessageReader<DamageEvent>,
    player_query: Query<Entity, With<Player>>,
    mut hero_query: Query<&mut HeroInstance, With<Player>>,
) {
    let Ok(player_entity) = player_query.single() else { return };
    let Ok(mut hero) = hero_query.single_mut() else { return };

    for event in damage_reader.read() {
        if event.source == player_entity {
            hero.ultimate_charge = (hero.ultimate_charge + event.amount * 0.5).min(100.0);
        }
    }
}
