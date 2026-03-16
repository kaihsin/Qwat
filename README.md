# Qwat

A 3D first-person hero shooter built with [Bevy](https://bevyengine.org/) 0.18.

## Status

Early development. Core movement and combat are implemented. Multiplayer is planned.

## Controls

| Key | Action |
|---|---|
| WASD | Move |
| Mouse | Look |
| Left Click | Fire |
| R | Reload |
| E | Ability (Biotic Field) |
| Shift | Ability (Sprint) |
| Q | Ultimate (Tactical Visor) |
| Escape | Pause |
| Super (Win/Cmd) | Toggle cursor lock |
| Tab | Scoreboard |

## Running

```
cargo run
```

Requires a Vulkan-capable GPU.

Settings are saved to `%APPDATA%\qwat\settings.ron` on Windows.

## Tech Stack

| Crate | Role |
|---|---|
| `bevy` 0.18 | Engine |
| `avian3d` 0.5 | Physics |
| `bevy_egui` 0.39 | UI / HUD |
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
| 006 | Key Bindings | Draft |
| 007 | Multiplayer (lightyear) | Draft |
| 008 | Polish & Content | Draft |
