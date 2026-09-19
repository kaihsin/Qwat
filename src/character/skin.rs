//! Data model for blocky character skins. Pure data — no ECS systems.

use bevy::prelude::*;

/// A rigged body part. Each part gets its own pivot entity in the rig.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RigPart { Head, Torso, ArmL, ArmR, LegL, LegR }

impl RigPart {
    pub const ALL: [RigPart; 6] = [
        RigPart::Head, RigPart::Torso, RigPart::ArmL,
        RigPart::ArmR, RigPart::LegL, RigPart::LegR,
    ];
}

/// Which palette color a rig segment is painted with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteSlot { Skin, Shirt, Sleeves, Pants, Boots, Eyes }

#[derive(Clone, Copy, Debug)]
pub struct BlockyPalette {
    /// Head + hands.
    pub skin: Color,
    /// Torso.
    pub shirt: Color,
    /// Upper arms.
    pub sleeves: Color,
    pub pants: Color,
    pub boots: Color,
    pub eyes: Color,
}

impl BlockyPalette {
    pub fn color(&self, slot: PaletteSlot) -> Color {
        match slot {
            PaletteSlot::Skin => self.skin,
            PaletteSlot::Shirt => self.shirt,
            PaletteSlot::Sleeves => self.sleeves,
            PaletteSlot::Pants => self.pants,
            PaletteSlot::Boots => self.boots,
            PaletteSlot::Eyes => self.eyes,
        }
    }
}

/// An extra cube attached to a part's pivot (helmets, hoods, pads).
#[derive(Clone, Copy, Debug)]
pub struct Accessory {
    pub part: RigPart,
    pub size_px: Vec3,
    /// Center of the accessory cube relative to the part's pivot, in px.
    pub offset_px: Vec3,
    pub color: Color,
}

#[derive(Debug)]
pub struct BlockySkin {
    /// Globally unique, e.g. "soldier.default".
    pub id: &'static str,
    /// Display name, e.g. "Default".
    pub name: &'static str,
    pub palette: BlockyPalette,
    pub accessories: &'static [Accessory],
}

#[cfg(test)]
pub static TEST_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "test.default",
    name: "Test",
    palette: BlockyPalette {
        skin: Color::WHITE, shirt: Color::WHITE, sleeves: Color::WHITE,
        pants: Color::WHITE, boots: Color::WHITE, eyes: Color::BLACK,
    },
    accessories: &[],
}];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_maps_each_slot() {
        let p = BlockyPalette {
            skin: Color::srgb(0.1, 0.0, 0.0), shirt: Color::srgb(0.2, 0.0, 0.0),
            sleeves: Color::srgb(0.3, 0.0, 0.0), pants: Color::srgb(0.4, 0.0, 0.0),
            boots: Color::srgb(0.5, 0.0, 0.0), eyes: Color::srgb(0.6, 0.0, 0.0),
        };
        assert_eq!(p.color(PaletteSlot::Skin), p.skin);
        assert_eq!(p.color(PaletteSlot::Shirt), p.shirt);
        assert_eq!(p.color(PaletteSlot::Sleeves), p.sleeves);
        assert_eq!(p.color(PaletteSlot::Pants), p.pants);
        assert_eq!(p.color(PaletteSlot::Boots), p.boots);
        assert_eq!(p.color(PaletteSlot::Eyes), p.eyes);
    }
}
