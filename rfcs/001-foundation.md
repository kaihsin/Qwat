---
title: Foundation — First-Person Movement
status: Implemented
---

# RFC 001 — Foundation

## Motivation

Before any game mechanics can exist, a player needs to inhabit the world. This phase establishes the core loop that all future systems build on: a player entity that moves through a 3D space in first person, with input abstracted in a way that is ready for multiplayer from day one.

Without a solid `InputState` abstraction and fixed-timestep physics here, every subsequent phase would need retrofitting.

## Design

### Affected modules
- `src/main.rs` — app setup, plugin registration, fixed timestep
- `src/player/input.rs` — `InputState`, `MouseSettings`, `gather_input`
- `src/player/controller.rs` — `Player`, `Grounded`, `spawn_player`, `move_player`, `update_player_yaw`, `update_grounded`
- `src/player/camera.rs` — `PlayerCamera`, `update_camera_pitch`
- `src/player/mod.rs` — `PlayerPlugin`, cursor lock
- `src/map/mod.rs` — `MapPlugin`, test arena geometry, lighting

### Physics setup
- `PhysicsPlugins::default()` from `avian3d 0.5`
- Fixed timestep via `Time::<Fixed>::from_hz(64.0)`
- Movement systems run in `FixedUpdate` before `PhysicsSystems::StepSimulation`

### Player entity
- `RigidBody::Dynamic` + `Collider::capsule(0.4, 1.0)` + `LockedAxes::ROTATION_LOCKED`
- Yaw rotation on the player body; pitch on the `PlayerCamera` child entity
- Downward `ShapeCaster` (sphere radius 0.35, distance 0.15) for ground detection
- Movement sets `LinearVelocity` directly; vertical component preserved for gravity

### InputState
```rust
pub struct InputState {
    pub move_dir: Vec2,     // WASD, normalized
    pub yaw_delta: f32,     // mouse X
    pub pitch_delta: f32,   // mouse Y
    pub jump: bool,
    pub sprint: bool,
    pub fire_primary: bool,
    pub fire_secondary: bool,
}
```
Mouse motion read from `AccumulatedMouseMotion` (bevy 0.18 resource — sums all deltas per frame).

### Test map
- Static flat ground: `Collider::half_space(Vec3::Y)`
- 5 static cover boxes with `Collider::cuboid`
- `DirectionalLight` + `AmbientLight` entity (bevy 0.18: `AmbientLight` is a component, not a resource)

### HUD
- Crosshair rendered via `bevy_egui 0.39` overlay
- `EguiContexts::ctx_mut()` returns `Result` in 0.39 — handled with `let Ok(ctx) = ... else { return }`

### bevy 0.18 API notes
- `CursorOptions` is a required component of `Window`, queried separately
- `get_single_mut()` removed — use `single_mut()`
- `PhysicsSet` renamed to `PhysicsSystems`

## Alternatives

### A — Use `bevy_rapier3d` instead of `avian3d`
Rapier is more mature and has more examples. Rejected because avian3d has a more idiomatic Bevy ECS API and is the direction the ecosystem is moving.

### B — Use a dedicated FPS controller crate
`bevy_fps_controller` or similar. Rejected because these don't have bevy 0.18 support and would hide the physics integration we need full control over.

## Unresolved Questions

- None — phase is complete.

## Implementation Slices

All tasks completed:
- [x] `Cargo.toml` with `avian3d 0.5`, `bevy_egui 0.39`, `serde 1`
- [x] Fixed 64Hz physics timestep
- [x] Module scaffold: `player`, `weapons`, `heroes`, `map`, `ui`
- [x] `InputState` resource + `gather_input` system
- [x] First-person camera (yaw on body, pitch on child)
- [x] Character controller: walk, sprint, jump, air control
- [x] Test map: flat ground + cover boxes + lighting
- [x] Crosshair HUD
