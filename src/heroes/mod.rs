pub mod abilities;
pub mod animation;
pub mod definition;
pub mod instance;
pub mod roster;

use bevy::pbr::MaterialPlugin;
use bevy::prelude::*;

use abilities::{
    charge_ultimate, setup_biotic_field_assets, setup_biotic_field_ring_assets, setup_decoy_assets,
    setup_charge_indicator_assets, setup_expanding_ring_assets, setup_mine_assets,
    setup_mine_radius_assets, setup_thermal_assets, setup_thermal_xray_assets,
    tick_abilities, tick_biotic_fields, tick_charge_indicator, tick_decoys, tick_expanding_rings,
    tick_flying_mines, tick_kinetic_charge, tick_phantom_ads, tick_proximity_mines, tick_thermal_sight, update_ads_fov,
    use_abilities, BioticFieldMaterial, BioticFieldRingMaterial, ChargeIndicatorMaterial,
    HologramMaterial, MineRadiusMaterial, ThermalXRayMaterial,
};

pub use instance::HeroInstance;

use std::collections::HashMap;
use crate::heroes::roster::{soldier::SOLDIER, breacher::BREACHER, phantom::PHANTOM};

/// Handles to per-hero glTF scenes, keyed by `HeroDefinition::model_path`.
/// Populated at startup; remains empty until `.glb` files exist in `assets/`.
#[derive(Resource, Default)]
pub struct HeroModelAssets(pub HashMap<&'static str, Handle<Scene>>);

/// Load glTF scenes for any hero that has a `model_path`.
/// Writes into the already-initialized `HeroModelAssets` resource via `ResMut`.
/// Handles are stored even if the file doesn't exist yet — Bevy resolves lazily.
pub fn load_hero_models(
    mut assets: ResMut<HeroModelAssets>,
    asset_server: Res<AssetServer>,
) {
    for def in [&SOLDIER, &BREACHER, &PHANTOM] {
        if let Some(path) = def.model_path {
            assets.0.insert(path, asset_server.load(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_model_assets_is_default() {
        let assets = HeroModelAssets::default();
        assert!(assets.0.is_empty());
    }
}

pub struct HeroesPlugin;

impl Plugin for HeroesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeroModelAssets>()
            .add_plugins(MaterialPlugin::<BioticFieldMaterial>::default())
            .add_plugins(MaterialPlugin::<BioticFieldRingMaterial>::default())
            .add_plugins(MaterialPlugin::<MineRadiusMaterial>::default())
            .add_plugins(MaterialPlugin::<ChargeIndicatorMaterial>::default())
            .add_plugins(MaterialPlugin::<HologramMaterial>::default())
            .add_plugins(MaterialPlugin::<ThermalXRayMaterial>::default())
            .add_systems(Startup, (load_hero_models, animation::setup_soldier_animations, setup_biotic_field_assets, setup_biotic_field_ring_assets, setup_mine_assets, setup_mine_radius_assets, setup_decoy_assets, setup_thermal_assets, setup_thermal_xray_assets, setup_charge_indicator_assets, setup_expanding_ring_assets))
            .add_observer(animation::on_animation_player_added)
            .add_systems(
                Update,
                (animation::tick_hero_animations.run_if(in_state(crate::AppState::InGame)),
                 tick_abilities, use_abilities, tick_biotic_fields, tick_proximity_mines, tick_flying_mines, tick_kinetic_charge, charge_ultimate, tick_decoys, tick_thermal_sight, tick_charge_indicator.run_if(in_state(crate::AppState::InGame)), tick_expanding_rings.run_if(in_state(crate::AppState::InGame)), tick_phantom_ads.run_if(in_state(crate::AppState::InGame)), update_ads_fov.run_if(in_state(crate::AppState::InGame))),
            );
    }
}
