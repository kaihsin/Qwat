# RFC 005 — Landing Page & Settings: Design Spec

**Date:** 2026-03-15
**Status:** Approved
**RFC:** [rfcs/005-landing-settings.md](../../../rfcs/005-landing-settings.md)

---

## Overview

Introduce an `AppState` machine, a persistent `GameSettings` resource, and egui-based main menu and pause menu UIs. This is a prerequisite for multiplayer (RFC 006) and removes the current hard-launch-into-game behaviour.

---

## State Machine

```
MainMenu ──(Play pressed)──► InGame ──(Escape)──► Paused
                                 ▲                    │
                                 └──(Resume pressed)──┘
                                 │
                           (Quit to Menu)──► MainMenu
```

Implemented with Bevy `States`:

```rust
#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    InGame,
    Paused,
}
```

Registered in `main.rs` via `app.init_state::<AppState>()`.

---

## Module Changes

| File | Change |
|---|---|
| `src/main.rs` | Register `AppState`; add `SettingsPlugin`; gate all gameplay systems to `InGame` |
| `src/settings/mod.rs` | **New** — `GameSettings` resource, `SettingsPlugin`, load/save logic |
| `src/ui/mod.rs` | Add `draw_main_menu`, `draw_pause_menu`, `draw_settings_panel`, `handle_escape` systems; gate `draw_hud`, `tick_hit_marker`, `tick_hit_indicators` to `InGame`; register `ShowSettings` and `SettingsDraft` |
| `src/player/input.rs` | Replace `MouseSettings` with `Res<GameSettings>`; delete `MouseSettings` |
| `src/map/mod.rs` | Move `spawn_test_map` + `spawn_lights` from `Startup` to `OnEnter(AppState::InGame)`; add `GameWorld` marker to all spawned entities |
| `src/game/mod.rs` | Move `register_entities` from `PostStartup` to `OnEnter(InGame)` after spawns; add `reset_match_state` on `OnEnter(InGame)` before spawns; gate all Update systems to `InGame` |
| `src/ai/mod.rs` | Move `spawn_bots` from `Startup` to `OnEnter(AppState::InGame)`; gate `bot_update_targets`, `bot_move`, `bot_attack` to `InGame` |
| `src/ai/bot.rs` | Add `GameWorld` marker to all entities spawned by `spawn_bots`; remove direct `scoreboard.register` call (registration moves to `register_entities`) |
| `src/weapons/mod.rs` | Gate `tick_weapon`, `fire_hitscan`, `apply_damage_system`, `move_projectiles` to `InGame`; `setup_projectile_assets` stays on `Startup` (asset loading only) |
| `src/player/mod.rs` | Move `spawn_player` from `Startup` to `OnEnter(AppState::InGame)`; remove `MouseSettings` init; change `CursorLocked` initial value to `false`; add `lock_cursor_on_enter` (`OnEnter(InGame)`), `unlock_cursor_on_pause` (`OnEnter(Paused)`), `unlock_cursor_on_menu` (`OnEnter(MainMenu)`); gate `toggle_cursor_lock` and `reset_camera_on_respawn` to `InGame`; keep `enforce_cursor_state` ungated |
| `Cargo.toml` | Add `ron = "0.9"` (new — not currently in Cargo.toml) and `dirs = "6"` (new) |

---

## Dependencies Added

Both are new additions to `Cargo.toml` (neither is currently present):

```toml
ron  = "0.9"
dirs = "6"
```

`serde` with the `derive` feature is already present.

---

## GameSettings Resource

Lives in `src/settings/mod.rs`. Replaces `MouseSettings` in `src/player/input.rs` entirely.

```rust
#[derive(Resource, Serialize, Deserialize, Clone)]
pub struct GameSettings {
    pub mouse_sensitivity: f32,
    pub master_volume: f32,   // 0.0–1.0, placeholder until audio RFC
    pub fullscreen: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 0.0010,
            master_volume: 1.0,
            fullscreen: false,
        }
    }
}
```

### Persistence

- Path: `dirs::config_dir() / "qwat" / "settings.ron"`
- If `dirs::config_dir()` returns `None` (some platforms), treat as missing: return `Default` on load, skip write on save silently
- Load at startup via `SettingsPlugin`; fallback to `Default` on any error (file missing, `None` dir, parse error)
- Save called imperatively from UI on Apply — fire-and-forget (`let _ = ...`), failure is non-fatal

```rust
pub fn load_settings() -> GameSettings { ... }
pub fn save_settings(settings: &GameSettings) { ... }
```

---

## GameWorld Marker & World Lifetime

`GameWorld` is a marker component inserted on every gameplay entity: map meshes, colliders, player, bots, lights, spawn points, and the camera rig.

**Note on egui and the camera:** `bevy_egui` renders egui in its own render graph pass (`EguiPrimaryContextPass`) independently of any scene camera. The main menu and pause menu work correctly without a `Camera3d` in the scene. Only `draw_hud`'s world-space health bar projection needs a camera, and that system is gated to `InGame`. No separate menu camera is needed.

On `OnExit(AppState::InGame)`, a despawn system removes all `GameWorld` entities recursively:

```rust
#[derive(Component)]
pub struct GameWorld;

fn despawn_game_world(mut commands: Commands, query: Query<Entity, With<GameWorld>>) {
    for e in &query { commands.entity(e).despawn_recursive(); }
}
```

---

## Match State Reset

`Scoreboard`, `MatchState`, and `KillFeed` are plain resources. `reset_match_state` resets all three to their `Default` values on `OnEnter(InGame)` so a second match starts fresh with empty scoreboard, fresh `MatchPhase::InProgress`, and empty kill feed.

`spawn_bots` currently calls `scoreboard.register` directly — this call is removed. All entity registration is consolidated into `register_entities`, which queries `(Entity, &DisplayName, &Team)` after all spawns complete, covering both player and bots uniformly.

`OnEnter(InGame)` system ordering in `GamePlugin` and `AiPlugin`:

```
reset_match_state → spawn_player, spawn_test_map, spawn_lights, spawn_bots → register_entities
```

Explicit Bevy ordering:
- `reset_match_state.before(spawn_player).before(spawn_bots)`
- `register_entities.after(spawn_player).after(spawn_bots)`

The game Update systems (`track_deaths`, `tick_respawning`, `tick_spawn_shield`, `tick_match`, `tick_kill_feed`) are all gated to `InGame`.

---

## Cursor Handling

### Cursor transition systems

Three dedicated systems manage cursor state at state boundaries. All live in `PlayerPlugin`:

| System | Schedule | Action |
|---|---|---|
| `lock_cursor_on_enter` | `OnEnter(InGame)` | `CursorLocked(true)` |
| `unlock_cursor_on_pause` | `OnEnter(Paused)` | `CursorLocked(false)` |
| `unlock_cursor_on_menu` | `OnEnter(MainMenu)` | `CursorLocked(false)` |

`handle_escape` does **not** directly mutate `CursorLocked`. All cursor changes go through state transitions, which trigger the above systems.

### `enforce_cursor_state`

Kept **ungated** (runs in all states). This is the OS-recovery mechanism that corrects cursor state when the OS forcibly releases the grab (Alt-Tab, Win key, etc.). It reads `CursorLocked` and enforces the actual OS cursor state to match — it does not decide what `CursorLocked` should be, only that the OS reflects it correctly.

### Initial cursor state

`CursorLocked` initial value changes from `true` to `false`. `setup_cursor` (already a `Startup` system) will correctly free the cursor on startup since the app starts in `MainMenu`.

### `toggle_cursor_lock` (Super key debug toggle)

Gated to `InGame` only, preventing corruption of cursor state in menus.

### `gather_input`

Remains ungated — runs in all states so mouse deltas are always consumed (preventing stale accumulation). Movement and look systems are gated to `InGame` so accumulated input has no effect while paused or in the menu.

A `reset_input_state` system runs on **both** `OnEnter(Paused)` and `OnEnter(InGame)` to zero out `InputState`, flushing any stale deltas.

---

## UI Systems

All menu and settings systems run on `EguiPrimaryContextPass`, gated by state. Since only one state is active at a time, `draw_hud` (`InGame`), `draw_main_menu` (`MainMenu`), and `draw_pause_menu`+`draw_settings_panel` (`Paused`) are mutually exclusive — no additional ordering constraints within the schedule are required.

`tick_hit_marker` and `tick_hit_indicators` are gated to `InGame` (they feed `draw_hud` and query `With<Player>` which doesn't exist outside `InGame`).

### Settings State Resources

Both resources are registered by `UiPlugin` at startup. They are **always mutated as a pair** — no system should set one without setting the other:

```rust
#[derive(Resource, Default)]
pub struct ShowSettings(pub bool);

#[derive(Resource, Default)]
pub struct SettingsDraft(pub Option<GameSettings>);
```

| State | `ShowSettings` | `SettingsDraft` |
|---|---|---|
| Panel closed | `false` | `None` |
| Panel open | `true` | `Some(draft)` |

Opening: `show_settings.0 = true`, `draft.0 = Some(current_settings.clone())`.
Closing: `show_settings.0 = false`, `draft.0 = None`.

`draw_settings_panel` renders only when both `show_settings.0 == true` and `draft.0.is_some()`.

### Main Menu (`MainMenu` state)

Full-screen centered egui window, `collapsible(false)`:

```
╔═══════════════╗
║     QWAT      ║
║               ║
║  [ Play ]     ║
║  [ Settings ] ║
║  [ Quit ]     ║
╚═══════════════╝
```

- **Play** → `next_state.set(AppState::InGame)`
- **Settings** → open settings panel
- **Quit** → `app_exit.write(AppExit::Success)`

### Pause Menu (`Paused` state)

Triggered by `Escape` pressed while `InGame` (via `handle_escape`).

```
╔═════════════════╗
║    PAUSED       ║
║                 ║
║  [ Resume ]     ║
║  [ Settings ]   ║
║  [ Quit to Menu ]║
╚═════════════════╝
```

- **Resume** → `next_state.set(AppState::InGame)` (cursor re-locked via `OnEnter(InGame)`)
- **Settings** → open settings panel
- **Quit to Menu** → `next_state.set(AppState::MainMenu)` (triggers `OnExit(InGame)` despawn + `OnEnter(MainMenu)` cursor unlock)

### Settings Panel (both states)

Shared system `draw_settings_panel`, renders when `show_settings.0 == true`. egui window: `collapsible(false)`. Edits `SettingsDraft`, not the live resource.

```
┌─ Settings ────────────────────────────────┐
│  Mouse Sensitivity   [──●────────]  0.001 │
│  Master Volume       [────●──────]  0.75  │
│  Fullscreen          [ ✓ ]                │
│          [ Apply ]   [ Cancel ]           │
└───────────────────────────────────────────┘
```

- **Apply**: overwrite live `GameSettings` with draft, call `save_settings`, apply fullscreen via `Query<&mut Window, With<PrimaryWindow>>`, close panel
- **Cancel**: discard draft, close panel
- Sensitivity takes effect immediately on Apply
- Fullscreen: `WindowMode::BorderlessFullscreen(MonitorSelection::Current)` / `WindowMode::Windowed`

### ESC to close settings panel

`handle_escape` reads `ButtonInput<KeyCode>` directly (not egui keyboard events). When `Escape` just-pressed and `show_settings.0 == true`, closes panel (Cancel behaviour).

### HUD

`draw_hud` gains `run_if(in_state(AppState::InGame))`.

---

## Escape Key Handling

`handle_escape` system in `Update`, reads `ButtonInput<KeyCode>`:

| Current State | `show_settings` | Action |
|---|---|---|
| `InGame` | — | `next_state.set(Paused)` |
| `Paused` | `true` | Cancel settings panel |
| `Paused` | `false` | (no action) |
| `MainMenu` | `true` | Cancel settings panel |
| `MainMenu` | `false` | (no action) |

The settings panel can only be opened from `MainMenu` or `Paused` buttons — there is no path to open it while `InGame`, so `InGame | true` does not arise.

Cursor release on `InGame → Paused` handled by `unlock_cursor_on_pause` (`OnEnter(Paused)`).

---

## Implementation Slices

1. **`AppState` + gate gameplay systems** — register state; wrap all gameplay `add_systems` in `run_if(in_state(InGame))`; verify game still runs
2. **`GameSettings` + persistence** — new `src/settings/mod.rs`; load on startup; replace `MouseSettings` in `gather_input`; change initial `CursorLocked` to `false`
3. **`GameWorld` marker + despawn** — tag all gameplay entities (player, map, bots, lights, camera rig); `OnExit(InGame)` cleanup
4. **Move world spawn + match reset to `OnEnter(InGame)`** — player, map, bots, lights; `reset_match_state` before spawns; `register_entities` after spawns (explicit ordering); gate `GamePlugin` and `AiPlugin` Update systems to `InGame`; `reset_input_state` on `OnEnter(InGame)`
5. **Cursor lifecycle systems** — `lock_cursor_on_enter`, `unlock_cursor_on_pause`, `unlock_cursor_on_menu`; keep `enforce_cursor_state` ungated; `reset_input_state` on `OnEnter(Paused)`; gate `toggle_cursor_lock` to `InGame`
6. **Main menu UI** — full-screen egui panel in `MainMenu` state; Settings button stubs until slice 7
7. **Settings panel + `handle_escape`** — `ShowSettings`/`SettingsDraft` resources; shared egui panel; Apply/Cancel; fullscreen toggle; ESC closes panel
8. **Pause menu** — `Paused` state menu with Resume, Settings, Quit to Menu; gate `tick_hit_marker`/`tick_hit_indicators` to `InGame`

---

## Deferred / Out of Scope

- Key-binding rebind UI (follow-up RFC)
- Hero-select pre-match screen (remains mid-match for now)
- `master_volume` wiring to audio plugin (placeholder field only)
