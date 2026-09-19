use bevy::prelude::{Color, Vec3};
use crate::character::skin::{Accessory, BlockyPalette, BlockySkin, RigPart};
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

const STEEL: Color = Color::srgb(0.45, 0.48, 0.52);
const STEEL_DARK: Color = Color::srgb(0.35, 0.37, 0.40);

pub static BREACHER_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "breacher.default",
    name: "Default",
    palette: BlockyPalette {
        skin: Color::srgb(0.60, 0.42, 0.30),
        shirt: STEEL,
        sleeves: STEEL_DARK,
        pants: Color::srgb(0.22, 0.22, 0.24),
        boots: Color::srgb(0.12, 0.12, 0.12),
        eyes: Color::srgb(0.10, 0.10, 0.15),
    },
    accessories: &[
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 3.0, 9.0), offset_px: Vec3::new(0.0, 7.0, 0.0), color: STEEL },
        // Crest
        Accessory { part: RigPart::Head, size_px: Vec3::new(1.0, 2.0, 7.0), offset_px: Vec3::new(0.0, 9.0, 0.0), color: STEEL_DARK },
        // Shoulder pads
        Accessory { part: RigPart::ArmL, size_px: Vec3::new(5.0, 3.0, 5.0), offset_px: Vec3::new(0.0, 1.0, 0.0), color: STEEL },
        Accessory { part: RigPart::ArmR, size_px: Vec3::new(5.0, 3.0, 5.0), offset_px: Vec3::new(0.0, 1.0, 0.0), color: STEEL },
    ],
}];

pub static BREACHER: HeroDefinition = HeroDefinition {
    name: "Breacher",
    role: "Brawler",
    max_hp: 250.0,
    move_speed: 5.5,
    weapon: WeaponConfig {
        damage: 15.0,   // per pellet
        range: 20.0,
        fire_rate: 2.0,
        ammo: 6,
        reload_time: 1.2,
        pellets: 6,
    },
    kit: HeroAbilityKit::Breacher {
        mine_damage: 80.0,
        mine_radius: 1.5,
        mine_max: 2,
        e_cooldown: 10.0,
        charge_distance: 10.0,
        charge_damage: 50.0,
        charge_duration: 0.4,
        charge_cooldown: 8.0,
    },
    model_path: None,
    skins: &BREACHER_SKINS,
};
