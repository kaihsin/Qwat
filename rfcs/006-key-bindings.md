---
title: Key Bindings
status: Draft
---

# RFC 006 — Key Bindings

## Motivation

All input actions are currently hardcoded in `gather_input`. Players cannot
remap controls, and the settings panel only exposes mouse sensitivity, volume,
and fullscreen. This RFC adds a fully rebindable key binding system persisted
alongside the existing `GameSettings`.

---

## Design

### Binding type

A `Binding` enum in `src/settings/mod.rs` covers both keyboard keys and mouse
buttons:

```rust
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub enum Binding {
    Key(KeyCode),
    Mouse(MouseButton),
}
```

### KeyBindings struct

```rust
#[derive(Serialize, Deserialize, Clone)]
pub struct KeyBindings {
    pub forward:        Binding,   // default: Key(KeyCode::KeyW)
    pub backward:       Binding,   // default: Key(KeyCode::KeyS)
    pub left:           Binding,   // default: Key(KeyCode::KeyA)
    pub right:          Binding,   // default: Key(KeyCode::KeyD)
    pub jump:           Binding,   // default: Key(KeyCode::Space)
    pub fire:           Binding,   // default: Mouse(MouseButton::Left)
    pub reload:         Binding,   // default: Key(KeyCode::KeyR)
    pub ability_e:      Binding,   // default: Key(KeyCode::KeyE)
    pub ability_shift:  Binding,   // default: Key(KeyCode::ShiftLeft)
    pub ultimate:       Binding,   // default: Key(KeyCode::KeyQ)
}
```

`GameSettings` gains `pub bindings: KeyBindings`. Persisted automatically via
the existing ron save/load path (`<config_dir>/qwat/settings.ron`).

Conflicts (two actions on the same key) are allowed — no detection or warning.

---

### Input system

Two helpers in `src/player/input.rs`:

```rust
fn binding_pressed(b: &Binding, kb: &ButtonInput<KeyCode>, mb: &ButtonInput<MouseButton>) -> bool {
    match b {
        Binding::Key(k)   => kb.pressed(*k),
        Binding::Mouse(m) => mb.pressed(*m),
    }
}

fn binding_just_pressed(b: &Binding, kb: &ButtonInput<KeyCode>, mb: &ButtonInput<MouseButton>) -> bool {
    match b {
        Binding::Key(k)   => kb.just_pressed(*k),
        Binding::Mouse(m) => mb.just_pressed(*m),
    }
}
```

`gather_input` already takes `Res<GameSettings>` and
`mouse_buttons: Res<ButtonInput<MouseButton>>`. No new parameters are needed.
It replaces hardcoded key checks using the actual `InputState` field names:

| `InputState` field | Helper | `KeyBindings` field |
|---|---|---|
| `move_dir.y += 1.0` | `binding_pressed` | `bindings.forward` |
| `move_dir.y -= 1.0` | `binding_pressed` | `bindings.backward` |
| `move_dir.x -= 1.0` | `binding_pressed` | `bindings.left` |
| `move_dir.x += 1.0` | `binding_pressed` | `bindings.right` |
| `jump` | `binding_just_pressed` | `bindings.jump` |
| `sprint` | `binding_pressed` | `bindings.ability_shift` |
| `fire_primary` | `binding_pressed` | `bindings.fire` |
| `fire_reload` | `binding_just_pressed` | `bindings.reload` |
| `ability_shift` | `binding_just_pressed` | `bindings.ability_shift` |
| `ability_e` | `binding_just_pressed` | `bindings.ability_e` |
| `ability_q` | `binding_just_pressed` | `bindings.ultimate` |

**`sprint` and `ability_shift` share one binding** (`bindings.ability_shift`,
default `ShiftLeft`). `sprint` uses `binding_pressed` (held) and `ability_shift`
uses `binding_just_pressed` (edge). No separate binding is needed.

**`fire_secondary`** (`MouseButton::Right`) is not rebindable in this RFC and
stays hardcoded. The existing line `input.fire_secondary = mouse_buttons.pressed(MouseButton::Right);`
is unchanged.

`InputState` struct is unchanged.

---

### Settings UI

**`PendingRebind` resource** (in `src/ui/mod.rs`):

```rust
#[derive(Resource, Default)]
pub struct PendingRebind(pub Option<ActionSlot>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActionSlot {
    Forward, Backward, Left, Right, Jump,
    Fire, Reload, AbilityE, AbilityShift, Ultimate,
}
```

**Rebind table** added to `draw_settings_panel` below the existing sliders:

```
┌─ Key Bindings ────────────────────────────────┐
│  Forward        [ W          ] [ Rebind ]     │
│  Backward       [ S          ] [ Rebind ]     │
│  Left           [ A          ] [ Rebind ]     │
│  Right          [ D          ] [ Rebind ]     │
│  Jump           [ Space      ] [ Rebind ]     │
│  Fire           [ Mouse Left ] [ Rebind ]     │
│  Reload         [ R          ] [ Rebind ]     │
│  Ability (E)    [ E          ] [ Rebind ]     │
│  Ability (Shift)[ Left Shift ] [ Rebind ]     │
│  Ultimate       [ Q          ] [ Rebind ]     │
└───────────────────────────────────────────────┘
```

Clicking **[Rebind]** sets `PendingRebind(Some(slot))` and the button label
changes to `"Press key..."`.

**`listen_for_rebind` system** runs on `Update` (ungated), ordered
`.before(handle_escape)`. While `PendingRebind` is `Some(slot)`:

The following keys are **banned** and can never be bound to any action:

```rust
const BANNED_KEYS: &[KeyCode] = &[
    KeyCode::Escape,
    KeyCode::Enter,
    KeyCode::NumpadEnter,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
];
```

1. Check `kb.just_pressed(KeyCode::Escape)` first — if true, clear
   `PendingRebind`, return early (cancel, no binding change).
2. Otherwise poll `kb.get_just_pressed()` skipping all `BANNED_KEYS` — first
   result wins, writes new `Binding::Key(k)` into `SettingsDraft` for `slot`,
   clears `PendingRebind`.
3. Otherwise poll `mb.get_just_pressed()` — first result wins, writes
   `Binding::Mouse(m)`, clears `PendingRebind`.
4. If only banned keys were pressed (and not Escape), do nothing — stay in
   `PendingRebind` mode.

Banned keys must be skipped in step 2 so they are never stored as a binding.
`handle_escape` runs after `listen_for_rebind` in the same frame. Because
`listen_for_rebind` clears `PendingRebind` when Escape is pressed,
`handle_escape` will see `PendingRebind` as `None` and proceed normally —
Bevy's `ButtonInput` is a shared resource and both systems see the same input,
so the ordering of side effects (clearing `PendingRebind`) is what matters,
not any notion of "consuming" the key event.

`handle_escape` checks `PendingRebind` at the start of its settings-close path:
if `Some`, it clears `PendingRebind` and returns (no close). When actually
closing the settings panel (PendingRebind is `None`), `handle_escape` also
explicitly sets `PendingRebind(None)` to guard against any stale state.

`draw_settings_panel` runs on `EguiPrimaryContextPass`, which Bevy schedules
after `Update`. `listen_for_rebind` (in `Update`) therefore always runs first,
leaving `PendingRebind` and `SettingsDraft` in a settled state before egui
renders. No explicit ordering between `listen_for_rebind` and
`draw_settings_panel` is needed.

Apply/Cancel work exactly as now — bindings live in `SettingsDraft` and are
only committed to `GameSettings` (and saved to disk) on Apply.

---

## Affected modules

| File | Change |
|---|---|
| `src/settings/mod.rs` | Add `Binding`, `KeyBindings`; extend `GameSettings` |
| `src/player/input.rs` | Add `binding_pressed`/`binding_just_pressed` helpers; update `gather_input` |
| `src/ui/mod.rs` | Add `ActionSlot`, `PendingRebind`; call `app.init_resource::<PendingRebind>()`; extend `draw_settings_panel`; add `listen_for_rebind` ordered `.before(handle_escape)`; update `handle_escape` |

---

## Out of scope

- Conflict detection / warnings
- Binding display names from a localization table
- Mouse axis rebinding (look sensitivity is already exposed)
- Controller / gamepad support

---

## Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a fully rebindable key binding system persisted with `GameSettings`, with a rebind table in the settings panel.

**Architecture:** `Binding`/`KeyBindings` types live in `src/settings/mod.rs` alongside `GameSettings` and are persisted automatically via the existing ron save path. Two helper functions in `src/player/input.rs` replace all hardcoded key checks in `gather_input`. The settings panel gains a rebind table driven by a `PendingRebind` resource; `handle_escape` gains priority-ordered Escape handling (cancel rebind → close settings → pause).

**Tech Stack:** Bevy 0.18, bevy_egui 0.39, serde + ron (already in use), `ButtonInput<KeyCode>` / `ButtonInput<MouseButton>`

---

### File Map

| File | Change |
|---|---|
| `src/settings/mod.rs` | Add `Binding` enum, `KeyBindings` struct, extend `GameSettings` and its `Default` |
| `src/player/input.rs` | Add `binding_pressed` / `binding_just_pressed` helpers + unit tests; update `gather_input` |
| `src/ui/mod.rs` | Add `ActionSlot`, `PendingRebind`; register resource; add `listen_for_rebind` ordered before `handle_escape`; extend `draw_settings_panel` with rebind table; update `handle_escape` |

---

### Task 1: Binding types in settings

**Files:**
- Modify: `src/settings/mod.rs`

#### Context

`GameSettings` currently has three fields (`mouse_sensitivity`, `master_volume`, `fullscreen`). `Default` is hand-written. The file already imports `serde::{Deserialize, Serialize}`. No other files need to change to compile after this task.

#### Steps

- [ ] **Step 1: Write a failing test for `KeyBindings` ron round-trip**

Add at the bottom of `src/settings/mod.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keybindings_ron_roundtrip() {
        let original = KeyBindings::default();
        let serialized = ron::to_string(&original).expect("serialize");
        let deserialized: KeyBindings = ron::from_str(&serialized).expect("deserialize");
        // spot-check two fields
        assert_eq!(deserialized.forward, original.forward);
        assert_eq!(deserialized.fire, original.fire);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

```
cargo test -p game keybindings_ron_roundtrip 2>&1 | head -20
```

Expected: compile error — `KeyBindings` not found.

- [ ] **Step 3: Add `Binding` enum and `KeyBindings` struct**

In `src/settings/mod.rs`, add after the existing imports (before `GameSettings`):

```rust
use bevy::input::mouse::MouseButton;
use bevy::prelude::KeyCode;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum Binding {
    Key(KeyCode),
    Mouse(MouseButton),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct KeyBindings {
    pub forward:       Binding,
    pub backward:      Binding,
    pub left:          Binding,
    pub right:         Binding,
    pub jump:          Binding,
    pub fire:          Binding,
    pub reload:        Binding,
    pub ability_e:     Binding,
    pub ability_shift: Binding,
    pub ultimate:      Binding,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            forward:       Binding::Key(KeyCode::KeyW),
            backward:      Binding::Key(KeyCode::KeyS),
            left:          Binding::Key(KeyCode::KeyA),
            right:         Binding::Key(KeyCode::KeyD),
            jump:          Binding::Key(KeyCode::Space),
            fire:          Binding::Mouse(MouseButton::Left),
            reload:        Binding::Key(KeyCode::KeyR),
            ability_e:     Binding::Key(KeyCode::KeyE),
            ability_shift: Binding::Key(KeyCode::ShiftLeft),
            ultimate:      Binding::Key(KeyCode::KeyQ),
        }
    }
}
```

- [ ] **Step 4: Extend `GameSettings` with `bindings` field**

Change `GameSettings` to:

```rust
#[derive(Resource, Serialize, Deserialize, Clone)]
pub struct GameSettings {
    pub mouse_sensitivity: f32,
    pub master_volume: f32,
    pub fullscreen: bool,
    pub bindings: KeyBindings,
}
```

Update its `Default` impl:

```rust
impl Default for GameSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 0.0010,
            master_volume: 1.0,
            fullscreen: false,
            bindings: KeyBindings::default(),
        }
    }
}
```

- [ ] **Step 5: Run test to verify it passes**

```
cargo test -p game keybindings_ron_roundtrip 2>&1
```

Expected: `test settings::tests::keybindings_ron_roundtrip ... ok`

- [ ] **Step 6: Verify the project still compiles**

```
cargo check 2>&1
```

Expected: no errors. (If the saved `settings.ron` on disk is missing the `bindings` key, `ron::from_str` will return `Err` and `load_settings` falls back to `Default` — that's fine.)

- [ ] **Step 7: Commit**

```
git add src/settings/mod.rs
git commit -m "feat(settings): add Binding enum and KeyBindings to GameSettings"
```

---

### Task 2: Input helpers and updated gather_input

**Files:**
- Modify: `src/player/input.rs`

#### Context

`gather_input` signature (current):
```rust
pub fn gather_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    settings: Res<crate::settings::GameSettings>,
    mut input: ResMut<InputState>,
)
```

Both `keyboard` and `mouse_buttons` are already parameters — no new parameters needed.

`InputState` fields (do NOT change the struct):
- `move_dir`, `yaw_delta`, `pitch_delta`, `jump`, `sprint`
- `fire_primary`, `fire_secondary`, `fire_reload`
- `ability_shift`, `ability_e`, `ability_q`

`fire_secondary` stays hardcoded to `MouseButton::Right` — not rebindable in this RFC.

The `Binding` enum is in `crate::settings`. Import it.

#### Steps

- [ ] **Step 1: Write failing unit tests for helpers**

Add at the bottom of `src/player/input.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;
    use crate::settings::Binding;

    fn pressed_kb(key: KeyCode) -> ButtonInput<KeyCode> {
        let mut kb = ButtonInput::<KeyCode>::default();
        kb.press(key);
        kb
    }

    fn pressed_mb(btn: MouseButton) -> ButtonInput<MouseButton> {
        let mut mb = ButtonInput::<MouseButton>::default();
        mb.press(btn);
        mb
    }

    #[test]
    fn binding_pressed_key_match() {
        let kb = pressed_kb(KeyCode::KeyW);
        let mb = ButtonInput::<MouseButton>::default();
        assert!(binding_pressed(&Binding::Key(KeyCode::KeyW), &kb, &mb));
        assert!(!binding_pressed(&Binding::Key(KeyCode::KeyS), &kb, &mb));
    }

    #[test]
    fn binding_pressed_mouse_match() {
        let kb = ButtonInput::<KeyCode>::default();
        let mb = pressed_mb(MouseButton::Left);
        assert!(binding_pressed(&Binding::Mouse(MouseButton::Left), &kb, &mb));
        assert!(!binding_pressed(&Binding::Mouse(MouseButton::Right), &kb, &mb));
    }

    #[test]
    fn binding_just_pressed_key_match() {
        let kb = pressed_kb(KeyCode::Space);  // press() sets just_pressed too
        let mb = ButtonInput::<MouseButton>::default();
        assert!(binding_just_pressed(&Binding::Key(KeyCode::Space), &kb, &mb));
        assert!(!binding_just_pressed(&Binding::Key(KeyCode::KeyW), &kb, &mb));
    }

    #[test]
    fn binding_just_pressed_mouse_match() {
        let kb = ButtonInput::<KeyCode>::default();
        let mb = pressed_mb(MouseButton::Left);
        assert!(binding_just_pressed(&Binding::Mouse(MouseButton::Left), &kb, &mb));
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

```
cargo test -p game binding_pressed 2>&1 | head -20
```

Expected: compile error — `binding_pressed` not found.

- [ ] **Step 3: Add helper functions**

Add these two functions to `src/player/input.rs` (above `gather_input`). Also add the import at the top:

```rust
use crate::settings::Binding;
```

```rust
pub fn binding_pressed(
    b: &Binding,
    kb: &ButtonInput<KeyCode>,
    mb: &ButtonInput<MouseButton>,
) -> bool {
    match b {
        Binding::Key(k)   => kb.pressed(*k),
        Binding::Mouse(m) => mb.pressed(*m),
    }
}

pub fn binding_just_pressed(
    b: &Binding,
    kb: &ButtonInput<KeyCode>,
    mb: &ButtonInput<MouseButton>,
) -> bool {
    match b {
        Binding::Key(k)   => kb.just_pressed(*k),
        Binding::Mouse(m) => mb.just_pressed(*m),
    }
}
```

- [ ] **Step 4: Run tests to verify helpers pass**

```
cargo test -p game binding_pressed 2>&1
cargo test -p game binding_just_pressed 2>&1
```

Expected: all 4 tests pass.

- [ ] **Step 5: Update `gather_input` to use bindings**

Replace the body of `gather_input` with the version below. The function signature is **unchanged** — both `keyboard` and `mouse_buttons` are already present.

```rust
pub fn gather_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    settings: Res<crate::settings::GameSettings>,
    mut input: ResMut<InputState>,
) {
    let b = &settings.bindings;

    // Reset per-frame fields
    input.fire_primary = false;
    input.fire_secondary = false;
    input.fire_reload = false;

    // Movement
    let mut move_dir = Vec2::ZERO;
    if binding_pressed(&b.forward,  &keyboard, &mouse_buttons) { move_dir.y += 1.0; }
    if binding_pressed(&b.backward, &keyboard, &mouse_buttons) { move_dir.y -= 1.0; }
    if binding_pressed(&b.left,     &keyboard, &mouse_buttons) { move_dir.x -= 1.0; }
    if binding_pressed(&b.right,    &keyboard, &mouse_buttons) { move_dir.x += 1.0; }
    input.move_dir = move_dir.normalize_or_zero();

    input.sprint = binding_pressed(&b.ability_shift, &keyboard, &mouse_buttons);
    if binding_just_pressed(&b.jump, &keyboard, &mouse_buttons) {
        input.jump = true;
    }

    // Mouse look
    input.yaw_delta   = -mouse_motion.delta.x * settings.mouse_sensitivity;
    input.pitch_delta = -mouse_motion.delta.y * settings.mouse_sensitivity;

    // Fire
    input.fire_primary  = binding_pressed(&b.fire, &keyboard, &mouse_buttons);
    input.fire_secondary = mouse_buttons.pressed(MouseButton::Right); // not rebindable
    input.fire_reload   = binding_just_pressed(&b.reload, &keyboard, &mouse_buttons);

    // Abilities
    input.ability_shift = binding_just_pressed(&b.ability_shift, &keyboard, &mouse_buttons);
    input.ability_e     = binding_just_pressed(&b.ability_e,     &keyboard, &mouse_buttons);
    input.ability_q     = binding_just_pressed(&b.ultimate,      &keyboard, &mouse_buttons);
}
```

- [ ] **Step 6: Compile check**

```
cargo check 2>&1
```

Expected: no errors.

- [ ] **Step 7: Commit**

```
git add src/player/input.rs
git commit -m "feat(input): replace hardcoded keys with KeyBindings helpers"
```

---

### Task 3: Rebind UI in settings panel

**Files:**
- Modify: `src/ui/mod.rs`

#### Context

Current `UiPlugin::build` registers:
```rust
app.init_resource::<HitMarker>()
   .init_resource::<HitIndicators>()
   .init_resource::<ShowSettings>()
   .init_resource::<SettingsDraft>()
   // ...
   .add_systems(Update, handle_escape);
```

`draw_settings_panel` takes `draft: ResMut<SettingsDraft>` and does `draft.0.take()` / `draft.0 = Some(d)` pattern.

`handle_escape` currently:
```rust
fn handle_escape(...) {
    if !keyboard.just_pressed(KeyCode::Escape) { return; }
    if show_settings.0 { /* close settings */ return; }
    if *state.get() == AppState::InGame { /* pause */ }
}
```

After this task, Escape priority order will be:
1. Cancel active rebind → clear `PendingRebind`, return
2. Close settings panel → close, return
3. Pause game

#### Steps

- [ ] **Step 1: Add `ActionSlot` and `PendingRebind`**

Add these types to `src/ui/mod.rs` near the other resource declarations (after `SettingsDraft`):

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActionSlot {
    Forward, Backward, Left, Right, Jump,
    Fire, Reload, AbilityE, AbilityShift, Ultimate,
}

#[derive(Resource, Default)]
pub struct PendingRebind(pub Option<ActionSlot>);
```

- [ ] **Step 2: Register `PendingRebind` and add `listen_for_rebind` system**

In `UiPlugin::build`, extend the resource and system registrations:

```rust
app.init_resource::<HitMarker>()
   .init_resource::<HitIndicators>()
   .init_resource::<ShowSettings>()
   .init_resource::<SettingsDraft>()
   .init_resource::<PendingRebind>()          // NEW
   .add_systems(Startup, spawn_ui_camera)
   .add_systems(OnEnter(AppState::MainMenu), ui_camera_enter_menu)
   .add_systems(OnEnter(AppState::InGame), ui_camera_enter_ingame)
   .add_systems(Update, (tick_hit_marker, tick_hit_indicators).run_if(in_state(AppState::InGame)))
   .add_systems(EguiPrimaryContextPass, draw_hud.run_if(in_state(AppState::InGame)))
   .add_systems(EguiPrimaryContextPass, draw_main_menu.run_if(in_state(AppState::MainMenu)))
   .add_systems(EguiPrimaryContextPass, draw_pause_menu.run_if(in_state(AppState::Paused)))
   .add_systems(EguiPrimaryContextPass, draw_settings_panel)
   .add_systems(Update, (listen_for_rebind, handle_escape).chain()); // NEW chain replaces bare handle_escape
```

`.chain()` on a tuple of systems runs them in order: `listen_for_rebind` then `handle_escape`.

- [ ] **Step 3: Add banned keys constant and helper functions**

Add near the top of `src/ui/mod.rs` (after imports, before `UiPlugin`):

```rust
use crate::settings::{Binding, KeyBindings};

const BANNED_KEYS: &[KeyCode] = &[
    KeyCode::Escape,
    KeyCode::Enter,
    KeyCode::NumpadEnter,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
];

fn binding_label(b: &Binding) -> String {
    match b {
        Binding::Key(k) => format!("{k:?}"),
        Binding::Mouse(MouseButton::Left)   => "Mouse Left".to_string(),
        Binding::Mouse(MouseButton::Right)  => "Mouse Right".to_string(),
        Binding::Mouse(MouseButton::Middle) => "Mouse Middle".to_string(),
        Binding::Mouse(m) => format!("{m:?}"),
    }
}

fn get_binding(bindings: &KeyBindings, slot: ActionSlot) -> &Binding {
    match slot {
        ActionSlot::Forward      => &bindings.forward,
        ActionSlot::Backward     => &bindings.backward,
        ActionSlot::Left         => &bindings.left,
        ActionSlot::Right        => &bindings.right,
        ActionSlot::Jump         => &bindings.jump,
        ActionSlot::Fire         => &bindings.fire,
        ActionSlot::Reload       => &bindings.reload,
        ActionSlot::AbilityE     => &bindings.ability_e,
        ActionSlot::AbilityShift => &bindings.ability_shift,
        ActionSlot::Ultimate     => &bindings.ultimate,
    }
}

fn set_binding(bindings: &mut KeyBindings, slot: ActionSlot, binding: Binding) {
    match slot {
        ActionSlot::Forward      => bindings.forward      = binding,
        ActionSlot::Backward     => bindings.backward     = binding,
        ActionSlot::Left         => bindings.left         = binding,
        ActionSlot::Right        => bindings.right        = binding,
        ActionSlot::Jump         => bindings.jump         = binding,
        ActionSlot::Fire         => bindings.fire         = binding,
        ActionSlot::Reload       => bindings.reload       = binding,
        ActionSlot::AbilityE     => bindings.ability_e    = binding,
        ActionSlot::AbilityShift => bindings.ability_shift = binding,
        ActionSlot::Ultimate     => bindings.ultimate     = binding,
    }
}
```

- [ ] **Step 4: Add `listen_for_rebind` system**

Add this function to `src/ui/mod.rs`:

```rust
fn listen_for_rebind(
    kb: Res<ButtonInput<KeyCode>>,
    mb: Res<ButtonInput<MouseButton>>,
    mut pending_rebind: ResMut<PendingRebind>,
    mut draft: ResMut<SettingsDraft>,
) {
    let Some(slot) = pending_rebind.0 else { return };

    // Find first just-pressed key that is not banned
    let key_binding = kb.get_just_pressed()
        .find(|k| !BANNED_KEYS.contains(k))
        .map(|k| Binding::Key(*k));

    // Fall back to mouse button
    let new_binding = key_binding
        .or_else(|| mb.get_just_pressed().next().map(|b| Binding::Mouse(*b)));

    if let Some(binding) = new_binding {
        if let Some(d) = &mut draft.0 {
            set_binding(&mut d.bindings, slot, binding);
        }
        pending_rebind.0 = None;
    }
    // If only banned keys (or nothing) were pressed, stay in PendingRebind mode.
}
```

- [ ] **Step 5: Update `handle_escape` to handle rebind cancellation**

Replace the existing `handle_escape` function with:

```rust
fn handle_escape(
    keyboard: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    mut pending_rebind: ResMut<PendingRebind>,
) {
    if !keyboard.just_pressed(KeyCode::Escape) { return; }

    // Priority 1: cancel active rebind
    if pending_rebind.0.is_some() {
        pending_rebind.0 = None;
        return;
    }

    // Priority 2: close settings panel
    if show_settings.0 {
        show_settings.0 = false;
        draft.0 = None;
        pending_rebind.0 = None; // safety clear
        return;
    }

    // Priority 3: pause the game
    if *state.get() == AppState::InGame {
        next_state.set(AppState::Paused);
    }
}
```

- [ ] **Step 6: Compile check**

```
cargo check 2>&1
```

Expected: no errors. Fix any import issues (e.g., `MouseButton` may need `use bevy::input::mouse::MouseButton;` if not already imported through `bevy::prelude::*`).

- [ ] **Step 7: Extend `draw_settings_panel` with rebind table**

Add `pending_rebind: ResMut<PendingRebind>` to `draw_settings_panel`'s parameters, then append the rebind table inside the `egui::Window` closure, after `ui.checkbox(...)` and before the `ui.separator()` / button row.

Updated function signature:

```rust
fn draw_settings_panel(
    mut contexts: EguiContexts,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    mut settings: ResMut<crate::settings::GameSettings>,
    mut window_query: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut pending_rebind: ResMut<PendingRebind>,   // NEW
) -> Result {
```

Inside the `egui::Window::new("Settings")` closure, after `ui.checkbox(&mut d.fullscreen, "Fullscreen");`, add:

```rust
            ui.separator();
            ui.label("Key Bindings");
            ui.separator();

            let rows: &[(ActionSlot, &str)] = &[
                (ActionSlot::Forward,      "Forward"),
                (ActionSlot::Backward,     "Backward"),
                (ActionSlot::Left,         "Left"),
                (ActionSlot::Right,        "Right"),
                (ActionSlot::Jump,         "Jump"),
                (ActionSlot::Fire,         "Fire"),
                (ActionSlot::Reload,       "Reload"),
                (ActionSlot::AbilityE,     "Ability (E)"),
                (ActionSlot::AbilityShift, "Ability (Shift)"),
                (ActionSlot::Ultimate,     "Ultimate"),
            ];

            for &(slot, label) in rows {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.label(binding_label(get_binding(&d.bindings, slot)));
                    let is_pending = pending_rebind.0 == Some(slot);
                    let btn_text = if is_pending { "Press key..." } else { "Rebind" };
                    if ui.button(btn_text).clicked() && !is_pending {
                        pending_rebind.0 = Some(slot);
                    }
                });
            }
```

The existing `ui.separator()` and `ui.horizontal(|ui| { Apply / Cancel })` remain after this block.

- [ ] **Step 8: Compile check**

```
cargo check 2>&1
```

Expected: no errors.

- [ ] **Step 9: Smoke test**

```
cargo run 2>&1
```

Manual checks:
1. Main menu appears. Click **Settings** → settings panel opens with sliders + rebind table.
2. Click **Rebind** on Forward → button shows "Press key...".
3. Press `T` → Forward binding updates to "KeyT". Settings panel still open.
4. Click **Rebind** on Fire → press Escape → rebind cancelled (button goes back to "Rebind"), settings panel stays open.
5. Press Escape again → settings panel closes.
6. Click **Apply** → settings saved. Re-open Settings → bindings persist.
7. Restart game → settings loaded from disk, bindings preserved.

- [ ] **Step 10: Commit**

```
git add src/ui/mod.rs
git commit -m "feat(ui): add key binding rebind table and listen_for_rebind system"
```

---

### Done

All three tasks complete. Run final check:

```
cargo test 2>&1
cargo check 2>&1
```

Then use `superpowers:finishing-a-development-branch` to decide how to integrate.
