//! Rig geometry (in Minecraft pixels) and the rig builder.

use bevy::prelude::*;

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
}
