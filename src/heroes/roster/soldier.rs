use bevy::prelude::{Color, Vec3};
use crate::character::skin::{Accessory, BlockyPalette, BlockySkin, RigPart};
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

const OLIVE: Color = Color::srgb(0.33, 0.40, 0.22);
const OLIVE_DARK: Color = Color::srgb(0.27, 0.33, 0.18);

pub static SOLDIER_SKINS: [BlockySkin; 1] = [BlockySkin {
    id: "soldier.default",
    name: "Default",
    palette: BlockyPalette {
        skin: Color::srgb(0.85, 0.68, 0.52),
        shirt: OLIVE,
        sleeves: OLIVE_DARK,
        pants: Color::srgb(0.55, 0.50, 0.36),
        boots: Color::srgb(0.12, 0.12, 0.12),
        eyes: Color::srgb(0.10, 0.10, 0.15),
    },
    accessories: &[
        // Helmet (spans y 5.5–8.5 px above the neck, clear of the eyes at 4.5–5.5)
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 3.0, 9.0), offset_px: Vec3::new(0.0, 7.0, 0.0), color: OLIVE },
        // Brim
        Accessory { part: RigPart::Head, size_px: Vec3::new(9.0, 1.0, 2.0), offset_px: Vec3::new(0.0, 6.0, 5.0), color: OLIVE_DARK },
    ],
}];

pub static SOLDIER: HeroDefinition = HeroDefinition {
    name: "Soldier",
    role: "Assault",
    max_hp: 200.0,
    move_speed: 6.0,
    weapon: WeaponConfig {
        damage: 20.0,
        range: 100.0,
        fire_rate: 8.0,
        ammo: 30,
        reload_time: 1.5,
        pellets: 1,
    },
    kit: HeroAbilityKit::Soldier {
        biotic_field_cooldown: 15.0,
        biotic_field_duration: 5.0,
        biotic_field_radius: 5.0,
        biotic_field_heal_per_sec: 15.0,
        ult_aim_range: 10.0,
        ult_duration: 6.0,
    },
    model_path: None,
    skins: &SOLDIER_SKINS,
};
