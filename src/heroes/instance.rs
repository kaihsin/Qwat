use bevy::prelude::*;

use crate::heroes::definition::HeroDefinition;

#[derive(Clone)]
pub struct AbilitySlot {
    /// Total cooldown after the active window ends.
    pub cooldown_max: f32,
    /// Seconds until the ability can be used again (counts down through active + cooldown).
    pub cooldown_remaining: f32,
    /// How long the ability stays active once triggered.
    pub duration: f32,
    /// Seconds remaining in the active window.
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

    pub fn is_ready(&self) -> bool {
        self.cooldown_remaining <= 0.0
    }

    pub fn is_active(&self) -> bool {
        self.active_remaining > 0.0
    }

    /// Trigger the ability: start active window, then cooldown begins after it ends.
    pub fn activate(&mut self) {
        self.active_remaining = self.duration;
        self.cooldown_remaining = self.duration + self.cooldown_max;
    }

    pub fn tick(&mut self, dt: f32) {
        self.cooldown_remaining = (self.cooldown_remaining - dt).max(0.0);
        self.active_remaining = (self.active_remaining - dt).max(0.0);
    }

    /// 0.0 = ready, 1.0 = just activated. Used for HUD overlay fill.
    pub fn cooldown_frac(&self) -> f32 {
        let total = self.duration + self.cooldown_max;
        if total <= 0.0 {
            0.0
        } else {
            (self.cooldown_remaining / total).clamp(0.0, 1.0)
        }
    }
}

pub struct AbilitySet {
    pub shift: AbilitySlot,
    pub e: AbilitySlot,
    pub ult: AbilitySlot,
}

#[derive(Component)]
pub struct HeroInstance {
    pub def: &'static HeroDefinition,
    pub abilities: AbilitySet,
    /// 0.0 – 100.0; ult is usable at 100.
    pub ultimate_charge: f32,
}

impl HeroInstance {
    pub fn new(def: &'static HeroDefinition) -> Self {
        Self {
            def,
            abilities: AbilitySet {
                shift: AbilitySlot::new(def.sprint_cooldown, def.sprint_duration),
                e: AbilitySlot::new(def.biotic_field_cooldown, def.biotic_field_duration),
                // Ult has no cooldown — gated by charge instead.
                ult: AbilitySlot::new(0.0, def.ult_duration),
            },
            ultimate_charge: 0.0,
        }
    }
}
