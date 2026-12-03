//! A match-only Barrett and its rounds, dealt in static info to every place.
use super::cowboy::Gun;
use super::dictionary::{Dictionary, PROFILE_SLOTS};
use super::game_data::{GameData, GameDataError};
use super::maps::{self, MapMode, MatchMap};
use super::match_msgs::static_info::{FULL_CONDITION, MatchItem, MatchKit, MatchProfile};
use super::twist::STORE_LIVES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Arms {
    rifle: u16,
    pub(super) ammo: u16,
    rounds: u16,
}

impl Arms {
    fn of(dictionary: &Dictionary) -> Result<Option<Self>, String> {
        let name = "barrett_instagib";
        if dictionary.item_named(name).is_none() {
            return Ok(None);
        }
        let gun = Gun::of(dictionary, name, &[(7, 8)])?;
        if dictionary
            .item_named("ammo_instagib")
            .map(|item| item.dict_id)
            != Some(gun.ammo)
        {
            return Err("the Barrett requires its Instagib rounds".into());
        }
        Ok(Some(Self {
            rifle: gun.gun,
            ammo: gun.ammo,
            rounds: gun.rounds(3),
        }))
    }

    fn shared() -> Option<Self> {
        static ARMS: std::sync::OnceLock<Option<Arms>> = std::sync::OnceLock::new();
        *ARMS.get_or_init(|| Self::of(Dictionary::shared()).expect("checked Instagib content"))
    }

    /// Resolve the card to its own native project. All ordinary FFA matches
    /// and their recordings continue to use the original map's object table.
    pub(super) fn for_match(map: MatchMap) -> Option<(MatchMap, Self)> {
        let layout = if map.map().instagib_of.is_some() {
            map
        } else {
            let paired = maps::all()
                .iter()
                .find(|layout| layout.instagib_of == Some(map.map().id))?;
            MatchMap::of(paired.id)?
        };
        Some((layout, Self::shared()?))
    }

    pub(super) fn arm(self, profile: &mut MatchProfile) {
        profile.items = vec![
            MatchItem {
                instance_id: 1,
                dict_id: self.rifle,
                condition_or_stack: FULL_CONDITION,
                ..MatchItem::default()
            },
            MatchItem {
                instance_id: 2,
                dict_id: self.ammo,
                condition_or_stack: u32::from(self.rounds) * STORE_LIVES,
                ..MatchItem::default()
            },
        ];
        let mut modifiers = [0.0; super::skills::MODIFIERS];
        modifiers[super::skills::slot_modifier::ARTEFACT_SLOTS] =
            artefact_carry::keeper::SPRINGS_PER_PLACE as f32;
        let artefact_power =
            super::skills::modifier_index("artefact_power").expect("artefact skill modifier");
        modifiers[artefact_power] =
            f32::from(artefact_carry::keeper::INSTAGIB | artefact_carry::keeper::COURIER);
        for kit in &mut profile.kits {
            let mut slots = [None; PROFILE_SLOTS];
            slots[7] = Some((0, 1));
            slots[8] = Some((1, self.rounds));
            *kit = MatchKit::new(
                kit.state,
                kit.id,
                std::mem::take(&mut kit.name),
                slots,
                modifiers,
            );
        }
    }
}

pub fn check(data: &GameData) -> Result<(), GameDataError> {
    let fail = |why: String| GameDataError(format!("{}: Instagib: {why}", data.origin));
    let arms = Arms::of(Dictionary::shared()).map_err(fail)?;
    let count =
        artefact_carry::keeper::SPRINGS_PER_PLACE * usize::from(artefact_carry::keeper::POOL);
    let mut paired = std::collections::HashSet::new();
    for layout in maps::all() {
        let Some(base_id) = layout.instagib_of else {
            continue;
        };
        let base = maps::map_mode(base_id).filter(|map| {
            map.is_playable() && map.mode == maps::GameMode::FreeForAll && map.instagib_of.is_none()
        });
        if base.is_none() || !paired.insert(base_id) {
            return Err(fail(format!(
                "{} must pair with one ordinary FFA map",
                layout.config
            )));
        }
        if arms.is_none() || !layout.is_playable() || !has_springs(layout, count) {
            return Err(fail(format!(
                "{} needs the Barrett and {count} reserved Springs",
                layout.config
            )));
        }
    }
    Ok(())
}

fn has_springs(layout: &MapMode, count: usize) -> bool {
    use srp_validate::world::Artefact;
    layout
        .world_objects
        .anomalies
        .iter()
        .filter_map(|a| a.artefacts)
        .any(|pool| {
            pool.containers == 0
                && pool
                    .artefacts
                    .iter()
                    .filter(|item| item.core == Artefact::Spring)
                    .count()
                    >= count
        })
}

#[cfg(test)]
mod tests {
    use super::super::faces::Face;
    use super::super::match_msgs::static_info::NO_PROTECTION;
    use super::*;

    #[test]
    fn different_kits_get_identical_arms_and_skills() {
        let mut profile = MatchProfile {
            name: "player".into(),
            clan_tag: String::new(),
            team: 0,
            squad: 0,
            protection: NO_PROTECTION,
            face: Face::DEFAULT,
            items: vec![MatchItem::default()],
            kits: vec![MatchKit::empty(1, "first"), MatchKit::empty(2, "second")],
            notice: crate::v026g::match_msgs::static_info::Notice::Skipped,
        };
        profile.kits[1].slots[0] = Some((0, 1));
        profile.kits[1].modifiers[3] = 0.5;
        let arms = Arms {
            rifle: 4800,
            ammo: 4801,
            rounds: 30,
        };
        arms.arm(&mut profile);
        assert_eq!(profile.items.len(), 2);
        assert_eq!(profile.kits[0].slots, profile.kits[1].slots);
        assert_eq!(profile.kits[0].modifiers, profile.kits[1].modifiers);
        let kit = &profile.kits[1];
        assert_eq!(kit.slots.iter().flatten().count(), 2);
        assert_eq!(kit.slots[7], Some((0, 1)));
        assert_eq!(kit.slots[8], Some((1, 30)));
        assert_eq!(kit.modifiers[3], 0.0);
        assert_eq!(
            kit.modifiers[super::super::skills::slot_modifier::ARTEFACT_SLOTS],
            4.0
        );
        assert_eq!(profile.items[1].condition_or_stack, 30 * STORE_LIVES);
    }
}
