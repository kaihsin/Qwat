pub mod abilities;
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

pub struct HeroesPlugin;

impl Plugin for HeroesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<BioticFieldMaterial>::default())
            .add_plugins(MaterialPlugin::<BioticFieldRingMaterial>::default())
            .add_plugins(MaterialPlugin::<MineRadiusMaterial>::default())
            .add_plugins(MaterialPlugin::<ChargeIndicatorMaterial>::default())
            .add_plugins(MaterialPlugin::<HologramMaterial>::default())
            .add_plugins(MaterialPlugin::<ThermalXRayMaterial>::default())
            .add_systems(Startup, (setup_biotic_field_assets, setup_biotic_field_ring_assets, setup_mine_assets, setup_mine_radius_assets, setup_decoy_assets, setup_thermal_assets, setup_thermal_xray_assets, setup_charge_indicator_assets, setup_expanding_ring_assets))
            .add_systems(
                Update,
                (tick_abilities, use_abilities, tick_biotic_fields, tick_proximity_mines, tick_flying_mines, tick_kinetic_charge, charge_ultimate, tick_decoys, tick_thermal_sight, tick_charge_indicator.run_if(in_state(crate::AppState::InGame)), tick_expanding_rings.run_if(in_state(crate::AppState::InGame)), tick_phantom_ads.run_if(in_state(crate::AppState::InGame)), update_ads_fov.run_if(in_state(crate::AppState::InGame))),
            );
    }
}
