---
title: Multiplayer (lightyear)
status: Draft
---

# RFC 005 — Multiplayer

## Motivation

The game is designed for competitive multiplayer. All prior phases made architectural decisions specifically to reach this phase without a rewrite: `InputState` abstraction, event-based damage, fixed timestep, headless-capable simulation. This phase wires those decisions together with a real network stack.

## Design

### Affected modules
- `Cargo.toml` — add `lightyear`
- `src/main.rs` — conditional server/client app setup
- `src/net/mod.rs` — `NetPlugin` (new module)
- `src/net/protocol.rs` — message types, component replication config
- `src/net/server.rs` — server-side session management
- `src/net/client.rs` — client connection, prediction, reconciliation
- `src/player/input.rs` — `InputState` marked as network message
- `src/game/match.rs` — server-authoritative match state

### Network topology
```
Client ──[InputState]──► Server (authoritative simulation)
Client ◄──[WorldSnapshot]── Server
```
- Server runs the full simulation (physics, abilities, damage, AI)
- Clients run a predicted local simulation and reconcile against server snapshots
- No client authority over any game state

### Protocol (`src/net/protocol.rs`)
```rust
// Client → Server (every tick)
#[derive(Message, Serialize, Deserialize)]
pub struct InputMessage {
    pub tick: u64,
    pub input: InputState,
}

// Server → Client (every tick)
#[derive(Message, Serialize, Deserialize)]
pub struct WorldSnapshot {
    pub tick: u64,
    pub players: Vec<PlayerSnapshot>,
    pub projectiles: Vec<ProjectileSnapshot>,
    pub scores: Scoreboard,
    pub match_state: MatchState,
}
```

### Server (`src/net/server.rs`)
- Headless Bevy app (`DefaultPlugins` with no window/render)
- Accepts player connections, assigns team/hero
- Runs full simulation: physics, weapons, abilities, AI, match logic
- Broadcasts `WorldSnapshot` to all clients each tick
- Receives `InputMessage` from each client, applies to that client's player entity

### Client (`src/net/client.rs`)
- Sends `InputMessage` each frame
- Applies own input immediately (client-side prediction)
- On `WorldSnapshot` receipt: compare predicted state to authoritative state
- On mismatch: rollback to snapshot tick, re-simulate forward with buffered inputs
- Interpolates remote entities (other players, projectiles) between snapshots

### Lag compensation for hitscan
- Client sends hit confirmation with the tick at which the shot was fired
- Server rewinds entity positions to that tick (using position history buffer)
- Validates the hit server-side before applying `DamageEvent`
- History buffer: 20 ticks (≈ 300ms at 64Hz) — covers up to 150ms one-way latency

### Lobby system
- Simple IP-based: host enters listen mode, clients enter IP
- Later: matchmaking stub (Phase 6 or beyond)
- Hero selection synchronized to server before match start

### Replication scope
| Data | Method |
|---|---|
| Player transforms | `WorldSnapshot` every tick |
| `Health` | `WorldSnapshot` (delta only) |
| `AbilitySet` cooldowns | `WorldSnapshot` (delta only) |
| `Scoreboard` | `WorldSnapshot` (delta only) |
| `MatchState` | `WorldSnapshot` |
| `DamageEvent` | Server → client message (for hit feedback only) |
| `InputState` | Client → server every tick |

## Alternatives

### A — Use a pure rollback library (e.g. `bevy_ggrs`)
Peer-to-peer rollback with no dedicated server. Simpler to host. Rejected because it gives no anti-cheat foundation and makes server-side lag compensation impossible.

### B — Use a custom UDP protocol
Full control. Rejected — `lightyear` provides connection management, reliability, ordering, and prediction/rollback built-in. Reimplementing these correctly is months of work.

### C — Snapshot interpolation only, no prediction
Simpler client code. Rejected — at 64Hz with any latency, movement would feel noticeably delayed without prediction.

## Unresolved Questions

- What lightyear version is compatible with bevy 0.18?
- Should the server be a separate binary or a feature flag on the same binary?
- Maximum player count: 5v5 (10 players) — does this fit comfortably in a single `WorldSnapshot`?
- Cheating mitigation: server validates hitscan hits, but how do we handle speed hacks?

## Implementation Slices

1. Add `lightyear` to `Cargo.toml`, confirm bevy 0.18 compatibility
2. Define `InputMessage` and `WorldSnapshot` structs + serde
3. Server binary: headless app, accept connections, run simulation
4. Client: connect, send `InputMessage` each tick
5. Server: broadcast `WorldSnapshot` each tick
6. Client: apply `WorldSnapshot` — basic remote entity interpolation (no prediction yet)
7. Client-side prediction for local player movement
8. Rollback/reconciliation on snapshot mismatch
9. Hitscan lag compensation (position history buffer on server)
10. Hero selection sync + match start handshake
11. Test: 2 players LAN
12. Test: 2 players remote (measure feel at 50ms / 100ms ping)
