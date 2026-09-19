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

---

## Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add procedurally-synthesized footstep, weapon and damage sound effects, played spatially through a central `SfxEvent` bus.

**Architecture:** A Bevy-free `synth.rs` generates `Vec<f32>` sample buffers at startup. These become `PcmAudio` assets, a custom `Decodable` type that feeds rodio raw samples with no encoding step. Gameplay systems write `SfxEvent { kind, position }`; one `play_sfx` system spawns spatial `AudioPlayer` entities that despawn themselves.

**Tech Stack:** Rust (edition 2024), Bevy 0.18 (`bevy_audio` + re-exported rodio 0.20.1), avian3d 0.5.

**Verification commands:**
- Tests: `cargo test --bin game audio`
- Full check: `cargo check`
- Run: `cargo run`

---

### Refinements vs. the design above

Two details settled while writing the plan:

1. `PcmDecoder::current_frame_len` returns `Some(remaining)` rather than `None`. rodio treats `None` as "unknown", which is correct for a stream but needlessly pessimistic for a fixed buffer.
2. Generators call a shared `finish()` helper that applies the attack ramp and clamps to [-1, 1], so no generator can forget either. This is what makes the "no clipping" and "no start click" tests hold by construction rather than by vigilance.

### File map

| File | Responsibility |
|---|---|
| `src/audio/synth.rs` (new) | `Pcg32`, DSP primitives, 10 generators. No Bevy. |
| `src/audio/pcm.rs` (new) | `PcmAudio` asset + `PcmDecoder` + `Decodable` impl |
| `src/audio/mod.rs` (new) | `SfxPlugin`, `SfxEvent`/`SfxKind`, `SfxAssets`, `play_sfx`, `sync_volume`, `damage_to_sfx`, `death_to_sfx` |
| `src/audio/footsteps.rs` (new) | `Footsteps`, `advance_stride`, `tick_footsteps` |
| `src/main.rs` | Register `mod audio`, `SfxPlugin`, and the spatial scale on `AudioPlugin` |
| `src/player/controller.rs` | `Footsteps` on player; `SpatialListener` on camera child |
| `src/ai/bot.rs` | `Footsteps` on bots; `Gunshot` on bot fire |
| `src/weapons/hitscan.rs` | `Gunshot`, `DryFire`, `Reload` writes |

`pcm.rs` is split from `mod.rs` because the `Decodable`/`Source` implementation is a self-contained adapter with its own tests, and `mod.rs` is already carrying the plugin, the event bus and four systems.

---

## Chunk 1 — Synthesis core (no Bevy)

### Task 1: Deterministic RNG

**Files:**
- Create: `src/audio/synth.rs`
- Create: `src/audio/mod.rs` (module declaration only, for now)
- Modify: `src/main.rs`

- [x] **Step 1: Write the failing tests**

Create `src/audio/synth.rs` containing only this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_f32_stays_in_range() {
        let mut rng = Pcg32::new(1);
        for _ in 0..10_000 {
            let v = rng.next_f32();
            assert!((-1.0..1.0).contains(&v), "out of range: {v}");
        }
    }

    #[test]
    fn next_f32_is_not_constant() {
        let mut rng = Pcg32::new(1);
        let first = rng.next_f32();
        assert!((0..100).any(|_| rng.next_f32() != first));
    }

    #[test]
    fn same_seed_same_stream() {
        let (mut a, mut b) = (Pcg32::new(42), Pcg32::new(42));
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn different_seeds_diverge() {
        let (mut a, mut b) = (Pcg32::new(1), Pcg32::new(2));
        assert!((0..100).any(|_| a.next_u32() != b.next_u32()));
    }

    /// `Local<Pcg32>` resolves through `FromWorld`, which requires `Default`.
    /// A degenerate default (all-zero state) would make every sound identical.
    #[test]
    fn default_is_not_degenerate() {
        let mut rng = Pcg32::default();
        let first = rng.next_u32();
        assert!((0..100).any(|_| rng.next_u32() != first));
    }
}
```

Create `src/audio/mod.rs`:

```rust
pub mod synth;
```

Add to `src/main.rs` beside the other `mod` declarations (after `mod ai;`):

```rust
mod audio;
```

- [x] **Step 2: Run the tests to verify they fail**

Run: `cargo test --bin game audio::synth`
Expected: FAIL to compile — `cannot find type Pcg32 in this scope`.

- [x] **Step 3: Implement `Pcg32`**

Prepend to `src/audio/synth.rs`, above the test module:

```rust
//! Procedural sound synthesis. Deliberately free of Bevy: this module turns
//! parameters into `Vec<f32>` sample buffers and nothing else, so it can be
//! tested with no `App`, no asset server and no audio device.

/// Sample rate for every generated buffer.
pub const SAMPLE_RATE: u32 = 44_100;

/// Small PCG-XSH-RR generator.
///
/// Hand-rolled rather than pulling in `rand` (which is only a transitive
/// dependency here). Being explicitly seeded is the point: it makes synthesis
/// reproducible, which is what lets the tests assert on generator output.
pub struct Pcg32 {
    state: u64,
    inc: u64,
}

const PCG_MULT: u64 = 6_364_136_223_846_793_005;

impl Pcg32 {
    pub fn new(seed: u64) -> Self {
        let mut rng = Self { state: 0, inc: (seed << 1) | 1 };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(PCG_MULT).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// Uniform in [-1.0, 1.0).
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32 / 4_294_967_296.0) * 2.0 - 1.0
    }
}

impl Default for Pcg32 {
    /// Required by `Local<Pcg32>`: `Local<T>` needs `T: FromWorld`, which is
    /// blanket-implemented only for `T: Default`. The seed is arbitrary but
    /// must be non-zero — a zero-state PCG never leaves zero.
    fn default() -> Self {
        Self::new(0x853c_49e6_748f_ea9b)
    }
}
```

- [x] **Step 4: Run the tests to verify they pass**

Run: `cargo test --bin game audio::synth`
Expected: PASS, 5 tests.

- [x] **Step 5: Commit**

```bash
git add src/audio/ src/main.rs
git commit -m "feat(audio): deterministic PCG for sound synthesis"
```

---

### Task 2: DSP primitives

**Files:**
- Modify: `src/audio/synth.rs`

- [x] **Step 1: Write the failing tests**

Add to the `tests` module in `src/audio/synth.rs`:

```rust
#[test]
fn env_exp_starts_at_one_and_decays() {
    assert!((env_exp(0.0, 30.0) - 1.0).abs() < 1e-6);
    assert!(env_exp(0.1, 30.0) < env_exp(0.01, 30.0));
    assert!(env_exp(1.0, 30.0) < 0.01);
}

#[test]
fn env_attack_ramps_then_holds() {
    assert!(env_attack(0.0, 0.01) < 1e-6);
    assert!((env_attack(0.005, 0.01) - 0.5).abs() < 1e-3);
    assert!((env_attack(0.5, 0.01) - 1.0).abs() < 1e-6);
}

#[test]
fn lowpass_attenuates_alternating_signal() {
    // +1/-1 every sample is the highest representable frequency; a lowpass
    // must shrink it. Compare energy before and after.
    let mut buf: Vec<f32> = (0..1000).map(|i| if i % 2 == 0 { 1.0 } else { -1.0 }).collect();
    let before: f32 = buf.iter().map(|s| s * s).sum();
    lowpass(&mut buf, 0.1);
    let after: f32 = buf.iter().map(|s| s * s).sum();
    assert!(after < before * 0.5, "before {before}, after {after}");
}

#[test]
fn samples_for_matches_duration() {
    assert_eq!(samples_for(1.0), SAMPLE_RATE as usize);
    assert_eq!(samples_for(0.5), SAMPLE_RATE as usize / 2);
}

#[test]
fn finish_clamps_and_ramps() {
    let mut buf = vec![5.0_f32; samples_for(0.05)];
    finish(&mut buf);
    assert!(buf.iter().all(|s| (-1.0..=1.0).contains(s)), "not clamped");
    assert!(buf[0].abs() < 0.1, "no attack ramp: {}", buf[0]);
}
```

- [x] **Step 2: Run to verify failure**

Run: `cargo test --bin game audio::synth`
Expected: FAIL to compile — `cannot find function env_exp`.

- [x] **Step 3: Implement the primitives**

Add to `src/audio/synth.rs`, after `Pcg32`:

```rust
use core::f32::consts::TAU;

/// Length in samples of a buffer of `duration` seconds.
pub fn samples_for(duration: f32) -> usize {
    (duration * SAMPLE_RATE as f32) as usize
}

/// Exponential decay envelope: 1.0 at t = 0, approaching 0.
pub fn env_exp(t: f32, decay: f32) -> f32 {
    (-t * decay).exp()
}

/// Linear attack ramp over `attack` seconds, then 1.0.
///
/// Without this, a buffer that starts at full amplitude clicks audibly on
/// every playback — very obvious on a weapon firing 8 times a second.
pub fn env_attack(t: f32, attack: f32) -> f32 {
    if attack <= 0.0 { 1.0 } else { (t / attack).clamp(0.0, 1.0) }
}

pub fn sine(t: f32, freq: f32) -> f32 {
    (TAU * freq * t).sin()
}

/// Sine whose instantaneous frequency moves linearly from `f0` to `f1` across
/// `duration`. Phase is the integral of frequency, hence the t² term.
pub fn sweep(t: f32, duration: f32, f0: f32, f1: f32) -> f32 {
    let phase = TAU * (f0 * t + (f1 - f0) * t * t / (2.0 * duration));
    phase.sin()
}

/// One-pole IIR lowpass, in place. Smaller `alpha` = more filtering.
pub fn lowpass(samples: &mut [f32], alpha: f32) {
    let mut prev = 0.0;
    for s in samples.iter_mut() {
        prev += alpha * (*s - prev);
        *s = prev;
    }
}

/// Final pass every generator runs: apply the anti-click attack ramp and clamp.
///
/// Centralizing this is what makes the "no clipping" and "no start click"
/// tests hold by construction — a new generator cannot forget them.
pub fn finish(samples: &mut [f32]) {
    const ATTACK: f32 = 0.002;
    for (i, s) in samples.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        *s = (*s * env_attack(t, ATTACK)).clamp(-1.0, 1.0);
    }
}
```

- [x] **Step 4: Run to verify they pass**

Run: `cargo test --bin game audio::synth`
Expected: PASS, 10 tests.

- [x] **Step 5: Commit**

```bash
git add src/audio/synth.rs
git commit -m "feat(audio): DSP primitives for sound synthesis"
```

---

### Task 3: The ten generators

**Files:**
- Modify: `src/audio/synth.rs`

- [x] **Step 1: Write the failing tests**

Add to the `tests` module. Note the table-driven shape: every generator gets every invariant, so adding an eleventh sound cannot skip a check.

```rust
/// Every generator, paired with its expected duration in seconds.
fn all_generators() -> Vec<(&'static str, fn(u64) -> Vec<f32>, f32)> {
    // NB: `gen` is a reserved keyword in edition 2024 — the binding is `make`.
    vec![
        ("footstep", footstep as fn(u64) -> Vec<f32>, 0.11),
        ("land",      land,      0.18),
        ("jump",      jump,      0.09),
        ("gunshot",   gunshot,   0.15),
        ("dry_fire",  dry_fire,  0.03),
        ("reload",    reload,    0.40),
        ("impact",    impact,    0.09),
        ("headshot",  headshot,  0.08),
        ("hitmarker", hitmarker, 0.04),
        ("death",     death,     0.50),
    ]
}

#[test]
fn generators_have_expected_length() {
    for (name, make, dur) in all_generators() {
        let buf = make(7);
        let expected = samples_for(dur);
        assert!(
            (buf.len() as i64 - expected as i64).abs() <= 1,
            "{name}: got {} samples, expected ~{expected}", buf.len()
        );
    }
}

#[test]
fn generators_never_clip() {
    for (name, make, _) in all_generators() {
        for (i, s) in make(7).iter().enumerate() {
            assert!((-1.0..=1.0).contains(s), "{name} sample {i} = {s}");
        }
    }
}

#[test]
fn generators_are_not_silent() {
    for (name, make, _) in all_generators() {
        let peak = make(7).iter().fold(0.0_f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.05, "{name} is effectively silent (peak {peak})");
    }
}

#[test]
fn generators_do_not_start_with_a_click() {
    for (name, make, _) in all_generators() {
        assert!(make(7)[0].abs() < 0.05, "{name} starts at {}", make(7)[0]);
    }
}

#[test]
fn generators_are_deterministic() {
    for (name, make, _) in all_generators() {
        assert_eq!(make(7), make(7), "{name} is not deterministic");
    }
}

/// Only the noise-based generators depend on the seed; the purely tonal ones
/// (headshot, hitmarker, death) are identical by design, so they are excluded.
#[test]
fn noisy_generators_respond_to_seed() {
    let noisy: Vec<(&str, fn(u64) -> Vec<f32>)> = vec![
        ("footstep", footstep), ("land", land), ("jump", jump),
        ("gunshot", gunshot), ("dry_fire", dry_fire),
        ("reload", reload), ("impact", impact),
    ];
    for (name, make) in noisy {
        assert_ne!(make(1), make(2), "{name} ignores its seed");
    }
}
```

- [x] **Step 2: Run to verify failure**

Run: `cargo test --bin game audio::synth`
Expected: FAIL to compile — `cannot find function footstep`.

- [x] **Step 3: Implement the generators**

Add to `src/audio/synth.rs`. Every constant here is a first guess, to be retuned by ear in Task 12.

```rust
/// Fill a buffer with white noise in [-1, 1).
fn noise(n: usize, rng: &mut Pcg32) -> Vec<f32> {
    (0..n).map(|_| rng.next_f32()).collect()
}

/// A filtered noise burst with a low sine "body" under it — the shape shared
/// by footsteps, impacts and gunfire.
fn thump(
    seed: u64,
    duration: f32,
    cutoff: f32,
    decay: f32,
    body_freq: f32,
    noise_gain: f32,
    body_gain: f32,
) -> Vec<f32> {
    let mut rng = Pcg32::new(seed);
    let n = samples_for(duration);
    let mut out = noise(n, &mut rng);
    lowpass(&mut out, cutoff);

    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        *s = (*s * noise_gain + sine(t, body_freq) * body_gain) * env_exp(t, decay);
    }
    finish(&mut out);
    out
}

pub fn footstep(seed: u64) -> Vec<f32> {
    thump(seed, 0.11, 0.25, 38.0, 80.0, 0.75, 0.45)
}

pub fn land(seed: u64) -> Vec<f32> {
    thump(seed, 0.18, 0.18, 24.0, 65.0, 0.85, 0.65)
}

pub fn jump(seed: u64) -> Vec<f32> {
    thump(seed, 0.09, 0.30, 45.0, 110.0, 0.35, 0.55)
}

pub fn gunshot(seed: u64) -> Vec<f32> {
    // Full-band transient (no lowpass on the attack) over a short body.
    let mut rng = Pcg32::new(seed);
    let n = samples_for(0.15);
    let mut out = noise(n, &mut rng);

    // Tail only: filter a copy and blend it in after the transient.
    let mut tail = out.clone();
    lowpass(&mut tail, 0.08);

    for i in 0..n {
        let t = i as f32 / SAMPLE_RATE as f32;
        let transient = out[i] * env_exp(t, 60.0);
        let body = sine(t, 120.0) * env_exp(t, 30.0) * 0.6;
        let tail_v = tail[i] * env_exp(t, 12.0) * 0.35;
        out[i] = transient * 0.8 + body + tail_v;
    }
    finish(&mut out);
    out
}

pub fn dry_fire(seed: u64) -> Vec<f32> {
    thump(seed, 0.03, 0.12, 180.0, 220.0, 0.9, 0.2)
}

pub fn reload(seed: u64) -> Vec<f32> {
    // Two clicks: magazine out, magazine in.
    let n = samples_for(0.40);
    let mut out = vec![0.0; n];
    let click_a = dry_fire(seed);
    let click_b = dry_fire(seed.wrapping_add(1));
    let offset_b = samples_for(0.22);

    for (i, s) in click_a.iter().enumerate() {
        out[i] += *s;
    }
    for (i, s) in click_b.iter().enumerate() {
        if let Some(slot) = out.get_mut(offset_b + i) {
            *slot += *s * 0.85;
        }
    }
    finish(&mut out);
    out
}

pub fn impact(seed: u64) -> Vec<f32> {
    thump(seed, 0.09, 0.12, 50.0, 140.0, 0.6, 0.5)
}

/// Deliberately tonal, so it reads as a distinct event next to `impact`
/// rather than merely a louder one. Loudness is unreliable feedback mid-fight.
pub fn headshot(_seed: u64) -> Vec<f32> {
    let n = samples_for(0.08);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            sine(t, 1200.0) * env_exp(t, 45.0) * 0.8
        })
        .collect();
    finish(&mut out);
    out
}

pub fn hitmarker(_seed: u64) -> Vec<f32> {
    let n = samples_for(0.04);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            sine(t, 2000.0) * env_exp(t, 90.0) * 0.6
        })
        .collect();
    finish(&mut out);
    out
}

pub fn death(_seed: u64) -> Vec<f32> {
    let dur = 0.50;
    let n = samples_for(dur);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            sweep(t, dur, 400.0, 120.0) * env_exp(t, 6.0) * 0.7
        })
        .collect();
    finish(&mut out);
    out
}
```

- [x] **Step 4: Run to verify they pass**

Run: `cargo test --bin game audio::synth`
Expected: PASS, 16 tests.

If `generators_are_not_silent` fails for a sound, its `decay` is too aggressive for its duration — lower the decay rather than raising the gain, or the tail will clip.

- [x] **Step 5: Commit**

```bash
git add src/audio/synth.rs
git commit -m "feat(audio): ten procedural SFX generators"
```

---

## Chunk 2 — Playable assets

### Task 4: `PcmAudio` asset and decoder

This is the task that makes audio work at all. See *Audio format: raw PCM, not WAV* above for why `AudioSource` + WAV bytes would panic on the first sound played.

**Files:**
- Create: `src/audio/pcm.rs`
- Modify: `src/audio/mod.rs`

- [x] **Step 1: Write the failing tests**

Create `src/audio/pcm.rs` with only this test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::audio::{Decodable, Source};
    use std::sync::Arc;

    fn asset() -> PcmAudio {
        PcmAudio {
            samples: Arc::from(vec![0.0, 0.5, -0.5, 1.0].as_slice()),
            sample_rate: 44_100,
        }
    }

    #[test]
    fn decoder_yields_every_sample_in_order_then_stops() {
        let got: Vec<f32> = asset().decoder().collect();
        assert_eq!(got, vec![0.0, 0.5, -0.5, 1.0]);
    }

    #[test]
    fn decoder_reports_mono_and_correct_rate() {
        let d = asset().decoder();
        assert_eq!(d.channels(), 1);
        assert_eq!(d.sample_rate(), 44_100);
    }

    #[test]
    fn decoder_reports_total_duration() {
        let a = PcmAudio { samples: Arc::from(vec![0.0; 44_100].as_slice()), sample_rate: 44_100 };
        let secs = a.decoder().total_duration().expect("duration").as_secs_f32();
        assert!((secs - 1.0).abs() < 1e-3, "got {secs}s");
    }

    #[test]
    fn decoder_frame_len_counts_down() {
        let mut d = asset().decoder();
        assert_eq!(d.current_frame_len(), Some(4));
        d.next();
        assert_eq!(d.current_frame_len(), Some(3));
    }
}
```

Update `src/audio/mod.rs`:

```rust
pub mod pcm;
pub mod synth;
```

- [x] **Step 2: Run to verify failure**

Run: `cargo test --bin game audio::pcm`
Expected: FAIL to compile — `cannot find type PcmAudio`.

- [x] **Step 3: Implement the asset and decoder**

Prepend to `src/audio/pcm.rs`:

```rust
//! A raw-sample audio asset.
//!
//! Bevy's built-in `AudioSource` holds *encoded* bytes and decodes them through
//! rodio with an unconditional `.unwrap()` (`bevy_audio/src/audio_source.rs:101`).
//! Bevy 0.18's default `audio` feature enables vorbis only, so rodio is built
//! without `hound` and would reject WAV bytes — panicking the audio thread on
//! the first sound. Since synthesis produces samples anyway, encoding them just
//! to decode them again is wasted work: this type hands rodio the samples
//! directly via `Decodable`.
//!
//! No new dependency needed — `bevy_audio` re-exports the required rodio items
//! (`bevy_audio/src/lib.rs:55`).

use std::sync::Arc;
use std::time::Duration;

use bevy::asset::Asset;
use bevy::audio::{Decodable, Source};
use bevy::reflect::TypePath;

/// Mono f32 samples, ready to play.
#[derive(Asset, TypePath)]
pub struct PcmAudio {
    pub samples: Arc<[f32]>,
    pub sample_rate: u32,
}

impl PcmAudio {
    pub fn new(samples: Vec<f32>) -> Self {
        Self {
            samples: Arc::from(samples.as_slice()),
            sample_rate: crate::audio::synth::SAMPLE_RATE,
        }
    }
}

/// Cursor over a `PcmAudio`'s samples. Cheap to construct: the sample data is
/// shared via `Arc`, so each playback clones a pointer, not a buffer.
pub struct PcmDecoder {
    samples: Arc<[f32]>,
    pos: usize,
    sample_rate: u32,
}

impl Iterator for PcmDecoder {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let s = self.samples.get(self.pos).copied();
        if s.is_some() {
            self.pos += 1;
        }
        s
    }
}

impl Source for PcmDecoder {
    /// rodio 0.20 names this `current_frame_len` (renamed `current_span_len` in
    /// 0.21). `Some(remaining)` rather than `None`: the length is known exactly.
    fn current_frame_len(&self) -> Option<usize> {
        Some(self.samples.len().saturating_sub(self.pos))
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(
            self.samples.len() as f64 / self.sample_rate as f64,
        ))
    }
}

impl Decodable for PcmAudio {
    type DecoderItem = f32;
    type Decoder = PcmDecoder;

    fn decoder(&self) -> PcmDecoder {
        PcmDecoder {
            samples: self.samples.clone(),
            pos: 0,
            sample_rate: self.sample_rate,
        }
    }
}
```

- [x] **Step 4: Run to verify they pass**

Run: `cargo test --bin game audio::pcm`
Expected: PASS, 4 tests.

If `Source` complains about a missing or extra method, check the vendored trait and match it exactly:
`~/.cargo/registry/src/*/rodio-0.20.1/src/source/mod.rs`

- [x] **Step 5: Commit**

```bash
git add src/audio/
git commit -m "feat(audio): raw-PCM audio asset with rodio Decodable impl"
```

---

### Task 5: Event bus, assets and playback

**Files:**
- Modify: `src/audio/mod.rs`
- Modify: `src/main.rs`

- [x] **Step 1: Write `mod.rs`**

There is no unit test for this task: it is entirely Bevy wiring, and a test that spins up an `App` to assert "a system was registered" restates the code without checking anything. The real verification is Task 12's listening pass, plus `cargo check`.

Replace `src/audio/mod.rs` with:

```rust
//! Procedural sound effects.
//!
//! Gameplay systems write `SfxEvent`; `play_sfx` turns each one into a spatial,
//! self-despawning audio entity. Mirrors the `VfxEvent` bus in `src/vfx/mod.rs`.

pub mod footsteps;
pub mod pcm;
pub mod synth;

use bevy::audio::{AddAudioSource, GlobalVolume, SpatialListener, Volume};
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
    players: Query<(), With<crate::player::controller::Player>>,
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
        if players.contains(event.source) {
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
```

> **Note on the two player queries.** `damage_to_sfx` takes both `players` (a `With<Player>` filter used only for `contains`) and `player_tf` (the same filter, fetching `&GlobalTransform`). Bevy permits this — both are read-only — but if it complains, merge them into `player_tf` and use `player_tf.contains(event.source)`.

- [x] **Step 2: Register the plugin and set the spatial scale**

In `src/main.rs`, replace `.add_plugins(DefaultPlugins)` with:

```rust
        // Spatial audio attenuates by clamped inverse-square on *scaled* units
        // (rodio `spatial.rs:66`). The default scale of 1.0 with a world in
        // metres would put a sound 30 m away at gain 0.001 — inaudible. At 0.1,
        // sound is full within 10 m and still audible across the arena.
        .add_plugins(DefaultPlugins.set(bevy::audio::AudioPlugin {
            default_spatial_scale: bevy::audio::SpatialScale::new(0.1),
            ..default()
        }))
```

And register the plugin after `.add_plugins(vfx::VfxPlugin)`:

```rust
        .add_plugins(audio::SfxPlugin)
```

- [x] **Step 3: Add the listener to the camera**

In `src/player/controller.rs`, in the `.with_children(...)` block of `spawn_player` (around `:132`), add to the camera's component tuple:

```rust
                // Panning follows where the player looks, not where the body
                // faces — hence on the camera child, not the player root.
                // `SpatialListener::default()` is a *four-metre* ear gap
                // (`bevy_audio/src/audio.rs:182`), absurd at metre scale.
                SpatialListener::new(0.2),
```

Import it: `use bevy::audio::SpatialListener;`

Check whether `new()` takes the total gap or a per-ear offset and halve if needed; the listening pass will make an error here obvious as wildly exaggerated panning.

- [x] **Step 4: Verify it compiles**

Run: `cargo check`
Expected: clean, after replacing the stub described in the note above.

- [x] **Step 5: Commit**

```bash
git add src/audio/ src/main.rs src/player/controller.rs
git commit -m "feat(audio): SfxEvent bus, spatial playback and volume sync"
```

---

## Chunk 3 — Hooks

### Task 6: Footstep cadence

**Files:**
- Create: `src/audio/footsteps.rs`
- Modify: `src/player/controller.rs`, `src/ai/bot.rs`

- [x] **Step 1: Write the failing tests**

Create `src/audio/footsteps.rs` with only:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    /// Walking 10 m at 5 m/s with a 2 m stride is 5 steps.
    #[test]
    fn walking_produces_expected_step_count() {
        let (mut accum, mut steps) = (0.0, 0);
        for _ in 0..120 {
            let (a, s) = advance_stride(accum, 5.0, 2.0 / 120.0);
            accum = a;
            steps += s;
        }
        assert_eq!(steps, 5);
    }

    #[test]
    fn faster_movement_produces_more_steps() {
        let count = |speed: f32| {
            let (mut accum, mut steps) = (0.0, 0);
            for _ in 0..120 {
                let (a, s) = advance_stride(accum, speed, 1.0 / 120.0);
                accum = a;
                steps += s;
            }
            steps
        };
        assert!(count(9.0) > count(4.0));
    }

    #[test]
    fn creeping_below_the_floor_produces_nothing() {
        let (mut accum, mut steps) = (0.0, 0);
        for _ in 0..600 {
            let (a, s) = advance_stride(accum, MIN_STEP_SPEED - 0.1, 1.0 / 60.0);
            accum = a;
            steps += s;
        }
        assert_eq!(steps, 0);
    }

    /// A single long frame must not silently drop strides it spanned, and the
    /// remainder must carry, so cadence does not drift with frame rate.
    #[test]
    fn one_long_frame_equals_many_short_ones() {
        // 11 m, deliberately NOT a whole number of strides: summing 1100 small
        // floats lands a hair under the exact total, so a boundary-aligned
        // distance would make this knife-edge on rounding, not on the logic.
        let (_, big) = advance_stride(0.0, 10.0, 1.1);
        assert_eq!(big, 5, "long frame dropped strides");

        let (mut accum, mut small) = (0.0, 0);
        for _ in 0..1100 {
            let (a, s) = advance_stride(accum, 10.0, 0.001);
            accum = a;
            small += s;
        }
        assert_eq!(big, small, "frame rate changed the step count");
    }
}
```

- [x] **Step 2: Run to verify failure**

Run: `cargo test --bin game audio::footsteps`
Expected: FAIL to compile — `cannot find function advance_stride`.

- [x] **Step 3: Implement the pure core and the system**

Prepend to `src/audio/footsteps.rs`:

```rust
//! Footstep cadence for the player and bots.
//!
//! Decides *when* a foot lands and writes an `SfxEvent`. Knows nothing about
//! what a footstep sounds like.

use avian3d::prelude::LinearVelocity;
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;

use super::{SfxEvent, SfxKind};
use crate::player::controller::{Grounded, Sliding};

/// Metres between footfalls.
const STRIDE_LENGTH: f32 = 2.0;
/// Below this, movement does not count as walking. Exists so that physics
/// jitter against a wall cannot accumulate into phantom steps.
const MIN_STEP_SPEED: f32 = 0.5;

#[derive(Component, Default)]
pub struct Footsteps {
    pub distance_accum: f32,
    pub was_grounded: bool,
}

/// Advance the stride accumulator, returning the new value and how many
/// footfalls were crossed.
///
/// Distance-based rather than timed: cadence then tracks speed automatically,
/// so sprinting speeds the steps up and walking slows them down with no
/// sprint-aware branch. It also keeps step spacing physically consistent,
/// which is what makes footsteps useful for judging an opponent's distance.
///
/// Returns a count, not a bool: one long frame can span several strides, and a
/// bool would silently drop the extras.
pub fn advance_stride(accum: f32, speed: f32, dt: f32) -> (f32, u32) {
    if speed < MIN_STEP_SPEED {
        return (accum, 0);
    }
    let mut accum = accum + speed * dt;
    let mut steps = 0;
    while accum >= STRIDE_LENGTH {
        accum -= STRIDE_LENGTH; // subtract, not reset: the remainder carries
        steps += 1;
    }
    (accum, steps)
}

pub fn tick_footsteps(
    time: Res<Time>,
    mut query: Query<(
        &Transform,
        &LinearVelocity,
        Option<&Grounded>,
        Has<Sliding>,
        &mut Footsteps,
    )>,
    mut writer: MessageWriter<SfxEvent>,
) {
    let dt = time.delta_secs();

    for (transform, velocity, grounded, sliding, mut steps) in &mut query {
        let position = transform.translation;

        // Bots have no `Grounded` component — they are held on the ground by
        // their mover and never jump, so absent means grounded.
        let grounded = grounded.map_or(true, |g| g.0);

        if grounded != steps.was_grounded {
            let kind = if grounded { SfxKind::Land } else { SfxKind::Jump };
            if grounded {
                steps.distance_accum = 0.0;
            }
            writer.write(SfxEvent { kind, position });
            steps.was_grounded = grounded;
        }

        // A slide is not a walk.
        if sliding || !grounded {
            continue;
        }

        let speed = Vec2::new(velocity.x, velocity.z).length();
        let (accum, count) = advance_stride(steps.distance_accum, speed, dt);
        steps.distance_accum = accum;

        for _ in 0..count {
            writer.write(SfxEvent { kind: SfxKind::Footstep, position });
        }
    }
}
```

- [x] **Step 4: Run to verify they pass**

Run: `cargo test --bin game audio::footsteps`
Expected: PASS, 4 tests.

- [x] **Step 5: Attach the component at both spawn sites**

In `src/player/controller.rs`, in `spawn_player`'s first component tuple (beside `Grounded::default()`, around `:83`):

```rust
                crate::audio::footsteps::Footsteps::default(),
```

In `src/ai/bot.rs`, in `spawn_bots`'s first component tuple (beside `BotController { .. }`, around `:55`):

```rust
                    crate::audio::footsteps::Footsteps::default(),
```

- [x] **Step 6: Verify and commit**

Run: `cargo check`
Expected: clean.

```bash
git add src/audio/footsteps.rs src/player/controller.rs src/ai/bot.rs
git commit -m "feat(audio): distance-based footstep cadence for player and bots"
```

---

### Task 7: Weapon sounds

**Files:**
- Modify: `src/weapons/hitscan.rs`, `src/ai/bot.rs`

- [x] **Step 1: Player gunshot**

In `fire_hitscan`, add `mut sfx_writer: MessageWriter<crate::audio::SfxEvent>` to the signature, then beside the existing `MuzzleFlash` write at `:167` — **inside the `i == 0` pellet guard**, so one trigger pull makes one bang rather than one per pellet:

```rust
            sfx_writer.write(crate::audio::SfxEvent {
                kind: crate::audio::SfxKind::Gunshot,
                position: origin,
            });
```

- [x] **Step 2: Bot gunshot**

In `bot_attack` in `src/ai/bot.rs`, add the same writer parameter, then beside the existing `ProjectileTrail` write at `:254`:

```rust
        sfx_writer.write(crate::audio::SfxEvent {
            kind: crate::audio::SfxKind::Gunshot,
            position: eye,
        });
```

`eye` is already in scope from `:235`.

- [x] **Step 3: Reload**

In `tick_weapon` (`src/weapons/hitscan.rs:61`), add the writer parameter plus `player_tf: Query<&GlobalTransform, With<Player>>`. Inside the `if wants_reload && ...` block, after setting `reloading = true`:

```rust
        if let Ok(tf) = player_tf.single() {
            sfx_writer.write(crate::audio::SfxEvent {
                kind: crate::audio::SfxKind::Reload,
                position: tf.translation(),
            });
        }
```

This sits inside the `if`, so it fires on the transition into reloading, not every frame of it.

- [x] **Step 4: Dry fire**

The obvious trigger does not work. `tick_weapon` auto-reloads the instant ammo hits zero (`src/weapons/hitscan.rs:79-83`), so `ammo == 0 && !reloading` is never observable. The useful feedback is instead "you are pressing fire during a reload".

In `fire_hitscan`, **above** the early return at `:126` (`if !input.fire_primary || !can_fire { return; }`), add a `Local<bool>` edge detector so a held mouse button clicks once rather than every frame of a 1.5 s reload:

```rust
    // Rising edge only: a held fire button during a reload should click once.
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
```

Add `mut prev_fire: Local<bool>` to the signature. Note this must come after `weapon` is obtained from `player_query` but before the early return.

- [x] **Step 5: Verify and commit**

Run: `cargo check`
Expected: clean.

```bash
git add src/weapons/hitscan.rs src/ai/bot.rs
git commit -m "feat(audio): gunshot, reload and dry-fire sounds"
```

---

### Task 8: Verify the whole suite

- [x] **Step 1: Run every test**

Run: `cargo test`
Expected: PASS, including the ~24 new tests and all pre-existing ones.

- [x] **Step 2: Confirm nothing regressed**

Run: `cargo check`
Expected: no warnings introduced by this work.

---

## Chunk 4 — Listening pass

### Task 9: Manual verification on a real audio device

**This task is not optional and cannot be replaced by tests.** The WAV/codec failure described in the design panics only when an output stream exists, and `audio_output.rs:117` returns early without one — so a headless test run would pass even if playback were completely broken.

- [x] **Step 1: Run the game** — builds and starts cleanly; no audio panic. Listening steps below still pending.

Run: `cargo run`

- [ ] **Step 2: Work through the checklist**

Tick each; note anything that sounds wrong rather than fixing mid-pass.

- [ ] Firing produces one bang per shot, not one per pellet
- [ ] Rapid fire overlaps cleanly with no clicking or crackle
- [ ] Reload plays two distinct clicks, once per reload
- [ ] Holding fire during a reload clicks once, not continuously
- [ ] Walking produces evenly spaced footsteps
- [ ] Sprinting audibly speeds the cadence up
- [ ] Jumping and landing each play once, and sliding is silent
- [ ] Body hits and headshots are unmistakably different sounds
- [ ] A kill plays the descending death tone
- [ ] **A bot approaching from behind is audible, and grows louder as it nears**
- [ ] **That bot pans correctly left/right — and panning is not wildly exaggerated** (if it is, `SpatialListener::new` takes a per-ear offset; halve the argument)
- [ ] Moving the master volume slider attenuates *while a sound is playing*
- [ ] Setting the slider to 0.0 is fully silent

- [ ] **Step 3: Retune constants**

Every gain, jitter, spatial-scale, ear-separation and stride value in this plan is a first guess. Adjust in `base_gain`/`jitter` (`src/audio/mod.rs`), `SpatialScale::new` (`src/main.rs`), `SpatialListener::new` (`src/player/controller.rs`) and `STRIDE_LENGTH`/`MIN_STEP_SPEED` (`src/audio/footsteps.rs`).

The generator tests are invariant-based, not snapshot-based, so retuning inside the stated durations will not break them. Changing a *duration* requires updating the table in `all_generators()`.

- [ ] **Step 4: Commit the tuning**

```bash
git add -A
git commit -m "tune(audio): SFX gains, spatial scale and stride length by ear"
```
