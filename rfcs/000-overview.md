---
title: Qwat — Game Overview & Architecture
status: Implemented
---

# Qwat — 3D First-Person Hero Shooter

## Game Design

### Core Loop
1. Select a hero
2. Enter a match (arena/map)
3. Use movement, primary fire, and abilities to defeat opponents
4. Win condition depends on game mode

### Hero Structure
Each hero has:
- **Primary fire** — main weapon (hitscan or projectile)
- **Secondary fire** — alt-fire or ADS
- **Ability 1 (E)** — offensive or utility skill, short cooldown
- **Ability 2 (Shift)** — mobility or defensive skill
- **Ultimate (Q)** — high-impact ability, charges via damage dealt/received

### Game Modes
| Mode | Description |
|---|---|
| Deathmatch | Free-for-all elimination |
| Team Deathmatch | 5v5 elimination |
| Control Point | Capture and hold zones |
| Payload | Escort/stop the objective |

---

## Technical Stack

| Crate | Version | Role |
|---|---|---|
| `bevy` | 0.18 | Core engine |
| `avian3d` | 0.5 | Physics: collisions, character controller, projectiles |
| `bevy_egui` | 0.39 | HUD, menus, debug UI |
| `lightyear` | TBD | Multiplayer networking (Phase 5) |
| `serde` | 1 | Serialization for configs and network messages |

---

## Systems Design

### Player / Character
- `Player` component drives yaw; `PlayerCamera` child drives pitch
- Input abstracted via `InputState` resource — same struct used for local and network input
- `CharacterController` via avian3d: `RigidBody::Dynamic` + `LockedAxes::ROTATION_LOCKED`
- Ground detection via downward `ShapeCaster`

### Weapon
- `Weapon` component: fire rate, ammo, `WeaponType`
- **Hitscan**: raycast from camera via avian3d ray query
- **Projectile**: spawned entity with velocity, lifetime, hit logic
- `DamageEvent { target, amount, source }` decouples weapon type from damage application

### Ability
- `AbilitySet` component: 4 slots (primary, secondary, E, Shift, Q)
- `CooldownTimer` per slot
- `UltimateCharge` component fills on damage dealt/received

### Hero
- `HeroDefinition` — static data as Bevy `Asset`, loaded from `.ron`
- `HeroInstance` — runtime component (HP, cooldowns, ult charge)

### Health & Damage
- `Health { current, max }` on all damageable entities
- `DamageEvent` → `apply_damage_system` → `DeathEvent` on HP 0
- Supports: flat damage, shields, healing

### Map / Level
- Maps loaded from GLTF scenes
- `SpawnPoint` marker components for player/bot spawns
- `CollisionLayer` separates player, projectile, environment

### Bot / AI
- `BotController` FSM: Idle → Patrol → Chase → Attack → Retreat
- Bots produce `InputState` — identical path to networked players

### UI / HUD
- `bevy_egui` for all overlays and menus
- HUD reads directly from ECS queries — no shared mutable UI state

---

## Multiplayer Readiness

All singleplayer phases are designed so multiplayer (Phase 5) requires no simulation rewrites:

| Decision | Reason |
|---|---|
| `InputState` abstraction | Network input replaces local input without touching simulation |
| Fixed 64Hz physics timestep | Consistent across server and client |
| `DamageEvent` / `DeathEvent` | Serializable; can be sent over the wire |
| Hero data in `.ron` | Shared between client and server |
| No rendering in simulation systems | Server can run headless |

When `lightyear` is added (Phase 5):
- **Server**: authoritative headless simulation
- **Client**: sends `InputState`, receives `WorldSnapshot`, runs prediction + rollback

---

## Data Formats

### Hero Definition (`.ron`)
```ron
HeroDefinition(
    name: "Soldier",
    max_hp: 200.0,
    move_speed: 6.0,
    primary: HitscanWeapon(damage: 20.0, fire_rate: 8.0, ammo: 30),
    ability_e: AbilityRef("biotic_field"),
    ability_shift: AbilityRef("sprint"),
    ultimate: AbilityRef("tactical_visor"),
)
```

### Map Manifest (`.ron`)
```ron
MapManifest(
    name: "Practice Range",
    scene: "maps/practice_range.glb",
    spawn_points: ["spawn_a", "spawn_b"],
    game_modes: [Deathmatch, TeamDeathmatch],
)
```

---

## Module Structure

```
src/
├── main.rs              — App setup, plugin registration
├── player/
│   ├── mod.rs           — PlayerPlugin
│   ├── controller.rs    — Player, movement, ground detection
│   ├── camera.rs        — PlayerCamera, pitch system
│   └── input.rs         — InputState, gather_input
├── weapons/
│   ├── mod.rs
│   ├── hitscan.rs
│   ├── projectile.rs
│   └── damage.rs        — DamageEvent, apply_damage_system
├── heroes/
│   ├── mod.rs
│   ├── definition.rs    — HeroDefinition asset
│   ├── instance.rs      — HeroInstance, AbilitySet
│   ├── abilities.rs     — CooldownTimer, UltimateCharge
│   └── roster/
│       └── soldier.rs
├── map/
│   ├── mod.rs
│   └── loader.rs        — MapManifest, SpawnPoint
├── ai/
│   ├── mod.rs
│   └── bot.rs           — BotController, FSM
├── game/
│   ├── mod.rs
│   ├── modes.rs         — Game mode logic
│   ├── match.rs         — Match state machine
│   └── score.rs         — Scoreboard
└── ui/
    ├── mod.rs
    ├── hud.rs           — Crosshair, health, abilities
    └── menus.rs         — Hero select, end screen
```

---

## Design Constraints

These apply to every phase:

1. **`InputState` is the only way characters act** — never call movement code directly.
2. **Physics timestep fixed at 64Hz** — no frame-rate-dependent movement.
3. **`DamageEvent` / `DeathEvent` are the interface between systems** — systems do not call each other directly.
4. **Hero stats live in `.ron` files** — no hardcoded values in Rust.
5. **No rendering code in simulation systems** — server must be able to run headless.

---

## Phase Index

| RFC | Phase | Status |
|---|---|---|
| [001-foundation](001-foundation.md) | Foundation — first-person movement | Implemented |
| [002-combat-core](002-combat-core.md) | Combat Core — shooting & damage | Implemented |
| [003-hero-system](003-hero-system.md) | Hero System — abilities & selection | Implemented |
| [004-bots-singleplayer](004-bots-singleplayer.md) | Bots & Singleplayer Loop | Implemented |
| [005-landing-settings](005-landing-settings.md) | Landing Page & Settings | Implemented |
| [006-key-bindings](006-key-bindings.md) | Key Bindings | Draft |
| [007-multiplayer](007-multiplayer.md) | Multiplayer (lightyear) | Draft |
| [008-polish-content](008-polish-content.md) | Polish & Content | Draft |

---

## Out of Scope
- Ranked matchmaking
- Anti-cheat
- Voice chat
- Cosmetics / progression system
- Console/mobile platform support
