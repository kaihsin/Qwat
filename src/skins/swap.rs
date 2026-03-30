#![allow(dead_code)] // components forward-declared for Tasks 8-9

use bevy::prelude::*;
use std::collections::HashMap;
use crate::skins::registry::SkinId;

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
    /// Reference to the player entity (carries HeroInstance) for active_skin update.
    pub hero_entity: Entity,
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
