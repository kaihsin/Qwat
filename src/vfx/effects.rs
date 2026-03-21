use bevy::prelude::*;
use bevy_hanabi::prelude::*;
use bevy_hanabi::Gradient as HanabiGradient;

/// VFX effect asset definitions for all five built-in effects.
///
/// Each helper function builds one [`EffectAsset`] using bevy_hanabi 0.18
/// modifiers and returns a handle into the asset store.

/// Pre-built effect handles. Initialized at Startup; read by spawn_vfx.
#[derive(Resource)]
pub struct VfxAssets {
    pub muzzle_flash: Handle<EffectAsset>,
    pub projectile_trail: Handle<EffectAsset>,
    pub biotic_field_glow: Handle<EffectAsset>,
    pub tactical_visor_pulse: Handle<EffectAsset>,
    pub biotic_field_mist: Handle<EffectAsset>,
    pub mine_idle_sparks: Handle<EffectAsset>,
    pub mine_explosion: Handle<EffectAsset>,
    pub mine_smoke: Handle<EffectAsset>,
    pub charge_trail: Handle<EffectAsset>,
    pub decoy_trail: Handle<EffectAsset>,
    pub thermal_pulse: Handle<EffectAsset>,
    pub dust_slide: Handle<EffectAsset>,
}

/// Bright yellow-orange burst (~20 particles, once, tight cone).
fn muzzle_flash_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    // Lifetime: 0.05s
    let lifetime = writer.lit(0.05_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    // Spawn on the surface of a small sphere (tight cone approximation)
    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.02_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Surface,
    };

    // Outward velocity: fast burst
    let speed = writer.lit(8.0_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    // Small particle size
    let size = writer.lit(0.02_f32).expr();
    let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

    let module = writer.finish();

    // Yellow-orange gradient: bright yellow -> orange -> transparent
    let gradient = HanabiGradient::linear(
        Vec4::new(1.0, 0.9, 0.1, 1.0), // bright yellow
        Vec4::new(1.0, 0.4, 0.0, 0.0), // orange, fade out
    );

    let effect = EffectAsset::new(2, SpawnerSettings::once(2.0.into()), module)
        .with_name("muzzle_flash")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .init(init_size)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// White/blue trail (~15 particles/frame, looping at 60/s, short lifetime).
fn projectile_trail_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    // Short lifetime: 0.1s
    let lifetime = writer.lit(0.1_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    // Spawn tightly around origin (trail follows projectile)
    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.01_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    // Low outward velocity — trail drifts slightly
    let speed = writer.lit(0.5_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let module = writer.finish();

    // White to light-blue gradient, fading out
    let gradient = HanabiGradient::linear(
        Vec4::new(1.0, 1.0, 1.0, 1.0),     // white
        Vec4::new(0.4, 0.6, 1.0, 0.0),     // light blue, transparent
    );

    let effect = EffectAsset::new(4, SpawnerSettings::rate(4.0.into()), module)
        .with_name("projectile_trail")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Green glow ring (~40 particles, looping, ring shape).
fn biotic_field_glow_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    // Moderate lifetime: 1.5s
    let lifetime = writer.lit(1.5_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    // Spawn on a circle (ring) in the XZ plane
    let center = writer.lit(Vec3::ZERO).expr();
    let axis = writer.lit(Vec3::Y).expr();
    let radius = writer.lit(1.0_f32).expr();
    let init_pos = SetPositionCircleModifier {
        center,
        axis,
        radius,
        dimension: ShapeDimension::Surface,
    };

    // Gentle upward drift velocity
    let velocity = writer.lit(Vec3::new(0.0, 0.3, 0.0)).expr();
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity);

    let module = writer.finish();

    // Green gradient: bright green -> fade out
    let gradient = HanabiGradient::linear(
        Vec4::new(0.1, 1.0, 0.2, 1.0), // bright green
        Vec4::new(0.0, 0.5, 0.1, 0.0), // dim green, transparent
    );

    let effect = EffectAsset::new(128, SpawnerSettings::rate(40.0.into()), module)
        .with_name("biotic_field_glow")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Amber/gold radial burst (~80 particles, once, 0.9s) — enhanced Tactical Visor activation.
fn tactical_visor_pulse_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    // Lifetime: 0.9s — long enough to be dramatic
    let lifetime = writer.lit(0.9_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    // Spawn on a large sphere around the player so particles are visible in first-person
    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(2.0_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Surface,
    };

    // Fast outward burst — dramatic activation feel
    let speed = writer.lit(5.0_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let module = writer.finish();

    // Amber/gold gradient: keep recognizable Tactical Visor palette
    let gradient = HanabiGradient::linear(
        Vec4::new(1.0, 0.8, 0.1, 1.0), // bright amber-gold
        Vec4::new(1.0, 0.4, 0.0, 0.0), // orange, fade out
    );

    let effect = EffectAsset::new(128, SpawnerSettings::once(80.0.into()), module)
        .with_name("tactical_visor_pulse")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Gold-green mist particles rising from biotic field center (~30/s, looping).
fn biotic_field_mist_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(1.2_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.8_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    // Gentle upward drift
    let velocity = writer.lit(Vec3::new(0.0, 0.5, 0.0)).expr();
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.6, 1.0, 0.2, 0.6), // gold-green, semi-opaque
        Vec4::new(0.3, 0.8, 0.1, 0.0), // fade out
    );

    let effect = EffectAsset::new(128, SpawnerSettings::rate(30.0.into()), module)
        .with_name("biotic_field_mist")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Red sparks drifting from an armed proximity mine (~8/s, looping).
fn mine_idle_sparks_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(0.6_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.1_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Surface,
    };

    let speed = writer.lit(0.8_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    // Downward gravity
    let accel = writer.lit(Vec3::new(0.0, -3.0, 0.0)).expr();
    let update_accel = AccelModifier::new(accel);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(1.0, 0.2, 0.0, 1.0), // bright red-orange
        Vec4::new(0.6, 0.0, 0.0, 0.0), // dark red, fade out
    );

    let effect = EffectAsset::new(32, SpawnerSettings::rate(8.0.into()), module)
        .with_name("mine_idle_sparks")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .update(update_accel)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Bright white-orange core burst when a proximity mine detonates (once, 80 particles).
fn mine_explosion_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    let lifetime = writer.lit(0.35_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.2_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    let speed = writer.lit(9.0_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let size = writer.lit(0.06_f32).expr();
    let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(1.0, 0.85, 0.4, 1.0), // bright white-orange
        Vec4::new(1.0, 0.3, 0.0, 0.0),  // orange-red, transparent
    );

    let effect = EffectAsset::new(256, SpawnerSettings::once(80.0.into()), module)
        .with_name("mine_explosion")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .init(init_size)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Directional disc burst behind Breacher during Kinetic Charge (once, 40 particles).
/// SetVelocityCircleModifier fires particles radially outward in the plane perpendicular
/// to `axis`. The spawned entity is rotated so its Y axis faces the charge direction,
/// making this a forward-facing ring burst that reads as propulsion exhaust.
fn charge_trail_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    let lifetime = writer.lit(0.2_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.1_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Surface,
    };

    let axis = writer.lit(Vec3::Y).expr();
    let speed = writer.lit(12.0_f32).expr();
    let init_vel = SetVelocityCircleModifier { center, axis, speed };

    let size = writer.lit(0.04_f32).expr();
    let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.7, 0.9, 1.0, 1.0), // bright blue-white
        Vec4::new(0.2, 0.5, 1.0, 0.0), // blue, transparent
    );

    let effect = EffectAsset::new(128, SpawnerSettings::once(40.0.into()), module)
        .with_name("charge_trail")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .init(init_size)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Blue ghost trail following Phantom's decoy (~15/s, looping).
fn decoy_trail_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();
    let lifetime = writer.lit(0.5_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.15_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Volume,
    };

    let velocity = writer.lit(Vec3::new(0.0, 0.4, 0.0)).expr();
    let init_vel = SetAttributeModifier::new(Attribute::VELOCITY, velocity);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.4, 0.7, 1.0, 0.7), // blue-cyan, semi-transparent
        Vec4::new(0.2, 0.4, 0.8, 0.0), // darker blue, fade out
    );

    let effect = EffectAsset::new(64, SpawnerSettings::rate(15.0.into()), module)
        .with_name("decoy_trail")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Cyan radial disc shockwave when Thermal Sight activates (once, 100 particles).
/// Particles spawn on a flat horizontal circle and fire radially outward — reads as
/// a "vision wave" sweeping the ground plane.
fn thermal_pulse_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    let lifetime = writer.lit(0.4_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    // Spawn on a flat disc in the XZ plane
    let center = writer.lit(Vec3::ZERO).expr();
    let axis   = writer.lit(Vec3::Y).expr();
    let radius = writer.lit(0.1_f32).expr();
    let init_pos = SetPositionCircleModifier {
        center,
        axis,
        radius,
        dimension: ShapeDimension::Surface,
    };

    // Fire radially outward in the XZ plane
    let origin = writer.lit(Vec3::ZERO).expr();
    let t_axis = writer.lit(Vec3::Y).expr();
    let speed  = writer.lit(7.0_f32).expr();
    let init_vel = SetVelocityTangentModifier { origin, axis: t_axis, speed };

    let size = writer.lit(0.05_f32).expr();
    let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.0, 0.9, 1.0, 1.0), // bright cyan
        Vec4::new(0.0, 0.6, 0.9, 0.0), // teal, transparent
    );

    let effect = EffectAsset::new(256, SpawnerSettings::once(100.0.into()), module)
        .with_name("thermal_pulse")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .init(init_size)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Warm tan/grey dust puff (~20/s, looping, low scatter).
fn dust_slide_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    let lifetime = writer.lit(0.4_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.3_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center, radius,
        dimension: ShapeDimension::Surface,
    };

    let speed = writer.lit(1.2_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let size = writer.lit(0.05_f32).expr();
    let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.75, 0.65, 0.50, 0.8),
        Vec4::new(0.55, 0.50, 0.40, 0.0),
    );

    let effect = EffectAsset::new(64, SpawnerSettings::rate(20.0.into()), module)
        .with_name("dust_slide")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .init(init_size)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

/// Slow grey-tan smoke cloud spawned alongside mine_explosion (once, 40 particles).
fn mine_smoke_effect(effects: &mut Assets<EffectAsset>) -> Handle<EffectAsset> {
    let writer = ExprWriter::new();

    let lifetime = writer.lit(0.9_f32).expr();
    let init_lifetime = SetAttributeModifier::new(Attribute::LIFETIME, lifetime);

    let center = writer.lit(Vec3::ZERO).expr();
    let radius = writer.lit(0.4_f32).expr();
    let init_pos = SetPositionSphereModifier {
        center,
        radius,
        dimension: ShapeDimension::Surface,
    };

    let speed = writer.lit(1.8_f32).expr();
    let init_vel = SetVelocitySphereModifier { center, speed };

    let size = writer.lit(0.12_f32).expr();
    let init_size = SetAttributeModifier::new(Attribute::SIZE, size);

    let module = writer.finish();

    let gradient = HanabiGradient::linear(
        Vec4::new(0.55, 0.50, 0.45, 0.6), // grey-tan, semi-opaque
        Vec4::new(0.40, 0.38, 0.35, 0.0), // fade out
    );

    let effect = EffectAsset::new(128, SpawnerSettings::once(40.0.into()), module)
        .with_name("mine_smoke")
        .init(init_pos)
        .init(init_vel)
        .init(init_lifetime)
        .init(init_size)
        .render(ColorOverLifetimeModifier::new(gradient));

    effects.add(effect)
}

pub fn setup_vfx_assets(
    mut commands: Commands,
    mut effects: ResMut<Assets<EffectAsset>>,
) {
    commands.insert_resource(VfxAssets {
        muzzle_flash:         muzzle_flash_effect(&mut effects),
        projectile_trail:     projectile_trail_effect(&mut effects),
        biotic_field_glow:    biotic_field_glow_effect(&mut effects),
        tactical_visor_pulse: tactical_visor_pulse_effect(&mut effects),
        biotic_field_mist:    biotic_field_mist_effect(&mut effects),
        mine_idle_sparks:     mine_idle_sparks_effect(&mut effects),
        mine_explosion:       mine_explosion_effect(&mut effects),
        mine_smoke:           mine_smoke_effect(&mut effects),
        charge_trail:         charge_trail_effect(&mut effects),
        decoy_trail:          decoy_trail_effect(&mut effects),
        thermal_pulse:        thermal_pulse_effect(&mut effects),
        dust_slide:           dust_slide_effect(&mut effects),
    });
}
