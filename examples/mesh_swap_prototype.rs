//! Prototype: validates that swapping a SkinnedMesh scene under a shared armature
//! preserves AnimationPlayer continuity. Run with:
//!   cargo run --example mesh_swap_prototype
//!
//! Expected behaviour:
//! - A capsule animates on screen
//! - Press Space to swap to the second capsule mesh
//! - Animation continues uninterrupted after the swap
//! - No panics; no black/invisible meshes
//!
//! NOTE: Requires proto/base.glb and proto/skin_a.glb.
//! These are minimal Blender capsule meshes with identical armatures (single bone is sufficient).

use bevy::prelude::*;
use bevy_mesh::skinning::SkinnedMesh; // not re-exported via bevy::prelude in Bevy 0.18

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, setup)
        .add_systems(Update, trigger_swap_on_space)
        .run();
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn(Camera3d::default());
    commands.spawn(DirectionalLight::default());
    // Load the first scene (requires assets/proto/base.glb with an armature)
    commands.spawn((
        SceneRoot(asset_server.load("proto/base.glb#Scene0")),
        Name::new("ArmatureRoot"),
    ));
}

fn trigger_swap_on_space(
    keys: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    skinned: Query<Entity, With<SkinnedMesh>>,
    armature: Query<Entity, (With<Name>, With<SceneRoot>)>,
) {
    if keys.just_pressed(KeyCode::Space) {
        // Despawn current skinned meshes
        for e in &skinned {
            commands.entity(e).despawn();
        }
        // Spawn replacement scene under armature root
        if let Ok(root) = armature.single() {
            let scene: Handle<Scene> = asset_server.load("proto/skin_a.glb#Scene0");
            commands.entity(root).with_child(SceneRoot(scene));
            info!("Mesh swapped successfully");
        }
    }
}
