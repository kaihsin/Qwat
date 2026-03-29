use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

pub static PHANTOM: HeroDefinition = HeroDefinition {
    name: "Phantom",
    slug: "phantom",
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
};
