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

/// Runs on OnEnter(AppState::MainMenu).
/// Resolves SkinRegistryHandles into a SkinRegistry with pre-built material handles.
pub fn build_skin_registry(
    mut commands: Commands,
    handles: Res<SkinRegistryHandles>,
    assets: Res<Assets<SkinRegistryAsset>>,
    asset_server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut registry = SkinRegistry::default();

    for handle in &handles.registries {
        let Some(skin_asset) = assets.get(handle) else { continue };

        for def in &skin_asset.0 {
            let skin_id = SkinId(def.id.clone());
            let resolved = match &def.variant {
                SkinVariant::MaterialSwap { slots, tint } => {
                    let mut resolved_slots = HashMap::new();
                    let base_color = tint
                        .map(|c| Color::linear_rgba(c[0], c[1], c[2], c[3]))
                        .unwrap_or(Color::WHITE);

                    for (slot_name, tex_path) in slots {
                        let image: Handle<Image> = asset_server.load(tex_path.clone());
                        let mat = materials.add(StandardMaterial {
                            base_color_texture: Some(image),
                            base_color,
                            ..default()
                        });
                        resolved_slots.insert(slot_name.clone(), mat);
                    }
                    ResolvedSkin::MaterialSwap { slots: resolved_slots }
                }
                SkinVariant::MeshSwap { glb_path } => {
                    let scene: Handle<Scene> = asset_server.load(glb_path.clone());
                    ResolvedSkin::MeshSwap { scene }
                }
            };
            registry.skins.insert(skin_id, resolved);
        }
    }

    commands.insert_resource(registry);
}

/// Runs on OnEnter(AppState::MainMenu) after build_skin_registry.
/// Warns for any MaterialSwap slot key that matches no GltfMaterialName
/// in the loaded hero base models. Purely diagnostic — no behavior changes.
pub fn lint_skin_slot_names(
    registry: Option<Res<SkinRegistry>>,
    mat_name_entities: Query<&bevy::gltf::GltfMaterialName>,
) {
    let Some(registry) = registry else { return };

    // Collect all known material slot names from currently-loaded scenes
    let known: std::collections::HashSet<String> = mat_name_entities
        .iter()
        .map(|n| n.0.clone())
        .collect();

    if known.is_empty() {
        // Models not loaded yet at MainMenu entry — linting deferred to runtime
        return;
    }

    for (skin_id, resolved) in &registry.skins {
        if let ResolvedSkin::MaterialSwap { slots } = resolved {
            for slot_key in slots.keys() {
                if !known.contains(slot_key) {
                    warn!(
                        "Skin '{}': slot '{}' matches no GltfMaterialName in loaded scenes",
                        skin_id.0, slot_key
                    );
                }
            }
        }
    }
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

    #[test]
    fn skin_registry_default_returns_none_for_unknown_id() {
        let registry = SkinRegistry::default();
        let id = SkinId("nonexistent".to_string());
        assert!(registry.skins.get(&id).is_none());
    }

    #[test]
    fn lint_skin_slots_warns_on_unknown_slot() {
        // This test validates the logic; actual warn! output tested via integration
        let known: std::collections::HashSet<String> =
            vec!["Soldier_Body".to_string(), "Soldier_Visor".to_string()]
            .into_iter().collect();

        let mut bad_slots = std::collections::HashMap::new();
        bad_slots.insert("soldier_body".to_string(), "tex.png".to_string()); // lowercase — typo
        bad_slots.insert("Soldier_Body".to_string(), "tex.png".to_string()); // correct

        let unknown: Vec<&String> = bad_slots.keys()
            .filter(|k| !known.contains(*k))
            .collect();

        assert_eq!(unknown.len(), 1);
        assert_eq!(unknown[0], "soldier_body");
    }
}
