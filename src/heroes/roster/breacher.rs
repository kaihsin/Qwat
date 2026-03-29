use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

pub static BREACHER: HeroDefinition = HeroDefinition {
    name: "Breacher",
    slug: "breacher",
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
};
