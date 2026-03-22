# Qwat

A 3D first-person hero shooter built with [Bevy](https://bevyengine.org/) 0.18.

## Status

Active development. Core gameplay loop is complete: three playable heroes, bot opponents, full map, damage numbers, headshot system, particle VFX, and a working singleplayer session.

## Heroes

| Hero | Role | Primary | E Ability | Q Ultimate |
|---|---|---|---|---|
| Soldier | Assault | Assault rifle | Biotic Field (heal aura) | Tactical Visor (rapid fire) |
| Breacher | Tank | Pump shotgun | Proximity Mine | Kinetic Charge (dash) |
| Phantom | Sniper | Bolt-action rifle | Decoy | Thermal Sight (wallhack) |

Shift is Sprint for all heroes.

## Controls

| Key | Action |
|---|---|
| WASD | Move |
| Mouse | Look |
| Left Click | Fire |
| Right Click | ADS (Phantom only) |
| R | Reload |
| E | Ability |
| Shift | Sprint |
| Q | Ultimate |
| Escape | Pause |
| Super (Win/Cmd) | Toggle cursor lock |
| Tab | Scoreboard |

## Running

```
cargo run
```

Requires a Vulkan-capable GPU. Settings are saved to `%APPDATA%\qwat\settings.ron` on Windows.

## Tech Stack

| Crate | Role |
|---|---|
| `bevy` 0.18 | Engine |
| `avian3d` 0.5 | Physics |
| `bevy_egui` 0.39 | UI / HUD |
| `bevy_hanabi` | Particle VFX |
| `ron` 0.9 | Config serialization |
| `dirs` 6 | Platform config paths |

## Roadmap

See [rfcs/000-overview.md](rfcs/000-overview.md) for the full phase index.

| RFC | Phase | Status |
|---|---|---|
| 001 | Foundation — first-person movement | Implemented |
| 002 | Combat Core — shooting & damage | Implemented |
| 003 | Hero System — abilities & selection | Implemented |
| 004 | Bots & Singleplayer Loop | Implemented |
| 005 | Landing Page & Settings | Implemented |
| 006 | Key Bindings | Implemented |
| 007 | Multi-Hero Roster | Implemented |
| 008 | VFX Foundation | Implemented |
| 009 | Ability VFX | Implemented |
| 010 | Bullet VFX & Headshot System | Implemented |
| 011 | VFX Movement & Damage Numbers | Implemented |
| — | Multiplayer (lightyear) | Planned |
| — | Polish & Content | Planned |
