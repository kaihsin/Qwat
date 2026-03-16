---
title: Hero System — Abilities & Selection
status: Implemented
---

# RFC 003 — Hero System

## Motivation

The defining feature of a hero shooter over a standard FPS is the hero kit: a character identity with a unique weapon, two abilities, and an ultimate. This phase introduces the data-driven hero system and implements the first full hero ("Soldier"), giving the player a complete kit to use before bots are added.

Hero data lives in `.ron` files so new heroes can be added without Rust changes.

## Design

### Affected modules
- `src/heroes/mod.rs` — `HeroesPlugin`
- `src/heroes/definition.rs` — `HeroDefinition` asset, `.ron` loader
- `src/heroes/instance.rs` — `HeroInstance`, `AbilitySet`
- `src/heroes/abilities.rs` — `CooldownTimer`, `UltimateCharge`, ability dispatch
- `src/heroes/roster/soldier.rs` — Soldier hero implementation
- `src/ui/mod.rs` — hero select screen, ability HUD

### HeroDefinition asset
```rust
#[derive(Asset, TypePath, Deserialize)]
pub struct HeroDefinition {
    pub name: String,
    pub max_hp: f32,
    pub move_speed: f32,
    pub primary: WeaponConfig,
    pub ability_e: String,      // ability ID, resolved at runtime
    pub ability_shift: String,
    pub ultimate: String,
}
```
Loaded from `assets/heroes/<slug>.hero.ron` via Bevy's asset server.

### HeroInstance (runtime)
```rust
#[derive(Component)]
pub struct HeroInstance {
    pub definition: Handle<HeroDefinition>,
    pub ability_set: AbilitySet,
    pub ultimate_charge: f32,   // 0.0 – 1.0
}
```

### AbilitySet
```rust
pub struct AbilitySet {
    pub e: AbilitySlot,
    pub shift: AbilitySlot,
    pub ultimate: AbilitySlot,
}

pub struct AbilitySlot {
    pub id: String,
    pub cooldown: Timer,
    pub active: bool,
}
```

### Ability dispatch
- Each ability is a system registered with a label matching its `id`
- On input (`KeyCode::KeyE`, `ShiftLeft`, `KeyCode::KeyQ`): check cooldown, send `AbilityEvent { hero, slot }`
- Ability systems listen for `AbilityEvent` and implement the effect
- `UltimateCharge` fills at 1% per damage point dealt/received; ultimate available at 100%

### Soldier hero
| Slot | Name | Effect |
|---|---|---|
| Primary | Pulse Rifle | Hitscan, 20 dmg/shot, 8 shots/sec, 30 ammo |
| Shift | Sprint | +60% move speed for 3s, 8s cooldown |
| E | Biotic Field | Spawns a healing AoE (15 HP/s for 5s), 15s cooldown |
| Q | Tactical Visor | Hitscan auto-aim within 10m, infinite ammo, 6s duration |

### Hero select screen
- Simple `bevy_egui` modal before match start
- Lists available heroes (initially just Soldier)
- On confirm: spawns player with selected `HeroDefinition` loaded and `HeroInstance` attached

### Ability HUD
- Row of 3 ability icons above the crosshair area
- Each icon shows cooldown overlay (dark fill draining to clear)
- Ult icon shows charge bar below it
- All data queried directly from `HeroInstance` on the local player entity

### Multiplayer constraint
- `AbilityEvent` is a plain struct — serializable for Phase 5
- Cooldown state lives in `AbilitySlot::cooldown` on the entity — replicated as part of `WorldSnapshot`

## Alternatives

### A — Hardcode abilities in Rust enums
Simpler initially. Rejected because adding a second hero would require code changes. `.ron` + dispatch table scales to arbitrary hero counts.

### B — Use Bevy dynamic systems for abilities
Register each ability as a Bevy `System` by label, enabled/disabled per hero. More idiomatic but complex. Rejected in favor of `AbilityEvent` dispatch which is simpler and network-friendly.

## Unresolved Questions

- Should hero swap mid-match be supported? (Overwatch allows it; Marvel Rivals does not on spawn.)
- How do ability animations integrate with the transform/model system (Phase 6)?
- Should `UltimateCharge` persist across respawns or reset on death?

## Implementation Slices

1. `HeroDefinition` asset type + `.ron` file format + Bevy asset loader
2. `HeroInstance` + `AbilitySet` + `CooldownTimer` components
3. `UltimateCharge` fill on `DamageEvent`
4. Ability input reading → `AbilityEvent` dispatch
5. Soldier: sprint (Shift), biotic field (E), tactical visor (Q)
6. Hero select screen (bevy_egui)
7. Ability cooldown HUD + ult charge bar
