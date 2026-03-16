---
title: Landing Page & Settings
status: Implemented
---

# RFC 005 — Landing Page & Settings

## Motivation

The game currently launches directly into a live match with no way to configure
options or gracefully start/quit. Before multiplayer (RFC 006) this work must
land because:

1. Multiplayer needs a lobby/matchmaking screen to live in — the main menu is
   that shell.
2. Settings (sensitivity, key bindings, audio) need to be persistent so players
   don't reconfigure every session.
3. The `AppState` machine introduced here is a prerequisite for pause menus,
   hero-select, and eventual matchmaking flows.

---

## Design

### App state machine

```
MainMenu ──(Play pressed)──► InGame ──(Escape)──► Paused
                                 ▲                    │
                                 └──(Resume pressed)──┘
                                 │
                           (Quit to Menu)──► MainMenu
```

Bevy `States` drives all of this:

```rust
#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    InGame,
    Paused,
}
```

All gameplay plugins (player movement, AI, weapons, game logic) are gated to
`InGame` via `run_if(in_state(AppState::InGame))`. The `MainMenu` and `Paused`
states only run their respective UI systems.

---

### Affected modules

| File | Change |
|---|---|
| `src/main.rs` | Register `AppState`; add `SettingsPlugin`; gate gameplay systems |
| `src/settings/mod.rs` | **New** — `GameSettings` resource + load/save |
| `src/ui/mod.rs` | Add `draw_main_menu`, `draw_pause_menu`, `draw_settings_panel`, `handle_escape`; gate `draw_hud`, `tick_hit_marker`, `tick_hit_indicators` to `InGame` |
| `src/player/input.rs` | Replace `MouseSettings` with `Res<GameSettings>`; delete `MouseSettings` |
| `src/player/mod.rs` | Move `spawn_player` to `OnEnter(InGame)`; change `CursorLocked` initial value to `false`; add cursor lifecycle systems; gate `toggle_cursor_lock` and `reset_camera_on_respawn` to `InGame`; keep `enforce_cursor_state` ungated |
| `src/map/mod.rs` | Move `spawn_test_map` + `spawn_lights` to `OnEnter(InGame)`; add `GameWorld` marker |
| `src/game/mod.rs` | Add `reset_match_state` on `OnEnter(InGame)`; move `register_entities` to `OnEnter(InGame)` after spawns; gate all Update systems to `InGame` |
| `src/ai/mod.rs` | Move `spawn_bots` to `OnEnter(InGame)`; gate AI Update systems to `InGame` |
| `src/ai/bot.rs` | Add `GameWorld` marker; remove direct `scoreboard.register` call (consolidated into `register_entities`) |
| `src/weapons/mod.rs` | Gate `tick_weapon`, `fire_hitscan`, `apply_damage_system`, `move_projectiles` to `InGame`; `setup_projectile_assets` stays on `Startup` |
| `Cargo.toml` | Add `ron = "0.9"` and `dirs = "6"` (both new — not currently present) |

---

### `GameSettings` resource

Replaces the existing `MouseSettings` in `src/player/input.rs` entirely.

```rust
// src/settings/mod.rs

#[derive(Resource, Serialize, Deserialize, Clone)]
pub struct GameSettings {
    pub mouse_sensitivity: f32,
    pub master_volume:     f32,   // 0.0–1.0, placeholder until audio lands
    pub fullscreen:        bool,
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

Saved to `<user_config_dir>/qwat/settings.ron`. On startup, load from disk if
present; fall back to `Default`. Write to disk on Apply. If
`dirs::config_dir()` returns `None`, return `Default` on load and skip the
write silently.

---

### Persistence

```toml
# Cargo.toml additions (both are new)
ron  = "0.9"
dirs = "6"
```

Load path: `dirs::config_dir() / "qwat" / "settings.ron"`.

```rust
pub fn load_settings() -> GameSettings {
    let path = settings_path();
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| ron::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &GameSettings) {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(s) = ron::to_string(settings) {
        let _ = std::fs::write(path, s);
    }
}
```

---

### Main menu UI

Full-screen egui window (`collapsible(false)`), centered column:

```
  ╔═══════════════╗
  ║     QWAT      ║
  ║               ║
  ║  [ Play ]     ║
  ║  [ Settings ] ║
  ║  [ Quit ]     ║
  ╚═══════════════╝
```

- **Play** → `next_state.set(AppState::InGame)` (world spawns via `OnEnter`).
- **Settings** → `show_settings.0 = true`, init `SettingsDraft` from current
  `GameSettings`.
- **Quit** → `app_exit.write(AppExit::Success)`.

The world is **not** spawned at `Startup` — it moves into `OnEnter(InGame)` so
the menu runs on a clean world.

---

### Settings panel

Accessible from both the main menu and the pause menu (same system):

```
  ┌─ Settings ────────────────────────────────┐
  │  Mouse Sensitivity   [──●────────]  0.001 │
  │  Master Volume       [────●──────]  0.75  │
  │  Fullscreen          [ ✓ ]                │
  │          [ Apply ]   [ Cancel ]           │
  └───────────────────────────────────────────┘
```

Edits a local `SettingsDraft` copy while the panel is open:

```rust
#[derive(Resource, Default)]
pub struct ShowSettings(pub bool);

#[derive(Resource, Default)]
pub struct SettingsDraft(pub Option<GameSettings>);
```

`ShowSettings` and `SettingsDraft` are always mutated as a pair. Opening: set
both. Closing (Apply or Cancel): clear both.

- **Apply**: overwrite live `GameSettings`, call `save_settings`, apply
  fullscreen via `Query<&mut Window, With<PrimaryWindow>>`, close panel.
- **Cancel** / **ESC**: discard draft, close panel.
- Sensitivity takes effect immediately on Apply.
- Fullscreen: `WindowMode::BorderlessFullscreen(MonitorSelection::Current)` /
  `WindowMode::Windowed`.

ESC is handled by `handle_escape` reading `ButtonInput<KeyCode>` directly (not
egui keyboard events).

---

### Pause menu

Triggered by `Escape` while `InGame` (via `handle_escape`). Transitions to
`Paused`; cursor released by `unlock_cursor_on_pause` on `OnEnter(Paused)`.

```
  ╔═════════════════╗
  ║    PAUSED       ║
  ║                 ║
  ║  [ Resume ]     ║
  ║  [ Settings ]   ║
  ║  [ Quit to Menu ]║
  ╚═════════════════╝
```

- **Resume** → `next_state.set(InGame)`, cursor re-locked via
  `lock_cursor_on_enter` on `OnEnter(InGame)`.
- **Settings** → open settings panel.
- **Quit to Menu** → `next_state.set(MainMenu)` — triggers `OnExit(InGame)`
  despawn and `OnEnter(MainMenu)` cursor unlock.

### Escape key handling

`handle_escape` runs in `Update`, reads `ButtonInput<KeyCode>`:

| State | `show_settings` | Action |
|---|---|---|
| `InGame` | — | `next_state.set(Paused)` |
| `Paused` | `true` | Cancel settings panel |
| `Paused` | `false` | no-op |
| `MainMenu` | `true` | Cancel settings panel |
| `MainMenu` | `false` | no-op |

The settings panel can only be opened from `MainMenu` or `Paused` buttons —
the `InGame | true` case does not arise.

---

### Cursor lifecycle

Three state-entry systems own all cursor transitions:

| System | Schedule | Action |
|---|---|---|
| `lock_cursor_on_enter` | `OnEnter(InGame)` | `CursorLocked(true)` |
| `unlock_cursor_on_pause` | `OnEnter(Paused)` | `CursorLocked(false)` |
| `unlock_cursor_on_menu` | `OnEnter(MainMenu)` | `CursorLocked(false)` |

`handle_escape` does **not** directly touch `CursorLocked`. `enforce_cursor_state`
stays ungated — it is an OS-recovery mechanism that re-syncs the actual cursor
grab to `CursorLocked` after Alt-Tab / Win key steals focus. `CursorLocked`
initial value changes from `true` to `false` (app starts in `MainMenu`).

`gather_input` stays ungated. A `reset_input_state` system zeros out
`InputState` on `OnEnter(Paused)` and `OnEnter(InGame)` to flush stale deltas.

---

### World lifetime

`GameWorld` marker on every gameplay entity (map, player, bots, lights, spawn
points, camera rig). `bevy_egui` renders independently of a scene camera, so
no separate menu camera is needed.

On `OnExit(AppState::InGame)`:

```rust
fn despawn_game_world(
    mut commands: Commands,
    query: Query<Entity, With<GameWorld>>,
) {
    for e in &query { commands.entity(e).despawn_recursive(); }
}
```

---

### Match state reset

`Scoreboard`, `MatchState`, and `KillFeed` are plain resources. A
`reset_match_state` system runs on `OnEnter(InGame)` before spawning and resets
all three to `Default`, so a second match starts fresh.

`spawn_bots` previously called `scoreboard.register` directly — that call is
removed. All entity registration is consolidated into `register_entities`, which
queries `(Entity, &DisplayName, &Team)` after all spawns complete.

`OnEnter(InGame)` ordering:

```
reset_match_state → spawn_player, spawn_test_map, spawn_lights, spawn_bots → register_entities
```

Explicit: `reset_match_state.before(spawn_player).before(spawn_bots)`,
`register_entities.after(spawn_player).after(spawn_bots)`.

---

## Alternatives

### A — Single `AppState::Menu` toggled by pause flag
Simpler state machine but conflates "no world loaded" with "world paused".
Rejected — it makes `OnEnter`/`OnExit` cleanup ambiguous and complicates
multiplayer lobby later.

### B — Persist settings as TOML
`toml` crate is clean but `ron` is the project's existing data format (hero
definitions). Rejected for redundancy.

### C — Settings window always visible in-game (F10 toggle)
Would work but muddies in-game HUD. Rejected — pause menu is the expected UX.

---

## Unresolved Questions

- Key-binding UI: fully custom rebind table vs. hardcoded keys with only
  sensitivity exposed. Defer to follow-up RFC.
- When audio lands, `master_volume` needs to wire into the audio plugin.

---

## Implementation Slices

1. **`AppState` + gate gameplay systems** — register state; wrap all gameplay
   `add_systems` in `run_if(in_state(AppState::InGame))`; verify game still
   runs.
2. **`GameSettings` + persistence** — `src/settings/mod.rs`; load on startup;
   replace `MouseSettings` in `gather_input`; change `CursorLocked` initial
   value to `false`.
3. **`GameWorld` marker + despawn** — tag map, player, bots, lights, camera
   rig; `OnExit(InGame)` cleanup system.
4. **Move spawns + match reset to `OnEnter(InGame)`** — player, map, bots,
   lights; `reset_match_state` before spawns; `register_entities` after spawns
   (explicit ordering); `reset_input_state` on `OnEnter(InGame)`; gate
   `GamePlugin`, `AiPlugin`, `WeaponsPlugin` Update systems to `InGame`.
5. **Cursor lifecycle systems** — `lock_cursor_on_enter`,
   `unlock_cursor_on_pause`, `unlock_cursor_on_menu`; `reset_input_state` on
   `OnEnter(Paused)`; gate `toggle_cursor_lock` and `reset_camera_on_respawn`
   to `InGame`; keep `enforce_cursor_state` ungated.
6. **Main menu UI** — full-screen egui panel in `MainMenu` state.
7. **Settings panel + `handle_escape`** — `ShowSettings`/`SettingsDraft`;
   Apply/Cancel; fullscreen toggle via `Query<&mut Window, With<PrimaryWindow>>`.
8. **Pause menu** — `Paused` state menu wired to Resume / Settings / Quit to
   Menu; gate `tick_hit_marker` / `tick_hit_indicators` to `InGame`.

---

## Implementation Plan

> **For agentic workers:** Use `superpowers:executing-plans` or
> `superpowers:subagent-driven-development` to execute this plan. Steps use
> checkbox syntax for tracking.

**Goal:** Add `AppState` machine, persistent `GameSettings`, main menu, settings
panel, and pause menu so the game no longer hard-launches into a match.

**Architecture:** Bevy `States` gates all gameplay systems to `InGame`. World
entities carry a `GameWorld` marker and are despawned on `OnExit(InGame)`.
`GameSettings` (ron + dirs) replaces `MouseSettings`. Menus are egui panels
gated by state on `EguiPrimaryContextPass`.

**Tech stack:** Bevy 0.18, bevy_egui 0.39, avian3d 0.5, ron 0.9, dirs 6,
serde 1.

---

### Task 1: AppState + gate all gameplay systems

**Files:**
- Modify: `src/main.rs`
- Modify: `src/player/mod.rs`
- Modify: `src/game/mod.rs`
- Modify: `src/ai/mod.rs`
- Modify: `src/weapons/mod.rs`
- Modify: `src/map/mod.rs`
- Modify: `src/ui/mod.rs`

- [ ] In `src/main.rs`, add `app.init_state::<AppState>()` and define:

```rust
#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash)]
pub enum AppState { #[default] MainMenu, InGame, Paused }
```

- [ ] In `src/player/mod.rs`, add `run_if(in_state(AppState::InGame))` to
  `gather_input`, `update_player_yaw`, `update_camera_pitch`, `move_player`,
  `update_grounded`, `toggle_cursor_lock`, `reset_camera_on_respawn`. Leave
  `enforce_cursor_state` ungated.

- [ ] In `src/game/mod.rs`, add `run_if(in_state(AppState::InGame))` to
  `track_deaths`, `tick_respawning`, `tick_spawn_shield`, `tick_match`,
  `tick_kill_feed`.

- [ ] In `src/ai/mod.rs`, add `run_if(in_state(AppState::InGame))` to
  `bot_update_targets`, `bot_move`, `bot_attack`.

- [ ] In `src/weapons/mod.rs`, add `run_if(in_state(AppState::InGame))` to
  `tick_weapon`, `fire_hitscan`, `apply_damage_system`, `move_projectiles`.
  Leave `setup_projectile_assets` on `Startup`.

- [ ] In `src/ui/mod.rs`, add `run_if(in_state(AppState::InGame))` to
  `draw_hud`. Leave `tick_hit_marker` and `tick_hit_indicators` ungated for
  now (gated in Task 8).

- [ ] Run `cargo check` — expect zero errors.

- [ ] Run `cargo run` — game should launch straight into a match as before
  (default state is `MainMenu` but world still spawns at `Startup` until
  Task 4; gameplay systems still work).

- [ ] Commit:

```bash
git add src/main.rs src/player/mod.rs src/game/mod.rs src/ai/mod.rs src/weapons/mod.rs src/map/mod.rs src/ui/mod.rs
git commit -m "feat: add AppState, gate gameplay systems to InGame"
```

---

### Task 2: GameSettings resource + persistence

**Files:**
- Create: `src/settings/mod.rs`
- Modify: `src/main.rs`
- Modify: `src/player/input.rs`
- Modify: `src/player/mod.rs`
- Modify: `Cargo.toml`

- [ ] Add to `Cargo.toml`:

```toml
ron  = "0.9"
dirs = "6"
```

- [ ] Create `src/settings/mod.rs`:

```rust
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Resource, Serialize, Deserialize, Clone)]
pub struct GameSettings {
    pub mouse_sensitivity: f32,
    pub master_volume: f32,
    pub fullscreen: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self { mouse_sensitivity: 0.0010, master_volume: 1.0, fullscreen: false }
    }
}

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("qwat").join("settings.ron"))
}

pub fn load_settings() -> GameSettings {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| ron::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &GameSettings) {
    let Some(path) = settings_path() else { return };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(s) = ron::to_string(settings) {
        let _ = std::fs::write(path, s);
    }
}

fn insert_settings(mut commands: Commands) {
    commands.insert_resource(load_settings());
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, insert_settings);
    }
}
```

- [ ] In `src/main.rs`, add `mod settings;` and
  `.add_plugins(settings::SettingsPlugin)`.

- [ ] In `src/player/input.rs`, delete `MouseSettings` struct and its
  `Default` impl. Change `gather_input` signature to take
  `Res<crate::settings::GameSettings>` instead of `Res<MouseSettings>`.
  Update sensitivity references: `settings.mouse_sensitivity`.

- [ ] In `src/player/mod.rs`, remove `init_resource::<MouseSettings>()` and
  the `MouseSettings` import. Add `use crate::settings::GameSettings;` where
  needed.

- [ ] Run `cargo check` — expect zero errors.

- [ ] Run `cargo run` — mouse sensitivity should work as before. Check
  `<config_dir>/qwat/settings.ron` is created on exit (or after first Apply
  later). On Windows: `%APPDATA%\qwat\settings.ron`.

- [ ] Commit:

```bash
git add Cargo.toml src/settings/mod.rs src/main.rs src/player/input.rs src/player/mod.rs
git commit -m "feat: add GameSettings resource, replace MouseSettings"
```

---

### Task 3: GameWorld marker + OnExit despawn

**Files:**
- Modify: `src/game/mod.rs`
- Modify: `src/player/controller.rs`
- Modify: `src/map/mod.rs`
- Modify: `src/ai/bot.rs`
- Modify: `src/player/camera.rs`

- [ ] In `src/game/mod.rs`, add the marker and despawn system:

```rust
#[derive(Component)]
pub struct GameWorld;

fn despawn_game_world(mut commands: Commands, query: Query<Entity, With<GameWorld>>) {
    for e in &query { commands.entity(e).despawn_recursive(); }
}
```

Register in `GamePlugin::build`:
```rust
app.add_systems(OnExit(AppState::InGame), despawn_game_world);
```

- [ ] In `src/player/controller.rs`, add `GameWorld` to the player spawn
  bundle (and all children — camera rig entity if spawned separately).

- [ ] In `src/player/camera.rs`, if `PlayerCamera` is spawned as a child
  entity separately, ensure its spawn includes `GameWorld`. If spawned as part
  of the player bundle hierarchy, `despawn_recursive` covers it automatically.

- [ ] In `src/map/mod.rs`, add `GameWorld` to every `commands.spawn(...)` call
  in `spawn_test_map` and `spawn_lights` (ground, walls, cover boxes, spawn
  point markers, lights, ambient light).

- [ ] In `src/ai/bot.rs`, add `GameWorld` to the bot spawn bundle.

- [ ] Run `cargo check` — expect zero errors.

- [ ] Commit:

```bash
git add src/game/mod.rs src/player/controller.rs src/player/camera.rs src/map/mod.rs src/ai/bot.rs
git commit -m "feat: add GameWorld marker, despawn on OnExit(InGame)"
```

---

### Task 4: Move spawns + match reset to OnEnter(InGame)

**Files:**
- Modify: `src/player/mod.rs`
- Modify: `src/map/mod.rs`
- Modify: `src/ai/mod.rs`
- Modify: `src/ai/bot.rs`
- Modify: `src/game/mod.rs`
- Modify: `src/player/input.rs`

- [ ] In `src/player/mod.rs`, move `spawn_player` registration from `Startup`
  to `OnEnter(AppState::InGame)`.

- [ ] In `src/map/mod.rs`, move `spawn_test_map` and `spawn_lights` from
  `Startup` to `OnEnter(AppState::InGame)`.

- [ ] In `src/ai/mod.rs`, move `spawn_bots` from `Startup` to
  `OnEnter(AppState::InGame)`.

- [ ] In `src/ai/bot.rs`, remove the `mut scoreboard: ResMut<Scoreboard>`
  parameter from `spawn_bots` and delete the `scoreboard.register(...)` call
  at the bottom of the loop.

- [ ] In `src/game/mod.rs`, add:

```rust
fn reset_match_state(
    mut scoreboard: ResMut<Scoreboard>,
    mut match_state: ResMut<MatchState>,
    mut kill_feed: ResMut<KillFeed>,
) {
    *scoreboard = Scoreboard::default();
    *match_state = MatchState::default();
    *kill_feed = KillFeed::default();
}
```

Move `register_entities` from `PostStartup` to `OnEnter(AppState::InGame)`.

Register with explicit ordering in `GamePlugin::build`:

```rust
app.add_systems(
    OnEnter(AppState::InGame),
    (
        reset_match_state,
        (spawn_player, spawn_test_map, spawn_lights, spawn_bots),
        register_entities,
    ).chain(),
);
```

Note: `spawn_test_map` and `spawn_lights` come from `MapPlugin` and
`spawn_player` from `PlayerPlugin` — use `.before`/`.after` system ordering
across plugins, or move ordering coordination to `main.rs`.

- [ ] In `src/player/input.rs`, add a `reset_input_state` system and register
  it `OnEnter(AppState::InGame)` in `PlayerPlugin`:

```rust
fn reset_input_state(mut input: ResMut<InputState>) {
    *input = InputState::default();
}
```

- [ ] Run `cargo check`.

- [ ] Run `cargo run` — app starts on a black screen (no world yet, default
  state is `MainMenu` and menu UI doesn't exist yet). Press nothing and verify
  no crash. The game will be unplayable until Task 6 adds the menu, but it
  should not panic.

- [ ] Commit:

```bash
git add src/player/mod.rs src/map/mod.rs src/ai/mod.rs src/ai/bot.rs src/game/mod.rs src/player/input.rs
git commit -m "feat: move world spawns to OnEnter(InGame), add match state reset"
```

---

### Task 5: Cursor lifecycle systems

**Files:**
- Modify: `src/player/mod.rs`
- Modify: `src/player/input.rs`

- [ ] Change `CursorLocked` initial value in `PlayerPlugin::build` from
  `CursorLocked(true)` to `CursorLocked(false)`.

- [ ] Add three cursor systems to `src/player/mod.rs`:

```rust
fn lock_cursor_on_enter(mut locked: ResMut<CursorLocked>, mut opts: Query<&mut CursorOptions>) {
    locked.0 = true;
    if let Ok(mut o) = opts.single_mut() { apply_cursor(&mut o, true); }
}

fn unlock_cursor_on_pause(mut locked: ResMut<CursorLocked>, mut opts: Query<&mut CursorOptions>) {
    locked.0 = false;
    if let Ok(mut o) = opts.single_mut() { apply_cursor(&mut o, false); }
}

fn unlock_cursor_on_menu(mut locked: ResMut<CursorLocked>, mut opts: Query<&mut CursorOptions>) {
    locked.0 = false;
    if let Ok(mut o) = opts.single_mut() { apply_cursor(&mut o, false); }
}
```

Register in `PlayerPlugin::build`:

```rust
app.add_systems(OnEnter(AppState::InGame),  lock_cursor_on_enter)
   .add_systems(OnEnter(AppState::Paused),  unlock_cursor_on_pause)
   .add_systems(OnEnter(AppState::MainMenu), unlock_cursor_on_menu);
```

- [ ] Add `reset_input_state` on `OnEnter(AppState::Paused)` (already exists
  from Task 4 — just register an additional schedule entry):

```rust
app.add_systems(OnEnter(AppState::Paused), reset_input_state);
```

- [ ] Gate `toggle_cursor_lock` and `reset_camera_on_respawn` to `InGame` in
  their `add_systems` calls (add `run_if(in_state(AppState::InGame))`).

- [ ] Run `cargo check`.

- [ ] Run `cargo run` — cursor should be visible and free on startup (black
  screen). No crash.

- [ ] Commit:

```bash
git add src/player/mod.rs src/player/input.rs
git commit -m "feat: add cursor lifecycle systems for state transitions"
```

---

### Task 6: Main menu UI

**Files:**
- Modify: `src/ui/mod.rs`

- [ ] Register `ShowSettings` and `SettingsDraft` resources in `UiPlugin::build`:

```rust
#[derive(Resource, Default)]
pub struct ShowSettings(pub bool);

#[derive(Resource, Default)]
pub struct SettingsDraft(pub Option<crate::settings::GameSettings>);

// in UiPlugin::build:
app.init_resource::<ShowSettings>()
   .init_resource::<SettingsDraft>();
```

- [ ] Add `draw_main_menu` system, registered on `EguiPrimaryContextPass` with
  `run_if(in_state(AppState::MainMenu))`:

```rust
fn draw_main_menu(
    mut contexts: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    settings: Res<crate::settings::GameSettings>,
    mut app_exit: EventWriter<AppExit>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.heading("QWAT");
            ui.add_space(16.0);
            if ui.button("  Play  ").clicked() {
                next_state.set(AppState::InGame);
            }
            if ui.button("  Settings  ").clicked() {
                show_settings.0 = true;
                draft.0 = Some(settings.clone());
            }
            if ui.button("  Quit  ").clicked() {
                app_exit.write(AppExit::Success);
            }
        });
    });
    Ok(())
}
```

- [ ] Run `cargo check`.

- [ ] Run `cargo run` — main menu should appear. Play button should launch the
  game (cursor locks, world spawns, shooting works). Quit exits. Settings does
  nothing visible yet (panel built in Task 7).

- [ ] Commit:

```bash
git add src/ui/mod.rs
git commit -m "feat: add main menu UI"
```

---

### Task 7: Settings panel + handle_escape

**Files:**
- Modify: `src/ui/mod.rs`

- [ ] Add `draw_settings_panel` system, registered on `EguiPrimaryContextPass`
  with no state gate (called from within state-gated menu systems, or run
  ungated and guarded by `show_settings.0`):

```rust
fn draw_settings_panel(
    mut contexts: EguiContexts,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    mut settings: ResMut<crate::settings::GameSettings>,
    mut window_query: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
) -> Result {
    if !show_settings.0 { return Ok(()); }
    let Some(ref mut d) = draft.0 else { return Ok(()); };
    let ctx = contexts.ctx_mut()?;

    let mut open = true;
    egui::Window::new("Settings")
        .collapsible(false)
        .open(&mut open)  // we'll ignore this — closed via buttons only
        .show(ctx, |ui| {
            ui.add(egui::Slider::new(&mut d.mouse_sensitivity, 0.0001..=0.005)
                .text("Mouse Sensitivity"));
            ui.add(egui::Slider::new(&mut d.master_volume, 0.0..=1.0)
                .text("Master Volume"));
            ui.checkbox(&mut d.fullscreen, "Fullscreen");
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Apply").clicked() {
                    *settings = d.clone();
                    crate::settings::save_settings(&settings);
                    if let Ok(mut window) = window_query.single_mut() {
                        window.mode = if settings.fullscreen {
                            bevy::window::WindowMode::BorderlessFullscreen(
                                bevy::window::MonitorSelection::Current,
                            )
                        } else {
                            bevy::window::WindowMode::Windowed
                        };
                    }
                    show_settings.0 = false;
                    draft.0 = None;
                }
                if ui.button("Cancel").clicked() {
                    show_settings.0 = false;
                    draft.0 = None;
                }
            });
        });
    Ok(())
}
```

- [ ] Add `handle_escape` system, registered on `Update` (ungated):

```rust
fn handle_escape(
    keyboard: Res<ButtonInput<KeyCode>>,
    state: Res<State<AppState>>,
    mut next_state: ResMut<NextState<AppState>>,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
) {
    if !keyboard.just_pressed(KeyCode::Escape) { return; }
    if show_settings.0 {
        show_settings.0 = false;
        draft.0 = None;
        return;
    }
    if *state.get() == AppState::InGame {
        next_state.set(AppState::Paused);
    }
}
```

- [ ] Register both systems in `UiPlugin::build`:

```rust
app.add_systems(EguiPrimaryContextPass, draw_settings_panel)
   .add_systems(Update, handle_escape);
```

- [ ] Wire up the Settings button in `draw_main_menu` (already done in Task 6
  — it sets `show_settings.0 = true` and inits `draft.0`).

- [ ] Run `cargo check`.

- [ ] Run `cargo run` — Settings button on main menu opens the panel. Apply
  saves to disk and closes. Cancel discards. ESC closes the panel. Sensitivity
  change takes effect immediately in-game after Apply.

- [ ] Commit:

```bash
git add src/ui/mod.rs
git commit -m "feat: add settings panel and handle_escape system"
```

---

### Task 8: Pause menu + final gating

**Files:**
- Modify: `src/ui/mod.rs`

- [ ] Add `draw_pause_menu` system, registered on `EguiPrimaryContextPass`
  with `run_if(in_state(AppState::Paused))`:

```rust
fn draw_pause_menu(
    mut contexts: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut show_settings: ResMut<ShowSettings>,
    mut draft: ResMut<SettingsDraft>,
    settings: Res<crate::settings::GameSettings>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() / 3.0);
            ui.heading("PAUSED");
            ui.add_space(16.0);
            if ui.button("  Resume  ").clicked() {
                next_state.set(AppState::InGame);
            }
            if ui.button("  Settings  ").clicked() {
                show_settings.0 = true;
                draft.0 = Some(settings.clone());
            }
            if ui.button("  Quit to Menu  ").clicked() {
                next_state.set(AppState::MainMenu);
            }
        });
    });
    Ok(())
}
```

- [ ] Gate `tick_hit_marker` and `tick_hit_indicators` to `InGame` in
  `UiPlugin::build` (add `run_if(in_state(AppState::InGame))`).

- [ ] Run `cargo check`.

- [ ] Run `cargo run` — full flow:
  - Main menu appears on launch with free cursor.
  - Play starts the match, cursor locks.
  - ESC pauses, cursor unlocks, pause menu appears.
  - Resume re-locks cursor and resumes gameplay.
  - Settings works from both menus.
  - Quit to Menu despawns the world and returns to main menu.
  - Play again from main menu starts a fresh match (scoreboard reset).

- [ ] Commit:

```bash
git add src/ui/mod.rs
git commit -m "feat: add pause menu, complete RFC 005 landing page & settings"
```
