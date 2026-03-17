use bevy::input::mouse::MouseButton;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum Binding {
    Key(KeyCode),
    Mouse(MouseButton),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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

#[derive(Resource, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GameSettings {
    pub mouse_sensitivity: f32,
    pub master_volume: f32,
    pub fullscreen: bool,
    pub bindings: KeyBindings,
}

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
