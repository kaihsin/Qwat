---
title: Procedural Sound Effects
status: Draft
---

# RFC 013 — Procedural Sound Effects

## Design

**Date:** 2026-09-19
**Project:** Qwat (Bevy 0.18 FPS)
**Scope:** Footstep, weapon and damage sound effects, synthesized procedurally in Rust. No external audio assets, no VFX changes.

---

## Overview

The game currently has no audio of any kind: no `bevy_audio` usage, no `assets/audio/` directory. `GameSettings::master_volume` exists (`src/settings/mod.rs:46`) and has a working slider in the settings UI (`src/ui/mod.rs:1153`), but nothing reads it.

This RFC adds a sound layer built on three commitments:

1. **Procedurally synthesized.** Every sound is generated in Rust at startup as a buffer of raw samples. No audio files ship with the repo. Sounds are tuned by editing constants, and the synthesis code is pure and unit-testable.
2. **Event-driven.** Gameplay systems write an `SfxEvent`; a single system plays it. This mirrors the existing `VfxEvent` bus (`src/vfx/mod.rs:14`) so the module reads as native to the codebase.
3. **Fully spatial.** Every sound emits from its source's world position with distance attenuation and panning, so players can hear where enemies are.

Non-goals are listed in *Constraints and Non-Goals* below.

### Why synthesized rather than sampled

The alternative — shipping `.ogg` files — was considered and rejected for this pass. Synthesis keeps the whole audio layer in version-controlled source, makes every sound deterministic and testable without an audio backend, and suits the game's blocky, stylized art direction. It costs fidelity: these are programmer-art sounds.

### Audio format: raw PCM, not WAV

**The obvious approach does not work.** `bevy_audio::AudioSource` is `{ bytes: Arc<[u8]> }` and decodes through rodio at playback with an unconditional unwrap:

```rust
// bevy_audio-0.18.1/src/audio_source.rs:101
fn decoder(&self) -> Self::Decoder {
    rodio::Decoder::new(Cursor::new(self.clone())).unwrap()
}
```

Bevy 0.18's default `audio` feature enables **vorbis only**; `wav` is a separate, non-default feature. The lockfile confirms rodio 0.20.1 is built with just `cpal` and `lewton` (`Cargo.lock:5041`) — `hound`, rodio's WAV backend, is absent. Handing it WAV bytes would return `UnrecognizedFormat` and **panic the audio thread on the first sound played**. Worse, that panic sits behind a device check (`audio_output.rs:117` returns early with no output stream), so headless CI would never catch it.

Two ways out. Adding `features = ["wav"]` to Bevy would work but pulls in `hound` and forces a pointless encode-then-decode round trip. Instead, this RFC registers a **custom raw-sample asset**, which `bevy_audio` explicitly supports via the `Decodable` trait and `AddAudioSource` (`audio_source.rs:82`, `:108`):

```rust
#[derive(Asset, TypePath)]
pub struct PcmAudio {
    pub samples: Arc<[f32]>,
    pub sample_rate: u32,
}

pub struct PcmDecoder { samples: Arc<[f32]>, pos: usize, sample_rate: u32 }

impl Iterator for PcmDecoder { type Item = f32; /* yields samples then None */ }
impl Source for PcmDecoder { /* 1 channel, sample_rate, total_duration */ }

impl Decodable for PcmAudio {
    type DecoderItem = f32;
    type Decoder = PcmDecoder;
    fn decoder(&self) -> PcmDecoder { /* ... */ }
}
```

Registered once with `app.add_audio_source::<PcmAudio>()`, then played as `AudioPlayer::<PcmAudio>(handle)`.

This needs **no new dependency**: `bevy_audio` re-exports the required rodio items at `lib.rs:55` (`pub use rodio::{cpal::Sample as CpalSample, source::Source, Sample}`), reachable as `bevy::audio::Source`. It also removes the encoder entirely — synthesis produces `Vec<f32>` and stops there.

> **Implementation note.** rodio 0.20 names the frame-length method `current_frame_len`; it was renamed `current_span_len` in 0.21. Implement against the vendored 0.20.1 signature and let the compiler confirm.

Swapping in real sampled audio later remains easy but is no longer free: it means going back to `AudioSource` (and, for `.wav`, the `wav` feature). `.ogg` works out of the box.

### Why no `rand` dependency

`rand` appears in `Cargo.lock` only as a transitive dependency and is not available to this crate. Rather than adding it, `synth.rs` carries a small PCG generator. This is not merely dependency avoidance: an explicitly seeded generator makes synthesis reproducible, which is what allows the unit tests below to assert on output.

---

## Architecture — new module `src/audio/`

```
src/audio/
  mod.rs        SfxPlugin, SfxEvent / SfxKind, SfxAssets, PcmAudio + Decodable,
                setup_sfx_assets, play_sfx, damage_to_sfx, death_to_sfx, sync_volume
  synth.rs      Bevy-free synthesis: PCG, DSP primitives, per-sound generators
  footsteps.rs  Footsteps component, advance_stride, cadence system
```

The plugin is named `SfxPlugin`, not `AudioPlugin`, to avoid colliding with Bevy's own `AudioPlugin` from `DefaultPlugins`. It registers in `src/main.rs` alongside `VfxPlugin`.

Boundaries:

- `synth.rs` depends on nothing but `std`. It converts parameters to `Vec<f32>`. It can be tested with `cargo test` and no `App`, no audio device, no asset server.
- `mod.rs` owns every decision about *when* and *how loud*, and owns the `PcmAudio` asset type.
- `footsteps.rs` owns cadence only. It decides *when a foot lands* and writes an event; it knows nothing about how a footstep sounds.

Gameplay modules (`weapons`, `ai`, `player`) gain only `MessageWriter<SfxEvent>` parameters and single-line writes. No gameplay module learns anything about audio.

---

## `synth.rs` — synthesis

### Primitives

| Function | Role |
|---|---|
| `Pcg32::new(seed)` / `next_u32` / `next_f32` | Deterministic noise source; `next_f32` returns [-1.0, 1.0) |
| `impl Default for Pcg32` | **Required** — `Local<Pcg32>` resolves through `FromWorld`, which is blanket-implemented only for `Default`. Uses a fixed non-zero seed; a zero-state PCG is degenerate |
| `env_exp(t, decay)` | Exponential decay envelope, 1.0 at t=0 |
| `env_attack(t, attack)` | Short linear attack ramp, prevents click-on-start |
| `lowpass(samples, alpha)` | One-pole IIR filter, in place |
| `sine(t, freq)` | Sine oscillator |
| `sweep(t, duration, f0, f1)` | Linear-frequency sweep, used for the death tone |

`env_attack` exists for a specific reason: a buffer that begins at full amplitude produces an audible click on every playback, which is especially obvious on a rapid-fire weapon.

All generators clamp their output to [-1.0, 1.0] before returning, so a bad envelope constant produces quiet clipping rather than a wrapped-around scream.

Sample rate is 44100 throughout.

### Generators

Each is `fn(seed: u64) -> Vec<f32>`, composed from the primitives above.

| Generator | Duration | Recipe |
|---|---|---|
| `footstep` | ~110 ms | Lowpassed noise burst (alpha ~0.25) + 80 Hz sine thump, fast exponential decay |
| `land` | ~180 ms | As `footstep`, lower cutoff, longer decay, higher gain |
| `jump` | ~90 ms | 110 Hz thump with a short noise transient, no tail |
| `gunshot` | ~150 ms | Full-band noise transient (fast decay) + 120 Hz body + lowpassed tail |
| `dry_fire` | ~30 ms | Hard-decayed noise click, heavily lowpassed |
| `reload` | ~400 ms | Two `dry_fire`-like clicks at t=0 and t≈220 ms (magazine out, magazine in) |
| `impact` | ~90 ms | Dull lowpassed thud (alpha ~0.12), no high content |
| `headshot` | ~80 ms | ~1200 Hz sine blip, fast decay — deliberately tonal so it cannot be confused with `impact` |
| `hitmarker` | ~40 ms | ~2 kHz tick, the shooter's confirmation |
| `death` | ~500 ms | Descending sweep 400 Hz → 120 Hz |

`headshot` and `impact` are tonal-versus-noisy rather than merely louder-versus-quieter, because loudness differences are unreliable feedback in a firefight.

---

## Event bus (`mod.rs`)

```rust
#[derive(Message, Clone, Copy)]
pub struct SfxEvent {
    pub kind: SfxKind,
    pub position: Vec3,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SfxKind {
    Footstep, Land, Jump,
    Gunshot, DryFire, Reload,
    Impact, Headshot, Hitmarker,
    Death,
}
```

`SfxAssets` is a `Resource` holding one `Handle<PcmAudio>` per kind, with `fn handle(&self, kind: SfxKind) -> Handle<PcmAudio>` doing an exhaustive `match`. Exhaustiveness is the point: adding a variant to `SfxKind` fails to compile until a sound is wired for it.

`setup_sfx_assets` runs at `Startup`, calls each generator with a distinct fixed seed, wraps each `Vec<f32>` in `PcmAudio`, and adds them to `Assets<PcmAudio>`.

### Playback

```rust
fn play_sfx(
    mut reader: MessageReader<SfxEvent>,
    assets: Option<Res<SfxAssets>>,
    mut rng: Local<Pcg32>,
    mut commands: Commands,
)
```

Per event:

```rust
commands.spawn((
    AudioPlayer::<PcmAudio>(assets.handle(event.kind)),
    PlaybackSettings::DESPAWN
        .with_spatial(true)
        .with_volume(Volume::Linear(base_gain(event.kind)))
        .with_speed(1.0 + rng.next_f32() * jitter(event.kind)),
    Transform::from_translation(event.position),
));
```

- `PlaybackSettings::DESPAWN` retires each entity when its sound finishes, so there is **no cleanup system to write** and no leak.
- Playback-speed jitter breaks up repetition without extra buffers. With `next_f32` in [-1.0, 1.0), `1.0 + next_f32() * 0.08` spans [0.92, 1.08) — ±8%, the widest setting, used for footsteps. Tonal sounds like `headshot` get zero jitter, since detuning a confirmation cue undermines its recognizability.

`base_gain` and `jitter` are `match` tables at the top of `mod.rs`, grouped for tuning by ear.

The `Option<Res<SfxAssets>>` guard follows the existing convention in `spawn_vfx` (`src/vfx/mod.rs:72`): the system no-ops cleanly on any frame before `Startup` assets exist.

Audio entities deliberately do **not** get the `GameWorld` marker. `despawn_game_world` only runs `OnEnter(AppState::MainMenu)` (`src/game/mod.rs:194`), while `DESPAWN` already retires every sound within 500 ms — the marker would buy nothing and adds a second despawn path on the same entity.

### Volume

`master_volume` drives Bevy's `GlobalVolume` rather than being multiplied in at spawn time. Bevy already applies it to every sink (`audio_output.rs:292`: `sink.set_volume(settings.volume * global_volume.volume)`).

A small `sync_volume` system writes `GlobalVolume` from `GameSettings` when the resource changes (`if settings.is_changed()`). This is both less code than a per-spawn multiply and better behaved: dragging the slider affects sounds that are *already playing*, which a spawn-time multiply cannot do.

### Spatial configuration

Two settings must change from their defaults, or spatial audio will be actively broken rather than merely untuned.

**Attenuation scale.** rodio applies clamped inverse-square attenuation on raw scaled units (`rodio-0.20.1/src/source/spatial.rs:66`: `(1.0 / left_dist_sq).min(1.0)`), and `DefaultSpatialScale` defaults to `SpatialScale(Vec3::ONE)`. The game works in meters, so at default scale a sound 10 m away plays at gain 0.01 and one at 30 m at 0.001 — enemies would be inaudible past roughly 5–8 m, defeating the entire point of spatializing.

Set `SpatialScale::new(0.1)` via `DefaultPlugins.set(AudioPlugin { default_spatial_scale: .., ..default() })` in `src/main.rs:28`. At 0.1, sound is at full volume within 10 m, ~0.11 gain at 30 m and ~0.04 at 50 m — an audible, useful falloff across arena distances.

**Ear separation.** `SpatialListener::default()` is `SpatialListener::new(4.0)` (`audio.rs:180-186`) — a **four-metre** ear gap, which at meter scale exaggerates near-field panning grotesquely. Use `SpatialListener::new(0.2)`, roughly a human head width. Verify against the constructor whether the argument is the total gap or a per-ear offset and adjust accordingly.

Both values are starting points for the listening pass.

**Where the listener goes.** The camera is spawned as a child inside `spawn_player` (`src/player/controller.rs:132-135`), which runs at `OnEnter(AppState::InGame)` (`src/game/mod.rs:165`) — *not* at `Startup`. The `SpatialListener` is added at that spawn site, on the `PlayerCamera` entity, so panning follows where the player looks rather than where their body faces. Bevy plays audio in `PostUpdate` after `TransformSystems::Propagate` (`bevy_audio/src/lib.rs:86-89`), so the child camera's `GlobalTransform` is current when read.

### Spatialization of the player's own sounds

Every `SfxEvent` carries its emitter's world position, with no special case for the local player. Because the player's emitter position is within centimeters of the camera, their own gunfire and footsteps arrive centered and — given the clamp at gain 1.0 — unattenuated, as a consequence of the general rule. The shooter's `Hitmarker` likewise emits at the shooter's own position, so it too is centered. One code path covers both self and others.

---

## Hook points

| Sound | Site | Note |
|---|---|---|
| `Gunshot` (player) | `fire_hitscan` (`src/weapons/hitscan.rs:167`) | Beside the existing `MuzzleFlash` write, inside the `i == 0` pellet guard so one shot makes one bang |
| `Gunshot` (bot) | `bot_attack` (`src/ai/bot.rs:254`) | Beside the existing `ProjectileTrail` write; position is `bot_tf.translation + EYE_OFFSET` (`src/ai/bot.rs:235`) |
| `DryFire` | `fire_hitscan`, above the early return at `:126` | See below — the naive condition is unreachable |
| `Reload` | `tick_weapon` | On the transition into `reloading`, not every frame |
| `Impact` / `Headshot` / `Hitmarker` | New `damage_to_sfx`, `.after(apply_damage_system)` | Same shape as `damage_numbers::accumulate_damage` |
| `Death` | New `death_to_sfx` reading `DeathEvent` | See ordering constraint below |
| `Footstep` / `Jump` / `Land` | `footsteps.rs` | See below |

### `DryFire` needs a different trigger than "out of ammo"

The obvious condition — fire pressed while `ammo == 0` — **can never be true**. `tick_weapon` auto-reloads unconditionally the moment ammo hits zero (`src/weapons/hitscan.rs:79-83`):

```rust
let wants_reload = input.fire_reload || weapon.ammo == 0;
if wants_reload && weapon.ammo < weapon.max_ammo {
    weapon.reloading = true;
```

There is no frame in which `ammo == 0 && !reloading`. The useful feedback is therefore *"you are pressing fire during a reload"*: emit `DryFire` when `input.fire_primary` rises while `weapon.reloading`. A `Local<bool>` edge detector on `fire_primary` keeps it to one click per press rather than one per frame across a 1.5 s reload. This write must sit **above** `fire_hitscan`'s early return at `:126` (`if !input.fire_primary || !can_fire { return; }`), which otherwise bails before any hook is reached.

### Positions for damage and death events

Neither `DamageEvent` nor `DeathEvent` carries a position (`src/weapons/damage.rs:7`, `:15`) — `death_to_vfx` gets away with forwarding an `Entity`, but `SfxEvent` needs a `Vec3`. Both new systems therefore take a `Query<&GlobalTransform>` and look up the subject, skipping the event if the lookup fails.

`death_to_sfx` must be ordered `.before(ragdoll::handle_ragdoll)`: that system and respawn teardown run in the same `Update` set (`src/vfx/mod.rs:44-45`) and will have moved or removed the dying entity. Reading the transform first, then emitting a `Vec3`, is what makes the "playback never dangles" property real.

### `Hitmarker` and identifying the local player

`DamageEvent.source` is the shooter, not the projectile — `src/weapons/projectile.rs:128` and `:148` set `source: projectile.source`, which is the firing entity. A `Player` marker component exists (`src/player/controller.rs:31`), so `Query<(), With<Player>>::contains(event.source)` decides whether to emit a hitmarker.

### Ordering and deduplication in `damage_to_sfx`

`damage_to_sfx` runs `.after(apply_damage_system)` for the same reason `accumulate_damage` does: events consumed beforehand would report hits the health system later ignores (`Friendly`, `SpawnShield`).

It builds a `HashMap<Entity, bool>` (target → was-headshot) across the batch `MessageReader` yields, then emits one sound per target, preferring `Headshot` over `Impact` when both occur. Without this, a shotgun blast (`WeaponType::Shotgun`, `src/weapons/hitscan.rs:18`) stacks a dozen near-identical impacts at nearly the same position, which reads as distortion rather than as a hit.

**This only partly solves the problem, by design.** In this codebase every weapon — including `WeaponType::Hitscan` — spawns travelling `Projectile` entities rather than resolving instantly (`src/weapons/hitscan.rs:153-163`), so pellets from one shot can land on *different frames* and escape per-frame dedup. Accepting partial collapse is deliberate: a time-windowed dedup would need per-target state and a tunable window, which is not worth it before the listening pass shows whether residual stacking is actually audible. If it is, revisit then.

---

## Footsteps (`footsteps.rs`)

```rust
#[derive(Component, Default)]
pub struct Footsteps {
    pub distance_accum: f32,
    pub was_grounded: bool,
}
```

Added at the two existing spawn sites: `spawn_player` (`src/player/controller.rs:91`) and `spawn_bots` (`src/ai/bot.rs:29`), both of which run `OnEnter(AppState::InGame)`.

The cadence system queries `(&Transform, &LinearVelocity, Option<&Grounded>, Has<Sliding>, &mut Footsteps)` and each frame:

1. If `Sliding` is present, emit nothing. A slide is not a walk.
2. Read grounded as `grounded.map_or(true, |g| g.0)`.
3. Compute horizontal speed from the `x`/`z` components of `LinearVelocity`.
4. On a `was_grounded` false→true transition, emit `Land` and zero the accumulator; on true→false, emit `Jump`.
5. While grounded, call `advance_stride` and emit one `Footstep` per step it reports.

The player has `LinearVelocity` implicitly, via avian's `RigidBody::Dynamic` required components (`src/player/controller.rs:85`); it is already queried mutably at `:254` and `:339`.

### The pure core

```rust
fn advance_stride(accum: f32, speed: f32, dt: f32) -> (f32, u32)
```

Returns the new accumulator and **how many strides were crossed**. Below `MIN_STEP_SPEED` (~0.5 m/s) it accumulates nothing and reports zero; otherwise it adds `speed * dt` and, while the accumulator exceeds `STRIDE_LENGTH` (~2.0 m), subtracts a stride and counts one.

Returning a count rather than a `bool` matters: one long frame can span more than one stride, and a `bool` would silently drop the extra — which is exactly what the "small `dt` steps equal one large one" test is meant to catch.

Grounded and sliding state stay in the system rather than in this signature. That split is deliberate: `advance_stride` is the part with arithmetic worth testing, while the transitions are single `if`s over component state that a test would only restate.

**Why distance rather than a timer.** Accumulating distance makes cadence track speed automatically: sprinting produces faster steps and walking slower ones with no sprint-aware branch and no second timer. It also keeps step spacing physically consistent, which is what makes footsteps useful for judging an opponent's distance. Subtracting `STRIDE_LENGTH` rather than zeroing preserves the remainder, so cadence does not drift at high frame rates.

The `MIN_STEP_SPEED` floor exists so that physics jitter against a wall does not accumulate into phantom steps.

**Bots.** Bots have `LinearVelocity` but no `Grounded` component — the only `Grounded` in the codebase is on the player (`src/player/controller.rs:44`). `Option<&Grounded>` defaulting to `true` handles this: bots are kept on the ground by their mover and do not jump, so they produce footsteps and never spurious `Jump`/`Land`. `Sliding` is a genuine insert/remove component (inserted `src/player/controller.rs:296`, removed `:237` and `:325`), so `Has<Sliding>` is sound.

---

## Error handling & edge cases

| Case | Behavior |
|---|---|
| `SfxAssets` not yet inserted | `play_sfx` returns early; events are dropped, not queued |
| Dying entity's transform unavailable | `death_to_sfx` / `damage_to_sfx` skip the event rather than emitting at the origin |
| `master_volume == 0.0` | `GlobalVolume` goes to zero; sounds still spawn and despawn normally |
| Shotgun pellets | Collapsed per target per frame; cross-frame stacking accepted (see above) |
| Rapid fire outpacing sound duration | Overlapping playback is correct and desirable; `DESPAWN` cleans each up independently |
| Headless / no audio device | `audio_output.rs:117` returns early with no output stream, so systems run and tests are unaffected |

---

## Testing

The project's convention is inline `#[cfg(test)] mod tests` (e.g. `src/ai/bot.rs:263`, `src/settings/mod.rs:95`); there is no `tests/` directory. Some existing tests do build an `App` (`src/map/builders.rs:142`), so a Bevy-free module is the exception here, not the house style — which is precisely the point of isolating `synth.rs`.

### Unit tests in `synth.rs` (no Bevy, no audio device)

1. **Length** — sample count equals `duration * sample_rate` within one sample, for every generator.
2. **No clipping** — every generator's output lies within [-1.0, 1.0].
3. **Non-silence** — every generator produces at least one sample above a small threshold, catching an envelope that decays to nothing.
4. **Determinism** — the same seed yields an identical buffer.
5. **Seed sensitivity** — different seeds yield different output for the noise-based generators.
6. **No start click** — the first few samples are near zero, verifying `env_attack` is applied.
7. **PCG range** — `next_f32` stays within [-1.0, 1.0) across many draws and is not constant.
8. **PCG default** — `Pcg32::default()` is non-degenerate: it does not yield a constant stream.

### Unit tests for `PcmDecoder`

Worth testing directly, because a wrong `Source` implementation is silent-or-garbled at runtime with no compile error:

1. The decoder yields exactly the source samples, in order, then `None`.
2. It reports 1 channel and the asset's sample rate.
3. `total_duration` matches `samples.len() / sample_rate`.

### Unit tests for `advance_stride`

1. Walking at a known speed for a known duration produces the expected step count.
2. Sprinting produces proportionally more steps over the same duration.
3. Speed below `MIN_STEP_SPEED` produces none.
4. Remainder carries: many small `dt` calls produce the same total as one large `dt` spanning the same distance, including when that large `dt` spans more than one stride.

### Manual verification

Synthesized audio cannot be meaningfully asserted on for quality, so a listening pass is part of the work: fire, hold fire during a reload, walk, sprint, jump, land, hit a bot in the body and the head, kill one, and let a bot approach from behind to confirm the sound arrives from the correct side and grows as it nears. Verify the slider attenuates *while a sound is playing* and that 0.0 is silent.

Because the WAV/codec failure mode described above panics only when an output stream exists, **the audio path must be exercised on a real device at least once** before this is considered done. Passing tests do not cover it.

---

## Constraints and Non-Goals

- **No VFX changes.** The disabled `MuzzleFlash` and `ProjectileTrail` stubs (`src/vfx/mod.rs:76-81`) stay disabled. This RFC is audio only.
- **No ability sounds.** Biotic Field, Tactical Visor, mines, dash and Thermal Sight are out of scope.
- **No slide scrape, no ambience, no music, no voice lines.**
- **No per-hero or per-weapon sound variation.** One `Gunshot` for every weapon in this pass.
- **No surface-dependent footsteps.** The map has no material metadata to key off.
- **No sound occlusion.** Walls do not muffle; only distance attenuates.
- **No audio settings beyond the existing master volume.** No separate SFX/music buses.
- **No time-windowed impact dedup.** Per-frame only; revisit if the listening pass shows it matters.

The gain, jitter, spatial-scale, ear-separation and stride constants are all first guesses, expected to change during the manual listening pass.
