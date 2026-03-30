use bevy::prelude::*;
use bevy::ecs::message::MessageReader;
use bevy::gltf::GltfMaterialName;
use bevy_mesh::skinning::SkinnedMesh; // not re-exported via bevy::prelude in Bevy 0.18
use std::collections::HashMap;
use crate::skins::registry::{SkinId, SkinRegistry, ResolvedSkin};
use crate::heroes::instance::HeroInstance;

/// Fired by any system that wants to equip a skin on a spawned hero entity.
/// The SkinPlugin reads this and routes to the correct swap path.
#[derive(Message, Clone)]
pub struct ChangeSkin {
    pub hero_entity: Entity,
    pub skin_id: SkinId,
}

/// Inserted alongside SceneRoot when a hero scene is spawned.
/// Replaced by HeroSkinRoot once SceneSpawner has populated children.
#[derive(Component)]
pub struct PendingHeroSkinInit;

/// Carries the hero slug from spawn time to when HeroSkinRoot is inserted.
/// Inserted alongside PendingHeroSkinInit by spawn_player; never removed (retained for debugging).
#[derive(Component)]
pub struct HeroSkinRootSlug(pub &'static str);

/// Inserted by promote_pending_skin_init after scene children exist.
/// The Added<HeroSkinRoot> observer captures OriginalMaterials and applies active_skin.
#[derive(Component)]
pub struct HeroSkinRoot {
    pub hero_slug: &'static str,
}

/// Captured on hero spawn from the embedded .glb materials.
/// Used to restore the Default skin after another skin has been applied.
#[derive(Component)]
pub struct OriginalMaterials {
    /// GltfMaterialName → the Handle<StandardMaterial> embedded in base.glb
    pub slots: HashMap<String, Handle<StandardMaterial>>,
}

/// Inserted on the armature root entity by Frame N of the mesh-swap path.
/// NOT removed until the Added<SkinnedMesh> observer finishes joint re-linking (Frame N+2).
#[derive(Component)]
pub struct PendingMeshSwap {
    pub scene_handle: Handle<Scene>,
    /// Built before old SkinnedMesh entities are despawned; carried to joint re-linking.
    pub original_bones: HashMap<Name, Entity>,
}

/// Runs in SpawnScene schedule after SceneSpawnerSystems::Spawn.
/// Upgrades PendingHeroSkinInit markers to HeroSkinRoot once scene children exist.
pub fn promote_pending_skin_init(
    mut commands: Commands,
    pending: Query<(Entity, &HeroSkinRootSlug), With<PendingHeroSkinInit>>,
) {
    for (entity, slug) in &pending {
        commands.entity(entity)
            .remove::<PendingHeroSkinInit>()
            .insert(HeroSkinRoot { hero_slug: slug.0 });
    }
}

/// Observer: fires when HeroSkinRoot is added (after SceneSpawner has populated children).
/// Captures original materials, then applies active_skin via do_material_swap.
pub fn on_hero_skin_root_added(
    trigger: On<Add, HeroSkinRoot>,
    mut commands: Commands,
    hero_instances: Query<&HeroInstance>,
    children: Query<&Children>,
    mat_names: Query<(Entity, &GltfMaterialName, Option<&MeshMaterial3d<StandardMaterial>>)>,
    registry: Option<Res<SkinRegistry>>,
) {
    let entity = trigger.entity;

    // Capture original materials before any swap
    let mut original_slots: HashMap<String, Handle<StandardMaterial>> = HashMap::new();
    for child in children.iter_descendants::<Children>(entity) {
        if let Ok((_, mat_name, Some(mat))) = mat_names.get(child) {
            original_slots.insert(mat_name.0.clone(), mat.0.clone());
        }
    }
    commands.entity(entity).insert(OriginalMaterials { slots: original_slots });

    // Apply active_skin
    let Ok(instance) = hero_instances.get(entity) else { return };
    let skin_id = instance.active_skin.clone();

    // Pass None for originals: OriginalMaterials was just inserted via commands (deferred),
    // so it's not yet visible in the world. Default-skin restore never fires on initial spawn.
    if let Some(registry) = registry {
        do_material_swap(entity, &skin_id, &registry,
            None, &children, &mat_names, &mut commands);
    } else {
        warn!("on_hero_skin_root_added: SkinRegistry not yet built; active_skin '{}' not applied", skin_id.0);
    }
}

/// System: reads ChangeSkin messages and routes to material-swap or mesh-swap path.
pub fn apply_skin_system(
    mut reader: MessageReader<ChangeSkin>,
    mut hero_instances: Query<&mut HeroInstance>,
    children: Query<&Children>,
    mat_names: Query<(Entity, &GltfMaterialName, Option<&MeshMaterial3d<StandardMaterial>>)>,
    original_mats: Query<&OriginalMaterials>,
    registry: Option<Res<SkinRegistry>>,
    mut commands: Commands,
    bone_names: Query<&Name>,
    skinned_meshes: Query<&SkinnedMesh>,
) {
    let Some(registry) = registry else { return };

    for event in reader.read() {
        let skin_id = &event.skin_id;
        let hero_entity = event.hero_entity;

        let Some(resolved) = registry.skins.get(skin_id) else {
            warn!("ChangeSkin: unknown skin id '{}'", skin_id.0);
            continue;
        };

        match resolved {
            ResolvedSkin::MaterialSwap { .. } => {
                let originals = original_mats.get(hero_entity).ok();
                do_material_swap(hero_entity, skin_id, &registry,
                    originals, &children, &mat_names, &mut commands);
                if let Ok(mut inst) = hero_instances.get_mut(hero_entity) {
                    inst.active_skin = skin_id.clone();
                }
            }
            ResolvedSkin::MeshSwap { scene } => {
                // Build original bone map before despawning anything
                let mut original_bones: HashMap<Name, Entity> = HashMap::new();
                for child in children.iter_descendants::<Children>(hero_entity) {
                    if let Ok(name) = bone_names.get(child) {
                        original_bones.insert(name.clone(), child);
                    }
                }

                // Despawn current SkinnedMesh entities
                for child in children.iter_descendants::<Children>(hero_entity) {
                    if skinned_meshes.get(child).is_ok() {
                        commands.entity(child).despawn();
                    }
                }

                // Insert PendingMeshSwap — removed by on_skinned_mesh_added after joint re-linking
                commands.entity(hero_entity).insert(PendingMeshSwap {
                    scene_handle: scene.clone(),
                    original_bones,
                });
                // active_skin updated here (Frame N) rather than in on_skinned_mesh_added;
                // joint re-linking in the observer is purely structural.
                if let Ok(mut inst) = hero_instances.get_mut(hero_entity) {
                    inst.active_skin = skin_id.clone();
                }
            }
        }
    }
}

/// Observer: fires when PendingMeshSwap is inserted.
/// Spawns the replacement skin scene as a child of the armature root.
/// Does NOT remove PendingMeshSwap — on_skinned_mesh_added reads it on the next frame.
pub fn on_pending_mesh_swap_added(
    trigger: On<Add, PendingMeshSwap>,
    pending: Query<&PendingMeshSwap>,
    mut commands: Commands,
) {
    let entity = trigger.entity;
    let Ok(swap) = pending.get(entity) else { return };
    commands.entity(entity).with_child(SceneRoot(swap.scene_handle.clone()));
}

/// Observer: fires when a new SkinnedMesh entity is added (after scene spawn).
/// Re-links joints to the original live bone entities and removes PendingMeshSwap.
pub fn on_skinned_mesh_added(
    trigger: On<Add, SkinnedMesh>,
    mut skinned_meshes: Query<&mut SkinnedMesh>,
    pending: Query<&PendingMeshSwap>,
    bone_names: Query<&Name>,
    parent_query: Query<&ChildOf>,
    mut commands: Commands,
) {
    let new_mesh_entity = trigger.entity;

    // Traverse up to find the root entity carrying PendingMeshSwap
    let mut cursor = new_mesh_entity;
    let swap_root_entity = loop {
        if pending.get(cursor).is_ok() { break Some(cursor); }
        match parent_query.get(cursor) {
            Ok(child_of) => cursor = child_of.0,
            Err(_) => break None,
        }
    };

    let Some(swap_root_entity) = swap_root_entity else { return };
    let Ok(swap) = pending.get(swap_root_entity) else { return };

    // Re-link joints: replace scene-spawned duplicate bone entities with originals
    if let Ok(mut skinned) = skinned_meshes.get_mut(new_mesh_entity) {
        for joint in skinned.joints.iter_mut() {
            if let Ok(name) = bone_names.get(*joint) {
                if let Some(&original) = swap.original_bones.get(name) {
                    *joint = original;
                } else {
                    warn!("Mesh swap: no original bone found for '{}'", name);
                }
            }
        }
    }

    // TODO: despawn duplicate bone hierarchy from the spawned skin scene (spec Slice 6).
    // TODO: verify inverse_bindposes parity — current code assumes base.glb and skin.glb
    //       share identical bind poses (art pipeline contract). If they diverge,
    //       mesh deformation will be wrong with no diagnostic.

    // Joint re-linking complete — remove the pending marker
    commands.entity(swap_root_entity).remove::<PendingMeshSwap>();
}

/// Shared logic for applying a MaterialSwap skin (or restoring Default).
fn do_material_swap(
    hero_entity: Entity,
    skin_id: &SkinId,
    registry: &SkinRegistry,
    originals: Option<&OriginalMaterials>,
    children: &Query<&Children>,
    mat_names: &Query<(Entity, &GltfMaterialName, Option<&MeshMaterial3d<StandardMaterial>>)>,
    commands: &mut Commands,
) {
    let Some(ResolvedSkin::MaterialSwap { slots }) = registry.skins.get(skin_id) else {
        return;
    };

    for child in children.iter_descendants::<Children>(hero_entity) {
        let Ok((child_entity, mat_name, _)) = mat_names.get(child) else { continue };

        if slots.is_empty() {
            // Default skin: restore original handle
            if let Some(orig) = originals.and_then(|o| o.slots.get(&mat_name.0)) {
                commands.entity(child_entity)
                    .insert(MeshMaterial3d(orig.clone()));
            }
        } else if let Some(handle) = slots.get(&mat_name.0) {
            commands.entity(child_entity)
                .insert(MeshMaterial3d(handle.clone()));
        }
        // Unmatched slots are left unchanged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promote_pending_skin_init_inserts_hero_skin_root() {
        use bevy::prelude::*;
        use bevy::ecs::system::RunSystemOnce;

        let mut app = App::new();
        app.add_plugins(MinimalPlugins);

        // Spawn entity with PendingHeroSkinInit + HeroSkinRootSlug
        let entity = app.world_mut().spawn((
            PendingHeroSkinInit,
            HeroSkinRootSlug("soldier"),
        )).id();

        // Run the system once
        app.world_mut().run_system_once(promote_pending_skin_init).unwrap();
        app.update();

        assert!(app.world().get::<HeroSkinRoot>(entity).is_some());
        assert!(app.world().get::<PendingHeroSkinInit>(entity).is_none());
    }

    #[test]
    fn pending_mesh_swap_stores_all_required_fields() {
        let scene: Handle<Scene> = Handle::default();
        let mut bones = HashMap::new();
        bones.insert(Name::new("Spine"), Entity::from_raw_u32(2).unwrap());

        let swap = PendingMeshSwap {
            scene_handle: scene.clone(),
            original_bones: bones,
        };
        assert_eq!(swap.original_bones.len(), 1);
    }

    #[test]
    fn change_skin_event_stores_entity_and_id() {
        let e = Entity::from_raw_u32(42).unwrap();
        let id = SkinId("soldier_arctic".to_string());
        let event = ChangeSkin { hero_entity: e, skin_id: id.clone() };
        assert_eq!(event.hero_entity, e);
        assert_eq!(event.skin_id, id);
    }

    #[test]
    fn original_materials_starts_empty() {
        let om = OriginalMaterials { slots: HashMap::new() };
        assert!(om.slots.is_empty());
    }

    #[test]
    fn apply_material_swap_inserts_handle_on_matching_slot() {
        use bevy::prelude::*;
        use bevy::gltf::GltfMaterialName;
        use crate::skins::registry::{ResolvedSkin, SkinRegistry, SkinId};

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
           .add_plugins(bevy::asset::AssetPlugin::default())
           .init_asset::<bevy::pbr::StandardMaterial>()
           .add_message::<ChangeSkin>()
           .add_systems(Update, apply_skin_system);

        let mut materials = app.world_mut()
            .resource_mut::<Assets<StandardMaterial>>();
        let mat_handle = materials.add(StandardMaterial::default());

        // Build a registry with one MaterialSwap skin
        let skin_id = SkinId("soldier_test".to_string());
        let mut slots = std::collections::HashMap::new();
        slots.insert("Soldier_Body".to_string(), mat_handle.clone());
        let mut registry = SkinRegistry::default();
        registry.skins.insert(skin_id.clone(),
            ResolvedSkin::MaterialSwap { slots });
        app.world_mut().insert_resource(registry);

        // Spawn hero entity + mesh child with GltfMaterialName
        let hero = app.world_mut().spawn_empty().id();
        let mesh_child = app.world_mut()
            .spawn(GltfMaterialName("Soldier_Body".to_string()))
            .id();
        app.world_mut().entity_mut(hero).add_child(mesh_child);

        // Inject ChangeSkin message directly into the Messages resource
        app.world_mut().write_message(ChangeSkin {
            hero_entity: hero,
            skin_id,
        });

        app.update();

        // Assert the mesh child has the new material
        let has_mat = app.world()
            .get::<MeshMaterial3d<StandardMaterial>>(mesh_child)
            .is_some();
        assert!(has_mat);
    }
}
