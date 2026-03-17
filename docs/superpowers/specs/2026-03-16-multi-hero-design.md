# Multi-Hero System Design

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
