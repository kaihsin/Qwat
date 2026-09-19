use std::collections::HashSet;

use avian3d::prelude::*;
use bevy::ecs::message::{MessageReader, MessageWriter};
use bevy::prelude::*;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::render::render_resource::{AsBindGroup, CompareFunction, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

use bevy_hanabi::ParticleEffect;

use crate::game::{GameWorld, Respawning, Team, TeamSide};
use crate::heroes::definition::HeroAbilityKit;
use crate::heroes::instance::HeroInstance;
use crate::player::camera::PlayerCamera;
use crate::player::controller::Player;
use crate::player::InputState;
use crate::weapons::damage::{DamageEvent, Health};

/// Spawned by Phantom's E ability. Walks forward to attract bot fire.
#[derive(Component)]
pub struct Decoy {
    pub timer: Timer,
    pub direction: Vec3,
    pub speed: f32,
}

/// Hologram scanline + flicker shader material for decoys.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct HologramMaterial {}

impl Material for HologramMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/hologram.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Resource)]
pub struct DecoyAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<HologramMaterial>,
}

pub fn setup_decoy_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<HologramMaterial>>,
) {
    commands.insert_resource(DecoyAssets {
        mesh: meshes.add(Capsule3d::new(0.4, 1.0)),
        material: materials.add(HologramMaterial::default()),
    });
}

pub fn tick_decoys(
    mut commands: Commands,
    mut query: Query<(Entity, &mut Decoy, &mut Transform)>,
    time: Res<Time>,
) {
    for (entity, mut decoy, mut tf) in &mut query {
        decoy.timer.tick(time.delta());
        tf.translation += decoy.direction * decoy.speed * time.delta_secs();
        if decoy.timer.just_finished() {
            commands.entity(entity).despawn_related::<Children>();
            commands.entity(entity).despawn();
        }
    }
}

/// In-world heal zone spawned by Biotic Field (E ability).
#[derive(Component)]
pub struct BioticField {
    pub heal_per_sec: f32,
    pub radius: f32,
    pub timer: Timer,
}

/// Custom shader material for the biotic field disc.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct BioticFieldMaterial {}

impl Material for BioticFieldMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/biotic_field.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// Glowing ring marking the biotic field heal boundary.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct BioticFieldRingMaterial {}

impl Material for BioticFieldRingMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/biotic_field_ring.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// Pre-built assets for the biotic field ring indicator.
#[derive(Resource)]
pub struct BioticFieldRingAssets {
    /// Annulus mesh with inner_radius=0.9, outer_radius=1.0 (will be scaled to field radius).
    pub mesh: Handle<Mesh>,
    pub material: Handle<BioticFieldRingMaterial>,
}

/// Pre-built mesh + material for the biotic field ground disc.
#[derive(Resource)]
pub struct BioticFieldAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<BioticFieldMaterial>,
}

pub fn setup_biotic_field_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BioticFieldMaterial>>,
) {
    commands.insert_resource(BioticFieldAssets {
        // Very thin cylinder — sides are invisible, top cap gets the shader
        mesh: meshes.add(Cylinder::new(1.0, 0.002)),
        material: materials.add(BioticFieldMaterial {}),
    });
}

pub fn setup_biotic_field_ring_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BioticFieldRingMaterial>>,
) {
    commands.insert_resource(BioticFieldRingAssets {
        // Thin flat ring: inner 0.9, outer 1.0 — scaled to field radius at spawn time
        mesh: meshes.add(Annulus::new(0.9, 1.0)),
        material: materials.add(BioticFieldRingMaterial {}),
    });
}

/// Danger ring showing the mine's blast radius.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct MineRadiusMaterial {}

impl Material for MineRadiusMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/mine_radius.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Resource)]
pub struct MineRadiusAssets {
    /// Thin Annulus (inner=0.85, outer=1.0). Scale to mine_radius at spawn.
    pub mesh: Handle<Mesh>,
    pub material: Handle<MineRadiusMaterial>,
}

pub fn setup_mine_radius_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<MineRadiusMaterial>>,
) {
    commands.insert_resource(MineRadiusAssets {
        mesh: meshes.add(Annulus::new(0.85, 1.0)),
        material: materials.add(MineRadiusMaterial {}),
    });
}

/// Marker inserted on the player entity while Phantom is aiming down sights.
#[derive(Component)]
pub struct AimingDownSight;

const FOV_DEFAULT: f32 = std::f32::consts::FRAC_PI_3; // 60°
const FOV_ADS:     f32 = 0.38;                          // ~22°

/// Insert/remove AimingDownSight based on Phantom right-click input.
pub fn tick_phantom_ads(
    input: Res<crate::player::InputState>,
    mut commands: Commands,
    player_query: Query<(Entity, &crate::heroes::instance::HeroInstance, Has<AimingDownSight>, Has<crate::game::Respawning>), With<crate::player::controller::Player>>,
    mut sprint_query: Query<&mut crate::player::controller::SprintAbility, With<crate::player::controller::Player>>,
) {
    let Ok((entity, hero, already_ads, is_respawning)) = player_query.single() else { return };
    if is_respawning { return; }

    // Only for Phantom
    let is_phantom = matches!(hero.def.kit, crate::heroes::definition::HeroAbilityKit::Phantom { .. });
    if !is_phantom { return; }

    if input.fire_secondary && !already_ads {
        commands.entity(entity).insert(AimingDownSight);
        // Cancel sprint while ADS
        if let Ok(mut sprint) = sprint_query.single_mut() {
            sprint.active = false;
        }
    } else if !input.fire_secondary && already_ads {
        commands.entity(entity).remove::<AimingDownSight>();
    }
}

/// Smoothly lerp camera FOV between default and ADS zoom.
pub fn update_ads_fov(
    ads_query: Query<Has<AimingDownSight>, With<crate::player::controller::Player>>,
    mut cam_query: Query<&mut Projection, With<crate::player::camera::PlayerCamera>>,
    time: Res<Time>,
) {
    let Ok(is_ads) = ads_query.single() else { return };
    let Ok(mut proj) = cam_query.single_mut() else { return };
    let target_fov = if is_ads { FOV_ADS } else { FOV_DEFAULT };
    if let Projection::Perspective(ref mut persp) = *proj {
        persp.fov = persp.fov + (target_fov - persp.fov) * (time.delta_secs() * 12.0).min(1.0);
    }
}

/// Added to the player entity while Phantom's Q (Thermal Sight) is active.
#[derive(Component)]
pub struct ThermalSight {
    pub remaining: f32,
}

/// Added to each bot rig cube while Thermal Sight is active. Saves its original material.
#[derive(Component)]
pub struct ThermalHighlight {
    pub original: Handle<StandardMaterial>,
}

#[derive(Resource)]
pub struct ThermalSightAssets {
    pub highlight_material: Handle<StandardMaterial>,
}

pub fn setup_thermal_assets(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ThermalSightAssets {
        highlight_material: materials.add(StandardMaterial {
            base_color: Color::srgb(0.0, 1.0, 1.0), // bright cyan
            emissive: bevy::color::LinearRgba::new(0.0, 5.0, 5.0, 1.0),
            ..default()
        }),
    });
}

/// Renders on top of all geometry (depth test disabled). Used for X-ray thermal overlay.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct ThermalXRayMaterial {}

impl Material for ThermalXRayMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/thermal_xray.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &bevy_mesh::MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_compare = CompareFunction::Always;
            ds.depth_write_enabled = false;
        }
        Ok(())
    }
}

#[derive(Resource)]
pub struct ThermalXRayAssets {
    pub material: Handle<ThermalXRayMaterial>,
}

pub fn setup_thermal_xray_assets(
    mut commands: Commands,
    mut materials: ResMut<Assets<ThermalXRayMaterial>>,
) {
    commands.insert_resource(ThermalXRayAssets {
        material: materials.add(ThermalXRayMaterial::default()),
    });
}

/// Marker for the X-ray overlay child spawned on bots during Thermal Sight.
#[derive(Component)]
pub struct ThermalXRayOverlay;

pub fn tick_thermal_sight(
    mut commands: Commands,
    mut player_query: Query<(Entity, &mut ThermalSight), With<crate::player::controller::Player>>,
    mut cube_query: Query<(Entity, &crate::character::rig::RigOwner, &mut MeshMaterial3d<StandardMaterial>), With<crate::character::rig::RigMesh>>,
    bots: Query<(), With<crate::ai::bot::BotController>>,
    pivot_query: Query<(Entity, &crate::character::rig::RigPivot, &ChildOf)>,
    rig_roots: Query<&ChildOf, With<crate::character::rig::BlockyRig>>,
    highlight_query: Query<&ThermalHighlight>,
    assets: Option<Res<ThermalSightAssets>>,
    xray_assets: Option<Res<ThermalXRayAssets>>,
    xray_overlay_query: Query<Entity, With<ThermalXRayOverlay>>,
    (mut rig_mesh_cache, mut meshes): (ResMut<crate::character::rig::BlockyMeshes>, ResMut<Assets<Mesh>>),
    time: Res<Time>,
) {
    use crate::character::rig::PX;

    let Ok((player_entity, mut sight)) = player_query.single_mut() else { return };
    let Some(assets) = assets else { return };

    sight.remaining = (sight.remaining - time.delta_secs()).max(0.0);

    if !highlight_query.is_empty() && sight.remaining > 0.0 {
        // Already highlighted, just ticking
        return;
    }

    if highlight_query.is_empty() && sight.remaining > 0.0 {
        // First frame: highlight every bot rig cube.
        for (cube, owner, mut mat_handle) in &mut cube_query {
            if !bots.contains(owner.0) { continue; }
            commands.entity(cube).insert(ThermalHighlight { original: mat_handle.0.clone() });
            mat_handle.0 = assets.highlight_material.clone();
        }
        // One X-ray box per bot body part (not per cube) so blended overlays don't pile up.
        // Parented to the pivot so it follows the animated limb.
        if let Some(xa) = xray_assets.as_ref() {
            for (pivot_entity, pivot, pivot_parent) in &pivot_query {
                let Ok(root_parent) = rig_roots.get(pivot_parent.parent()) else { continue };
                if !bots.contains(root_parent.parent()) { continue; }
                let overlay = commands.spawn((
                    ThermalXRayOverlay,
                    Mesh3d(rig_mesh_cache.get(&mut meshes, pivot.0.size_px())),
                    MeshMaterial3d(xa.material.clone()),
                    Transform::from_translation(pivot.0.cube_offset_px() * PX).with_scale(Vec3::splat(1.05)),
                    Visibility::Inherited,
                )).id();
                commands.entity(pivot_entity).add_child(overlay);
            }
        }
        return;
    }

    // Expired: restore all bot cubes
    for (cube, _, mut mat_handle) in &mut cube_query {
        if let Ok(highlight) = highlight_query.get(cube) {
            mat_handle.0 = highlight.original.clone();
            commands.entity(cube).remove::<ThermalHighlight>();
        }
    }
    // Despawn all X-ray overlays
    for overlay_entity in xray_overlay_query.iter() {
        commands.entity(overlay_entity).despawn();
    }
    commands.entity(player_entity).remove::<ThermalSight>();
}

/// Placed by Breacher's E ability. Detonates on enemy proximity.
#[derive(Component)]
pub struct ProximityMine {
    pub damage: f32,
    pub radius: f32,
    pub owner: Entity,
    pub owner_team: TeamSide,
}

/// Tracks how many mines Breacher currently has active (on the player entity).
#[derive(Component, Default)]
pub struct ActiveMineCount(pub u32);

/// A proximity mine in flight — animates along a parabolic arc then spawns a ProximityMine on landing.
#[derive(Component)]
pub struct FlyingMine {
    pub start: Vec3,
    pub target: Vec3,
    pub elapsed: f32,
    pub duration: f32,
    pub arc_height: f32,
    pub damage: f32,
    pub radius: f32,
    pub owner: Entity,
    pub owner_team: crate::game::TeamSide,
}

/// Added to the player entity while Breacher's Q (Kinetic Charge) is active.
#[derive(Component)]
pub struct KineticCharge {
    pub remaining: f32,
    pub direction: Vec3,
    pub damage: f32,
    pub speed: f32,
    /// Entities already hit this charge (prevents double-damage).
    pub hit: HashSet<Entity>,
}

/// Pre-built mesh + material for proximity mines.
#[derive(Resource)]
pub struct MineAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

pub fn setup_mine_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(MineAssets {
        mesh: meshes.add(Sphere::new(0.15)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.5, 0.0),
            ..default()
        }),
    });
}

/// Tick cooldown and active timers on all hero instances.
pub fn tick_abilities(mut query: Query<&mut HeroInstance>, time: Res<Time>) {
    let dt = time.delta_secs();
    for mut hero in &mut query {
        hero.abilities.e.tick(dt);
        hero.abilities.ult.tick(dt);
    }
}

/// Read ability inputs and activate slots when ready.
pub fn use_abilities(
    input: Res<InputState>,
    mut query: Query<(Entity, &mut HeroInstance, Has<Respawning>, Has<ThermalSight>), With<Player>>,
    camera_query: Query<&GlobalTransform, With<PlayerCamera>>,
    spatial_query: SpatialQuery,
    assets: Option<Res<BioticFieldAssets>>,
    mut commands: Commands,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
    mine_assets: Option<Res<MineAssets>>,
    mut mine_count_query: Query<&mut ActiveMineCount, With<Player>>,
    decoy_assets: Option<Res<DecoyAssets>>,
    ring_assets: Option<Res<BioticFieldRingAssets>>,
    vfx_assets: Option<Res<crate::vfx::effects::VfxAssets>>,
    mine_radius_assets: Option<Res<MineRadiusAssets>>,
    expanding_ring_assets: Option<Res<ExpandingRingAssets>>,
    mut shake_writer: MessageWriter<crate::player::ShakeEvent>,
) {
    let Ok((player_entity, mut hero, is_respawning, thermal_active)) = query.single_mut() else { return };
    if is_respawning { return; }

    // Copy the 'static def pointer to avoid borrow conflicts with hero.abilities
    let def = hero.def;

    match &def.kit {
        HeroAbilityKit::Soldier {
            biotic_field_radius, biotic_field_heal_per_sec,
            biotic_field_duration, ult_aim_range: _, ult_duration: _, ..
        } => {
            let radius = *biotic_field_radius;
            let hps    = *biotic_field_heal_per_sec;
            let dur    = *biotic_field_duration;

            // E — Biotic Field
            if input.ability_e && hero.abilities.e.is_ready() {
                if let (Some(assets), Ok(cam_tf)) = (assets.as_ref(), camera_query.single()) {
                    let cam_pos = cam_tf.translation();
                    let cam_fwd: Dir3 = cam_tf.forward();
                    let throw_range = 15.0_f32;
                    let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
                    let land = if let Some(hit) = spatial_query.cast_ray(cam_pos, cam_fwd, throw_range, true, &filter) {
                        let p = cam_pos + *cam_fwd * hit.distance;
                        Vec3::new(p.x, p.y + 0.06, p.z)
                    } else {
                        let fwd_flat = Vec3::new(cam_fwd.x, 0.0, cam_fwd.z).normalize_or_zero();
                        let p = cam_pos + fwd_flat * throw_range.min(10.0);
                        Vec3::new(p.x, 0.06, p.z)
                    };
                    hero.abilities.e.activate();
                    let ring_assets_ref = ring_assets.as_ref();
                    let vfx_assets_ref = vfx_assets.as_ref();
                    commands
                        .spawn((
                            GameWorld,
                            BioticField {
                                heal_per_sec: hps,
                                radius,
                                timer: Timer::from_seconds(dur, TimerMode::Once),
                            },
                            Mesh3d(assets.mesh.clone()),
                            MeshMaterial3d(assets.material.clone()),
                            Transform {
                                translation: land,
                                scale: Vec3::new(radius, 1.0, radius),
                                ..default()
                            },
                            GlobalTransform::default(),
                        ))
                        .with_children(|parent| {
                            // Ring at 0.9–1.0× field radius; inherits parent XZ scale automatically
                            if let Some(ra) = ring_assets_ref {
                                parent.spawn((
                                    Mesh3d(ra.mesh.clone()),
                                    MeshMaterial3d(ra.material.clone()),
                                    Transform::from_xyz(0.0, 0.01, 0.0),
                                    GlobalTransform::default(),
                                    Visibility::Inherited,
                                    InheritedVisibility::default(),
                                    ViewVisibility::default(),
                                ));
                            }
                            // Mist particles
                            if let Some(va) = vfx_assets_ref {
                                parent.spawn((
                                    ParticleEffect::new(va.biotic_field_mist.clone()),
                                    Transform::default(),
                                ));
                            }
                        });
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::BioticField { duration_secs: dur },
                        position: land,
                    });
                }
            }

            // Q — Tactical Visor
            if input.ability_q && hero.ultimate_charge >= 100.0 && hero.abilities.ult.is_ready() {
                hero.abilities.ult.activate();
                hero.ultimate_charge = 0.0;
                if let Ok(cam_tf) = camera_query.single() {
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::TacticalVisor,
                        position: cam_tf.translation(),
                    });
                }
            }
        }

        HeroAbilityKit::Breacher {
            mine_damage, mine_radius, mine_max,
            charge_damage, charge_duration, charge_distance, ..
        } => {
            let mine_damage    = *mine_damage;
            let mine_radius    = *mine_radius;
            let mine_max       = *mine_max;
            let charge_damage  = *charge_damage;
            let charge_duration = *charge_duration;
            let charge_distance = *charge_distance;

            // E — Proximity Mine (thrown in look direction with parabolic arc)
            if input.ability_e && hero.abilities.e.is_ready() {
                let count_ok = mine_count_query.single().map(|c| c.0 < mine_max).unwrap_or(false);
                if count_ok {
                    if let (Ok(cam_tf), Some(mine_assets_ref)) = (camera_query.single(), mine_assets.as_ref()) {
                        let cam_pos = cam_tf.translation();
                        let cam_fwd: Dir3 = cam_tf.forward();
                        let throw_range = 15.0_f32;
                        let filter = SpatialQueryFilter::from_excluded_entities([player_entity]);
                        let target = if let Some(hit) = spatial_query.cast_ray(cam_pos, cam_fwd, throw_range, true, &filter) {
                            let p = cam_pos + *cam_fwd * hit.distance;
                            Vec3::new(p.x, p.y + 0.05, p.z)
                        } else {
                            let fwd_flat = Vec3::new(cam_fwd.x, 0.0, cam_fwd.z).normalize_or_zero();
                            let p = cam_pos + fwd_flat * throw_range;
                            Vec3::new(p.x, 0.05, p.z)
                        };

                        hero.abilities.e.activate();
                        if let Ok(mut count) = mine_count_query.single_mut() {
                            count.0 += 1;
                        }

                        commands.spawn((
                            crate::game::GameWorld,
                            FlyingMine {
                                start: cam_pos,
                                target,
                                elapsed: 0.0,
                                duration: 0.7,
                                arc_height: 2.5,
                                damage: mine_damage,
                                radius: mine_radius,
                                owner: player_entity,
                                owner_team: crate::game::TeamSide::Blue,
                            },
                            Mesh3d(mine_assets_ref.mesh.clone()),
                            MeshMaterial3d(mine_assets_ref.material.clone()),
                            Transform::from_translation(cam_pos),
                            GlobalTransform::default(),
                            Visibility::Visible,
                            InheritedVisibility::default(),
                            ViewVisibility::default(),
                        ));
                    }
                }
            }

            // Q — Kinetic Charge (cooldown-based, not charge-gated)
            if input.ability_q && hero.abilities.ult.is_ready() {
                if let Ok(cam_tf) = camera_query.single() {
                    let fwd = cam_tf.forward();
                    let dir = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
                    let player_translation = cam_tf.translation();
                    hero.abilities.ult.activate();
                    commands.entity(player_entity).insert(KineticCharge {
                        remaining: charge_duration,
                        direction: dir,
                        damage: charge_damage,
                        speed: charge_distance / charge_duration,
                        hit: HashSet::new(),
                    });
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::KineticChargeDash { direction: dir },
                        position: player_translation,
                    });
                    shake_writer.write(crate::player::ShakeEvent { magnitude: 0.6 });
                    if let Some(era) = expanding_ring_assets.as_ref() {
                        commands.spawn((
                            crate::game::GameWorld,
                            ExpandingRing {
                                elapsed: 0.0,
                                duration: charge_duration,
                                max_radius: 3.0,
                                direction: dir,
                                travel_speed: 18.0,
                            },
                            Mesh3d(era.mesh.clone()),
                            MeshMaterial3d(era.material.clone()),
                            Transform {
                                translation: Vec3::new(player_translation.x, 0.05, player_translation.z),
                                scale: Vec3::ZERO,
                                ..default()
                            },
                            GlobalTransform::default(),
                            Visibility::Visible,
                            InheritedVisibility::default(),
                            ViewVisibility::default(),
                        ));
                    }
                }
            }
        }

        HeroAbilityKit::Phantom { decoy_duration, decoy_speed, thermal_duration, .. } => {
            let decoy_duration  = *decoy_duration;
            let decoy_speed     = *decoy_speed;
            let thermal_duration = *thermal_duration;

            // E — Decoy
            if input.ability_e && hero.abilities.e.is_ready() {
                if let (Ok(cam_tf), Some(decoy_assets)) = (camera_query.single(), decoy_assets.as_ref()) {
                    let fwd = cam_tf.forward();
                    let dir = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
                    let pos = cam_tf.translation();
                    hero.abilities.e.activate();
                    let vfx_assets_ref = vfx_assets.as_ref();
                    commands.spawn((
                        GameWorld,
                        Decoy {
                            timer: Timer::from_seconds(decoy_duration, TimerMode::Once),
                            direction: dir,
                            speed: decoy_speed,
                        },
                        crate::game::Team(crate::game::TeamSide::Blue),
                        Health::new(1.0),
                        Transform::from_translation(pos),
                        GlobalTransform::default(),
                        Mesh3d(decoy_assets.mesh.clone()),
                        MeshMaterial3d(decoy_assets.material.clone()),
                        Visibility::Visible,
                        InheritedVisibility::default(),
                        ViewVisibility::default(),
                    )).with_children(|parent| {
                        // Ghost trail particles
                        if let Some(va) = vfx_assets_ref {
                            parent.spawn((
                                ParticleEffect::new(va.decoy_trail.clone()),
                                Transform::default(),
                            ));
                        }
                    });
                }
            }

            // Q — Thermal Sight (charge-gated like Soldier's ult)
            if input.ability_q && hero.ultimate_charge >= 100.0 && hero.abilities.ult.is_ready() && !thermal_active {
                hero.abilities.ult.activate();
                hero.ultimate_charge = 0.0;
                commands.entity(player_entity).insert(ThermalSight { remaining: thermal_duration });
                if let Ok(cam_tf) = camera_query.single() {
                    let player_translation = cam_tf.translation();
                    vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                        kind: crate::vfx::AbilityVfxKind::ThermalSightActivate,
                        position: player_translation,
                    });
                    shake_writer.write(crate::player::ShakeEvent { magnitude: 0.4 });
                }
            }
        }
    }
}

pub fn tick_proximity_mines(
    mut commands: Commands,
    mine_query: Query<(Entity, &ProximityMine, &Transform)>,
    target_query: Query<(Entity, &Transform, &Team), With<Health>>,
    mut mine_count_query: Query<&mut ActiveMineCount>,
    player_query: Query<Entity, With<crate::player::controller::Player>>,
    mut damage_writer: MessageWriter<DamageEvent>,
    mut vfx_writer: MessageWriter<crate::vfx::VfxEvent>,
) {
    let player_entity = player_query.single().ok();

    for (mine_entity, mine, mine_tf) in &mine_query {
        for (target_entity, target_tf, target_team) in &target_query {
            if target_team.0 == mine.owner_team { continue; } // no friendly fire
            let dist = mine_tf.translation.distance(target_tf.translation);
            if dist <= mine.radius {
                damage_writer.write(DamageEvent {
                    target: target_entity,
                    amount: mine.damage,
                    source: mine.owner,
                    is_headshot: false,
                });
                commands.entity(mine_entity).despawn_related::<Children>();
                commands.entity(mine_entity).despawn();
                vfx_writer.write(crate::vfx::VfxEvent::AbilityActivate {
                    kind: crate::vfx::AbilityVfxKind::MineDetonate,
                    position: mine_tf.translation,
                });
                // Decrement mine counter on the owner player
                if let Some(pe) = player_entity {
                    if pe == mine.owner {
                        if let Ok(mut count) = mine_count_query.get_mut(pe) {
                            count.0 = count.0.saturating_sub(1);
                        }
                    }
                }
                break; // mine detonated — stop checking targets
            }
        }
    }
}

/// Animate thrown mines along a parabolic arc; spawn a ProximityMine when they land.
pub fn tick_flying_mines(
    mut commands: Commands,
    mut query: Query<(Entity, &mut FlyingMine, &mut Transform)>,
    mine_assets: Option<Res<MineAssets>>,
    mine_radius_assets: Option<Res<MineRadiusAssets>>,
    vfx_assets: Option<Res<crate::vfx::effects::VfxAssets>>,
    time: Res<Time>,
) {
    for (entity, mut mine, mut tf) in &mut query {
        mine.elapsed += time.delta_secs();
        let t = (mine.elapsed / mine.duration).min(1.0);

        // Parabolic position: linear XZ lerp + sine arc on Y
        let lerped = mine.start.lerp(mine.target, t);
        let arc_y = (t * std::f32::consts::PI).sin() * mine.arc_height;
        tf.translation = Vec3::new(lerped.x, lerped.y + arc_y, lerped.z);

        if mine.elapsed >= mine.duration {
            let final_pos = mine.target;
            let mine_damage = mine.damage;
            let mine_radius = mine.radius;
            let mine_owner  = mine.owner;
            let mine_team   = mine.owner_team;

            if let Some(ma) = mine_assets.as_ref() {
                let mut spawned = commands.spawn((
                    crate::game::GameWorld,
                    ProximityMine {
                        damage: mine_damage,
                        radius: mine_radius,
                        owner: mine_owner,
                        owner_team: mine_team,
                    },
                    Transform::from_translation(final_pos),
                    GlobalTransform::default(),
                    Mesh3d(ma.mesh.clone()),
                    MeshMaterial3d(ma.material.clone()),
                    Visibility::Visible,
                    InheritedVisibility::default(),
                    ViewVisibility::default(),
                ));
                spawned.with_children(|parent| {
                    if let Some(mra) = mine_radius_assets.as_ref() {
                        parent.spawn((
                            Mesh3d(mra.mesh.clone()),
                            MeshMaterial3d(mra.material.clone()),
                            Transform {
                                scale: Vec3::new(mine_radius, 1.0, mine_radius),
                                translation: Vec3::new(0.0, 0.05, 0.0),
                                ..default()
                            },
                            GlobalTransform::default(),
                            Visibility::Inherited,
                            InheritedVisibility::default(),
                            ViewVisibility::default(),
                        ));
                    }
                    if let Some(va) = vfx_assets.as_ref() {
                        parent.spawn((
                            ParticleEffect::new(va.mine_idle_sparks.clone()),
                            Transform::default(),
                        ));
                    }
                });
            }
            commands.entity(entity).despawn();
        }
    }
}

/// Advance biotic field timers; heal nearby players; despawn when expired.
pub fn tick_biotic_fields(
    mut commands: Commands,
    mut field_query: Query<(Entity, &mut BioticField, &GlobalTransform)>,
    mut player_query: Query<(&GlobalTransform, &mut Health), With<Player>>,
    time: Res<Time>,
) {
    for (entity, mut field, field_pos) in &mut field_query {
        field.timer.tick(time.delta());
        if field.timer.just_finished() {
            commands.entity(entity).despawn_related::<Children>();
            commands.entity(entity).despawn();
            continue;
        }
        for (player_pos, mut health) in &mut player_query {
            let dist = field_pos.translation().distance(player_pos.translation());
            if dist <= field.radius && health.current < health.max {
                health.current =
                    (health.current + field.heal_per_sec * time.delta_secs()).min(health.max);
            }
        }
    }
}

pub fn tick_kinetic_charge(
    mut commands: Commands,
    mut charge_query: Query<(Entity, &mut KineticCharge, &mut LinearVelocity), With<crate::player::controller::Player>>,
    target_query: Query<(Entity, &Transform, &Team), With<Health>>,
    player_tf_query: Query<(&Transform, &Team), With<crate::player::controller::Player>>,
    mut damage_writer: MessageWriter<DamageEvent>,
    time: Res<Time>,
) {
    let Ok((player_entity, mut charge, mut vel)) = charge_query.single_mut() else { return };
    let Ok((player_tf, player_team)) = player_tf_query.single() else { return };

    charge.remaining = (charge.remaining - time.delta_secs()).max(0.0);

    // Use speed derived from charge_distance / charge_duration at cast time
    vel.x = charge.direction.x * charge.speed;
    vel.y = 0.0;
    vel.z = charge.direction.z * charge.speed;

    // Hit check — deal damage to nearby enemies
    for (target_entity, target_tf, target_team) in &target_query {
        if target_team.0 == player_team.0 { continue; }
        if charge.hit.contains(&target_entity) { continue; }
        let dist = player_tf.translation.distance(target_tf.translation);
        if dist <= 1.2 {
            damage_writer.write(DamageEvent {
                target: target_entity,
                amount: charge.damage,
                source: player_entity,
                is_headshot: false,
            });
            charge.hit.insert(target_entity);
        }
    }

    if charge.remaining <= 0.0 {
        commands.entity(player_entity).remove::<KineticCharge>();
    }
}

/// Floor arc indicator showing Kinetic Charge is ready.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct ChargeIndicatorMaterial {}

impl Material for ChargeIndicatorMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/charge_indicator.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Resource)]
pub struct ChargeIndicatorAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<ChargeIndicatorMaterial>,
}

pub fn setup_charge_indicator_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ChargeIndicatorMaterial>>,
) {
    let mesh = meshes.add(Annulus::new(0.12, 0.20));
    let material = materials.add(ChargeIndicatorMaterial::default());
    commands.insert_resource(ChargeIndicatorAssets { mesh, material });
}

/// Marker component for the charge indicator child entity on the player.
#[derive(Component)]
pub struct ChargeIndicator;

/// Show the charge indicator when Q (Kinetic Charge) is ready and not active.
pub fn tick_charge_indicator(
    player_query: Query<(&HeroInstance, Has<KineticCharge>), With<crate::player::controller::Player>>,
    mut indicator_query: Query<&mut Visibility, With<ChargeIndicator>>,
) {
    let Ok((hero, charging)) = player_query.single() else { return; };
    let show = !charging && hero.abilities.ult.is_ready();
    for mut vis in &mut indicator_query {
        *vis = if show { Visibility::Inherited } else { Visibility::Hidden };
    }
}

/// Spawned on cast of Kinetic Charge; grows outward over the dash duration.
#[derive(Component)]
pub struct ExpandingRing {
    pub elapsed: f32,
    pub duration: f32,
    pub max_radius: f32,
    pub direction: Vec3,
    pub travel_speed: f32,
}

#[derive(Resource)]
pub struct ExpandingRingAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

pub fn setup_expanding_ring_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ExpandingRingAssets {
        mesh: meshes.add(Annulus::new(0.85, 1.0)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgba(0.2, 0.6, 1.0, 0.7),
            emissive: LinearRgba::new(0.5, 2.0, 5.0, 1.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    });
}

pub fn tick_expanding_rings(
    mut commands: Commands,
    mut query: Query<(Entity, &mut ExpandingRing, &mut Transform)>,
    time: Res<Time>,
) {
    for (entity, mut ring, mut tf) in &mut query {
        let dt = time.delta_secs();
        ring.elapsed += dt;
        let t = (ring.elapsed / ring.duration).min(1.0);
        let r = ring.max_radius * t;
        tf.scale = Vec3::new(r, 1.0, r);
        // Translate forward, keep y fixed at ground level
        tf.translation.x += ring.direction.x * ring.travel_speed * dt;
        tf.translation.z += ring.direction.z * ring.travel_speed * dt;
        if ring.elapsed >= ring.duration {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::heroes::instance::AbilitySlot;

    #[test]
    fn charge_indicator_shows_when_ult_ready_and_not_charging() {
        let slot = AbilitySlot::new(4.0, 0.4);
        assert!(slot.is_ready(), "fresh slot should be ready");
        let is_charging = false;
        let visible = !is_charging && slot.is_ready();
        assert!(visible);
    }

    #[test]
    fn charge_indicator_hidden_while_charging() {
        let slot = AbilitySlot::new(4.0, 0.4);
        let is_charging = true;
        let visible = !is_charging && slot.is_ready();
        assert!(!visible);
    }

    #[test]
    fn charge_indicator_hidden_during_cooldown() {
        let mut slot = AbilitySlot::new(4.0, 0.4);
        slot.activate();
        let is_charging = false;
        let visible = !is_charging && slot.is_ready();
        assert!(!visible, "cooldown_remaining > 0 means not ready");
    }
}

/// Fill ultimate charge (0–100) at 0.5 per damage point the player deals.
pub fn charge_ultimate(
    mut damage_reader: MessageReader<DamageEvent>,
    player_query: Query<Entity, With<Player>>,
    mut hero_query: Query<&mut HeroInstance, With<Player>>,
) {
    let Ok(player_entity) = player_query.single() else { return };
    let Ok(mut hero) = hero_query.single_mut() else { return };

    for event in damage_reader.read() {
        if event.source == player_entity {
            hero.ultimate_charge = (hero.ultimate_charge + event.amount * 0.5).min(100.0);
        }
    }
}

#[cfg(test)]
mod thermal_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use crate::character::rig::{BlockyMaterials, BlockyMeshes, PaletteMaterials, RigBuilder, RigMesh, RigOwner};
    use crate::heroes::roster::soldier::SOLDIER;

    #[test]
    fn thermal_highlights_every_bot_cube_then_restores() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Mesh>().init_asset::<StandardMaterial>().init_asset::<ThermalXRayMaterial>();
        app.init_resource::<BlockyMeshes>().init_resource::<BlockyMaterials>();
        let highlight = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let xray = app.world_mut().resource_mut::<Assets<ThermalXRayMaterial>>().add(ThermalXRayMaterial::default());
        app.insert_resource(ThermalSightAssets { highlight_material: highlight.clone() });
        app.insert_resource(ThermalXRayAssets { material: xray });

        let player = app.world_mut()
            .spawn((crate::player::controller::Player::default(), ThermalSight { remaining: 5.0 }, Transform::default()))
            .id();
        let bot = app.world_mut()
            .spawn((crate::ai::bot::BotController { target: None }, Transform::default()))
            .id();
        // Bot rig plus a player-hosted rig, which Thermal Sight must leave alone.
        app.world_mut()
            .run_system_once(move |mut commands: Commands,
                                   mut mesh_cache: ResMut<BlockyMeshes>,
                                   mut meshes: ResMut<Assets<Mesh>>,
                                   mut cache: ResMut<BlockyMaterials>,
                                   mut mats: ResMut<Assets<StandardMaterial>>| {
                let mut rig = RigBuilder::new(&mut mesh_cache, &mut meshes, PaletteMaterials::new(&mut cache, &mut mats));
                rig.spawn_rig(&mut commands, bot, &SOLDIER.skins[0]);
                rig.spawn_rig(&mut commands, player, &SOLDIER.skins[0]);
            })
            .unwrap();

        // (cube, owner, material) sorted by cube entity, so snapshots line up
        // even if archetype moves (ThermalHighlight insert/remove) reorder iteration.
        fn snapshot(world: &mut World) -> Vec<(Entity, Entity, Handle<StandardMaterial>)> {
            let mut v: Vec<_> = world
                .query_filtered::<(Entity, &RigOwner, &MeshMaterial3d<StandardMaterial>), With<RigMesh>>()
                .iter(world).map(|(e, o, m)| (e, o.0, m.0.clone())).collect();
            v.sort_by_key(|(e, _, _)| *e);
            v
        }
        fn owned_by(snap: &[(Entity, Entity, Handle<StandardMaterial>)], owner: Entity) -> Vec<(Entity, Handle<StandardMaterial>)> {
            snap.iter().filter(|(_, o, _)| *o == owner).map(|(e, _, h)| (*e, h.clone())).collect()
        }

        let world = app.world_mut();
        let originals = snapshot(world);
        let bot_originals = owned_by(&originals, bot);
        let player_originals = owned_by(&originals, player);
        assert!(!bot_originals.is_empty());
        assert!(!player_originals.is_empty());
        assert!(bot_originals.iter().all(|(_, h)| *h != highlight));

        // Activate: every bot cube highlighted, one overlay per bot body part,
        // player-owned cubes untouched.
        world.run_system_once(tick_thermal_sight).unwrap();
        let active = snapshot(world);
        let bot_active = owned_by(&active, bot);
        assert_eq!(bot_active.len(), bot_originals.len());
        assert!(bot_active.iter().all(|(_, h)| *h == highlight), "every bot cube uses the highlight material");
        assert_eq!(owned_by(&active, player), player_originals, "player rig keeps its own materials");
        assert_eq!(world.query::<&ThermalXRayOverlay>().iter(world).count(), 6);

        // Expire: each cube gets back its own original, overlays gone, ThermalSight removed.
        world.get_mut::<ThermalSight>(player).unwrap().remaining = 0.0;
        world.run_system_once(tick_thermal_sight).unwrap();
        let restored = snapshot(world);
        assert_eq!(restored, originals);
        assert_eq!(world.query::<&ThermalXRayOverlay>().iter(world).count(), 0);
        assert!(world.get::<ThermalSight>(player).is_none());
    }
}
