use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

pub static SOLDIER: HeroDefinition = HeroDefinition {
    name: "Soldier",
    slug: "soldier",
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
    model_path: Some("models/soldier.glb#Scene0"),
};
