use bevy::prelude::{Color, Vec3};
use crate::character::skin::{Accessory, BlockyPalette, BlockySkin, RigPart};
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

const VIOLET: Color = Color::srgb(0.25, 0.15, 0.35);

pub static PHANTOM_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "phantom.default",
    name: "Default",
    palette: BlockyPalette {
        skin: Color::srgb(0.88, 0.80, 0.74),
        shirt: VIOLET,
        sleeves: Color::srgb(0.18, 0.10, 0.26),
        pants: Color::srgb(0.10, 0.08, 0.12),
        boots: Color::srgb(0.10, 0.08, 0.12),
        eyes: Color::srgb(0.2, 0.9, 1.0),
    },
    accessories: &[
        // Hood top + back
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 2.0, 9.0), offset_px: Vec3::new(0.0, 8.0, 0.0), color: VIOLET },
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 7.0, 1.0), offset_px: Vec3::new(0.0, 4.5, -4.5), color: VIOLET },
    ],
}];

pub static PHANTOM: HeroDefinition = HeroDefinition {
    name: "Phantom",
    role: "Marksman",
    max_hp: 150.0,
    move_speed: 6.5,
    weapon: WeaponConfig {
        damage: 85.0,
        range: 100.0,
        fire_rate: 1.2,
        ammo: 5,
        reload_time: 2.0,
        pellets: 1,
    },
    kit: HeroAbilityKit::Phantom {
        decoy_duration: 3.0,
        decoy_speed: 3.5,
        e_cooldown: 12.0,
        thermal_duration: 5.0,
    },
    model_path: None,
    skins: &PHANTOM_SKINS,
};
