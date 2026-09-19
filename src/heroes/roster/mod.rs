pub mod soldier;
pub mod breacher;
pub mod phantom;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{breacher::BREACHER, phantom::PHANTOM, soldier::SOLDIER};
    use crate::character::rig::aabb_overlaps;
    use crate::character::skin::{PaletteSlot, RigPart};
    use crate::heroes::definition::HeroDefinition;

    fn roster() -> [&'static HeroDefinition; 3] { [&SOLDIER, &BREACHER, &PHANTOM] }

    #[test]
    fn every_hero_has_a_default_skin() {
        for hero in roster() {
            assert!(!hero.skins.is_empty(), "{} has no skins", hero.name);
        }
    }

    #[test]
    fn skin_ids_are_unique() {
        let mut seen = HashSet::new();
        for hero in roster() {
            for skin in hero.skins {
                assert!(seen.insert(skin.id), "duplicate skin id {}", skin.id);
            }
        }
    }

    #[test]
    fn head_accessories_do_not_cover_eyes() {
        let eyes: Vec<_> = RigPart::Head.segments().iter().filter(|s| s.slot == PaletteSlot::Eyes).collect();
        for hero in roster() {
            for skin in hero.skins {
                for acc in skin.accessories.iter().filter(|a| a.part == RigPart::Head) {
                    for eye in &eyes {
                        assert!(
                            !aabb_overlaps(acc.offset_px, acc.size_px, eye.offset_px, eye.size_px),
                            "{}: accessory {acc:?} overlaps an eye", skin.id,
                        );
                    }
                }
            }
        }
    }
}
