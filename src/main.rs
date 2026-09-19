use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_egui::EguiPlugin;

mod ai;
mod audio;
mod character;
mod game;
mod heroes;
use heroes::HeroesPlugin;
mod map;
mod player;
mod settings;
mod ui;
mod vfx;
mod weapons;

#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash)]
pub enum AppState {
    #[default]
    MainMenu,
    HeroSelect,
    InGame,
    Paused,
}

fn main() {
    App::new()
        // Spatial audio attenuates by clamped inverse-square on *scaled* units
        // (rodio `spatial.rs:66`). The default scale of 1.0 with a world in
        // metres would put a sound 30 m away at gain 0.001 — inaudible. At 0.1,
        // sound is full within 10 m and still audible across the arena.
        .add_plugins(DefaultPlugins.set(bevy::audio::AudioPlugin {
            default_spatial_scale: bevy::audio::SpatialScale::new(0.1),
            ..default()
        }))
        .add_plugins(bevy_hanabi::HanabiPlugin)
        .add_plugins(vfx::VfxPlugin)
        .add_plugins(audio::SfxPlugin)
        .add_plugins(PhysicsPlugins::default())
        .add_plugins(EguiPlugin::default())
        .init_state::<AppState>()
        .add_plugins(settings::SettingsPlugin)
        .add_plugins(player::PlayerPlugin)
        .add_plugins(map::MapPlugin)
        .add_plugins(ui::UiPlugin)
        .add_plugins(weapons::WeaponsPlugin)
        .add_plugins(HeroesPlugin)
        .add_plugins(character::CharacterPlugin)
        .add_plugins(game::GamePlugin)
        .add_plugins(ai::AiPlugin)
        // Fixed physics timestep at 64 Hz
        .insert_resource(Time::<Fixed>::from_hz(64.0))
        .run();
}
