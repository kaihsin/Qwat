---
title: Combat Core — Shooting & Damage
status: Implemented
---

# RFC 002 — Combat Core

## Motivation

The defining action of a hero shooter is shooting. This phase introduces the weapon system, two attack modes (hitscan and projectile), a decoupled damage pipeline, and the health/death lifecycle. All of these are foundational for Phase 3 (hero abilities) and Phase 4 (bots that fight back).

The damage pipeline is designed as an event bus so it can be trivially serialized and sent over the network in Phase 5.

## Design

### Affected modules
- `src/weapons/mod.rs` — `WeaponsPlugin`
- `src/weapons/hitscan.rs` — `Weapon`, `WeaponType`, hitscan ray query
- `src/weapons/projectile.rs` — `Projectile`, velocity, lifetime, collision
- `src/weapons/damage.rs` — `DamageEvent`, `Health`, `DeathEvent`, `apply_damage_system`
- `src/map/mod.rs` — spawn target dummies
- `src/ui/mod.rs` — hit marker, ammo display

### Weapon component
```rust
#[derive(Component)]
pub struct Weapon {
    pub weapon_type: WeaponType,
    pub fire_rate: f32,       // shots per second
    pub fire_timer: f32,      // time until next shot allowed
    pub ammo: u32,
    pub max_ammo: u32,
    pub reload_time: f32,
    pub reloading: bool,
}

pub enum WeaponType {
    Hitscan { damage: f32, range: f32 },
    Projectile { damage: f32, speed: f32, lifetime: f32 },
}
```

### Hitscan (`src/weapons/hitscan.rs`)
- On `fire_primary`: cast a ray from `PlayerCamera` world position along camera forward
- Use avian3d `SpatialQuery::cast_ray` with `CollisionLayers` to exclude the shooter
- On hit: send `DamageEvent { target, amount, source }`
- Range capped by `WeaponType::Hitscan.range`

### Projectile (`src/weapons/projectile.rs`)
```rust
#[derive(Component)]
pub struct Projectile {
    pub damage: f32,
    pub source: Entity,
    pub lifetime: Timer,
}
```
- Spawned at camera position, moving in camera forward direction
- Uses `LinearVelocity` for movement (avian3d physics)
- `Collider::sphere(0.05)` + `Sensor` for overlap detection
- On collision hit: send `DamageEvent`, despawn projectile
- On `lifetime` expiry: despawn without event

### Damage pipeline (`src/weapons/damage.rs`)
```rust
pub struct DamageEvent {
    pub target: Entity,
    pub amount: f32,
    pub source: Entity,
}
```
- `apply_damage_system` reads `DamageEvent`, mutates `Health`
- `Health { current: f32, max: f32 }` on all damageable entities
- When `current <= 0`: send `DeathEvent { entity, killed_by }`
- `DeathEvent` consumed by respawn system (Phase 4) and scoreboard (Phase 4)

### Target dummies
- Spawned in `src/map/mod.rs` with `Health`, `Collider`, mesh
- `TargetDummy` marker component
- On `DeathEvent`: play simple despawn animation (scale to zero), respawn after 3s

### Ammo & reload
- `fire_primary` input blocked when `ammo == 0` or `reloading`
- `KeyCode::KeyR` triggers reload: sets `reloading = true`, starts `reload_timer`
- On reload complete: `ammo = max_ammo`, `reloading = false`

### Hit feedback (HUD)
- **Hit marker**: brief white crosshair flash on `DamageEvent` where `source == local_player`
- **Ammo display**: bottom-right corner, `current / max`, red when ≤ 20%
- **Muzzle flash**: `Transform` scale pulse on the weapon entity for 1 frame

### Multiplayer constraint
`DamageEvent` and `DeathEvent` are plain structs with no ECS-internal references beyond `Entity`. Both can be serialized and replicated in Phase 5 without modification.

## Alternatives

### A — Direct health mutation instead of `DamageEvent`
Simpler code. Rejected because direct mutation cannot be intercepted for shields, damage reduction, or network replication. Events keep the pipeline open for extension.

### B — Use avian3d `Sensor` for hitscan too
Spawn a thin capsule collider for the ray. Rejected because avian3d's `SpatialQuery::cast_ray` is more precise and lower overhead for single-frame hitscan.

## Unresolved Questions

- Should `DamageEvent` carry a `DamageType` (bullet, explosion, ability) for resistances?
- Projectile vs hitscan decision per hero — or allow both on the same hero (e.g. primary hitscan, secondary projectile)?

## Implementation Slices

In dependency order:
1. `Health` component + `DamageEvent` + `apply_damage_system` + `DeathEvent`
2. `Weapon` component + fire rate timer + ammo/reload
3. Hitscan ray query on `fire_primary`
4. `Projectile` entity: spawn, move, lifetime, despawn
5. Projectile collision → `DamageEvent`
6. Target dummies in test map
7. Hit marker + ammo HUD elements
8. Muzzle flash transform effect
