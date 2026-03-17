pub mod effects;
pub mod ragdoll;

use bevy::ecs::message::{Message, MessageReader, MessageWriter};
use bevy::prelude::*;

use crate::AppState;
use effects::{setup_vfx_assets, VfxAssets};

/// All VFX triggers. Callers write this; spawn_vfx reads and spawns.
#[derive(Message, Clone)]
pub enum VfxEvent {
    MuzzleFlash { origin: Vec3, direction: Vec3 },
    HitImpact { position: Vec3 },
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
}

pub struct VfxPlugin;

impl Plugin for VfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<VfxEvent>()
            .add_systems(Startup, setup_vfx_assets)
            .add_systems(
                Update,
                (
                    death_to_vfx,
                    spawn_vfx.after(death_to_vfx),
                    ragdoll::handle_ragdoll.after(death_to_vfx),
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
    mut _commands: Commands,
) {
    let Some(_assets) = assets else { return };

    for event in vfx_reader.read() {
        // exhaustive match — compiler enforces all variants are handled
        match event {
            VfxEvent::MuzzleFlash { .. } => {}
            VfxEvent::HitImpact { .. } => {}
            VfxEvent::ProjectileTrail { .. } => {}
            VfxEvent::AbilityActivate { .. } => {}
            VfxEvent::Death { .. } => {}
        }
    }
}
