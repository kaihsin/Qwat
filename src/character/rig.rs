//! Rig geometry (in Minecraft pixels) and the rig builder.

use std::collections::HashMap;

use bevy::camera::visibility::RenderLayers;
use bevy::color::ColorToPacked;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::character::skin::BlockySkin;
use crate::character::skin::{PaletteSlot, RigPart};

/// One Minecraft pixel in metres: a 32 px character fills the 1.8 m capsule.
pub const PX: f32 = 1.8 / 32.0;
/// Body-space height of the head cube's center (neck 8 px + half head 4 px).
pub const HEAD_CENTER_Y: f32 = 12.0 * PX;
/// Radius of the headshot sphere around `HEAD_CENTER_Y`.
pub const HEAD_RADIUS: f32 = 0.25;

/// One colored cube of a part, positioned relative to the part's pivot.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub size_px: Vec3,
    pub offset_px: Vec3,
    pub slot: PaletteSlot,
}

const fn seg(size: [f32; 3], offset: [f32; 3], slot: PaletteSlot) -> Segment {
    Segment {
        size_px: Vec3::new(size[0], size[1], size[2]),
        offset_px: Vec3::new(offset[0], offset[1], offset[2]),
        slot,
    }
}

static HEAD_SEGMENTS: [Segment; 3] = [
    seg([8.0, 8.0, 8.0], [0.0, 4.0, 0.0], PaletteSlot::Skin),
    seg([2.0, 1.0, 0.5], [-2.0, 5.0, 4.25], PaletteSlot::Eyes),
    seg([2.0, 1.0, 0.5], [2.0, 5.0, 4.25], PaletteSlot::Eyes),
];
static TORSO_SEGMENTS: [Segment; 1] = [seg([8.0, 12.0, 4.0], [0.0, 6.0, 0.0], PaletteSlot::Shirt)];
static ARM_SEGMENTS: [Segment; 2] = [
    seg([4.0, 8.0, 4.0], [0.0, -2.0, 0.0], PaletteSlot::Sleeves),
    seg([4.0, 4.0, 4.0], [0.0, -8.0, 0.0], PaletteSlot::Skin),
];
static LEG_SEGMENTS: [Segment; 2] = [
    seg([4.0, 9.0, 4.0], [0.0, -4.5, 0.0], PaletteSlot::Pants),
    seg([4.0, 3.0, 4.0], [0.0, -10.5, 0.0], PaletteSlot::Boots),
];

impl RigPart {
    /// Size of the part's whole cube in px (used for the thermal overlay).
    pub const fn size_px(self) -> Vec3 {
        match self {
            RigPart::Head => Vec3::new(8.0, 8.0, 8.0),
            RigPart::Torso => Vec3::new(8.0, 12.0, 4.0),
            _ => Vec3::new(4.0, 12.0, 4.0),
        }
    }

    /// Pivot position in body space (origin = capsule center), in px.
    pub const fn pivot_px(self) -> Vec3 {
        match self {
            RigPart::Head => Vec3::new(0.0, 8.0, 0.0),
            RigPart::Torso => Vec3::new(0.0, -4.0, 0.0),
            RigPart::ArmL => Vec3::new(-6.0, 6.0, 0.0),
            RigPart::ArmR => Vec3::new(6.0, 6.0, 0.0),
            RigPart::LegL => Vec3::new(-2.0, -4.0, 0.0),
            RigPart::LegR => Vec3::new(2.0, -4.0, 0.0),
        }
    }

    /// Center of the part's whole cube relative to its pivot, in px.
    pub const fn cube_offset_px(self) -> Vec3 {
        match self {
            RigPart::Head => Vec3::new(0.0, 4.0, 0.0),
            RigPart::Torso => Vec3::new(0.0, 6.0, 0.0),
            RigPart::ArmL | RigPart::ArmR => Vec3::new(0.0, -4.0, 0.0),
            RigPart::LegL | RigPart::LegR => Vec3::new(0.0, -6.0, 0.0),
        }
    }

    /// Colored cubes making up this part.
    pub fn segments(self) -> &'static [Segment] {
        match self {
            RigPart::Head => &HEAD_SEGMENTS,
            RigPart::Torso => &TORSO_SEGMENTS,
            RigPart::ArmL | RigPart::ArmR => &ARM_SEGMENTS,
            RigPart::LegL | RigPart::LegR => &LEG_SEGMENTS,
        }
    }
}

/// True if two axis-aligned boxes overlap with positive volume (touching faces don't count).
pub fn aabb_overlaps(center_a: Vec3, size_a: Vec3, center_b: Vec3, size_b: Vec3) -> bool {
    let gap = (center_a - center_b).abs() - (size_a + size_b) * 0.5;
    gap.max_element() < -1e-4
}

// ── Components ────────────────────────────────────────────────────────────────

/// On any entity hosting a rig: the skin it wears (read by the corpse spawner).
#[derive(Component, Clone, Copy)]
pub struct RigSkin(pub &'static BlockySkin);

/// Marker on the rig root (direct child of the host).
#[derive(Component)]
pub struct BlockyRig;

/// A part's pivot (neck/shoulder/hip). Animation rotates this about local X.
#[derive(Component, Clone, Copy, Debug)]
pub struct RigPivot(pub RigPart);

/// Marker on every rig cube entity.
#[derive(Component)]
pub struct RigMesh;

/// The host entity a rig cube belongs to.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RigOwner(pub Entity);

// ── Asset caches ──────────────────────────────────────────────────────────────

/// One cuboid mesh per distinct size (in px), shared by all rigs.
#[derive(Resource, Default)]
pub struct BlockyMeshes(HashMap<[u32; 3], Handle<Mesh>>);

impl BlockyMeshes {
    pub fn get(&mut self, meshes: &mut Assets<Mesh>, size_px: Vec3) -> Handle<Mesh> {
        let key = size_px.to_array().map(f32::to_bits);
        self.0
            .entry(key)
            .or_insert_with(|| {
                let s = size_px * PX;
                meshes.add(Cuboid::new(s.x, s.y, s.z))
            })
            .clone()
    }
}

/// One StandardMaterial per distinct sRGBA color, shared by all rigs.
#[derive(Resource, Default)]
pub struct BlockyMaterials(HashMap<[u8; 4], Handle<StandardMaterial>>);

impl BlockyMaterials {
    pub fn get(&mut self, assets: &mut Assets<StandardMaterial>, color: Color) -> Handle<StandardMaterial> {
        let key = color.to_srgba().to_u8_array();
        self.0
            .entry(key)
            .or_insert_with(|| assets.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.9,
                ..default()
            }))
            .clone()
    }
}

/// Supplies a material handle for a color, so one builder can make
/// StandardMaterial rigs (bots, corpses) and HologramMaterial rigs (decoy).
pub trait RigMaterials {
    type M: Material;
    fn for_color(&mut self, color: Color) -> Handle<Self::M>;
}

/// Flat-colored StandardMaterials from the shared cache.
pub struct PaletteMaterials<'a> {
    cache: &'a mut BlockyMaterials,
    assets: &'a mut Assets<StandardMaterial>,
}

impl<'a> PaletteMaterials<'a> {
    pub fn new(cache: &'a mut BlockyMaterials, assets: &'a mut Assets<StandardMaterial>) -> Self {
        Self { cache, assets }
    }
}

impl RigMaterials for PaletteMaterials<'_> {
    type M = StandardMaterial;
    fn for_color(&mut self, color: Color) -> Handle<StandardMaterial> {
        self.cache.get(self.assets, color)
    }
}

/// The same material for every cube (e.g. the decoy hologram).
pub struct UniformMaterial<M: Material>(pub Handle<M>);

impl<M: Material> RigMaterials for UniformMaterial<M> {
    type M = M;
    fn for_color(&mut self, _color: Color) -> Handle<M> {
        self.0.clone()
    }
}

// ── Builder ───────────────────────────────────────────────────────────────────

/// Per-cube render settings. The default is world layer 0 with shadows on.
#[derive(Clone, Default)]
pub struct RigRenderOptions {
    pub layers: RenderLayers,
    pub no_shadows: bool,
}

pub struct RigBuilder<'a, R: RigMaterials> {
    mesh_cache: &'a mut BlockyMeshes,
    meshes: &'a mut Assets<Mesh>,
    materials: R,
    pub render: RigRenderOptions,
}

impl<'a, R: RigMaterials> RigBuilder<'a, R> {
    pub fn new(mesh_cache: &'a mut BlockyMeshes, meshes: &'a mut Assets<Mesh>, materials: R) -> Self {
        Self { mesh_cache, meshes, materials, render: RigRenderOptions::default() }
    }

    /// Spawn a full rig under `host` (host → BlockyRig → 6 pivots → cubes) and
    /// insert `RigSkin` on `host`. Returns the BlockyRig root.
    pub fn spawn_rig(&mut self, commands: &mut Commands, host: Entity, skin: &'static BlockySkin) -> Entity {
        let root = commands.spawn((BlockyRig, Transform::default(), Visibility::Inherited)).id();
        for part in RigPart::ALL {
            let pivot = self.spawn_part(commands, host, part, skin);
            commands.entity(root).add_child(pivot);
        }
        commands.entity(host).insert(RigSkin(skin)).add_child(root);
        root
    }

    /// Spawn one part's pivot (at its body-space position) with its segments and
    /// the skin's accessories for that part. The caller parents the returned pivot.
    pub fn spawn_part(&mut self, commands: &mut Commands, host: Entity, part: RigPart, skin: &'static BlockySkin) -> Entity {
        let pivot = commands
            .spawn((RigPivot(part), Transform::from_translation(part.pivot_px() * PX), Visibility::Inherited))
            .id();
        for s in part.segments() {
            self.spawn_cube(commands, pivot, host, s.size_px, s.offset_px, skin.palette.color(s.slot));
        }
        for a in skin.accessories.iter().filter(|a| a.part == part) {
            self.spawn_cube(commands, pivot, host, a.size_px, a.offset_px, a.color);
        }
        pivot
    }

    fn spawn_cube(&mut self, commands: &mut Commands, parent: Entity, host: Entity, size_px: Vec3, offset_px: Vec3, color: Color) {
        let mut cube = commands.spawn((
            RigMesh,
            RigOwner(host),
            Mesh3d(self.mesh_cache.get(self.meshes, size_px)),
            MeshMaterial3d(self.materials.for_color(color)),
            Transform::from_translation(offset_px * PX),
            Visibility::Inherited,
            self.render.layers.clone(),
        ));
        if self.render.no_shadows {
            cube.insert(NotShadowCaster);
        }
        let id = cube.id();
        commands.entity(parent).add_child(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (bottom, top) of a segment in body-space metres.
    fn span_y(part: RigPart, s: &Segment) -> (f32, f32) {
        let c = part.pivot_px().y + s.offset_px.y;
        ((c - s.size_px.y / 2.0) * PX, (c + s.size_px.y / 2.0) * PX)
    }

    fn close(a: f32, b: f32) -> bool { (a - b).abs() < 1e-5 }

    #[test]
    fn head_top_is_capsule_top() {
        let head = &RigPart::Head.segments()[0];
        assert!(close(span_y(RigPart::Head, head).1, 0.9));
    }

    #[test]
    fn feet_bottom_is_capsule_bottom() {
        for leg in [RigPart::LegL, RigPart::LegR] {
            let bottom = leg.segments().iter().map(|s| span_y(leg, s).0).fold(f32::MAX, f32::min);
            assert!(close(bottom, -0.9), "{leg:?} bottom = {bottom}");
        }
    }

    #[test]
    fn head_center_matches_const() {
        let c = (RigPart::Head.pivot_px().y + RigPart::Head.cube_offset_px().y) * PX;
        assert!(close(c, HEAD_CENTER_Y));
        assert!(close(HEAD_CENTER_Y, 0.675));
    }

    #[test]
    fn torso_top_meets_neck() {
        let torso = &RigPart::Torso.segments()[0];
        assert!(close(span_y(RigPart::Torso, torso).1, RigPart::Head.pivot_px().y * PX));
    }

    #[test]
    fn segments_fill_base_cube() {
        for part in RigPart::ALL {
            let body: Vec<_> = part.segments().iter().filter(|s| s.slot != PaletteSlot::Eyes).collect();
            let lo = body.iter().map(|s| s.offset_px.y - s.size_px.y / 2.0).fold(f32::MAX, f32::min);
            let hi = body.iter().map(|s| s.offset_px.y + s.size_px.y / 2.0).fold(f32::MIN, f32::max);
            let c = part.cube_offset_px().y;
            let h = part.size_px().y / 2.0;
            assert!(close(lo, c - h) && close(hi, c + h), "{part:?}: {lo}..{hi} vs {}..{}", c - h, c + h);
        }
    }

    #[test]
    fn aabb_overlap_rules() {
        let one = Vec3::ONE;
        assert!(aabb_overlaps(Vec3::ZERO, one, Vec3::splat(0.5), one));
        assert!(!aabb_overlaps(Vec3::ZERO, one, Vec3::new(1.0, 0.0, 0.0), one), "touching is not overlap");
        assert!(!aabb_overlaps(Vec3::ZERO, one, Vec3::new(2.0, 0.0, 0.0), one));
    }

    use bevy::ecs::system::RunSystemOnce;
    use crate::heroes::roster::soldier::SOLDIER;

    fn rig_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()));
        app.init_asset::<Mesh>().init_asset::<StandardMaterial>();
        app.init_resource::<BlockyMeshes>().init_resource::<BlockyMaterials>();
        app
    }

    fn spawn_soldier_rig(app: &mut App) -> Entity {
        let host = app.world_mut().spawn(Transform::default()).id();
        app.world_mut()
            .run_system_once(move |mut commands: Commands,
                                   mut mesh_cache: ResMut<BlockyMeshes>,
                                   mut meshes: ResMut<Assets<Mesh>>,
                                   mut cache: ResMut<BlockyMaterials>,
                                   mut mats: ResMut<Assets<StandardMaterial>>| {
                RigBuilder::new(&mut mesh_cache, &mut meshes, PaletteMaterials::new(&mut cache, &mut mats))
                    .spawn_rig(&mut commands, host, &SOLDIER.skins[0]);
            })
            .unwrap();
        host
    }

    #[test]
    fn rig_has_six_pivots_and_all_cubes() {
        let mut app = rig_app();
        let host = spawn_soldier_rig(&mut app);
        let world = app.world_mut();
        assert_eq!(world.query::<&RigPivot>().iter(world).count(), 6);
        let expected = 12 + SOLDIER.skins[0].accessories.len();
        let owners: Vec<RigOwner> = world.query_filtered::<&RigOwner, With<RigMesh>>().iter(world).copied().collect();
        assert_eq!(owners.len(), expected);
        assert!(owners.iter().all(|o| o.0 == host));
        assert!(world.get::<RigSkin>(host).is_some());
    }

    #[test]
    fn despawning_host_despawns_rig() {
        let mut app = rig_app();
        let host = spawn_soldier_rig(&mut app);
        app.world_mut().despawn(host);
        let world = app.world_mut();
        assert_eq!(world.query::<&RigMesh>().iter(world).count(), 0);
        assert_eq!(world.query::<&RigPivot>().iter(world).count(), 0);
    }

    #[test]
    fn material_cache_reuses_handles_per_color() {
        let mut cache = BlockyMaterials::default();
        let mut assets = Assets::<StandardMaterial>::default();
        let a = cache.get(&mut assets, Color::srgb(0.2, 0.4, 0.6));
        let b = cache.get(&mut assets, Color::srgb(0.2, 0.4, 0.6));
        let c = cache.get(&mut assets, Color::srgb(0.9, 0.4, 0.6));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }
}
