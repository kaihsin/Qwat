# Character VFX Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Apex-style damage number pop-ups, head/body hitbox split with 1.5× headshot multiplier, and per-hero glTF model slot wiring (capsule fallback until art ships).

**Architecture:** Three independent subsystems share one prerequisite: `DamageEvent` gains `is_headshot: bool`. Hitbox split uses a `HeadZone` child entity per character detected by `move_projectiles`. Damage numbers accumulate per-target in a `DmgAccumulator` resource and render via an egui overlay system. Hero models are loaded at startup via `AssetServer` and attached as `SceneRoot` children; the physics capsule stays authoritative.

**Tech Stack:** Bevy 0.18, avian3d (physics + `SpatialQuery`), bevy_egui (`EguiPrimaryContextPass`), bevy_hanabi (no changes). All tests: `cargo test`.

---

## Chunk 1: Foundation — `DamageEvent.is_headshot` + HeadZone hitboxes

### Task 1: Add `is_headshot` to `DamageEvent`

**Files:**
- Modify: `src/weapons/damage.rs`
- Modify: `src/weapons/projectile.rs` (only `DamageEvent` construction site)

- [ ] **Step 1: Add the field**

In `src/weapons/damage.rs`, update the struct:

```rust
#[derive(Message, Clone)]
pub struct DamageEvent {
    pub target: Entity,
    pub amount: f32,
    pub source: Entity,
    pub is_headshot: bool,   // ← new
}
```

- [ ] **Step 2: Update the only construction site**

In `src/weapons/projectile.rs`, line ~90, the `DamageEvent` write:

```rust
damage_writer.write(DamageEvent {
    target: hit.entity,
    amount: projectile.damage,
    source: projectile.source,
    is_headshot: false,   // ← add
});
```

- [ ] **Step 3: Verify it compiles**

```bash
cargo check
```
Expected: no errors. The compiler will catch any missed construction sites.

- [ ] **Step 4: Commit**

```bash
git add src/weapons/damage.rs src/weapons/projectile.rs
git commit -m "feat(damage): add is_headshot field to DamageEvent"
```

---

### Task 2: `HeadZone` component + head child on bots

**Files:**
- Modify: `src/weapons/damage.rs`
- Modify: `src/ai/bot.rs`

- [ ] **Step 1: Write the failing test**

Add to the bottom of `src/ai/bot.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::damage::HeadZone;
    use crate::game::GameWorld;

    #[test]
    fn head_zone_component_is_defined() {
        // Compile-time proof that HeadZone is importable and is a Component.
        // The real integration check is spawn_bots — tested by running the game.
        fn _assert_component<T: bevy::prelude::Component>() {}
        _assert_component::<HeadZone>();
        _assert_component::<GameWorld>();
    }
}
```

- [ ] **Step 2: Run test — expect compile failure**

```bash
cargo test -p qwat head_zone_component_is_defined 2>&1 | head -20
```
Expected: compile error — `HeadZone` not found.

- [ ] **Step 3: Add `HeadZone` component to `src/weapons/damage.rs`**

Below the `SpawnShield` struct, add:

```rust
/// Marker for the head hitbox child entity on characters.
/// No Health, no mesh — purely a physics trigger for headshot classification.
#[derive(Component)]
pub struct HeadZone;
```

- [ ] **Step 4: Spawn `HeadZone` child on each bot in `src/ai/bot.rs`**

In `spawn_bots`, the existing spawn block ends at line ~88 with `));`. Chain `.with_child(...)` directly after that closing `));` and before the `}` of the `for` loop — do not rewrite the bundle:

```rust
        // Existing: commands.spawn(( (...), (...) ));
        // Change the closing ));  to:
        ))
        .with_child((
            Collider::sphere(0.25),
            Transform::from_xyz(0.0, 0.9, 0.0),
            HeadZone,
            GameWorld,   // required: despawn_game_world uses bare despawn()
        ));
```

Also add `HeadZone` to the import at the top of `src/ai/bot.rs`:

```rust
use crate::weapons::damage::{Health, HeadZone};
```

- [ ] **Step 5: Run test — expect pass**

```bash
cargo test -p qwat head_zone_component_is_defined
```
Expected: `test tests::head_zone_component_is_defined ... ok`

- [ ] **Step 6: Full compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 7: Commit**

```bash
git add src/weapons/damage.rs src/ai/bot.rs
git commit -m "feat(hitbox): add HeadZone component and head child collider on bots"
```

---

### Task 3: Head zone detection + 1.5× multiplier in `move_projectiles`

**Files:**
- Modify: `src/weapons/projectile.rs`

The current `move_projectiles` function checks `has_health.contains(hit.entity)`. We extend it to also check for `HeadZone`.

- [ ] **Step 1: Write the failing test**

Add to `src/weapons/projectile.rs`:

```rust
#[cfg(test)]
mod tests {
    use crate::weapons::damage::HeadZone;

    #[test]
    fn headshot_multiplier_constant_is_correct() {
        // 1.5× headshot multiplier — spec requirement
        assert!((HEADSHOT_MULTIPLIER - 1.5).abs() < f32::EPSILON);
    }
}
```

- [ ] **Step 2: Run test — expect compile failure**

```bash
cargo test -p qwat headshot_multiplier_constant_is_correct 2>&1 | head -10
```
Expected: `HEADSHOT_MULTIPLIER` not found.

- [ ] **Step 3: Add the constant**

At the top of `src/weapons/projectile.rs`, after imports:

```rust
const HEADSHOT_MULTIPLIER: f32 = 1.5;
```

- [ ] **Step 4: Run test — expect pass**

```bash
cargo test -p qwat headshot_multiplier_constant_is_correct
```
Expected: `ok`

- [ ] **Step 5: Add `HeadZone` + `ChildOf` queries to `move_projectiles`**

Update the function signature to add two new queries:

```rust
pub fn move_projectiles(
    mut commands: Commands,
    mut projectile_query: Query<(Entity, &mut Projectile, &mut Transform)>,
    spatial_query: SpatialQuery,
    has_health: Query<(), With<crate::weapons::damage::Health>>,
    head_zones: Query<&ChildOf, With<crate::weapons::damage::HeadZone>>,  // ← new
    time: Res<Time>,
    mut damage_writer: MessageWriter<DamageEvent>,
) {
```

- [ ] **Step 6: Replace the hit-resolution block**

After Task 1, the hit block in `src/weapons/projectile.rs` (lines 88–96) looks like:

```rust
            // Only deal damage (and trigger hit marker) if the target can take damage
            if has_health.contains(hit.entity) {
                damage_writer.write(DamageEvent {
                    target: hit.entity,
                    amount: projectile.damage,
                    source: projectile.source,
                    is_headshot: false,
                });
            }
            commands.entity(entity).despawn();
```

Note: `despawn()` is unconditional — the projectile is always despawned on any hit. The replacement preserves this: every branch despawns the projectile.

Replace the inner block above with:

```rust
if let Ok(child_of) = head_zones.get(hit.entity) {
    // Hit the head zone child — resolve to parent, apply multiplier
    damage_writer.write(DamageEvent {
        target: child_of.parent(),
        amount: projectile.damage * HEADSHOT_MULTIPLIER,
        source: projectile.source,
        is_headshot: true,
    });
    commands.entity(entity).despawn();
} else if has_health.contains(hit.entity) {
    // Hit body directly
    damage_writer.write(DamageEvent {
        target: hit.entity,
        amount: projectile.damage,
        source: projectile.source,
        is_headshot: false,
    });
    commands.entity(entity).despawn();
} else {
    // Geometry hit — no damage, just despawn
    commands.entity(entity).despawn();
}
```

Note: `ChildOf::parent()` returns the parent `Entity`. Import `bevy::prelude::ChildOf` is available via `bevy::prelude::*`.

- [ ] **Step 7: Full compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 8: Commit**

```bash
git add src/weapons/projectile.rs
git commit -m "feat(hitbox): detect HeadZone hits, apply 1.5x headshot multiplier"
```

---

### Task 4: Gold crosshair flash on headshot + player `HeadZone` child

**Files:**
- Modify: `src/ui/mod.rs`
- Modify: `src/player/controller.rs`

- [ ] **Step 1: Add `is_headshot` to `HitMarker`**

In `src/ui/mod.rs`, update the struct:

```rust
#[derive(Resource, Default)]
pub struct HitMarker {
    pub timer: f32,
    pub is_headshot: bool,   // ← new
}
```

- [ ] **Step 2: Update `tick_hit_marker` to record headshot**

Find the existing `tick_hit_marker` function. Update the loop body:

```rust
for event in damage_reader.read() {
    if event.source == player_entity {
        hit_marker.timer = 0.15;
        hit_marker.is_headshot = event.is_headshot;   // ← new
    }
}
```

- [ ] **Step 3: Use `is_headshot` to color the hit `×` flash**

In `draw_hud` (`src/ui/mod.rs`, line ~453), find the `x_color` assignment inside the `if hit_marker.timer > 0.0` block:

```rust
        let x_color = egui::Color32::from_rgba_unmultiplied(255, 60, 60, alpha);
```

Replace that single line with:

```rust
        let x_color = if hit_marker.is_headshot {
            egui::Color32::from_rgba_unmultiplied(255, 215, 0, alpha)  // gold for headshot
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 60, 60, alpha)  // red for body hit
        };
```

The `×` marker (not the crosshair arms) is what flashes on each hit — this is the correct target. The crosshair arms (`crosshair_color`) are controlled by `soldier_ult_active` and are unchanged.

- [ ] **Step 4: Add `HeadZone` child on player spawn**

In `src/player/controller.rs`, `spawn_player` function. After the `.with_children(|parent| { ... })` block that adds the camera (line ~129), add a second `.with_child(...)` on the main entity.

The `.with_children` call is chained on `commands.spawn((...))`. Add another chained call:

```rust
commands
    .spawn((/* player bundle */))
    .with_children(|parent| {
        // existing camera child
        parent.spawn((Camera3d::default(), PlayerCamera::default(), /* ... */));
    })
    .with_child((                              // ← add this
        Collider::sphere(0.25),
        Transform::from_xyz(0.0, 0.9, 0.0),
        HeadZone,
        GameWorld,
    ));
```

Add to imports in `src/player/controller.rs`:

```rust
use crate::weapons::damage::HeadZone;
```

- [ ] **Step 5: Compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 6: Commit**

```bash
git add src/ui/mod.rs src/player/controller.rs
git commit -m "feat(hitbox): gold crosshair on headshot; add HeadZone child to player"
```

---

## Chunk 2: Damage Numbers

### Task 5: `DmgAccumulator` + pure accumulation logic

**Files:**
- Create: `src/vfx/damage_numbers.rs`
- Modify: `src/vfx/mod.rs`

- [ ] **Step 1: Write the failing tests**

Create `src/vfx/damage_numbers.rs` with just the tests first:

```rust
use bevy::prelude::*;
use std::collections::HashMap;

pub struct DmgEntry {
    pub total: f32,
    pub timer: f32,
    pub world_pos: Vec3,
    pub is_headshot: bool,
}

#[derive(Resource, Default)]
pub struct DmgAccumulator(pub HashMap<Entity, DmgEntry>);

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_entity(index: u32) -> Entity {
        // Entity::from_raw is available in Bevy for tests
        Entity::from_raw(index)
    }

    #[test]
    fn accumulate_adds_damage_and_resets_timer() {
        let mut acc = DmgAccumulator::default();
        let e = dummy_entity(1);
        let pos = Vec3::ZERO;

        // First hit
        upsert(&mut acc, e, 25.0, pos, false);
        assert_eq!(acc.0[&e].total, 25.0);
        assert!((acc.0[&e].timer - 0.5).abs() < f32::EPSILON);
        assert!(!acc.0[&e].is_headshot);

        // Second hit — accumulates, resets timer, ORs headshot
        upsert(&mut acc, e, 15.0, pos, true);
        assert_eq!(acc.0[&e].total, 40.0);
        assert!((acc.0[&e].timer - 0.5).abs() < f32::EPSILON);
        assert!(acc.0[&e].is_headshot);
    }

    #[test]
    fn tick_removes_expired_entries() {
        let mut acc = DmgAccumulator::default();
        let e = dummy_entity(2);
        upsert(&mut acc, e, 10.0, Vec3::ZERO, false);

        tick_entries(&mut acc, 0.3);
        assert!(acc.0.contains_key(&e));  // still alive at 0.2s remaining

        tick_entries(&mut acc, 0.3);
        assert!(!acc.0.contains_key(&e));  // expired
    }
}
```

- [ ] **Step 2: Run tests — expect compile failure**

```bash
cargo test -p qwat damage_numbers 2>&1 | head -15
```
Expected: `upsert` and `tick_entries` not found.

- [ ] **Step 3: Implement the pure helper functions**

Add above the `#[cfg(test)]` block:

```rust
pub const ACCUMULATE_WINDOW: f32 = 0.5;

/// Pure logic for upserting a damage hit into the accumulator.
/// Extracted for unit testing; called by `accumulate_damage` system.
pub fn upsert(
    acc: &mut DmgAccumulator,
    target: Entity,
    amount: f32,
    world_pos: Vec3,
    is_headshot: bool,
) {
    let entry = acc.0.entry(target).or_insert(DmgEntry {
        total: 0.0,
        timer: ACCUMULATE_WINDOW,
        world_pos,
        is_headshot: false,
    });
    entry.total += amount;
    entry.timer = ACCUMULATE_WINDOW;  // reset window on each hit
    entry.world_pos = world_pos;
    entry.is_headshot |= is_headshot;
}

/// Pure logic for ticking the accumulator. Extracted for unit testing.
pub fn tick_entries(acc: &mut DmgAccumulator, dt: f32) {
    for entry in acc.0.values_mut() {
        entry.timer -= dt;
    }
    acc.0.retain(|_, e| e.timer > 0.0);
}
```

- [ ] **Step 4: Run tests — expect pass**

```bash
cargo test -p qwat damage_numbers
```
Expected: `accumulate_adds_damage_and_resets_timer ... ok`, `tick_removes_expired_entries ... ok`

- [ ] **Step 5: Commit**

```bash
git add src/vfx/damage_numbers.rs
git commit -m "feat(vfx): DmgAccumulator with accumulate/tick pure logic + tests"
```

---

### Task 6: Bevy systems — `reset_dmg_accumulator`, `accumulate_damage`, `tick_damage_numbers`

**Files:**
- Modify: `src/vfx/damage_numbers.rs`

- [ ] **Step 1: Add the three systems**

Append to `src/vfx/damage_numbers.rs` (above the `#[cfg(test)]` block):

```rust
use bevy::ecs::message::MessageReader;
use crate::weapons::damage::DamageEvent;
use crate::weapons::damage::Health;

/// Clear stale entries when starting a new match.
/// Prevents phantom numbers from dead-entity ID reuse across sessions.
pub fn reset_dmg_accumulator(mut acc: ResMut<DmgAccumulator>) {
    acc.0.clear();
}

/// Read DamageEvents and upsert into DmgAccumulator.
pub fn accumulate_damage(
    mut damage_reader: MessageReader<DamageEvent>,
    mut acc: ResMut<DmgAccumulator>,
    transforms: Query<&GlobalTransform, With<Health>>,
) {
    for event in damage_reader.read() {
        // Use target's world position for the pop-up origin.
        // Fall back to ZERO if the entity no longer exists (edge case).
        let world_pos = transforms
            .get(event.target)
            .map(|t| t.translation() + Vec3::Y * 1.2)  // offset above head
            .unwrap_or(Vec3::ZERO);

        upsert(&mut acc, event.target, event.amount, world_pos, event.is_headshot);
    }
}

/// Tick down timers; remove expired entries.
pub fn tick_damage_numbers(mut acc: ResMut<DmgAccumulator>, time: Res<Time>) {
    tick_entries(&mut acc, time.delta_secs());
}
```

- [ ] **Step 2: Compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 3: Commit**

```bash
git add src/vfx/damage_numbers.rs
git commit -m "feat(vfx): accumulate_damage and tick_damage_numbers systems"
```

---

### Task 7: `draw_damage_numbers` egui system

**Files:**
- Modify: `src/vfx/damage_numbers.rs`

This system reads `DmgAccumulator`, projects each entry's `world_pos` to screen, and draws an animated bold number using the egui painter. It runs in `EguiPrimaryContextPass` (same as `draw_hud`).

- [ ] **Step 1: Add the draw system**

Append to `src/vfx/damage_numbers.rs`:

```rust
use bevy_egui::{egui, EguiContexts};
use crate::player::camera::PlayerCamera;

pub fn draw_damage_numbers(
    mut contexts: EguiContexts,
    acc: Res<DmgAccumulator>,
    camera_query: Query<(&Camera, &GlobalTransform), With<PlayerCamera>>,
) -> bevy::prelude::Result {
    let ctx = contexts.ctx_mut()?;
    let Ok((camera, cam_transform)) = camera_query.single() else {
        return Ok(());
    };

    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        "damage_numbers".into(),
    ));

    for entry in acc.0.values() {
        // World to viewport
        let Ok(viewport_pos) = camera.world_to_viewport(cam_transform, entry.world_pos) else {
            continue;
        };

        // Float upward as window ages: max 40px at expiry
        let age = ACCUMULATE_WINDOW - entry.timer;           // 0 → 0.5
        let y_offset = age * 80.0;                           // 0 → 40 px

        // Fade out in the last 0.2 s
        let alpha = ((entry.timer / 0.2).min(1.0) * 255.0) as u8;

        let color = if entry.is_headshot {
            egui::Color32::from_rgba_unmultiplied(255, 215, 0, alpha)  // gold
        } else {
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha) // white
        };

        let text = format!("{}", entry.total.round() as i32);
        let screen_pos = egui::pos2(viewport_pos.x, viewport_pos.y - y_offset);

        painter.text(
            screen_pos,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(22.0),
            color,
        );
    }

    Ok(())
}
```

- [ ] **Step 2: Compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 3: Commit**

```bash
git add src/vfx/damage_numbers.rs
git commit -m "feat(vfx): draw_damage_numbers egui overlay system"
```

---

### Task 8: Register damage numbers in `VfxPlugin` and `UiPlugin`

**Files:**
- Modify: `src/vfx/mod.rs`
- Modify: `src/ui/mod.rs`

- [ ] **Step 1: Register the module and systems in `VfxPlugin`**

In `src/vfx/mod.rs`, add the module and register systems:

```rust
pub mod damage_numbers;  // ← add at top with other pub mods

// In VfxPlugin::build, add to existing .add_systems calls:
app.add_message::<VfxEvent>()
    .init_resource::<damage_numbers::DmgAccumulator>()       // ← add
    .add_systems(Startup, setup_vfx_assets)
    .add_systems(OnEnter(crate::AppState::InGame),            // ← add
        damage_numbers::reset_dmg_accumulator)
    .add_systems(
        Update,
        (
            death_to_vfx,
            spawn_vfx.after(death_to_vfx),
            ragdoll::handle_ragdoll.after(death_to_vfx),
            damage_numbers::accumulate_damage,               // ← add
            damage_numbers::tick_damage_numbers              // ← add
                .after(damage_numbers::accumulate_damage),
        )
        .run_if(in_state(AppState::InGame)),
    );
```

- [ ] **Step 2: Register `draw_damage_numbers` in `UiPlugin`**

In `src/ui/mod.rs`, add the import and registration. At the top, add:

```rust
use crate::vfx::damage_numbers::draw_damage_numbers;
```

In `UiPlugin::build`, add alongside the existing `EguiPrimaryContextPass` systems:

```rust
.add_systems(EguiPrimaryContextPass,
    draw_damage_numbers.run_if(in_state(AppState::InGame)))
```

- [ ] **Step 3: Full compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 4: Run all tests**

```bash
cargo test
```
Expected: all tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/vfx/mod.rs src/ui/mod.rs
git commit -m "feat(vfx): register damage number systems in VfxPlugin and UiPlugin"
```

---

## Chunk 3: Hero Model Asset Slots

### Task 9: Add `model_path` to `HeroDefinition` + update roster statics

**Files:**
- Modify: `src/heroes/definition.rs`
- Modify: `src/heroes/roster/soldier.rs`
- Modify: `src/heroes/roster/breacher.rs`
- Modify: `src/heroes/roster/phantom.rs`

- [ ] **Step 1: Write the failing test**

Add to `src/heroes/definition.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_definition_model_path_field_exists() {
        // Constructing a HeroDefinition with model_path: None
        // fails to compile until the field is added — this is the red step.
        static TEST_HERO: HeroDefinition = HeroDefinition {
            name: "Test",
            role: "Test",
            max_hp: 100.0,
            move_speed: 5.0,
            weapon: WeaponConfig {
                damage: 10.0, range: 50.0, fire_rate: 5.0,
                ammo: 10, reload_time: 1.0, pellets: 1,
            },
            kit: HeroAbilityKit::Soldier {
                biotic_field_cooldown: 10.0, biotic_field_duration: 3.0,
                biotic_field_radius: 3.0, biotic_field_heal_per_sec: 10.0,
                ult_aim_range: 8.0, ult_duration: 5.0,
            },
            model_path: None,   // fails until field exists
        };
        assert!(TEST_HERO.model_path.is_none());
    }
}
```

- [ ] **Step 2: Run test — expect compile failure**

```bash
cargo test -p qwat hero_definition_model_path_field_exists 2>&1 | head -10
```
Expected: compile error — `model_path` not a field of `HeroDefinition`.

- [ ] **Step 3: Add the field to `HeroDefinition`**

In `src/heroes/definition.rs`:

```rust
#[derive(Clone, Debug)]
pub struct HeroDefinition {
    pub name: &'static str,
    pub role: &'static str,
    pub max_hp: f32,
    pub move_speed: f32,
    pub weapon: WeaponConfig,
    pub kit: HeroAbilityKit,
    /// Path to the glTF scene, e.g. `"models/heroes/soldier.glb#Scene0"`.
    /// `None` = use capsule placeholder until art ships.
    pub model_path: Option<&'static str>,
}
```

- [ ] **Step 4: Update all three roster statics**

`src/heroes/roster/soldier.rs` — add `model_path: None` at the end of the struct literal:

```rust
pub static SOLDIER: HeroDefinition = HeroDefinition {
    name: "Soldier",
    role: "Assault",
    max_hp: 200.0,
    move_speed: 6.0,
    weapon: WeaponConfig { /* unchanged */ },
    kit: HeroAbilityKit::Soldier { /* unchanged */ },
    model_path: None,   // ← add
};
```

Repeat for `src/heroes/roster/breacher.rs` (`pub static BREACHER`) and `src/heroes/roster/phantom.rs` (`pub static PHANTOM`).

Also update the inline test `HeroDefinition` statics in `src/heroes/instance.rs` (three `static HERO` definitions in the test module) — add `model_path: None` to each.

- [ ] **Step 5: Compile check — compiler finds all missed sites**

```bash
cargo check
```
Expected: no errors. If any static was missed, the compiler reports it here.

- [ ] **Step 6: Run all tests**

```bash
cargo test
```
Expected: all existing tests pass.

- [ ] **Step 7: Commit**

```bash
git add src/heroes/definition.rs src/heroes/roster/soldier.rs src/heroes/roster/breacher.rs src/heroes/roster/phantom.rs src/heroes/instance.rs
git commit -m "feat(heroes): add model_path field to HeroDefinition; set None on all roster statics"
```

---

### Task 10: `HeroModelAssets` resource + `load_hero_models` startup system

**Files:**
- Modify: `src/heroes/mod.rs`

- [ ] **Step 1: Write a compile-time test**

Add to `src/heroes/mod.rs` (above the `HeroesPlugin` impl):

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_model_assets_is_default() {
        let assets = HeroModelAssets::default();
        assert!(assets.0.is_empty());
    }
}
```

- [ ] **Step 2: Run — expect compile failure**

```bash
cargo test -p qwat hero_model_assets_is_default 2>&1 | head -10
```
Expected: `HeroModelAssets` not found.

- [ ] **Step 3: Add `HeroModelAssets` resource + `load_hero_models`**

In `src/heroes/mod.rs`, add before the `HeroesPlugin` struct:

```rust
use std::collections::HashMap;
use crate::heroes::roster::{soldier::SOLDIER, breacher::BREACHER, phantom::PHANTOM};

/// Handles to per-hero glTF scenes, keyed by `HeroDefinition::model_path`.
/// Populated at startup; remains empty until `.glb` files exist in `assets/`.
#[derive(Resource, Default)]
pub struct HeroModelAssets(pub HashMap<&'static str, Handle<Scene>>);

/// Load glTF scenes for any hero that has a `model_path`.
/// Writes into the already-initialized `HeroModelAssets` resource via `ResMut`.
/// Handles are stored even if the file doesn't exist yet — Bevy resolves lazily.
pub fn load_hero_models(
    mut assets: ResMut<HeroModelAssets>,
    asset_server: Res<AssetServer>,
) {
    for def in [&SOLDIER, &BREACHER, &PHANTOM] {
        if let Some(path) = def.model_path {
            assets.0.insert(path, asset_server.load(path));
        }
    }
}
```

- [ ] **Step 4: Register in `HeroesPlugin::build`**

In `src/heroes/mod.rs`, add to `HeroesPlugin::build`:

```rust
app.init_resource::<HeroModelAssets>()   // insert default empty map
   .add_systems(Startup, load_hero_models) // populate from HeroDefinition paths
   // ... existing systems ...
```

Use `init_resource` (not `insert_resource`) — registers the default empty `HashMap`. `load_hero_models` then populates it via `ResMut` at startup. Do not call `commands.insert_resource` in `load_hero_models`; use `ResMut` as shown in Step 3.

- [ ] **Step 5: Run test — expect pass**

```bash
cargo test -p qwat hero_model_assets_is_default
```
Expected: `ok`

- [ ] **Step 6: Compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 7: Commit**

```bash
git add src/heroes/mod.rs
git commit -m "feat(heroes): HeroModelAssets resource and load_hero_models startup system"
```

---

### Task 11: Attach `SceneRoot` model child on bot and player spawn

**Files:**
- Modify: `src/ai/bot.rs`
- Modify: `src/player/controller.rs`

- [ ] **Step 1: Update bot spawner**

In `src/ai/bot.rs`, add `hero_model_assets` to the `spawn_bots` function signature:

```rust
pub fn spawn_bots(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    spawn_points: Query<(&SpawnPoint, &Transform)>,
    existing: Query<(), (With<GameWorld>, With<BotController>)>,
    hero_model_assets: Res<crate::heroes::HeroModelAssets>,   // ← add
) {
```

After Task 2, the bot spawn inside the `for` loop ends with:

```rust
        ))
        .with_child((
            Collider::sphere(0.25),
            Transform::from_xyz(0.0, 0.9, 0.0),
            HeadZone,
            GameWorld,
        ));   // ← the semicolon after .with_child(...) terminates the spawn chain; replace this with .id()
```

Replace that final `));` with `)).id();` and capture the result, then add model attachment:

```rust
        let bot_entity = commands.spawn((/* unchanged bundle */))
            .with_child((
                Collider::sphere(0.25),
                Transform::from_xyz(0.0, 0.9, 0.0),
                HeadZone,
                GameWorld,
            ))
            .id();   // ← capture entity id

        // Attach hero model if available (currently None for all heroes)
        if let Some(path) = crate::heroes::roster::soldier::SOLDIER.model_path {
            if let Some(handle) = hero_model_assets.0.get(path) {
                commands.entity(bot_entity).with_child((
                    SceneRoot(handle.clone()),
                    Transform::IDENTITY,
                    GameWorld,
                ));
            }
        }
```

Add to imports in `src/ai/bot.rs`:

```rust
use bevy::scene::SceneRoot;
```

- [ ] **Step 2: Update player spawner**

In `src/player/controller.rs`, add `hero_model_assets` to `spawn_player` signature:

```rust
pub fn spawn_player(
    mut commands: Commands,
    existing: Query<(), With<Player>>,
    selected: Option<Res<SelectedHero>>,
    charge_assets: Option<Res<ChargeIndicatorAssets>>,
    hero_model_assets: Option<Res<crate::heroes::HeroModelAssets>>,  // ← add
) {
```

After Task 4, `spawn_player` already chains `.with_children(...)` and `.with_child(...)` on the spawn call. The chain currently ends with `.with_child((...));` (HeadZone child from Task 4). Change that trailing `;` to `.id();` and capture the entity:

```rust
    // Before (ends the chain with semicolon):
    .with_child((Collider::sphere(0.25), Transform::from_xyz(0.0, 0.9, 0.0), HeadZone, GameWorld));

    // After (capture id, then add model):
    let player_entity = commands
        .spawn((/* unchanged player bundle */))
        .with_children(|parent| { /* unchanged camera child */ })
        .with_child((Collider::sphere(0.25), Transform::from_xyz(0.0, 0.9, 0.0), HeadZone, GameWorld))
        .id();

    // Attach hero model if available
    if let Some(assets) = &hero_model_assets {
        if let Some(path) = def.model_path {
            if let Some(handle) = assets.0.get(path) {
                commands.entity(player_entity).with_child((
                    SceneRoot(handle.clone()),
                    Transform::IDENTITY,
                    GameWorld,
                ));
            }
        }
    }
```

Add to imports in `src/player/controller.rs`:

```rust
use bevy::scene::SceneRoot;
```

- [ ] **Step 3: Full compile check**

```bash
cargo check
```
Expected: no errors.

- [ ] **Step 4: Run all tests**

```bash
cargo test
```
Expected: all tests pass.

- [ ] **Step 5: Commit**

```bash
git add src/ai/bot.rs src/player/controller.rs
git commit -m "feat(heroes): attach SceneRoot model child on bot and player spawn"
```

---

## Final Verification

- [ ] **Build in release mode**

```bash
cargo build --release
```
Expected: no errors or warnings related to these changes.

- [ ] **Smoke test checklist (manual, in-game)**

1. Start a match — bots spawn, game runs normally.
2. Shoot a bot in the body → white hit marker, white damage number appears above them, accumulates with subsequent hits.
3. Shoot a bot in the head (aim high) → gold hit marker, gold damage number. HP drops faster than body shots.
4. Let a bot die → damage number fades, no crash.
5. End the match and start a new one → no stale damage numbers from previous session.
6. `cargo test` still passes after manual test confirms the game runs.
