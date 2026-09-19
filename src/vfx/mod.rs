pub mod damage_numbers;
pub mod effects;
pub mod ragdoll;

use bevy::ecs::message::{Message, MessageReader, MessageWriter};
use bevy::prelude::*;
use bevy_hanabi::ParticleEffect;

use crate::AppState;
use effects::{setup_vfx_assets, VfxAssets};

/// All VFX triggers. Callers write this; spawn_vfx reads and spawns.
#[derive(Message, Clone)]
pub enum VfxEvent {
    MuzzleFlash { origin: Vec3, direction: Vec3 },
    ProjectileTrail { entity: Entity },
    AbilityActivate { kind: AbilityVfxKind, position: Vec3 },
    Death { entity: Entity },
}

/// Note: BioticField carries duration_secs so spawn_vfx can set DespawnAfter
/// to match the field lifetime without hardcoding it.
#[derive(Clone)]
pub enum AbilityVfxKind {
    BioticField { duration_secs: f32 },
    TacticalVisor,
    MineDetonate,
    KineticChargeDash { direction: Vec3 },
    ThermalSightActivate,
}

pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<VfxEvent>()
            .init_resource::<damage_numbers::DmgAccumulator>()
            .add_systems(Startup, setup_vfx_assets)
            .add_systems(OnEnter(crate::AppState::InGame), damage_numbers::reset_dmg_accumulator)
            .add_systems(
                Update,
                (
                    death_to_vfx,
                    spawn_vfx.after(death_to_vfx),
                    ragdoll::handle_ragdoll.after(death_to_vfx),
                    ragdoll::tick_corpses,
                    damage_numbers::accumulate_damage
                        .after(crate::weapons::damage::apply_damage_system),
                    damage_numbers::tick_damage_numbers
                        .after(damage_numbers::accumulate_damage),
                )
                .run_if(in_state(AppState::InGame)),
            );
    }
}

fn death_to_vfx(
    mut death_reader: MessageReader<crate::weapons::damage::DeathEvent>,
    mut vfx_writer: MessageWriter<VfxEvent>,
) {
    for event in death_reader.read() {
        vfx_writer.write(VfxEvent::Death { entity: event.entity });
    }
}

fn spawn_vfx(
    mut vfx_reader: MessageReader<VfxEvent>,
    assets: Option<Res<VfxAssets>>,
    mut commands: Commands,
    mut shake_writer: MessageWriter<crate::player::ShakeEvent>,
) {
    let Some(assets) = assets else { return };

    for event in vfx_reader.read() {
        match event {
            VfxEvent::MuzzleFlash { .. } => {
                // Disabled — particles appeared as visible squares in first-person view
            }
            VfxEvent::ProjectileTrail { .. } => {
                // Disabled — trail effect not desired
            }
            VfxEvent::AbilityActivate { kind, position } => match kind {
                AbilityVfxKind::BioticField { duration_secs } => {
                    commands.spawn((
                        ParticleEffect::new(assets.biotic_field_glow.clone()),
                        Transform::from_translation(*position),
                        crate::game::DespawnAfter(Timer::from_seconds(*duration_secs, TimerMode::Once)),
                    ));
                }
                AbilityVfxKind::TacticalVisor => {
                    commands.spawn((
                        ParticleEffect::new(assets.tactical_visor_pulse.clone()),
                        Transform::from_translation(*position),
                        crate::game::DespawnAfter(Timer::from_seconds(1.0, TimerMode::Once)),
                    ));
                }
                AbilityVfxKind::MineDetonate => {
                    commands.spawn((
                        ParticleEffect::new(assets.mine_explosion.clone()),
                        Transform::from_translation(*position),
                        crate::game::DespawnAfter(Timer::from_seconds(1.0, TimerMode::Once)),
                        crate::game::GameWorld,
                    ));
                    commands.spawn((
                        ParticleEffect::new(assets.mine_smoke.clone()),
                        Transform::from_translation(*position),
                        crate::game::DespawnAfter(Timer::from_seconds(1.5, TimerMode::Once)),
                        crate::game::GameWorld,
                    ));
                    shake_writer.write(crate::player::ShakeEvent { magnitude: 0.5 });
                }
                AbilityVfxKind::KineticChargeDash { direction } => {
                    let mut transform = Transform::from_translation(*position);
                    transform.look_to(*direction, Vec3::Y);
                    commands.spawn((
                        ParticleEffect::new(assets.charge_trail.clone()),
                        transform,
                        crate::game::DespawnAfter(Timer::from_seconds(1.5, TimerMode::Once)),
                        crate::game::GameWorld,
                    ));
                }
                AbilityVfxKind::ThermalSightActivate => {
                    commands.spawn((
                        ParticleEffect::new(assets.thermal_pulse.clone()),
                        Transform::from_translation(*position),
                        crate::game::DespawnAfter(Timer::from_seconds(1.5, TimerMode::Once)),
                        crate::game::GameWorld,
                    ));
                }
            },
            VfxEvent::Death { .. } => {
                // Handled by handle_ragdoll — nothing to spawn here
            }
        }
    }
}
