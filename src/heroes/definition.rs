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
    /// Lowercase identifier used in skin IDs, e.g. `"soldier"`.
    /// Must match the prefix in `.skins.ron` skin IDs: `"<slug>_default"`.
    pub slug: &'static str,
    pub role: &'static str,
    pub max_hp: f32,
    pub move_speed: f32,
    pub weapon: WeaponConfig,
    pub kit: HeroAbilityKit,
    /// Path to the glTF scene, e.g. `"models/heroes/soldier.glb#Scene0"`.
    /// `None` = use capsule placeholder until art ships.
    pub model_path: Option<&'static str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_definition_model_path_field_exists() {
        static TEST_HERO: HeroDefinition = HeroDefinition {
            name: "Test",
            slug: "test",
            role: "Test",
            max_hp: 100.0,
            move_speed: 5.0,
            weapon: WeaponConfig {
                damage: 10.0, range: 50.0, fire_rate: 5.0,
                ammo: 10, reload_time: 1.0, pellets: 1,
            },
            kit: HeroAbilityKit::Soldier {
                biotic_field_cooldown: 10.0, biotic_field_duration: 3.0,
                biotic_field_radius: 3.0, biotic_field_heal_per_sec: 10.0,
                ult_aim_range: 8.0, ult_duration: 5.0,
            },
            model_path: None,
        };
        assert!(TEST_HERO.model_path.is_none());
    }
}
