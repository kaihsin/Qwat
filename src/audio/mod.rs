//! Procedural sound effects.
//!
//! Gameplay systems write `SfxEvent`; `play_sfx` turns each one into a spatial,
//! self-despawning audio entity. Mirrors the `VfxEvent` bus in `src/vfx/mod.rs`.

pub mod footsteps;
pub mod pcm;
pub mod synth;

use bevy::audio::{AddAudioSource, GlobalVolume, Volume};
use bevy::ecs::message::{Message, MessageReader, MessageWriter};
use bevy::prelude::*;

use crate::settings::GameSettings;
use crate::AppState;
use pcm::PcmAudio;
use synth::Pcg32;

/// Every sound the game can play.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SfxKind {
    Footstep,
    Land,
    Jump,
    Gunshot,
    DryFire,
    Reload,
    Impact,
    Headshot,
    Hitmarker,
    Death,
}

/// All SFX triggers. Callers write this; `play_sfx` reads and plays.
///
/// Carries a `Vec3` rather than an `Entity` on purpose: the emitter may be
/// despawned (a corpse, a spent projectile) before playback reads it.
#[derive(Message, Clone, Copy)]
pub struct SfxEvent {
    pub kind: SfxKind,
    pub position: Vec3,
}

/// Per-sound playback gain, before `GlobalVolume`. Tune by ear.
fn base_gain(kind: SfxKind) -> f32 {
    match kind {
        SfxKind::Footstep => 0.35,
        SfxKind::Land => 0.5,
        SfxKind::Jump => 0.3,
        SfxKind::Gunshot => 0.6,
        SfxKind::DryFire => 0.4,
        SfxKind::Reload => 0.45,
        SfxKind::Impact => 0.5,
        SfxKind::Headshot => 0.55,
        SfxKind::Hitmarker => 0.4,
        SfxKind::Death => 0.5,
    }
}

/// Playback-speed jitter, as a fraction. Breaks up repetition without needing
/// extra buffers. Tonal confirmation cues get none — detuning a hitmarker
/// makes it harder to recognize, which is the opposite of its job.
fn jitter(kind: SfxKind) -> f32 {
    match kind {
        SfxKind::Footstep => 0.08,
        SfxKind::Land | SfxKind::Jump => 0.05,
        SfxKind::Gunshot => 0.04,
        SfxKind::DryFire | SfxKind::Reload | SfxKind::Impact => 0.05,
        SfxKind::Headshot | SfxKind::Hitmarker | SfxKind::Death => 0.0,
    }
}

#[derive(Resource)]
pub struct SfxAssets {
    footstep: Handle<PcmAudio>,
    land: Handle<PcmAudio>,
    jump: Handle<PcmAudio>,
    gunshot: Handle<PcmAudio>,
    dry_fire: Handle<PcmAudio>,
    reload: Handle<PcmAudio>,
    impact: Handle<PcmAudio>,
    headshot: Handle<PcmAudio>,
    hitmarker: Handle<PcmAudio>,
    death: Handle<PcmAudio>,
}

impl SfxAssets {
    /// Exhaustive on purpose: adding an `SfxKind` variant fails to compile
    /// until a sound is wired up for it.
    fn handle(&self, kind: SfxKind) -> Handle<PcmAudio> {
        match kind {
            SfxKind::Footstep => self.footstep.clone(),
            SfxKind::Land => self.land.clone(),
            SfxKind::Jump => self.jump.clone(),
            SfxKind::Gunshot => self.gunshot.clone(),
            SfxKind::DryFire => self.dry_fire.clone(),
            SfxKind::Reload => self.reload.clone(),
            SfxKind::Impact => self.impact.clone(),
            SfxKind::Headshot => self.headshot.clone(),
            SfxKind::Hitmarker => self.hitmarker.clone(),
            SfxKind::Death => self.death.clone(),
        }
    }
}

pub struct SfxPlugin;

impl Plugin for SfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<PcmAudio>()
            .add_message::<SfxEvent>()
            .add_systems(Startup, setup_sfx_assets)
            .add_systems(Update, sync_volume)
            .add_systems(
                Update,
                (
                    play_sfx,
                    damage_to_sfx.after(crate::weapons::damage::apply_damage_system),
                    death_to_sfx.before(crate::vfx::ragdoll::handle_ragdoll),
                    footsteps::tick_footsteps,
                )
                    .run_if(in_state(AppState::InGame)),
            );
    }
}

/// Synthesize every sound once, at startup. Each generator gets a distinct
/// seed so the noise-based sounds do not come out identical.
fn setup_sfx_assets(mut commands: Commands, mut assets: ResMut<Assets<PcmAudio>>) {
    let mut add = |samples: Vec<f32>| assets.add(PcmAudio::new(samples));

    commands.insert_resource(SfxAssets {
        footstep: add(synth::footstep(1)),
        land: add(synth::land(2)),
        jump: add(synth::jump(3)),
        gunshot: add(synth::gunshot(4)),
        dry_fire: add(synth::dry_fire(5)),
        reload: add(synth::reload(6)),
        impact: add(synth::impact(7)),
        headshot: add(synth::headshot(8)),
        hitmarker: add(synth::hitmarker(9)),
        death: add(synth::death(10)),
    });
}

/// Drive Bevy's `GlobalVolume` from the settings slider.
///
/// Bevy already multiplies every sink by `GlobalVolume`
/// (`audio_output.rs:292`), so this is both less code than a per-spawn
/// multiply and better behaved: dragging the slider affects sounds that are
/// already playing.
fn sync_volume(settings: Res<GameSettings>, mut global: ResMut<GlobalVolume>) {
    if settings.is_changed() {
        global.volume = Volume::Linear(settings.master_volume);
    }
}

fn play_sfx(
    mut reader: MessageReader<SfxEvent>,
    assets: Option<Res<SfxAssets>>,
    mut rng: Local<Pcg32>,
    mut commands: Commands,
) {
    let Some(assets) = assets else { return };

    for event in reader.read() {
        commands.spawn((
            AudioPlayer::<PcmAudio>(assets.handle(event.kind)),
            PlaybackSettings::DESPAWN
                .with_spatial(true)
                .with_volume(Volume::Linear(base_gain(event.kind)))
                .with_speed(1.0 + rng.next_f32() * jitter(event.kind)),
            Transform::from_translation(event.position),
        ));
    }
}

/// One impact sound per victim per frame, preferring the headshot cue.
///
/// Every weapon here fires travelling projectiles rather than resolving
/// instantly (`src/weapons/hitscan.rs:153-163`), so shotgun pellets can land on
/// different frames and partly escape this. That residual stacking is accepted
/// for now — see the RFC's dedup note.
fn damage_to_sfx(
    mut reader: MessageReader<crate::weapons::damage::DamageEvent>,
    transforms: Query<&GlobalTransform>,
    player_tf: Query<&GlobalTransform, With<crate::player::controller::Player>>,
    mut writer: MessageWriter<SfxEvent>,
) {
    use bevy::platform::collections::HashMap;

    let mut hits: HashMap<Entity, bool> = HashMap::default();
    let mut shooter_hit = false;

    for event in reader.read() {
        // `DamageEvent.source` is the firing entity, not the projectile
        // (`src/weapons/projectile.rs:128`), so this identifies the shooter.
        let entry = hits.entry(event.target).or_insert(false);
        *entry |= event.is_headshot;
        if player_tf.contains(event.source) {
            shooter_hit = true;
        }
    }

    for (target, was_headshot) in hits {
        let Ok(tf) = transforms.get(target) else { continue };
        writer.write(SfxEvent {
            kind: if was_headshot { SfxKind::Headshot } else { SfxKind::Impact },
            position: tf.translation(),
        });
    }

    // The hitmarker is a UI cue, so it emits at the player's own position:
    // that puts it at the listener, centered and unpanned.
    if shooter_hit {
        if let Ok(tf) = player_tf.single() {
            writer.write(SfxEvent {
                kind: SfxKind::Hitmarker,
                position: tf.translation(),
            });
        }
    }
}

fn death_to_sfx(
    mut reader: MessageReader<crate::weapons::damage::DeathEvent>,
    transforms: Query<&GlobalTransform>,
    mut writer: MessageWriter<SfxEvent>,
) {
    for event in reader.read() {
        // Ordered before ragdoll/respawn teardown so this lookup still resolves.
        let Ok(tf) = transforms.get(event.entity) else { continue };
        writer.write(SfxEvent {
            kind: SfxKind::Death,
            position: tf.translation(),
        });
    }
}
