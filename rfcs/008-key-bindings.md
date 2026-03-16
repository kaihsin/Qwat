---
title: Key Bindings
status: Draft
---

# RFC 008 — Key Bindings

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

`gather_input` already takes `Res<GameSettings>`. It gains
`mb: Res<ButtonInput<MouseButton>>` and replaces all hardcoded key checks with
`binding_pressed(&settings.bindings.forward, &kb, &mb)` etc.

`InputState` is unchanged.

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

**`listen_for_rebind` system** runs on `Update` (ungated). While
`PendingRebind` is `Some(slot)`:

- Poll `ButtonInput<KeyCode>::get_just_pressed()` — first result wins.
- Poll `ButtonInput<MouseButton>::get_just_pressed()` — first result wins.
- `Escape` cancels: clears `PendingRebind`, no binding change.
- Any other key/button: writes new `Binding` into `SettingsDraft` for `slot`,
  clears `PendingRebind`.

**`handle_escape` priority** (existing system): if `PendingRebind` is `Some`,
cancel it instead of pausing the game or closing the settings panel.

Apply/Cancel work exactly as now — bindings live in `SettingsDraft` and are
only committed to `GameSettings` (and saved to disk) on Apply.

---

## Affected modules

| File | Change |
|---|---|
| `src/settings/mod.rs` | Add `Binding`, `KeyBindings`; extend `GameSettings` |
| `src/player/input.rs` | Add `binding_pressed`/`binding_just_pressed` helpers; update `gather_input` |
| `src/ui/mod.rs` | Add `ActionSlot`, `PendingRebind`; extend `draw_settings_panel`; add `listen_for_rebind`; update `handle_escape` |

---

## Out of scope

- Conflict detection / warnings
- Binding display names from a localization table
- Mouse axis rebinding (look sensitivity is already exposed)
- Controller / gamepad support
