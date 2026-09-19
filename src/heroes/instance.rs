use bevy::prelude::*;
use crate::heroes::definition::{HeroAbilityKit, HeroDefinition};

#[derive(Clone)]
pub struct AbilitySlot {
    pub cooldown_max: f32,
    pub cooldown_remaining: f32,
    pub duration: f32,
    pub active_remaining: f32,
}

impl AbilitySlot {
    pub fn new(cooldown: f32, duration: f32) -> Self {
        Self {
            cooldown_max: cooldown,
            cooldown_remaining: 0.0,
            duration,
            active_remaining: 0.0,
        }
    }

    pub fn is_ready(&self) -> bool { self.cooldown_remaining <= 0.0 }
    pub fn is_active(&self) -> bool { self.active_remaining > 0.0 }

    pub fn activate(&mut self) {
        self.active_remaining = self.duration;
        self.cooldown_remaining = self.duration + self.cooldown_max;
    }

    pub fn tick(&mut self, dt: f32) {
        self.cooldown_remaining = (self.cooldown_remaining - dt).max(0.0);
        self.active_remaining   = (self.active_remaining   - dt).max(0.0);
    }

    pub fn cooldown_frac(&self) -> f32 {
        let total = self.duration + self.cooldown_max;
        if total <= 0.0 { 0.0 } else { (self.cooldown_remaining / total).clamp(0.0, 1.0) }
    }
}

pub struct AbilitySet {
    pub e: AbilitySlot,
    pub ult: AbilitySlot,
}

#[derive(Component)]
pub struct HeroInstance {
    pub def: &'static HeroDefinition,
    pub abilities: AbilitySet,
    /// 0.0–100.0; ult usable at 100.
    pub ultimate_charge: f32,
    /// Index into def.skins. Always 0 until a skin-select UI exists.
    pub skin: usize,
}

impl HeroInstance {
    pub fn new(def: &'static HeroDefinition) -> Self {
        let (e_slot, ult_slot) = match &def.kit {
            HeroAbilityKit::Soldier { biotic_field_cooldown, biotic_field_duration, ult_duration, .. } =>
                (AbilitySlot::new(*biotic_field_cooldown, *biotic_field_duration),
                 AbilitySlot::new(0.0, *ult_duration)),
            HeroAbilityKit::Breacher { e_cooldown, charge_duration, charge_cooldown, .. } =>
                (AbilitySlot::new(*e_cooldown, 0.1),
                 AbilitySlot::new(*charge_cooldown, *charge_duration)),
            HeroAbilityKit::Phantom { e_cooldown, decoy_duration, thermal_duration, .. } =>
                (AbilitySlot::new(*e_cooldown, *decoy_duration),
                 AbilitySlot::new(0.0, *thermal_duration)),
        };
        Self {
            def,
            abilities: AbilitySet { e: e_slot, ult: ult_slot },
            ultimate_charge: 0.0,
            skin: 0,
        }
    }

    /// The skin this hero wears; falls back to the default if the index is out of range.
    pub fn skin(&self) -> &'static crate::character::skin::BlockySkin {
        self.def.skins.get(self.skin).unwrap_or(&self.def.skins[0])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heroes::definition::{HeroAbilityKit, HeroDefinition, WeaponConfig};

    #[test]
    fn soldier_kit_builds_correct_slots() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Soldier {
                biotic_field_cooldown: 15.0,
                biotic_field_duration: 5.0,
                biotic_field_radius: 5.0,
                biotic_field_heal_per_sec: 15.0,
                ult_aim_range: 10.0,
                ult_duration: 6.0,
            },
            model_path: None,
            skins: &crate::character::skin::TEST_SKINS,
        };
        let inst = HeroInstance::new(&HERO);
        assert_eq!(inst.abilities.e.cooldown_max, 15.0);
        assert_eq!(inst.abilities.e.duration, 5.0);
        assert_eq!(inst.abilities.ult.cooldown_max, 0.0);
        assert_eq!(inst.abilities.ult.duration, 6.0);
    }

    #[test]
    fn breacher_kit_builds_correct_slots() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Breacher {
                mine_damage: 80.0, mine_radius: 1.5, mine_max: 2,
                e_cooldown: 10.0, charge_distance: 10.0, charge_damage: 50.0,
                charge_duration: 0.4, charge_cooldown: 8.0,
            },
            model_path: None,
            skins: &crate::character::skin::TEST_SKINS,
        };
        let inst = HeroInstance::new(&HERO);
        assert_eq!(inst.abilities.e.cooldown_max, 10.0);
        assert_eq!(inst.abilities.ult.cooldown_max, 8.0);
        assert_eq!(inst.abilities.ult.duration, 0.4);
    }

    #[test]
    fn phantom_kit_builds_correct_slots() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Phantom {
                decoy_duration: 3.0, decoy_speed: 3.5, e_cooldown: 12.0, thermal_duration: 5.0,
            },
            model_path: None,
            skins: &crate::character::skin::TEST_SKINS,
        };
        let inst = HeroInstance::new(&HERO);
        assert_eq!(inst.abilities.e.cooldown_max, 12.0);
        assert_eq!(inst.abilities.e.duration, 3.0);
        assert_eq!(inst.abilities.ult.cooldown_max, 0.0);
        assert_eq!(inst.abilities.ult.duration, 5.0);
    }

    #[test]
    fn skin_falls_back_to_default_when_out_of_range() {
        static HERO: HeroDefinition = HeroDefinition {
            name: "T", role: "T", max_hp: 100.0, move_speed: 5.0,
            weapon: WeaponConfig { damage: 10.0, range: 50.0, fire_rate: 5.0, ammo: 10, reload_time: 1.0, pellets: 1 },
            kit: HeroAbilityKit::Phantom {
                decoy_duration: 3.0, decoy_speed: 3.5, e_cooldown: 12.0, thermal_duration: 5.0,
            },
            model_path: None,
            skins: &crate::character::skin::TEST_SKINS,
        };
        let mut inst = HeroInstance::new(&HERO);
        assert_eq!(inst.skin().id, "test.default");
        inst.skin = 7;
        assert_eq!(inst.skin().id, "test.default");
    }
}
