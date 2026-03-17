# Multi-Hero System Design

## Goal

Add two new playable heroes (Breacher and Phantom) alongside the existing Soldier, with a hero select screen at match start, hero-specific ability implementations, and sprint refactored as a universal movement mechanic.

## Architecture

### App State Flow

Add `AppState::HeroSelect` between `MainMenu` and `InGame`:

```
MainMenu → HeroSelect → InGame
```

The main menu "Play" button transitions to `HeroSelect` instead of directly to `InGame`. A `SelectedHero(&'static HeroDefinition)` resource is inserted when the player confirms their pick and is read by player spawn on `OnEnter(InGame)`.

### Sprint (Universal)

Sprint is removed from `HeroDefinition` and `AbilitySet`. All heroes share the same sprint behavior:
- Hold Shift to sprint (speed multiplier applied to movement)
- Fixed constants: 3.0s duration, 8.0s cooldown
- Implemented as a `SprintAbility` component on the player, managed by a dedicated system in `player/controller.rs`
- The `shift` slot is removed from `AbilitySet`; heroes have only `e` and `ult` slots

### Hero-Specific Abilities

`HeroDefinition` gains a `kit: HeroAbilityKit` field — an enum with a variant per hero holding that hero's ability parameters:

```rust
pub enum HeroAbilityKit {
    Soldier {
        biotic_field_cooldown: f32,
        biotic_field_duration: f32,
        biotic_field_radius: f32,
        biotic_field_heal_per_sec: f32,
        ult_aim_range: f32,
        ult_duration: f32,
    },
    Breacher {
        mine_damage: f32,
        mine_radius: f32,
        mine_max: u32,
        e_cooldown: f32,
        charge_distance: f32,
        charge_damage: f32,
        charge_duration: f32,
        ult_cooldown: f32,
    },
    Phantom {
        decoy_duration: f32,
        decoy_speed: f32,
        e_cooldown: f32,
        thermal_duration: f32,
        ult_cooldown: f32,
    },
}
```

`use_abilities` in `src/heroes/abilities.rs` matches on `hero.def.kit` to dispatch the correct behavior per hero.

The common fields that remain on `HeroDefinition` are: `name`, `role`, `max_hp`, `move_speed`, `weapon`, and `kit`.

---

## Hero Data

### Soldier (refactored, unchanged gameplay)
- **Role:** Assault
- **HP:** 200 | **Speed:** 6.0
- **Weapon:** Assault rifle — 20 dmg, 8 shots/s, 30 ammo, 1.5s reload, 100m range
- **E — Biotic Field:** Deploy a heal zone; 5s duration, 5m radius, 15 HP/s heal, 15s cooldown
- **Q — Tactical Visor:** Auto-aim assist for 6s; charged by damage dealt (0–100)

### Breacher (new)
- **Role:** Brawler
- **HP:** 250 | **Speed:** 5.5
- **Weapon:** Pump shotgun — 15 dmg × 6 pellets per shot, 2 shots/s, 6 ammo, 1.2s reload, 20m range
- **E — Proximity Mine:** Plant a mine at the player's feet. Detonates when an enemy enters 1.5m radius for 80 dmg. Max 2 mines active simultaneously. 10s cooldown.
- **Q — Kinetic Charge:** Dash 8m forward in 0.4s. Deal 50 dmg to any enemy physically overlapped during the dash. Not charge-based — 8s cooldown.

### Phantom (new)
- **Role:** Marksman
- **HP:** 150 | **Speed:** 6.5
- **Weapon:** Bolt-action rifle — 85 dmg, 1.2 shots/s, 5 ammo, 2.0s reload, 100m range
- **E — Decoy:** Spawn a ghost copy of the player that walks forward 10m over 3s. Bots re-target the decoy while it's alive. 12s cooldown.
- **Q — Thermal Sight:** Highlight all enemies through walls for 5s (render them with a bright tint regardless of occlusion). Charge-based (0–100, filled by damage dealt).

---

## Ability Implementations

### Proximity Mine (Breacher E)
- Spawn a `ProximityMine { damage, radius, owner }` entity at the player's feet with a small visible mesh
- Each frame: check distance from mine to all non-friendly entities with `Health`; if within radius, apply damage and despawn mine
- Track active mine count on `HeroInstance`; block activation if at max
- Mines persist until triggered or the player dies/respawns (despawn on respawn)

### Kinetic Charge (Breacher Q)
- Add a `KineticCharge { remaining: f32, direction: Vec3, damage: f32 }` component to the player
- Override player velocity each frame for `charge_duration` seconds
- Collect entities damaged during the charge in a `HashSet` to avoid double-hitting
- Remove component when timer expires

### Decoy (Phantom E)
- Spawn a `Decoy { timer: Timer, velocity: Vec3 }` capsule entity (same mesh/material as player)
- Walk it forward at `decoy_speed` each frame; despawn when timer expires
- Bots include decoys in their target scan (decoy has a `Health` component with low HP so bots target it naturally)

### Thermal Sight (Phantom Q)
- Add a `ThermalSight { remaining: f32 }` component to the player
- While active: change enemy mesh material color to a bright highlight color (store original, restore on expiry)
- Charge-based: filled by damage dealt (same `charge_ultimate` system, gated by hero kit variant)

---

## Hero Select UI

- `draw_hero_select` egui system runs `in_state(AppState::HeroSelect)`
- Three hero cards rendered horizontally, each showing:
  - Hero name + role
  - HP and speed
  - E and Q ability descriptions
  - "Select" button
- Clicking "Select" inserts `SelectedHero` resource and transitions to `AppState::InGame`
- No lock-in confirmation, no timer

---

## Files

| Action | Path |
|--------|------|
| Modify | `src/main.rs` — add `HeroSelect` state |
| Modify | `src/heroes/definition.rs` — add `HeroAbilityKit` enum, add `role`/`kit` fields, remove sprint fields |
| Modify | `src/heroes/instance.rs` — remove `shift` slot from `AbilitySet` |
| Modify | `src/heroes/roster/soldier.rs` — update to new definition shape |
| Create | `src/heroes/roster/breacher.rs` |
| Create | `src/heroes/roster/phantom.rs` |
| Modify | `src/heroes/roster/mod.rs` — expose new heroes |
| Modify | `src/heroes/abilities.rs` — enum-dispatch `use_abilities`; add Mine/Charge/Decoy/Thermal systems and components |
| Modify | `src/heroes/mod.rs` — register new ability systems |
| Modify | `src/player/controller.rs` — universal sprint component; read `SelectedHero` on spawn |
| Modify | `src/ui/mod.rs` — hero select screen; main menu routes to HeroSelect |

---

## Out of Scope

- Multiplayer / networked hero selection
- Hero-specific animations or unique meshes (heroes use the same capsule mesh with different materials for now)
- Audio cues per hero
- Hero-specific HUD elements beyond the existing cooldown display
