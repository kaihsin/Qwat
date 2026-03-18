---
title: Polish & Content
status: Draft
---

# RFC 006 — Polish & Content

## Motivation

The game is mechanically complete after Phase 5. This phase makes it worth playing: more heroes, more maps, audio, VFX, settings, and a performance pass. It also validates that the hero system and map system scale beyond their initial single instances.

## Design

### Affected modules
- `src/heroes/roster/` — additional hero files
- `src/map/` — additional map files + GLTF loader
- `src/audio/mod.rs` — new module: `AudioPlugin`, sound events
- `src/vfx/mod.rs` — new module: particle effects, muzzle flash, impact
- `src/ui/mod.rs` — main menu, settings screen
- `src/ui/menus.rs` — hero select polish, end screen

### Heroes (target: 3–5 total)
Archetypes to cover: damage, tank, support. Each defined in `assets/heroes/<slug>.hero.ron`.

Candidates:
| Hero | Archetype | Unique mechanic |
|---|---|---|
| Soldier (existing) | Damage | Hitscan rifle, biotic field |
| Ironwall (existing) | Tank | Barrier, charge, rally |
| Medic | Support | Heal beam (secondary), revive (E), mass rez (Q) |
| Blaze | Damage | Flamethrower (short range AoE), rocket jump (Shift) |
| Phantom | Flanker | Invisibility (Shift), backstab multiplier, teleport (Q) |

### Maps (target: 2–3 total)
- Load maps from GLTF (`assets/maps/<name>.glb`) via the map manifest
- Implement `src/map/loader.rs` GLTF loader using Bevy's asset server
- `SpawnPoint` and collision layers defined via GLTF object names / custom properties
- Map candidates: arena (existing), escort corridor (Payload mode), control room (Control Point)

### Audio (`src/audio/mod.rs`)
- `bevy_audio` (built into bevy) for 3D positional sound
- Sound events: `PlaySoundEvent { clip: SoundClip, position: Option<Vec3> }`
- Clips: footsteps, gunshot, reload, hit impact, ability activation, death, UI clicks
- Per-category volume settings (master, SFX, music)

### VFX (`src/vfx/mod.rs`)
- Muzzle flash: spawn a brief `PointLight` + `Mesh3d` quad at weapon origin, despawn after 1 frame
- Projectile trail: `bevy_hanabi` or manual quad billboard chain
- Hit impact: small burst of `Mesh3d` quads on `DamageEvent` at hit position
- Ability VFX: per-ability particle systems (biotic field glow, tactical visor outline)
- Death: ragdoll or dissolve shader on `DeathEvent`

### Main menu
- Background scene: animated arena with ambient movement
- Buttons: Play, Settings, Quit
- Play → hero select → match

### Settings screen
- Mouse sensitivity (writes to `MouseSettings` resource)
- FOV (writes to `Camera3d` component on `PlayerCamera`)
- Keybind remapping (writes to a `KeyBindings` resource, read by `gather_input`)
- Resolution / fullscreen toggle
- Volume sliders per category

### Kill feed & damage numbers
- Kill feed: last 5 kills shown top-right, fade after 5s
- Floating damage numbers: spawn a `Text2d` entity at hit position, float upward, fade out

### Performance pass
- Profile with `bevy_diagnostic` + frame time overlay
- Target: stable 60 FPS with 10 players + bots on mid-range hardware
- Likely hotspots: physics queries, egui draw calls, particle count
- Cull distant VFX, LOD on map geometry if needed

## Alternatives

### A — Use an existing particle system crate (`bevy_hanabi`)
Full GPU particle system. Included as optional — muzzle flash and basic impacts can be done with transform-animated meshes first; `bevy_hanabi` added if visual budget allows.

### B — Procedural maps only
No GLTF. Rejected — GLTF enables designer-friendly tooling and realistic environment art in the future.

## Unresolved Questions

- What art assets are available? Placeholder geo vs purchased packs vs original?
- Is `bevy_hanabi` compatible with bevy 0.18?
- Should hero unlocking / selection restrictions be added (e.g. one of each hero per team)?

## Implementation Slices

1. GLTF map loader + `SpawnPoint` extraction from scene
2. Second map (escort or control point layout)
3. Audio plugin + footstep + gunshot sounds
4. Muzzle flash + hit impact VFX
5. Medic hero (tests support archetype + heal beam)
6. Main menu + settings screen
7. Keybind remapping
8. Kill feed + floating damage numbers
9. Phantom or Blaze hero (tests flanker/damage archetype variety)
10. Performance profiling + optimization pass
