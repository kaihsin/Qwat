use bevy::prelude::*;
use bevy_hanabi::prelude::*;

/// Pre-built effect handles. Initialized at Startup; read by spawn_vfx.
#[derive(Resource)]
pub struct VfxAssets {
    pub muzzle_flash: Handle<EffectAsset>,
    pub hit_impact: Handle<EffectAsset>,
    pub projectile_trail: Handle<EffectAsset>,
    pub biotic_field_glow: Handle<EffectAsset>,
    pub tactical_visor_pulse: Handle<EffectAsset>,
}

pub fn setup_vfx_assets(
    mut commands: Commands,
    mut effects: ResMut<Assets<EffectAsset>>,
) {
    // Placeholder — replaced in Task 5
    let writer = ExprWriter::new();
    let module = writer.finish();
    let placeholder = effects.add(EffectAsset::new(1, SpawnerSettings::once(0.0.into()), module));

    commands.insert_resource(VfxAssets {
        muzzle_flash: placeholder.clone(),
        hit_impact: placeholder.clone(),
        projectile_trail: placeholder.clone(),
        biotic_field_glow: placeholder.clone(),
        tactical_visor_pulse: placeholder,
    });
}
