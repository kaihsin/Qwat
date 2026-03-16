#[derive(Clone)]
pub struct WeaponConfig {
    pub damage: f32,
    pub range: f32,
    pub fire_rate: f32,
    pub ammo: u32,
    pub reload_time: f32,
}

#[derive(Clone)]
pub struct HeroDefinition {
    pub name: &'static str,
    pub max_hp: f32,
    pub move_speed: f32,
    pub weapon: WeaponConfig,
    // Shift — Sprint
    pub sprint_duration: f32,
    pub sprint_cooldown: f32,
    // E — Biotic Field
    pub biotic_field_cooldown: f32,
    pub biotic_field_duration: f32,
    pub biotic_field_radius: f32,
    pub biotic_field_heal_per_sec: f32,
    // Q — Ultimate
    pub ult_duration: f32,
    pub ult_aim_range: f32,
}
