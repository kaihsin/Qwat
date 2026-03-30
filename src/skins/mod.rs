use bevy::prelude::*;
use bevy::scene::SceneSpawnerSystems;
use crate::AppState;

pub mod registry;
pub mod swap;

pub struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        app
            .add_message::<swap::ChangeSkin>()
            .add_systems(
                OnEnter(AppState::MainMenu),
                (registry::build_skin_registry,
                 registry::lint_skin_slot_names).chain(),
            )
            .add_systems(
                SpawnScene,
                swap::promote_pending_skin_init.after(SceneSpawnerSystems::Spawn),
            )
            .add_systems(
                Update,
                swap::apply_skin_system.run_if(in_state(AppState::InGame)),
            )
            .add_observer(swap::on_hero_skin_root_added)
            .add_observer(swap::on_pending_mesh_swap_added)
            .add_observer(swap::on_skinned_mesh_added);
    }
}
