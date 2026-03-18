---
title: Multi-Hero System
status: Implemented
---

# RFC 009 — Multi-Hero System


## Design

## Goal

Add two new playable heroes (Breacher and Phantom) alongside the existing Soldier, with a hero select screen at match start, hero-specific ability implementations, and sprint refactored as a universal movement mechanic.

## Architecture

### App State Flow

Add `AppState::HeroSelect` between `MainMenu` and `InGame`:

```
MainMenu → HeroSelect → InGame
```

The main menu "Play" button transitions to `HeroSelect` instead of directly to `InGame`. A `SelectedHero(&'static HeroDefinition)` resource is inserted when the player confirms their pick on the hero select screen. It is guaranteed to be present when `OnEnter(InGame)` fires because the only path to `InGame` goes through the select screen. `spawn_player` reads it as `Res<SelectedHero>`; if somehow absent (e.g. in tests), it falls back to `&SOLDIER`.

### Sprint (Universal)

Sprint is removed from `HeroDefinition` and `AbilitySet`. All heroes share the same sprint behavior via a `SprintAbility` component on the player:

```rust
pub struct SprintAbility {
    pub active: bool,          // true while sprinting
    pub stamina: f32,          // counts down while active (max = SPRINT_DURATION)
    pub cooldown: f32,         // counts down after sprint ends before stamina refills
}
const SPRINT_DURATION: f32 = 3.0;
const SPRINT_COOLDOWN: f32 = 8.0;
const SPRINT_MULTIPLIER: f32 = 1.6;
```

A `tick_sprint` system in `player/controller.rs`:
- Sets `active = true` while Shift is held AND `stamina > 0`
- Drains `stamina` while active; sets `active = false` when stamina hits 0
- Starts `cooldown` countdown after sprint ends; refills `stamina` when cooldown reaches 0

`SprintAbility` is bundled into the player entity in `spawn_player` with `stamina = SPRINT_DURATION` and `cooldown = 0.0`.

`move_player` applies `SPRINT_MULTIPLIER` to velocity when `sprint.active` is true. The existing `hero.abilities.shift.is_active()` check is replaced with `sprint.active`.

The `shift` slot is removed from `AbilitySet`; heroes have only `e` and `ult` slots.

### Hero-Specific Abilities

`HeroDefinition` gains a `kit: HeroAbilityKit` field — an enum with a variant per hero holding that hero's ability parameters. `ult_aim_range` for Soldier moves into its kit variant (noted explicitly as a breaking change to `HeroDefinition` top-level fields):

```rust
pub enum HeroAbilityKit {
    Soldier {
        biotic_field_cooldown: f32,
        biotic_field_duration: f32,
        biotic_field_radius: f32,
        biotic_field_heal_per_sec: f32,
        ult_aim_range: f32,   // moved from HeroDefinition top-level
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
        charge_cooldown: f32, // Q is cooldown-based (8s), not charge-based
    },
    Phantom {
        decoy_duration: f32,
        decoy_speed: f32,
        e_cooldown: f32,
        thermal_duration: f32,
        // Q is charge-based (0–100); no cooldown field needed
    },
}
```

`use_abilities` in `src/heroes/abilities.rs` matches on `hero.def.kit` to dispatch the correct behavior per hero.

The common fields that remain on `HeroDefinition` are: `name`, `role`, `max_hp`, `move_speed`, `weapon`, and `kit`.

### HeroInstance Construction

`HeroInstance::new` matches on `def.kit` to build `AbilitySet.e` and `AbilitySet.ult` with the correct cooldown/duration values:

```rust
let (e_slot, ult_slot) = match &def.kit {
    HeroAbilityKit::Soldier { biotic_field_cooldown, biotic_field_duration, ult_duration, .. } =>
        (AbilitySlot::new(*biotic_field_cooldown, *biotic_field_duration),
         AbilitySlot::new(0.0, *ult_duration)),
    HeroAbilityKit::Breacher { e_cooldown, charge_duration, charge_cooldown, .. } =>
        (AbilitySlot::new(*e_cooldown, 0.1),          // mine plants instantly
         AbilitySlot::new(*charge_cooldown, *charge_duration)),
    HeroAbilityKit::Phantom { e_cooldown, decoy_duration, .. } =>
        (AbilitySlot::new(*e_cooldown, *decoy_duration),
         AbilitySlot::new(0.0, 5.0)),                 // thermal: charge-gated, 5s duration
};
```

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
- **Q — Kinetic Charge:** Dash 8m forward in 0.4s. Deal 50 dmg to any enemy physically overlapped during the dash. Cooldown-based — 8s cooldown.

### Phantom (new)
- **Role:** Marksman
- **HP:** 150 | **Speed:** 6.5
- **Weapon:** Bolt-action rifle — 85 dmg, 1.2 shots/s, 5 ammo, 2.0s reload, 100m range
- **E — Decoy:** Spawn a ghost copy of the player that walks forward 10m over 3s. Bots re-target the decoy while it's alive. 12s cooldown.
- **Q — Thermal Sight:** Highlight all enemies through walls for 5s (render them with a bright tint). Charge-based (0–100, filled by damage dealt).

---

## Ability Dispatch Skeleton

`use_abilities` dispatches on `hero.def.kit`. The Soldier arm accesses fields via pattern matching:

```rust
match &hero.def.kit {
    HeroAbilityKit::Soldier { biotic_field_cooldown, biotic_field_radius,
                               biotic_field_heal_per_sec, biotic_field_duration,
                               ult_aim_range, ult_duration } => {
        // E — Biotic Field (existing logic, using pattern-matched locals)
        // Q — Tactical Visor (existing logic, using ult_aim_range / ult_duration)
    }
    HeroAbilityKit::Breacher { mine_damage, mine_radius, mine_max, e_cooldown,
                                charge_distance, charge_damage, charge_duration,
                                charge_cooldown } => {
        // E — Proximity Mine
        // Q — Kinetic Charge
    }
    HeroAbilityKit::Phantom { decoy_duration, decoy_speed, e_cooldown, thermal_duration } => {
        // E — Decoy
        // Q — Thermal Sight
    }
}
```

`tick_abilities` is also updated to remove `hero.abilities.shift.tick(dt)` (the shift slot no longer exists).

---

## Ability Implementations

### Proximity Mine (Breacher E)
- Spawn a `ProximityMine { damage: f32, radius: f32, owner: Entity }` entity at the player's feet with a small visible sphere mesh
- Each frame: check distance from mine to all entities with `Health` and `Team` whose team differs from the owner's team; if within radius, apply damage and despawn mine
- Track active mine count with a separate `ActiveMineCount(pub u32)` component added to the player only when Breacher is selected; block activation if at max. This keeps `HeroInstance` hero-agnostic.
- Mines despawn on player respawn (tagged with `GameWorld` so they are cleaned up with the rest of world entities)

### Kinetic Charge (Breacher Q)
- Add a `KineticCharge { remaining: f32, direction: Vec3, damage: f32, hit: HashSet<Entity> }` component to the player
- A `tick_kinetic_charge` system overrides the player's `LinearVelocity` each frame while `remaining > 0`
- Entities with `Health` that are within 1.2m of the player during the charge are damaged once (tracked in `hit` set)
- Component is removed when `remaining` reaches 0

### Decoy (Phantom E)
- Spawn a `Decoy { timer: Timer, direction: Vec3 }` capsule entity (`direction` = camera forward flattened to XZ plane at activation time) with:
  - The same orange bot material (visually distinct from the blue player)
  - `Health::new(1.0)` — low HP so bots naturally target it
  - `Team(TeamSide::Blue)` — same team as the player. `bot_update_targets` skips `team.0 == bot_team.0`, so Red bots (`TeamSide::Red`) will include the Blue decoy in their scan. Bots target whichever enemy is closest — no priority mechanism is added; "closest wins" is the accepted behavior.
  - No `Player`, `BotController`, or physics components — just a mesh that moves
- A `tick_decoys` system advances its translation by `direction * decoy_speed * dt` and ticks the timer; despawn when timer expires

### Thermal Sight (Phantom Q)
- At bot spawn time, each bot is given its own `StandardMaterial` instance (not shared) — change `spawn_bots` to call `materials.add(...)` per bot instead of cloning a single `bot_mat` handle
- Add a `ThermalSight { remaining: f32 }` component to the player when activated. Activation is blocked if `ThermalSight` is already present on the player (no re-activation while active).
- A `tick_thermal_sight` system:
  - On activation (first frame, i.e. `ThermalHighlight` not yet present on bots): stores each bot's current material handle in a `ThermalHighlight { original: Handle<StandardMaterial> }` component on each bot; swaps their material to a bright-cyan highlight material (stored in a `ThermalSightAssets` resource)
  - Each frame: ticks `remaining`; when it hits 0, restores all `ThermalHighlight` originals and removes both `ThermalHighlight` and `ThermalSight` components
- Charge-based: the existing `charge_ultimate` system fills charge for all heroes; the `use_abilities` Phantom arm gates on `hero.ultimate_charge >= 100.0`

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
| Modify | `src/heroes/definition.rs` — add `HeroAbilityKit` enum, add `role`/`kit` fields, remove sprint fields, move `ult_aim_range` into `Soldier` kit variant |
| Modify | `src/heroes/instance.rs` — remove `shift` slot from `AbilitySet`; update `HeroInstance::new` to match on kit for `e`/`ult` slot construction |
| Modify | `src/heroes/roster/soldier.rs` — update to new definition shape |
| Create | `src/heroes/roster/breacher.rs` |
| Create | `src/heroes/roster/phantom.rs` |
| Modify | `src/heroes/roster/mod.rs` — expose new heroes |
| Modify | `src/heroes/abilities.rs` — enum-dispatch `use_abilities` (remove `shift` tick from `tick_abilities`; show Soldier arm reading fields from `HeroAbilityKit::Soldier { .. }`); add Mine/Charge/Decoy/Thermal systems and components; add `ThermalSightAssets` resource |
| Modify | `src/heroes/mod.rs` — register new ability systems |
| Modify | `src/player/controller.rs` — add `SprintAbility` component + `tick_sprint` system; bundle `SprintAbility` in `spawn_player`; also bundle `ActiveMineCount(0)` when `matches!(def.kit, HeroAbilityKit::Breacher {..})`; read `SelectedHero` on spawn with Soldier fallback |
| Modify | `src/ai/bot.rs` — spawn bots with per-instance materials |
| Modify | `src/ui/mod.rs` — hero select screen; main menu routes to HeroSelect |

---

## Out of Scope

- Multiplayer / networked hero selection
- Hero-specific animations or unique meshes (heroes use capsule meshes; bots orange, player no visible mesh in FPS view)
- Audio cues per hero
- Hero-specific HUD elements beyond the existing cooldown display

---

## Implementation Plan

**Goal:** Add Breacher and Phantom heroes alongside Soldier, refactor sprint as a universal mechanic, and add a hero select screen before each match.

**Architecture:** `HeroDefinition` gains a `HeroAbilityKit` enum that holds all hero-specific ability params; `use_abilities` dispatches on the kit variant. Sprint moves from a hero ability slot to a `SprintAbility` component on the player. A new `AppState::HeroSelect` screen sits between `MainMenu` and `InGame`.

**Tech Stack:** Rust, Bevy 0.18, avian3d 0.5, bevy_egui 0.39, bevy_hanabi 0.18

---

## Chunk 1: Foundation, Sprint, and Hero Select

### Task 1: Refactor `HeroDefinition` and fix all callers

This is the big structural refactor. `HeroDefinition` loses its flat ability fields and gains a `kit: HeroAbilityKit` enum. All callers that reference the old fields must be updated in the same task so the project compiles.

**Files:**
- Rewrite: `src/heroes/definition.rs`
- Rewrite: `src/heroes/instance.rs`
- Rewrite: `src/heroes/roster/soldier.rs`
- Modify: `src/heroes/abilities.rs` (lines 56–138)
- Modify: `src/weapons/hitscan.rs` (line 118)
- Modify: `src/player/controller.rs` (lines 136–141)
- Modify: `src/ui/mod.rs` (lines 222, 615–619)

- [ ] **Step 1: Rewrite `src/heroes/definition.rs`**

Replace the entire file:

```rust
#[derive(Clone)]
pub struct WeaponConfig {
    pub damage: f32,
    pub range: f32,
    pub fire_rate: f32,
    pub ammo: u32,
    pub reload_time: f32,
    /// Number of projectiles per shot (1 = single, 6 = shotgun, etc.)
    pub pellets: u8,
}

#[derive(Clone)]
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
        charge_cooldown: f32,
    },
    Phantom {
        decoy_duration: f32,
        decoy_speed: f32,
        e_cooldown: f32,
        thermal_duration: f32,
    },
}

#[derive(Clone)]
pub struct HeroDefinition {
    pub name: &'static str,
    pub role: &'static str,
    pub max_hp: f32,
    pub move_speed: f32,
    pub weapon: WeaponConfig,
    pub kit: HeroAbilityKit,
}
```

- [ ] **Step 2: Rewrite `src/heroes/instance.rs`**

Replace the entire file. Note: `AbilitySlot` and its `impl` are unchanged; only `AbilitySet` (drops `shift`) and `HeroInstance::new` (matches on kit) change.

```rust
use bevy::prelude::*;
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition};

#[derive(Clone)]
pub struct AbilitySlot {
    pub cooldown_max: f32,
    pub cooldown_remaining: f32,
    pub duration: f32,
    pub active_remaining: f32,
}

impl AbilitySlot {
    pub fn new(cooldown: f32, duration: f32) -> Self {
        Self {
            cooldown_max: cooldown,
            cooldown_remaining: 0.0,
            duration,
            active_remaining: 0.0,
        }
    }

    pub fn is_ready(&self) -> bool { self.cooldown_remaining <= 0.0 }
    pub fn is_active(&self) -> bool { self.active_remaining > 0.0 }

    pub fn activate(&mut self) {
        self.active_remaining = self.duration;
        self.cooldown_remaining = self.duration + self.cooldown_max;
    }

    pub fn tick(&mut self, dt: f32) {
        self.cooldown_remaining = (self.cooldown_remaining - dt).max(0.0);
        self.active_remaining   = (self.active_remaining   - dt).max(0.0);
    }

    pub fn cooldown_frac(&self) -> f32 {
        let total = self.duration + self.cooldown_max;
        if total <= 0.0 { 0.0 } else { (self.cooldown_remaining / total).clamp(0.0, 1.0) }
    }
}

pub struct AbilitySet {
    pub e: AbilitySlot,
    pub ult: AbilitySlot,
}

#[derive(Component)]
pub struct HeroInstance {
    pub def: &'static HeroDefinition,
    pub abilities: AbilitySet,
    /// 0.0–100.0; ult usable at 100.
    pub ultimate_charge: f32,
}

impl HeroInstance {
    pub fn new(def: &'static HeroDefinition) -> Self {
        let (e_slot, ult_slot) = match &def.kit {
            HeroAbilityKit::Soldier { biotic_field_cooldown, biotic_field_duration, ult_duration, .. } =>
                (AbilitySlot::new(*biotic_field_cooldown, *biotic_field_duration),
                 AbilitySlot::new(0.0, *ult_duration)),
            HeroAbilityKit::Breacher { e_cooldown, charge_duration, charge_cooldown, .. } =>
                (AbilitySlot::new(*e_cooldown, 0.1),
                 AbilitySlot::new(*charge_cooldown, *charge_duration)),
            HeroAbilityKit::Phantom { e_cooldown, decoy_duration, .. } =>
                (AbilitySlot::new(*e_cooldown, *decoy_duration),
                 AbilitySlot::new(0.0, 5.0)),
        };
        Self {
            def,
            abilities: AbilitySet { e: e_slot, ult: ult_slot },
            ultimate_charge: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

    fn dummy_weapon() -> WeaponConfig {
        WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 }
    }

    #[test]
    fn soldier_kit_builds_correct_slots() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Soldier {
                biotic_field_cooldown: 15.0,
                biotic_field_duration: 5.0,
                biotic_field_radius: 5.0,
                biotic_field_heal_per_sec: 15.0,
                ult_aim_range: 10.0,
                ult_duration: 6.0,
            },
        };
        let inst = HeroInstance::new(&HERO);
        assert_eq!(inst.abilities.e.cooldown_max, 15.0);
        assert_eq!(inst.abilities.e.duration, 5.0);
        assert_eq!(inst.abilities.ult.cooldown_max, 0.0);
        assert_eq!(inst.abilities.ult.duration, 6.0);
    }

    #[test]
    fn breacher_kit_builds_correct_slots() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Breacher {
                mine_damage: 80.0, mine_radius: 1.5, mine_max: 2,
                e_cooldown: 10.0, charge_distance: 8.0, charge_damage: 50.0,
                charge_duration: 0.4, charge_cooldown: 8.0,
            },
        };
        let inst = HeroInstance::new(&HERO);
        assert_eq!(inst.abilities.e.cooldown_max, 10.0);
        assert_eq!(inst.abilities.ult.cooldown_max, 8.0);
        assert_eq!(inst.abilities.ult.duration, 0.4);
    }

    #[test]
    fn phantom_kit_builds_correct_slots() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Phantom {
                decoy_duration: 3.0, decoy_speed: 3.5, e_cooldown: 12.0, thermal_duration: 5.0,
            },
        };
        let inst = HeroInstance::new(&HERO);
        assert_eq!(inst.abilities.e.cooldown_max, 12.0);
        assert_eq!(inst.abilities.e.duration, 3.0);
        assert_eq!(inst.abilities.ult.cooldown_max, 0.0);
        assert_eq!(inst.abilities.ult.duration, 5.0);
    }
}
```

- [ ] **Step 3: Run the tests**

```bash
cargo test -p qwat heroes::instance::tests
```

Expected: 3 tests pass.

- [ ] **Step 4: Rewrite `src/heroes/roster/soldier.rs`**

```rust
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

pub static SOLDIER: HeroDefinition = HeroDefinition {
    name: "Soldier",
    role: "Assault",
    max_hp: 200.0,
    move_speed: 6.0,
    weapon: WeaponConfig {
        damage: 20.0,
        range: 100.0,
        fire_rate: 8.0,
        ammo: 30,
        reload_time: 1.5,
        pellets: 1,
    },
    kit: HeroAbilityKit::Soldier {
        biotic_field_cooldown: 15.0,
        biotic_field_duration: 5.0,
        biotic_field_radius: 5.0,
        biotic_field_heal_per_sec: 15.0,
        ult_aim_range: 10.0,
        ult_duration: 6.0,
    },
};
```

- [ ] **Step 5: Fix `src/heroes/abilities.rs` — `tick_abilities` and `use_abilities`**

In `tick_abilities`, remove the `hero.abilities.shift.tick(dt)` line:

```rust
pub fn tick_abilities(mut query: Query<&mut HeroInstance>, time: Res<Time>) {
    let dt = time.delta_secs();
    for mut hero in &mut query {
        hero.abilities.e.tick(dt);
        hero.abilities.ult.tick(dt);
    }
}
```

In `use_abilities`, replace the entire function body to dispatch on `hero.def.kit`. The Soldier arm restores all original logic; Breacher/Phantom arms are stubs. Add `use crate::heroes::definition::HeroAbilityKit;` to the top imports.

Replace the function body (keep the same signature and system params):

```rust
pub fn use_abilities(
    input: Res<InputState>,
    mut query: Query<(Entity, &mut HeroInstance, Has<Respawning>), With<Player>>,
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    spatial_query: SpatialQuery,
    assets: Option<Res<BioticFieldAssets>>,
    mut commands: Commands,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
) {
    let Ok((player_entity, mut hero, is_respawning)) = query.single_mut() else { return };
    if is_respawning { return; }

    // Copy the 'static def pointer to avoid borrow conflicts with hero.abilities
    let def = hero.def;

    match &def.kit {
        HeroAbilityKit::Soldier {
            biotic_field_radius, biotic_field_heal_per_sec,
            biotic_field_duration, ult_aim_range: _, ult_duration: _, ..
        } => {
            let radius  = *biotic_field_radius;
            let hps     = *biotic_field_heal_per_sec;
            let dur     = *biotic_field_duration;

            // E — Biotic Field
            if input.ability_e && hero.abilities.e.is_ready() {
                if let (Some(assets), Ok(cam_tf)) = (assets.as_ref(), camera_query.single()) {
                    let cam_pos = cam_tf.translation();
                    let cam_fwd: Dir3 = cam_tf.forward();
                    let throw_range = 15.0_f32;
                    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
                    let land = if let Some(hit) = spatial_query.cast_ray(
                        cam_pos, cam_fwd, throw_range, true, &filter,
                    ) {
                        let p = cam_pos + *cam_fwd * hit.distance;
                        Vec3::new(p.x, p.y + 0.06, p.z)
                    } else {
                        let fwd_flat = Vec3::new(cam_fwd.x, 0.0, cam_fwd.z).normalize_or_zero();
                        let p = cam_pos + fwd_flat * throw_range.min(10.0);
                        Vec3::new(p.x, 0.06, p.z)
                    };
                    hero.abilities.e.activate();
                    commands.spawn((
                        BioticField { heal_per_sec: hps, radius, timer: Timer::from_seconds(dur, TimerMode::Once) },
                        Mesh3d(assets.mesh.clone()),
                        MeshMaterial3d(assets.material.clone()),
                        Transform { translation: land, scale: Vec3::new(radius, 1.0, radius), ..default() },
                        GlobalTransform::default(),
                    ));
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::BioticField { duration_secs: dur },
                        position: land,
                    });
                }
            }

            // Q — Tactical Visor
            if input.ability_q && hero.ultimate_charge >= 100.0 && hero.abilities.ult.is_ready() {
                hero.abilities.ult.activate();
                hero.ultimate_charge = 0.0;
                if let Ok(cam_tf) = camera_query.single() {
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::TacticalVisor,
                        position: cam_tf.translation(),
                    });
                }
            }
        }

        HeroAbilityKit::Breacher { .. } => {
            // E and Q implemented in Tasks 6–7
        }

        HeroAbilityKit::Phantom { .. } => {
            // E and Q implemented in Tasks 8–9
        }
    }
}
```

Also add `use crate::heroes::definition::HeroAbilityKit;` to the imports at the top of `abilities.rs`.

- [ ] **Step 6: Fix `src/weapons/hitscan.rs` — ult_aim_range access**

Line 118 currently reads `hero.def.ult_aim_range`. Replace the `ult_range` binding:

```rust
let ult_range = hero_query.single().map(|h| {
    if let HeroAbilityKit::Soldier { ult_aim_range, .. } = &h.def.kit {
        *ult_aim_range
    } else {
        10.0
    }
}).unwrap_or(10.0);
```

Add `use crate::heroes::definition::HeroAbilityKit;` to the imports in `hitscan.rs`.

- [ ] **Step 7: Fix `src/player/controller.rs` — remove shift slot reference**

Replace the speed match (lines 136–141) with a temporary version that reads sprint from `InputState` directly. Sprint stamina logic comes in Task 3:

```rust
let speed = match hero_opt {
    Some(hero) => hero.def.move_speed,
    None => MOVE_SPEED,
};
```

(Sprint vignette and sprint-boost are temporarily disabled; restored in Task 3.)

- [ ] **Step 8: Fix `src/ui/mod.rs` — remove shift slot references**

Line 222: replace `h.abilities.shift.is_active()` with `false` (temporary until Task 3 wires up `SprintAbility`):

```rust
let sprint_active = false; // restored in Task 3
```

Lines 615–619: the ability HUD renders 3 slots including SHIFT. Drop SHIFT; keep E and Q only:

```rust
let slots: [(&str, &crate::heroes::instance::AbilitySlot); 2] = [
    ("E", &hero.abilities.e),
    ("Q", &hero.abilities.ult),
];
```

Also update the `total_w` calculation two lines above from `slot_size * 3.0 + gap_between * 2.0` to `slot_size * 2.0 + gap_between`:

```rust
let total_w = slot_size * 2.0 + gap_between;
```

Also change the "BIOTIC FIELD ACTIVE" label to generic text (it shows whenever `e` slot is active for any hero):

```rust
if field_active {
    overlay.text(
        egui::pos2(center.x, screen.max.y - 110.0),
        egui::Align2::CENTER_CENTER,
        "⊕  ABILITY ACTIVE",
        egui::FontId::proportional(14.0),
        egui::Color32::from_rgb(80, 220, 120),
    );
}
```

- [ ] **Step 9: Verify compile**

```bash
cargo check
```

Expected: no errors. Soldier gameplay unchanged — all existing biotic field and tactical visor logic still works.

- [ ] **Step 10: Run all tests**

```bash
cargo test
```

Expected: all tests pass (includes the 3 new kit-construction tests).

- [ ] **Step 11: Commit**

```bash
git add src/heroes/definition.rs src/heroes/instance.rs src/heroes/roster/soldier.rs \
        src/heroes/abilities.rs src/weapons/hitscan.rs \
        src/player/controller.rs src/ui/mod.rs
git commit -m "refactor(heroes): HeroAbilityKit enum, remove shift slot, fix all callers"
```

---

### Task 2: Add Breacher and Phantom definitions

Hero data only — no ability logic yet.

**Files:**
- Create: `src/heroes/roster/breacher.rs`
- Create: `src/heroes/roster/phantom.rs`
- Modify: `src/heroes/roster/mod.rs`

- [ ] **Step 1: Create `src/heroes/roster/breacher.rs`**

```rust
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

pub static BREACHER: HeroDefinition = HeroDefinition {
    name: "Breacher",
    role: "Brawler",
    max_hp: 250.0,
    move_speed: 5.5,
    weapon: WeaponConfig {
        damage: 15.0,   // per pellet
        range: 20.0,
        fire_rate: 2.0,
        ammo: 6,
        reload_time: 1.2,
        pellets: 6,
    },
    kit: HeroAbilityKit::Breacher {
        mine_damage: 80.0,
        mine_radius: 1.5,
        mine_max: 2,
        e_cooldown: 10.0,
        charge_distance: 8.0,
        charge_damage: 50.0,
        charge_duration: 0.4,
        charge_cooldown: 8.0,
    },
};
```

- [ ] **Step 2: Create `src/heroes/roster/phantom.rs`**

```rust
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

pub static PHANTOM: HeroDefinition = HeroDefinition {
    name: "Phantom",
    role: "Marksman",
    max_hp: 150.0,
    move_speed: 6.5,
    weapon: WeaponConfig {
        damage: 85.0,
        range: 100.0,
        fire_rate: 1.2,
        ammo: 5,
        reload_time: 2.0,
        pellets: 1,
    },
    kit: HeroAbilityKit::Phantom {
        decoy_duration: 3.0,
        decoy_speed: 3.5,
        e_cooldown: 12.0,
        thermal_duration: 5.0,
    },
};
```

- [ ] **Step 3: Update `src/heroes/roster/mod.rs`**

```rust
pub mod soldier;
pub mod breacher;
pub mod phantom;
```

- [ ] **Step 4: Verify compile**

```bash
cargo check
```

- [ ] **Step 5: Commit**

```bash
git add src/heroes/roster/breacher.rs src/heroes/roster/phantom.rs src/heroes/roster/mod.rs
git commit -m "feat(heroes): add Breacher and Phantom hero definitions"
```

---

### Task 3: Universal Sprint (`SprintAbility` component)

**Files:**
- Modify: `src/player/controller.rs`
- Modify: `src/player/mod.rs`
- Modify: `src/ui/mod.rs`

- [ ] **Step 1: Add `SprintAbility` to `src/player/controller.rs`**

Add this struct and constants near the top of the file (after existing constants):

```rust
const SPRINT_DURATION: f32 = 3.0;
const SPRINT_COOLDOWN: f32 = 8.0;

/// Universal sprint state — on the player entity for all heroes.
#[derive(Component)]
pub struct SprintAbility {
    pub active: bool,
    /// Seconds of sprint remaining (max = SPRINT_DURATION).
    pub stamina: f32,
    /// Seconds until stamina refills after sprint ends.
    pub cooldown: f32,
}

impl Default for SprintAbility {
    fn default() -> Self {
        Self { active: false, stamina: SPRINT_DURATION, cooldown: 0.0 }
    }
}
```

- [ ] **Step 2: Write the tests for `SprintAbility` logic**

Add a `#[cfg(test)]` block to `controller.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn tick_sprint_manually(sprint: &mut SprintAbility, held: bool, dt: f32) {
        if held && sprint.stamina > 0.0 {
            sprint.active = true;
            sprint.stamina = (sprint.stamina - dt).max(0.0);
        } else {
            sprint.active = false;
            if sprint.stamina < SPRINT_DURATION {
                if sprint.cooldown > 0.0 {
                    sprint.cooldown = (sprint.cooldown - dt).max(0.0);
                } else {
                    sprint.stamina = SPRINT_DURATION; // refill
                }
            }
        }
        // If just stopped sprinting, start cooldown
        if !held && sprint.stamina < SPRINT_DURATION && sprint.stamina > 0.0 && sprint.cooldown <= 0.0 {
            sprint.cooldown = SPRINT_COOLDOWN;
        }
    }

    #[test]
    fn sprint_drains_stamina_while_held() {
        let mut s = SprintAbility::default();
        tick_sprint_manually(&mut s, true, 1.0);
        assert!(s.active);
        assert!((s.stamina - 2.0).abs() < 0.001, "stamina should be 2.0 after 1s");
    }

    #[test]
    fn sprint_deactivates_when_stamina_empty() {
        let mut s = SprintAbility { stamina: 0.1, ..Default::default() };
        tick_sprint_manually(&mut s, true, 1.0);
        assert!(!s.active, "should deactivate when stamina hits 0");
        assert_eq!(s.stamina, 0.0);
    }
}
```

- [ ] **Step 3: Run the tests to confirm they compile (they will fail — `tick_sprint_manually` is inline)**

```bash
cargo test -p qwat player::controller::tests
```

Expected: 2 tests pass (the logic is inline in the test helper, not yet a system).

- [ ] **Step 4: Add `tick_sprint` system to `src/player/controller.rs`**

```rust
/// Manage sprint stamina and cooldown from held Shift input.
pub fn tick_sprint(
    input: Res<InputState>,
    time: Res<Time>,
    mut query: Query<&mut SprintAbility, With<Player>>,
) {
    let Ok(mut sprint) = query.single_mut() else { return };
    let dt = time.delta_secs();
    let held = input.sprint; // binding_pressed(Shift)

    if held && sprint.stamina > 0.0 {
        sprint.active = true;
        sprint.stamina = (sprint.stamina - dt).max(0.0);
        sprint.cooldown = SPRINT_COOLDOWN; // reset cooldown clock while sprinting
    } else {
        if sprint.active {
            // Just stopped — start cooldown
            sprint.cooldown = SPRINT_COOLDOWN;
        }
        sprint.active = false;
        if sprint.cooldown > 0.0 {
            sprint.cooldown = (sprint.cooldown - dt).max(0.0);
        } else {
            sprint.stamina = (sprint.stamina + dt * (SPRINT_DURATION / 2.0)).min(SPRINT_DURATION);
        }
    }
}
```

- [ ] **Step 5: Update `move_player` to use `SprintAbility`**

Change the query to include `SprintAbility` and update the speed calculation:

```rust
pub fn move_player(
    mut input: ResMut<InputState>,
    mut player_query: Query<(
        &Player,
        &Grounded,
        &mut LinearVelocity,
        Option<&HeroInstance>,
        Option<&SprintAbility>,
        Has<Respawning>,
    )>,
) {
    let Ok((player, grounded, mut velocity, hero_opt, sprint_opt, is_respawning)) =
        player_query.single_mut()
    else { return };

    if is_respawning {
        velocity.x = 0.0;
        velocity.z = 0.0;
        return;
    }

    let base_speed = hero_opt.map(|h| h.def.move_speed).unwrap_or(MOVE_SPEED);
    let speed = if sprint_opt.map(|s| s.active).unwrap_or(false) {
        base_speed * SPRINT_MULTIPLIER
    } else {
        base_speed
    };

    let yaw_rot = Quat::from_rotation_y(player.yaw);
    let wish_dir = yaw_rot * Vec3::new(input.move_dir.x, 0.0, -input.move_dir.y);
    velocity.x = wish_dir.x * speed;
    velocity.z = wish_dir.z * speed;

    if input.jump && grounded.0 {
        velocity.y = JUMP_IMPULSE;
        input.jump = false;
    }
}
```

- [ ] **Step 6: Bundle `SprintAbility` in `spawn_player`**

In the second spawn tuple (after `GlobalTransform::default()`), add `SprintAbility::default()`:

```rust
(
    GlobalTransform::default(),
    Visibility::default(),
    InheritedVisibility::default(),
    ViewVisibility::default(),
    Weapon { ... },
    HeroInstance::new(&SOLDIER),  // still SOLDIER for now — updated in Task 4
    Health::new(SOLDIER.max_hp),
    SprintAbility::default(),
    ShapeCaster::new(...),
)
```

- [ ] **Step 7: Register `tick_sprint` in `src/player/mod.rs`**

Import `tick_sprint` from controller:

```rust
use controller::{move_player, tick_sprint, update_grounded, update_player_yaw, Player};
```

Add it to the `FixedUpdate` chain:

```rust
.add_systems(
    FixedUpdate,
    (update_grounded, tick_sprint, move_player)
        .chain()
        .before(PhysicsSystems::StepSimulation)
        .run_if(in_state(AppState::InGame)),
);
```

- [ ] **Step 8: Update `draw_hud` in `src/ui/mod.rs` to read `SprintAbility`**

Add to `draw_hud` parameters:

```rust
sprint_query: Query<&crate::player::controller::SprintAbility, With<Player>>,
```

Replace the `sprint_active` line:

```rust
let sprint_active = sprint_query.single().map(|s| s.active).unwrap_or(false);
```

Also add a sprint stamina bar below the ability slots. Find the end of the ability HUD block and add (after the `egui::Area` closes):

```rust
// Sprint stamina bar
if let Ok(sprint) = sprint_query.single() {
    let bar_w = 120.0_f32;
    let bar_h = 6.0_f32;
    let bar_x = screen.center().x - bar_w / 2.0;
    let bar_y = screen.max.y - 22.0;
    egui::Area::new("sprint_bar".into())
        .fixed_pos(egui::pos2(bar_x, bar_y))
        .interactable(false)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(bar_w, bar_h),
                egui::Sense::hover(),
            );
            let p = ui.painter();
            p.rect_filled(rect, 3.0, egui::Color32::from_black_alpha(150));
            let frac = (sprint.stamina / SPRINT_DURATION_UI).clamp(0.0, 1.0);
            if frac > 0.0 {
                p.rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * frac, rect.height())),
                    3.0,
                    egui::Color32::from_rgb(120, 210, 255),
                );
            }
        });
}
```

Add a constant near the top of `ui/mod.rs` (after the existing constants):

```rust
/// Must match SPRINT_DURATION in player/controller.rs.
const SPRINT_DURATION_UI: f32 = 3.0;
```

- [ ] **Step 9: Verify compile and play test**

```bash
cargo check
cargo run
```

Expected: Play → InGame → Soldier spawns → hold Shift to sprint (vignette shows), stamina bar depletes, cooldown before refill.

- [ ] **Step 10: Commit**

```bash
git add src/player/controller.rs src/player/mod.rs src/ui/mod.rs
git commit -m "feat(player): universal sprint with SprintAbility component and stamina bar"
```

---

### Task 4: `AppState::HeroSelect`, `SelectedHero` resource, and hero select UI

**Files:**
- Modify: `src/main.rs`
- Modify: `src/player/mod.rs`
- Modify: `src/player/controller.rs`
- Modify: `src/ui/mod.rs`
- Modify: `src/game/mod.rs`

- [ ] **Step 1: Add `HeroSelect` to `AppState` in `src/main.rs`**

```rust
#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    HeroSelect,
    InGame,
    Paused,
}
```

- [ ] **Step 2: Add `SelectedHero` resource**

Add to `src/player/controller.rs` (near the top, after the `Player` struct):

```rust
use crate::heroes::definition::HeroDefinition;

/// Set on the hero select screen; read by spawn_player on OnEnter(InGame).
#[derive(Resource)]
pub struct SelectedHero(pub &'static HeroDefinition);
```

Export it in `src/player/mod.rs`:

```rust
pub use controller::SelectedHero;
```

- [ ] **Step 3: Update `spawn_player` to use `SelectedHero`**

Change `spawn_player` signature to take the resource and use the selected hero's data:

```rust
pub fn spawn_player(
    mut commands: Commands,
    existing: Query<(), With<Player>>,
    selected: Option<Res<SelectedHero>>,
) {
    if !existing.is_empty() { return; }

    let def: &'static HeroDefinition = selected
        .as_ref()
        .map(|s| s.0)
        .unwrap_or(&crate::heroes::roster::soldier::SOLDIER);

    // Build Weapon from def
    let weapon_type = if def.weapon.pellets > 1 {
        WeaponType::Shotgun {
            damage_per_pellet: def.weapon.damage,
            pellets: def.weapon.pellets,
            spread_degrees: 5.0,
        }
    } else {
        WeaponType::Hitscan {
            damage: def.weapon.damage,
            range: def.weapon.range,
        }
    };

    let entity_id = commands
        .spawn((
            (
                GameWorld,
                Player::default(),
                Team(TeamSide::Blue),
                DisplayName("You".to_string()),
                Grounded::default(),
                RigidBody::Dynamic,
                Collider::capsule(0.4, 1.0),
                LockedAxes::ROTATION_LOCKED,
                LinearDamping(0.0),
                GravityScale(2.0),
                Transform::from_xyz(0.0, 2.0, 25.0),
            ),
            (
                GlobalTransform::default(),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
                Weapon {
                    weapon_type,
                    fire_rate: def.weapon.fire_rate,
                    fire_timer: 0.0,
                    ammo: def.weapon.ammo,
                    max_ammo: def.weapon.ammo,
                    reload_time: def.weapon.reload_time,
                    reload_timer: 0.0,
                    reloading: false,
                },
                HeroInstance::new(def),
                Health::new(def.max_hp),
                SprintAbility::default(),
                ShapeCaster::new(
                    Collider::sphere(0.35),
                    Vec3::new(0.0, -0.5, 0.0),
                    Quat::IDENTITY,
                    Dir3::NEG_Y,
                )
                .with_max_distance(GROUND_CHECK_DIST)
                .with_ignore_self(true),
            ),
        ))
        .with_children(|parent| {
            parent.spawn((
                Camera3d::default(),
                PlayerCamera::default(),
                Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
            ));
        })
        .id();

    // Breacher gets a mine counter
    if matches!(def.kit, crate::heroes::definition::HeroAbilityKit::Breacher { .. }) {
        commands.entity(entity_id).insert(crate::heroes::abilities::ActiveMineCount(0));
    }
}
```

Also add `use crate::weapons::hitscan::WeaponType;` to the imports in `controller.rs` (if not already present).

Note: `WeaponType::Shotgun` is defined in Task 5. The code will compile once Task 5 is done; for this task, the `if def.weapon.pellets > 1` branch can temporarily use `WeaponType::Hitscan` as a placeholder — just keep pellets=1 for all heroes until Task 5 adds the variant. To do this, simplify the weapon_type assignment temporarily:

```rust
let weapon_type = WeaponType::Hitscan {
    damage: def.weapon.damage,
    range: def.weapon.range,
};
```

Then update it in Task 5.

- [ ] **Step 4: Add cursor unlock for `HeroSelect` in `src/player/mod.rs`**

```rust
.add_systems(OnEnter(AppState::HeroSelect), unlock_cursor_on_menu)
```

(Reuse the existing `unlock_cursor_on_menu` function — same behavior needed.)

- [ ] **Step 5: Add `draw_hero_select` to `src/ui/mod.rs`**

Add the system and register it. Add the following imports at the top of `ui/mod.rs`:

```rust
use crate::heroes::roster::{breacher::BREACHER, phantom::PHANTOM, soldier::SOLDIER};
use crate::player::SelectedHero;
```

Add the `ui_camera_enter_hero_select` function (same as `ui_camera_enter_menu` — black background):

```rust
fn ui_camera_enter_hero_select(mut q: Query<&mut Camera, With<UiCamera>>) {
    if let Ok(mut cam) = q.single_mut() {
        cam.clear_color = ClearColorConfig::Custom(Color::BLACK);
    }
}
```

Add the `draw_hero_select` system:

```rust
fn draw_hero_select(
    mut contexts: EguiContexts,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;

    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.heading("SELECT YOUR HERO");
            ui.add_space(24.0);

            ui.horizontal(|ui| {
                let heroes: &[(&crate::heroes::definition::HeroDefinition, &str)] = &[
                    (&SOLDIER, "Assault rifle\nHeal field (E)\nTactical Visor (Q)"),
                    (&BREACHER, "Pump shotgun\nProximity Mine (E)\nKinetic Charge (Q)"),
                    (&PHANTOM, "Bolt-action rifle\nDecoy (E)\nThermal Sight (Q)"),
                ];

                let card_w = 220.0_f32;
                let spacing = (ui.available_width() - card_w * 3.0).max(0.0) / 4.0;

                for (def, ability_text) in heroes {
                    ui.add_space(spacing);
                    ui.group(|ui| {
                        ui.set_width(card_w);
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new(def.name).size(22.0).strong());
                            ui.label(egui::RichText::new(def.role).size(14.0)
                                .color(egui::Color32::from_rgb(180, 180, 180)));
                            ui.separator();
                            ui.label(format!("HP: {:.0}   Speed: {:.1}", def.max_hp, def.move_speed));
                            ui.add_space(6.0);
                            ui.label(*ability_text);
                            ui.add_space(10.0);
                            if ui.button(egui::RichText::new("  SELECT  ").size(16.0)).clicked() {
                                commands.insert_resource(SelectedHero(def));
                                next_state.set(AppState::InGame);
                            }
                        });
                    });
                }
            });
        });
    });
    Ok(())
}
```

- [ ] **Step 6: Register new systems in `UiPlugin::build`**

Add to the `impl Plugin for UiPlugin`:

```rust
.add_systems(OnEnter(AppState::HeroSelect), ui_camera_enter_hero_select)
.add_systems(EguiPrimaryContextPass, draw_hero_select.run_if(in_state(AppState::HeroSelect)))
```

Also update `draw_main_menu` — change the Play button to go to `HeroSelect`:

```rust
if ui.button("  Play  ").clicked() {
    next_state.set(AppState::HeroSelect);
}
```

- [ ] **Step 7: Verify compile**

```bash
cargo check
```

- [ ] **Step 8: Play test**

```bash
cargo run
```

Expected: Play button → hero select screen with 3 cards → click "SELECT" on any hero → game starts → check HUD shows 2 ability slots (E and Q).

- [ ] **Step 9: Commit**

```bash
git add src/main.rs src/player/controller.rs src/player/mod.rs src/ui/mod.rs
git commit -m "feat(ui): hero select screen with HeroSelect state and SelectedHero resource"
```

---

## Chunk 2: New Abilities

### Task 5: Shotgun weapon type for Breacher

**Files:**
- Modify: `src/weapons/hitscan.rs`
- Modify: `src/player/controller.rs` (update weapon_type logic in spawn_player)

- [ ] **Step 1: Add `WeaponType::Shotgun` to `src/weapons/hitscan.rs`**

Add the variant to the enum:

```rust
pub enum WeaponType {
    Hitscan { damage: f32, range: f32 },
    Projectile { damage: f32, speed: f32, lifetime: f32 },
    Shotgun { damage_per_pellet: f32, pellets: u8, spread_degrees: f32 },
}
```

- [ ] **Step 2: Update `fire_hitscan` to handle `Shotgun`**

In `fire_hitscan`, the `damage` extraction happens before firing. For shotgun, each pellet spawns its own projectile with random spread. Replace the single-projectile spawn block with a loop:

```rust
// Determine damage and fire count
let (pellet_damage, pellet_count, spread_rad) = match weapon.weapon_type {
    WeaponType::Hitscan { damage, .. }     => (damage, 1u8, 0.0f32),
    WeaponType::Projectile { damage, .. }  => (damage, 1u8, 0.0f32),
    WeaponType::Shotgun { damage_per_pellet, pellets, spread_degrees } =>
        (damage_per_pellet, pellets, spread_degrees.to_radians()),
};

// During tactical visor: only fires if Soldier kit (shotgun heroes can't have visor)
let ult_active = hero_query.single().map(|h| h.abilities.ult.is_active()).unwrap_or(false);
let can_fire = if ult_active { weapon.can_fire_ult() } else { weapon.can_fire() };
if !input.fire_primary || !can_fire { return; }

let origin    = cam_transform.translation();
let cam_fwd   = cam_transform.forward();

let base_dir: Vec3 = if ult_active {
    let ult_range = hero_query.single().map(|h| {
        if let HeroAbilityKit::Soldier { ult_aim_range, .. } = &h.def.kit { *ult_aim_range } else { 10.0 }
    }).unwrap_or(10.0);
    find_auto_aim_dir(origin, *cam_fwd, ult_range, &enemy_query)
        .map(|d| *d).unwrap_or(*cam_fwd)
} else {
    *cam_fwd
};

// Spawn one projectile per pellet
use bevy::math::Quat;
for i in 0..pellet_count {
    let dir = if spread_rad > 0.0 {
        // Deterministic spread using pellet index as seed offset
        let angle = if pellet_count == 1 { 0.0 } else {
            let t = i as f32 / (pellet_count - 1) as f32 * 2.0 - 1.0;
            t * spread_rad
        };
        // Rotate around an arbitrary perpendicular axis
        let perp = base_dir.cross(Vec3::Y).normalize_or_zero();
        let rot = Quat::from_axis_angle(perp.try_into().unwrap_or(Dir3::Y), angle);
        *(rot * base_dir).try_normalize().unwrap_or(base_dir.try_into().unwrap_or(Dir3::Z))
    } else {
        base_dir
    };
    let projectile_entity = commands.spawn((
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.player_material.clone()),
        Transform::from_translation(origin),
        Projectile {
            damage: pellet_damage,
            source: player_entity,
            velocity: dir * 170.0,
            lifetime: Timer::from_seconds(2.0, TimerMode::Once),
        },
    )).id();

    if i == 0 {
        vfx_writer.write(crate::vfx::VfxEvent::MuzzleFlash { origin, direction: base_dir });
        vfx_writer.write(crate::vfx::VfxEvent::ProjectileTrail { entity: projectile_entity });
    }
}

if !ult_active { weapon.ammo -= 1; }
weapon.fire_timer = 1.0 / weapon.fire_rate;
```

Note: the spread uses a deterministic fan pattern. A simpler but less uniform approach using `sin/cos` on indices is acceptable. This is tunable later.

- [ ] **Step 3: Update `spawn_player` weapon_type assignment in `src/player/controller.rs`**

Replace the temporary `WeaponType::Hitscan` placeholder with the real pellet check:

```rust
let weapon_type = if def.weapon.pellets > 1 {
    WeaponType::Shotgun {
        damage_per_pellet: def.weapon.damage,
        pellets: def.weapon.pellets,
        spread_degrees: 5.0,
    }
} else {
    WeaponType::Hitscan {
        damage: def.weapon.damage,
        range: def.weapon.range,
    }
};
```

- [ ] **Step 4: Fix `can_fire` / damage extraction in `fire_hitscan`**

Remove the old `damage` extraction at the top of `fire_hitscan` (it's now folded into the pellet logic above). Also update any remaining `weapon.weapon_type` match arms that don't handle `Shotgun`. In `bot_attack` in `src/ai/bot.rs`, the bot damage extraction is:

```rust
let damage = match weapon.weapon_type {
    WeaponType::Hitscan { damage, .. } => damage,
    _ => 8.0,
};
```

The `_` arm already handles `Shotgun`, so no change needed there.

- [ ] **Step 5: Verify compile**

```bash
cargo check
```

- [ ] **Step 6: Play test as Breacher**

```bash
cargo run
```

Expected: Select Breacher → shoot → 6 projectiles per shot in a spread pattern.

- [ ] **Step 7: Commit**

```bash
git add src/weapons/hitscan.rs src/player/controller.rs
git commit -m "feat(weapons): add Shotgun weapon type with pellet spread for Breacher"
```

---

### Task 6: Breacher E — Proximity Mine

**Files:**
- Modify: `src/heroes/abilities.rs`
- Modify: `src/heroes/mod.rs`

- [ ] **Step 1: Add `ProximityMine` and `ActiveMineCount` to `src/heroes/abilities.rs`**

Add near the top (after existing imports):

```rust
use std::collections::HashMap;
use crate::game::{GameWorld, Team, TeamSide};
use crate::weapons::damage::DamageEvent;
use bevy::ecs::message::MessageWriter as DamageWriter;
```

Add the components:

```rust
/// Placed by Breacher's E ability. Detonates on enemy proximity.
#[derive(Component)]
pub struct ProximityMine {
    pub damage: f32,
    pub radius: f32,
    pub owner: Entity,
    pub owner_team: TeamSide,
}

/// Tracks how many mines Breacher currently has active.
#[derive(Component, Default)]
pub struct ActiveMineCount(pub u32);
```

- [ ] **Step 2: Add the `tick_proximity_mines` system**

```rust
/// Detonate mines when an enemy enters their radius.
pub fn tick_proximity_mines(
    mut commands: Commands,
    mine_query: Query<(Entity, &ProximityMine, &Transform)>,
    target_query: Query<(Entity, &Transform, &Team), With<crate::weapons::damage::Health>>,
    mut mine_count_query: Query<&mut ActiveMineCount>,
    player_query: Query<Entity, With<crate::player::controller::Player>>,
    mut damage_writer: DamageWriter<DamageEvent>,
) {
    let player_entity = player_query.single().ok();

    for (mine_entity, mine, mine_tf) in &mine_query {
        for (target_entity, target_tf, target_team) in &target_query {
            if target_team.0 == mine.owner_team { continue; } // friendly fire
            let dist = mine_tf.translation.distance(target_tf.translation);
            if dist <= mine.radius {
                damage_writer.write(DamageEvent {
                    target: target_entity,
                    amount: mine.damage,
                    source: mine.owner,
                });
                commands.entity(mine_entity).despawn();
                // Decrement mine counter on owner if still alive
                if let Some(pe) = player_entity {
                    if pe == mine.owner {
                        if let Ok(mut count) = mine_count_query.get_mut(pe) {
                            count.0 = count.0.saturating_sub(1);
                        }
                    }
                }
                break; // mine detonated — stop checking targets
            }
        }
    }
}
```

- [ ] **Step 3: Wire Breacher E in `use_abilities`**

In the `HeroAbilityKit::Breacher { .. }` arm, add mine placement logic. Replace the stub comment:

```rust
HeroAbilityKit::Breacher {
    mine_damage, mine_radius, mine_max, e_cooldown: _,
    charge_distance: _, charge_damage: _, charge_duration: _, charge_cooldown: _,
} => {
    let mine_damage = *mine_damage;
    let mine_radius = *mine_radius;
    let mine_max = *mine_max;

    // E — Proximity Mine
    if input.ability_e && hero.abilities.e.is_ready() {
        // Check mine count on player entity
        // (ActiveMineCount is added to player by spawn_player for Breacher)
        // We need the player entity — get it from the query's entity
        // Use a separate mine_count param — add it to use_abilities signature below
    }
    // Q — Kinetic Charge (Task 7)
}
```

Actually, to access `ActiveMineCount` we need to add it as a query param to `use_abilities`. Update the function signature to add:

```rust
mut mine_count_query: Query<&mut ActiveMineCount, With<Player>>,
```

And the E arm becomes:

```rust
// E — Proximity Mine
if input.ability_e && hero.abilities.e.is_ready() {
    let can_place = mine_count_query.single().map(|c| c.0 < mine_max).unwrap_or(false);
    if can_place {
        if let Ok(cam_tf) = camera_query.single() {
            let pos = cam_tf.translation() + Vec3::new(0.0, -1.0, 0.0); // at feet
            hero.abilities.e.activate();
            if let Ok(mut count) = mine_count_query.single_mut() {
                count.0 += 1;
            }
            commands.spawn((
                GameWorld,
                ProximityMine {
                    damage: mine_damage,
                    radius: mine_radius,
                    owner: player_entity,
                    owner_team: TeamSide::Blue,
                },
                Transform::from_translation(pos),
                GlobalTransform::default(),
                // Small visible sphere
                Mesh3d(mine_mesh.clone()),
                MeshMaterial3d(mine_material.clone()),
            ));
        }
    }
}
```

This requires mine mesh/material handles. Add a `MineAssets` resource similar to `BioticFieldAssets`:

```rust
#[derive(Resource)]
pub struct MineAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

pub fn setup_mine_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(MineAssets {
        mesh: meshes.add(Sphere::new(0.15)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.5, 0.0),
            ..default()
        }),
    });
}
```

Update `use_abilities` signature to also take `mine_assets: Option<Res<MineAssets>>` and use `mine_assets.as_ref()?.mesh.clone()`.

Full updated `use_abilities` Breacher E arm (incorporating mine mesh):

```rust
HeroAbilityKit::Breacher { mine_damage, mine_radius, mine_max, .. } => {
    let mine_damage = *mine_damage;
    let mine_radius = *mine_radius;
    let mine_max    = *mine_max;

    // E — Proximity Mine
    if input.ability_e && hero.abilities.e.is_ready() {
        let count_ok = mine_count_query.single().map(|c| c.0 < mine_max).unwrap_or(false);
        if count_ok {
            if let (Ok(cam_tf), Some(mine_assets)) = (camera_query.single(), mine_assets.as_ref()) {
                let pos = cam_tf.translation() + Vec3::new(0.0, -1.2, 0.0);
                hero.abilities.e.activate();
                if let Ok(mut count) = mine_count_query.single_mut() { count.0 += 1; }
                commands.spawn((
                    GameWorld,
                    ProximityMine {
                        damage: mine_damage, radius: mine_radius,
                        owner: player_entity, owner_team: TeamSide::Blue,
                    },
                    Transform::from_translation(pos),
                    GlobalTransform::default(),
                    Mesh3d(mine_assets.mesh.clone()),
                    MeshMaterial3d(mine_assets.material.clone()),
                    Visibility::Visible,
                    InheritedVisibility::default(),
                    ViewVisibility::default(),
                ));
            }
        }
    }

    // Q — Kinetic Charge (Task 7)
}
```

- [ ] **Step 4: Update `use_abilities` full signature**

The function now needs extra params. Updated signature:

```rust
pub fn use_abilities(
    input: Res<InputState>,
    mut query: Query<(Entity, &mut HeroInstance, Has<Respawning>), With<Player>>,
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    spatial_query: SpatialQuery,
    assets: Option<Res<BioticFieldAssets>>,
    mine_assets: Option<Res<MineAssets>>,
    mut mine_count_query: Query<&mut ActiveMineCount, With<Player>>,
    mut commands: Commands,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
)
```

- [ ] **Step 5: Register new systems in `src/heroes/mod.rs`**

Update imports:

```rust
use abilities::{
    charge_ultimate, setup_biotic_field_assets, setup_mine_assets, tick_abilities,
    tick_biotic_fields, tick_proximity_mines, use_abilities, BioticFieldMaterial,
};
```

Add to `build`:

```rust
.add_systems(Startup, setup_mine_assets)
.add_systems(Update, tick_proximity_mines.run_if(in_state(crate::AppState::InGame)));
```

Wait, the existing update systems don't use `run_if` directly — they're in a tuple. Update the tuple:

```rust
.add_systems(
    Update,
    (tick_abilities, use_abilities, tick_biotic_fields, charge_ultimate, tick_proximity_mines),
)
```

But we need `run_if(in_state(AppState::InGame))` on the new system. Add it inline:

```rust
(
    tick_abilities,
    use_abilities,
    tick_biotic_fields,
    charge_ultimate,
    tick_proximity_mines,
)
```

(All these systems already access game-world entities that only exist in InGame, so skipping the state guard is fine for now. Optionally wrap them all.)

- [ ] **Step 6: Verify compile**

```bash
cargo check
```

- [ ] **Step 7: Play test as Breacher**

```bash
cargo run
```

Expected: Select Breacher → press E → small orange sphere appears at feet → walk an enemy bot over it → it explodes (enemy takes 80 damage). Max 2 mines active.

- [ ] **Step 8: Commit**

```bash
git add src/heroes/abilities.rs src/heroes/mod.rs
git commit -m "feat(heroes): Breacher E - Proximity Mine"
```

---

### Task 7: Breacher Q — Kinetic Charge

**Files:**
- Modify: `src/heroes/abilities.rs`
- Modify: `src/heroes/mod.rs`

- [ ] **Step 1: Add `KineticCharge` component to `src/heroes/abilities.rs`**

```rust
use std::collections::HashSet;

/// Added to the player entity while Breacher's Q (Kinetic Charge) is active.
#[derive(Component)]
pub struct KineticCharge {
    pub remaining: f32,
    pub direction: Vec3,
    pub damage: f32,
    /// Entities already damaged this charge (prevent double-hit).
    pub hit: HashSet<Entity>,
}
```

- [ ] **Step 2: Add `tick_kinetic_charge` system**

```rust
pub fn tick_kinetic_charge(
    mut commands: Commands,
    mut query: Query<(Entity, &mut KineticCharge, &mut LinearVelocity), With<Player>>,
    target_query: Query<(Entity, &Transform, &Team), With<crate::weapons::damage::Health>>,
    player_tf_query: Query<(&Transform, &Team), With<Player>>,
    mut damage_writer: DamageWriter<DamageEvent>,
    time: Res<Time>,
) {
    let Ok((player_entity, mut charge, mut vel)) = query.single_mut() else { return };
    let Ok((player_tf, player_team)) = player_tf_query.single() else { return };

    charge.remaining = (charge.remaining - time.delta_secs()).max(0.0);

    // Override velocity with charge direction
    let charge_speed = 8.0 / 0.4; // distance / duration = units per second
    vel.x = charge.direction.x * charge_speed;
    vel.y = 0.0;
    vel.z = charge.direction.z * charge_speed;

    // Check proximity hits
    for (target_entity, target_tf, target_team) in &target_query {
        if target_team.0 == player_team.0 { continue; }
        if charge.hit.contains(&target_entity) { continue; }
        let dist = player_tf.translation.distance(target_tf.translation);
        if dist <= 1.2 {
            damage_writer.write(DamageEvent {
                target: target_entity,
                amount: charge.damage,
                source: player_entity,
            });
            charge.hit.insert(target_entity);
        }
    }

    if charge.remaining <= 0.0 {
        commands.entity(player_entity).remove::<KineticCharge>();
    }
}
```

- [ ] **Step 3: Wire Breacher Q in `use_abilities`**

In the `HeroAbilityKit::Breacher` arm, add the Q logic after the E block:

```rust
// Q — Kinetic Charge
if input.ability_q && hero.ultimate_charge >= 100.0 && hero.abilities.ult.is_ready() {
```

Wait — Breacher Q is cooldown-based (not charge-based). Check the spec: `charge_cooldown: 8.0` and the ult slot has `cooldown_max = charge_cooldown`. The ult charge check should NOT apply. Use only the slot readiness check:

```rust
// Q — Kinetic Charge (cooldown-based, not charge-gated)
if input.ability_q && hero.abilities.ult.is_ready() {
    if let Ok(cam_tf) = camera_query.single() {
        let fwd = cam_tf.forward();
        let dir = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
        hero.abilities.ult.activate();
        commands.entity(player_entity).insert(KineticCharge {
            remaining: charge_duration,
            direction: dir,
            damage: charge_damage,
            hit: HashSet::new(),
        });
    }
}
```

This requires binding `charge_duration` and `charge_damage` from the pattern. Update the Breacher arm pattern:

```rust
HeroAbilityKit::Breacher {
    mine_damage, mine_radius, mine_max,
    charge_damage, charge_duration, ..
} => {
    let mine_damage    = *mine_damage;
    let mine_radius    = *mine_radius;
    let mine_max       = *mine_max;
    let charge_damage  = *charge_damage;
    let charge_duration = *charge_duration;
    // E arm ...
    // Q arm ...
}
```

- [ ] **Step 4: Register `tick_kinetic_charge` in `src/heroes/mod.rs`**

Update imports to add `tick_kinetic_charge`:

```rust
use abilities::{
    charge_ultimate, setup_biotic_field_assets, setup_mine_assets, tick_abilities,
    tick_biotic_fields, tick_kinetic_charge, tick_proximity_mines, use_abilities, BioticFieldMaterial,
};
```

Add to Update systems tuple:

```rust
(tick_abilities, use_abilities, tick_biotic_fields, charge_ultimate,
 tick_proximity_mines, tick_kinetic_charge)
```

- [ ] **Step 5: Verify compile**

```bash
cargo check
```

- [ ] **Step 6: Play test as Breacher**

```bash
cargo run
```

Expected: Select Breacher → press Q → character dashes forward rapidly for ~0.4s, dealing 50 damage to any bot in the path. Cooldown indicator shows on Q slot.

- [ ] **Step 7: Commit**

```bash
git add src/heroes/abilities.rs src/heroes/mod.rs
git commit -m "feat(heroes): Breacher Q - Kinetic Charge dash"
```

---

### Task 8: Per-instance bot materials + Phantom E — Decoy

**Files:**
- Modify: `src/ai/bot.rs`
- Modify: `src/heroes/abilities.rs`
- Modify: `src/heroes/mod.rs`

- [ ] **Step 1: Update `spawn_bots` to use per-instance materials**

Currently bots share one `bot_mat` handle. Change it to create a fresh material per bot.

In `src/ai/bot.rs`, replace:

```rust
let bot_mat = materials.add(StandardMaterial {
    base_color: Color::srgb(0.9, 0.4, 0.1),
    ..default()
});
```

With per-bot material inside the loop:

```rust
// Remove the shared bot_mat line above the loop, and inside the loop:
let bot_mat = materials.add(StandardMaterial {
    base_color: Color::srgb(0.9, 0.4, 0.1),
    ..default()
});
```

Move the `materials.add(...)` call inside the `for (i, name)` loop, before the `commands.spawn`.

- [ ] **Step 2: Add `Decoy` component and `tick_decoys` system to `src/heroes/abilities.rs`**

```rust
/// Spawned by Phantom's E ability. Walks forward to attract bot fire.
#[derive(Component)]
pub struct Decoy {
    pub timer: Timer,
    pub direction: Vec3,
    pub speed: f32,
}

pub fn tick_decoys(
    mut commands: Commands,
    mut query: Query<(Entity, &mut Decoy, &mut Transform)>,
    time: Res<Time>,
) {
    for (entity, mut decoy, mut tf) in &mut query {
        decoy.timer.tick(time.delta());
        tf.translation += decoy.direction * decoy.speed * time.delta_secs();
        if decoy.timer.just_finished() {
            commands.entity(entity).despawn();
        }
    }
}
```

- [ ] **Step 3: Add `DecoyAssets` resource**

```rust
#[derive(Resource)]
pub struct DecoyAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

pub fn setup_decoy_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(DecoyAssets {
        mesh: meshes.add(Capsule3d::new(0.4, 1.0)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.6, 0.6, 1.0), // bluish tint — distinct from orange bots
            ..default()
        }),
    });
}
```

- [ ] **Step 4: Wire Phantom E in `use_abilities`**

Add `decoy_assets: Option<Res<DecoyAssets>>` to the `use_abilities` signature.

In the `HeroAbilityKit::Phantom { .. }` arm:

```rust
HeroAbilityKit::Phantom { decoy_duration, decoy_speed, thermal_duration: _, .. } => {
    let decoy_duration = *decoy_duration;
    let decoy_speed    = *decoy_speed;

    // E — Decoy
    if input.ability_e && hero.abilities.e.is_ready() {
        if let (Ok(cam_tf), Some(decoy_assets)) = (camera_query.single(), decoy_assets.as_ref()) {
            let fwd  = cam_tf.forward();
            let dir  = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
            let pos  = cam_tf.translation();
            hero.abilities.e.activate();
            commands.spawn((
                GameWorld,
                Decoy {
                    timer: Timer::from_seconds(decoy_duration, TimerMode::Once),
                    direction: dir,
                    speed: decoy_speed,
                },
                crate::game::Team(TeamSide::Blue),
                crate::weapons::damage::Health::new(1.0),
                Transform::from_translation(pos),
                GlobalTransform::default(),
                Mesh3d(decoy_assets.mesh.clone()),
                MeshMaterial3d(decoy_assets.material.clone()),
                Visibility::Visible,
                InheritedVisibility::default(),
                ViewVisibility::default(),
            ));
        }
    }

    // Q — Thermal Sight (Task 9)
}
```

- [ ] **Step 5: Register new symbols in `src/heroes/mod.rs`**

Update imports:

```rust
use abilities::{
    charge_ultimate, setup_biotic_field_assets, setup_decoy_assets, setup_mine_assets,
    tick_abilities, tick_biotic_fields, tick_decoys, tick_kinetic_charge,
    tick_proximity_mines, use_abilities, BioticFieldMaterial,
};
```

Add to Startup and Update:

```rust
.add_systems(Startup, (setup_biotic_field_assets, setup_mine_assets, setup_decoy_assets))
.add_systems(
    Update,
    (tick_abilities, use_abilities, tick_biotic_fields, charge_ultimate,
     tick_proximity_mines, tick_kinetic_charge, tick_decoys),
)
```

- [ ] **Step 6: Verify compile**

```bash
cargo check
```

- [ ] **Step 7: Play test as Phantom**

```bash
cargo run
```

Expected: Select Phantom → press E → a bluish capsule appears and walks forward for 3s → bots nearby re-target the decoy instead of the player → decoy despawns after 3s.

- [ ] **Step 8: Commit**

```bash
git add src/ai/bot.rs src/heroes/abilities.rs src/heroes/mod.rs
git commit -m "feat(heroes): per-instance bot materials and Phantom E - Decoy"
```

---

### Task 9: Phantom Q — Thermal Sight

**Files:**
- Modify: `src/heroes/abilities.rs`
- Modify: `src/heroes/mod.rs`

- [ ] **Step 1: Add `ThermalSight`, `ThermalHighlight`, and `ThermalSightAssets` to `src/heroes/abilities.rs`**

```rust
/// Added to the player while Phantom's Q (Thermal Sight) is active.
#[derive(Component)]
pub struct ThermalSight {
    pub remaining: f32,
}

/// Added to each bot entity while Thermal Sight is active. Stores original material.
#[derive(Component)]
pub struct ThermalHighlight {
    pub original: Handle<StandardMaterial>,
}

/// Pre-built highlight material for Thermal Sight.
#[derive(Resource)]
pub struct ThermalSightAssets {
    pub highlight_material: Handle<StandardMaterial>,
}

pub fn setup_thermal_assets(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ThermalSightAssets {
        highlight_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.0, 1.0, 1.0), // bright cyan
            emissive: bevy::color::LinearRgba::new(0.0, 2.0, 2.0, 1.0),
            ..default()
        }),
    });
}
```

- [ ] **Step 2: Add `tick_thermal_sight` system**

```rust
pub fn tick_thermal_sight(
    mut commands: Commands,
    mut player_query: Query<(Entity, &mut ThermalSight), With<Player>>,
    mut bot_query: Query<(Entity, &mut MeshMaterial3d<StandardMaterial>), With<crate::ai::bot::BotController>>,
    highlight_query: Query<&ThermalHighlight>,
    assets: Option<Res<ThermalSightAssets>>,
    time: Res<Time>,
) {
    let Ok((player_entity, mut sight)) = player_query.single_mut() else { return };
    let Some(assets) = assets else { return };

    sight.remaining = (sight.remaining - time.delta_secs()).max(0.0);

    // First frame: apply highlight to all bots
    if highlight_query.is_empty() {
        for (bot_entity, mut mat_handle) in &mut bot_query {
            let original = mat_handle.0.clone();
            commands.entity(bot_entity).insert(ThermalHighlight { original });
            mat_handle.0 = assets.highlight_material.clone();
        }
    }

    // Expired: restore all bots
    if sight.remaining <= 0.0 {
        for (bot_entity, mut mat_handle) in &mut bot_query {
            if let Ok(highlight) = highlight_query.get(bot_entity) {
                mat_handle.0 = highlight.original.clone();
                commands.entity(bot_entity).remove::<ThermalHighlight>();
            }
        }
        commands.entity(player_entity).remove::<ThermalSight>();
    }
}
```

- [ ] **Step 3: Wire Phantom Q in `use_abilities`**

In the `HeroAbilityKit::Phantom` arm, after the E block, add:

```rust
// Q — Thermal Sight (charge-based)
if input.ability_q && hero.ultimate_charge >= 100.0 && hero.abilities.ult.is_ready()
    && !thermal_active
{
    hero.abilities.ult.activate();
    hero.ultimate_charge = 0.0;
    commands.entity(player_entity).insert(ThermalSight { remaining: thermal_duration });
}
```

`thermal_active` needs to be detected. Add a `Has<ThermalSight>` check to the player query. Change the player query to:

```rust
mut query: Query<(Entity, &mut HeroInstance, Has<Respawning>, Has<ThermalSight>), With<Player>>,
```

And destructure:

```rust
let Ok((player_entity, mut hero, is_respawning, thermal_active)) = query.single_mut() else { return };
```

Also bind `thermal_duration` from the Phantom kit pattern:

```rust
HeroAbilityKit::Phantom { decoy_duration, decoy_speed, thermal_duration, .. } => {
    let decoy_duration  = *decoy_duration;
    let decoy_speed     = *decoy_speed;
    let thermal_duration = *thermal_duration;
    // E arm...
    // Q arm...
}
```

- [ ] **Step 4: Register in `src/heroes/mod.rs`**

Update imports:

```rust
use abilities::{
    charge_ultimate, setup_biotic_field_assets, setup_decoy_assets, setup_mine_assets,
    setup_thermal_assets, tick_abilities, tick_biotic_fields, tick_decoys, tick_kinetic_charge,
    tick_proximity_mines, tick_thermal_sight, use_abilities, BioticFieldMaterial,
};
```

Add `setup_thermal_assets` to Startup and `tick_thermal_sight` to Update.

- [ ] **Step 5: Verify compile**

```bash
cargo check
```

- [ ] **Step 6: Play test as Phantom**

```bash
cargo run
```

Expected: Select Phantom → deal damage until charge bar fills to 100 → press Q → all bots turn bright cyan through walls → after 5s, bots return to original orange color.

- [ ] **Step 7: Run all tests**

```bash
cargo test
```

Expected: all tests pass.

- [ ] **Step 8: Commit**

```bash
git add src/heroes/abilities.rs src/heroes/mod.rs
git commit -m "feat(heroes): Phantom Q - Thermal Sight highlights enemies through walls"
```

---

*Plan complete. Use superpowers:subagent-driven-development to execute tasks sequentially.*

