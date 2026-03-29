use bevy::prelude::*;
use bevy_asset_loader::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;

/// Newtype over String — prevents stringly-typed mix-ups with other IDs.
/// Values match the `id` field in SkinDefinition, e.g. `"soldier_arctic"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
pub struct SkinId(pub String);

impl SkinId {
    /// Returns `"<hero_slug>_default"` — the ID for the default skin entry.
    pub fn default_for(hero_slug: &str) -> Self {
        SkinId(format!("{}_default", hero_slug))
    }
}

#[derive(Deserialize, Clone, Debug)]
pub enum SkinTier {
    Base,
    Legendary,
}

#[derive(Deserialize, Clone, Debug)]
pub enum SkinVariant {
    /// Same mesh, swap named material slots.
    /// Empty `slots` map = no-op on initial equip; restores originals on Default re-equip.
    MaterialSwap {
        /// GltfMaterialName → texture asset path (relative to assets/)
        slots: HashMap<String, String>,
        /// Optional RGBA tint multiplied onto base_color. None = no tint.
        tint: Option<[f32; 4]>,
    },
    /// Full mesh replacement. Shares armature bone names with base.glb.
    MeshSwap {
        /// Path to replacement scene relative to assets/
        glb_path: String,
    },
}

#[derive(Deserialize, Clone, Debug)]
pub struct SkinDefinition {
    pub id: String,
    pub display_name: String,
    pub tier: SkinTier,
    pub variant: SkinVariant,
}

/// Top-level asset loaded from assets/skins/<hero>.skins.ron
#[derive(Asset, TypePath, Deserialize, Clone, Debug)]
pub struct SkinRegistryAsset(pub Vec<SkinDefinition>);

/// Loaded by bevy_asset_loader during AppState::Loading.
/// collection(typed) loads all *.skins.ron in assets/skins/ automatically.
#[derive(AssetCollection, Resource)]
pub struct SkinRegistryHandles {
    #[asset(path = "skins", collection(typed))]
    pub registries: Vec<Handle<SkinRegistryAsset>>,
}

/// Runtime resource built from SkinRegistryHandles on OnEnter(AppState::MainMenu).
/// Maps SkinId → pre-resolved asset handles for zero-cost equip.
#[derive(Resource, Default)]
pub struct SkinRegistry {
    pub skins: HashMap<SkinId, ResolvedSkin>,
}

#[derive(Debug, Clone)]
pub enum ResolvedSkin {
    MaterialSwap {
        /// GltfMaterialName → pre-built StandardMaterial handle
        slots: HashMap<String, Handle<StandardMaterial>>,
    },
    MeshSwap {
        scene: Handle<Scene>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_id_default_for_produces_correct_id() {
        let id = SkinId::default_for("soldier");
        assert_eq!(id.0, "soldier_default");
    }

    #[test]
    fn skin_registry_asset_deserializes_from_ron() {
        let ron_str = r#"([
            SkinDefinition(
                id: "soldier_default",
                display_name: "Default",
                tier: Base,
                variant: MaterialSwap(slots: {}, tint: None),
            ),
        ])"#;
        let asset: SkinRegistryAsset = ron::from_str(ron_str).unwrap();
        assert_eq!(asset.0.len(), 1);
        assert_eq!(asset.0[0].id, "soldier_default");
    }

    #[test]
    fn skin_id_eq_and_hash_work() {
        use std::collections::HashMap;
        let mut map: HashMap<SkinId, u32> = HashMap::new();
        let id = SkinId("soldier_arctic".to_string());
        map.insert(id.clone(), 42);
        assert_eq!(map[&id], 42);
    }
}
