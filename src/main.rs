use avian3d::prelude::*;
use bevy::prelude::*;
use bevy_egui::EguiPlugin;

mod ai;
mod game;
mod heroes;
use heroes::HeroesPlugin;
mod map;
mod player;
mod ui;
mod weapons;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(PhysicsPlugins::default())
        .add_plugins(EguiPlugin::default())
        .add_plugins(player::PlayerPlugin)
        .add_plugins(map::MapPlugin)
        .add_plugins(ui::UiPlugin)
        .add_plugins(weapons::WeaponsPlugin)
        .add_plugins(HeroesPlugin)
        .add_plugins(game::GamePlugin)
        .add_plugins(ai::AiPlugin)
        // Fixed physics timestep at 64 Hz
        .insert_resource(Time::<Fixed>::from_hz(64.0))
        .run();
}
