#[derive(Clone, Debug)]
pub struct WeaponConfig {
    pub damage: f32,
    pub range: f32,
    pub fire_rate: f32,
    pub ammo: u32,
    pub reload_time: f32,
    /// Number of projectiles per shot (1 = single, 6 = shotgun, etc.)
    pub pellets: u8,
}

#[derive(Clone, Debug)]
pub enum HeroAbilityKit {
    Soldier {
        biotic_field_cooldown: f32,
        biotic_field_duration: f32,
        biotic_field_radius: f32,
        biotic_field_heal_per_sec: f32,
        ult_aim_range: f32,
        ult_duration: f32,
    },
    Breacher {
        mine_damage: f32,
        mine_radius: f32,
        mine_max: u32,
        e_cooldown: f32,
        charge_distance: f32,
        charge_damage: f32,
        charge_duration: f32,
        charge_cooldown: f32,
    },
    Phantom {
        decoy_duration: f32,
        decoy_speed: f32,
        e_cooldown: f32,
        thermal_duration: f32,
    },
}

#[derive(Clone, Debug)]
pub struct HeroDefinition {
    pub name: &'static str,
    pub role: &'static str,
    pub max_hp: f32,
    pub move_speed: f32,
    pub weapon: WeaponConfig,
    pub kit: HeroAbilityKit,
}
