---
title: Bots & Singleplayer Loop
status: Implemented
---

# RFC 004 — Bots & Singleplayer Loop

## Motivation

A hero shooter needs opponents. This phase delivers a full playable singleplayer match: bots that fight back, a respawn cycle, a scoreboard, and a complete match flow from lobby to end screen. It is the last phase before multiplayer and must leave the codebase in a state where bots and human players are indistinguishable to the simulation.

## Design

### Affected modules
- `src/ai/mod.rs` — `AiPlugin`
- `src/ai/bot.rs` — `BotController`, FSM states, navigation
- `src/game/mod.rs` — `GamePlugin`
- `src/game/match.rs` — match state machine
- `src/game/modes.rs` — `GameMode`, TDM win condition
- `src/game/score.rs` — `Scoreboard`, kill/death/assist tracking
- `src/map/mod.rs` — `SpawnPoint` markers, proper arena map
- `src/player/controller.rs` — respawn system
- `src/ui/mod.rs` — scoreboard overlay, match end screen

### BotController
```rust
#[derive(Component)]
pub struct BotController {
    pub team: Team,
    pub state: BotState,
    pub target: Option<Entity>,
    pub nav_target: Option<Vec3>,
}

pub enum BotState {
    Idle,
    Patrol { waypoint_index: usize },
    Chase,
    Attack,
    Retreat { hp_threshold: f32 },
}
```
Bots produce `InputState` each tick — identical path to local player input and future network input.

### Bot FSM transitions
```
Idle ──(see_enemy)──► Chase ──(in_range)──► Attack
  ▲                                             │
  └──(no_target)──◄ Patrol ◄──(low_hp)── Retreat
```
- **Idle**: stand still, scan for enemies in `vision_range` (cone raycast)
- **Patrol**: move between `SpawnPoint` waypoints
- **Chase**: set `nav_target` to enemy position, approach
- **Attack**: fire primary weapon; use abilities if off cooldown
- **Retreat**: move away from enemy until HP recovers

### Navigation
- Simple waypoint graph defined in map file (array of `Vec3` nodes)
- Path = nearest waypoint to target, then direct movement
- No full navmesh in this phase — sufficient for arena-scale maps

### Respawn system
- On `DeathEvent`: entity enters `Respawning { timer: 5s }` state
- During respawn: hide entity, disable collision, show respawn timer in HUD
- On timer expiry: teleport to random team `SpawnPoint`, restore `Health`, re-enable

### Match state machine (`src/game/match.rs`)
```
Lobby ──(all_ready)──► Countdown(3s) ──► InProgress ──(win_condition)──► EndScreen(10s) ──► Lobby
```
- `Lobby`: hero select screen shown
- `Countdown`: 3-second timer, spawn all players/bots
- `InProgress`: normal gameplay
- `EndScreen`: show final scoreboard, auto-return to lobby

### Team Deathmatch win condition
- First team to 30 kills wins
- Score tracked in `Scoreboard` resource
- Scoreboard updated on `DeathEvent` — increment killer's kills, victim's deaths

### Assists
- Any player who dealt damage to a target within 5s of their death gets an assist
- Tracked via `DamageLog { target, source, timestamp }` component, pruned each frame

### Second hero
A tank archetype to provide variety and test ability system generality:
| Slot | Name | Effect |
|---|---|---|
| Primary | Scattergun | Projectile spread, 80 dmg/shot, 1.2 shots/sec, 6 ammo |
| Shift | Charge | Dash forward 8m, 10s cooldown |
| E | Barrier | 300HP shield in front for 3s, 20s cooldown |
| Q | Rally | All nearby allies gain 50 overhealth for 10s |

### Proper arena map
- Replace procedural boxes with a structured arena: two team bases, central control area, flanking corridors
- Still built from Bevy primitives (no GLTF yet)
- `SpawnPoint` entities placed at team bases

### Multiplayer constraint
- `BotController` produces `InputState` — in Phase 5, server-side bots produce input the same way
- `Scoreboard` is a plain resource; in Phase 5 it becomes a replicated resource
- Match state machine runs on server in Phase 5; client mirrors it via `WorldSnapshot`

## Alternatives

### A — Full navmesh (e.g. `oxidized_navigation`)
More realistic bot pathing. Rejected for this phase — waypoint graph is sufficient for simple arenas and avoids a new dependency. Can be upgraded in Phase 6.

### B — Script bots as pre-recorded input replays
Zero AI code. Rejected — too brittle and not generalizable to dynamic multiplayer matches.

## Unresolved Questions

- Should bots use abilities intelligently (e.g. retreat when low HP before using E), or always use them when off cooldown?
- How do we handle bot team composition — all same hero, or mixed?
- Should spectator mode be supported after death (pre-respawn)?

## Implementation Slices

1. `Respawning` state + respawn timer + `SpawnPoint` component
2. `Scoreboard` resource + kill/death tracking on `DeathEvent`
3. `BotController` + `BotState` FSM + `InputState` production
4. Bot navigation: waypoint graph + path following
5. Bot attack: fire primary when in range, retreat when low HP
6. Match state machine: Lobby → Countdown → InProgress → EndScreen
7. TDM win condition (30 kills)
8. Assist tracking via `DamageLog`
9. Second hero (tank archetype)
10. Proper arena map with `SpawnPoint` markers
11. Scoreboard HUD + match end screen
