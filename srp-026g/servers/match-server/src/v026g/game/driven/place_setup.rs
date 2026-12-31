//! What the bots are told of one place before the match begins, or as a new bot's place is added to it ([`PlaceSetup`]), and
//! how a place's profile is read for it: the worlds' later word on a place is read by the same ([`Game::observe_stock`]). This
//! is what is kept by place, for a bot or a human and whether a bot is in it or not; what a bot itself holds of its profile it
//! takes as it is armed (`Bot::arm_issued`).

use session::v026g::pvb::MatchBots;
use survarium::v026g::bot_skills::KitSpeeds;
use survarium::v026g::loadouts::{BotRole, bot_profile};
use survarium::v026g::maps::Sides;
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::*;
use crate::v026g::bots::guns::first_kit;
use crate::v026g::bots::kin::SpeedBonuses;
use crate::v026g::bots::live_grenades::{Player, Throws};
use crate::v026g::bots::reflex::{EnemyShot, WeaponKind};
use crate::v026g::bots::zone_cost::ZoneArmour;

/// What the bots are told of one place to keep by place, all read from its profile.
pub(super) struct PlaceSetup {
    /// The kit its first life is in: what it is taken for until a world names the kit in use.
    kit: u8,
    weapon: Option<WeaponKind>,
    /// [FT1] Its weapon 1 and its ammunition, until a world shows the hands'.
    enemy_shot: Option<EnemyShot>,
    shot_reach: Option<f32>,
    throws: Throws,
    /// [crossing prewarm] Every kit's armour, in order: the crossings a bot can ask all match are made at map load.
    kit_armours: Vec<ZoneArmour>,
    speed_bonuses: SpeedBonuses,
    quiet_steps: f32,
    /// The body's speed by the first kit's skills and weight, until a world shows a life's own.
    speed_level: Option<f32>,
    /// [A331] The first kit's computed speed factor for each weapon in hands (and empty hands).
    speeds: Option<KitSpeeds>,
}

impl PlaceSetup {
    /// Of the place of `profile`; `driven`: one of the server's.
    pub(super) fn of(profile: &MatchProfile, driven: bool) -> Self {
        let kit = start_kit(profile);
        Self {
            kit: kit as u8,
            weapon: weapon_of(profile, true),
            enemy_shot: EnemyShot::of_profile(profile, kit, 7),
            shot_reach: shot_reach_of(profile),
            throws: Throws::of_profile(profile, Player::of(driven), true),
            kit_armours: (0..profile.kits.len()).map(|kit| zone_armour_of(profile, kit)).collect(),
            speed_bonuses: kit_speed_bonuses(profile, kit),
            quiet_steps: kit_quiet_steps(profile, kit),
            speed_level: survarium::v026g::bot_skills::profile_movement_level(profile, kit),
            speeds: survarium::v026g::bot_skills::profile_kit_speeds(profile, kit),
        }
    }
}

impl Walkers {
    /// Tells the bots of `place` as `setup` has it. Gives what they were told, for its row of [`Walkers::told`].
    pub(super) fn tell(&mut self, place: usize, setup: PlaceSetup) -> PlaceTold {
        let PlaceSetup {
            kit,
            weapon,
            enemy_shot,
            shot_reach,
            throws,
            kit_armours,
            speed_bonuses,
            quiet_steps,
            speed_level,
            speeds,
        } = setup;
        self.bots.set_weapon(place, weapon);
        self.bots.set_enemy_shot_of(place, enemy_shot);
        self.bots.set_shot_reach_of(place, shot_reach);
        self.bots.set_throws(place, throws);
        self.bots.set_kit_armours(place, kit_armours);
        self.bots.set_speed_bonuses(place, speed_bonuses);
        self.bots.set_quiet_steps(place, quiet_steps);
        self.bots.set_speed_level(place, speed_level);
        if let Some(speeds) = &speeds {
            self.bots.set_speed_candidates(place, speeds.candidates());
            self.bots.set_none_speed_level(place, Some(speeds.none));
        }
        PlaceTold {
            speed_kit: speeds.map(|_| SpeedKit { kit, hands_slot: None, rung: None }),
            armour_kit: kit,
            held_weapon: (kit, 7, None),
            picked: None,
            rung: None,
        }
    }
}

/// [crossing prewarm] The armours of the bots `formed` may get, its server's `bots`: every role's kits as the match arms
/// them, by side. For a match that starts without one, so that its map's load makes their crossings.
pub(super) fn coming_armours(formed: &Formed, bots: MatchBots, shape: Sides) -> Vec<(Side, ZoneArmour)> {
    let teams: &[u8] = match shape {
        Sides::Teams => &[0, 1],
        Sides::Own => &[0],
    };
    let mut armours = Vec::new();
    for &team in teams {
        // A team byte of the two, so a side of the match.
        let Ok(side) = Side::of(shape, 0, team) else { continue };
        for role in BotRole::ALL {
            let mut profile = bot_profile(1, team, role, bots.equipment);
            formed.equipment.arm(formed.played, &mut profile);
            armours.extend((0..profile.kits.len()).map(|kit| (side, zone_armour_of(&profile, kit))));
        }
    }
    armours
}

/// The kit a place starts the match in ([`first_kit`]); its first for a profile with none loaded, whose place has no body.
pub(super) fn start_kit(profile: &MatchProfile) -> usize {
    first_kit(profile).unwrap_or(0)
}

/// A place's weapon 1 kind from its profile: a bot's by its role, but the
/// rusher's, whose weapon is whatever kit it wears
/// (`loadouts::RusherKit`: an SMG or the SPAS-12), and a player's, by the
/// item in slot 7 (its dictionary category and kind). With `by_data`
/// (`FireTuning::weapon_class_by_data`) every place's is the kind of the item
/// in slot 7 of the kit it starts in by the game data's class and sights, a bot's too: it is
/// the kind the other bots take it for (its own follows the weapon it holds).
pub(super) fn weapon_of(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    by_data: bool,
) -> Option<WeaponKind> {
    held_kind(profile, start_kit(profile), 7, by_data)
}

/// [Gap 6] [`weapon_of`] for the weapon in kit slot `slot` of kit `kit` (the world's kit in use and hands slot): a bot of
/// a role but the rusher's keeps its role's kind without `by_data`, as at the start.
pub(super) fn held_kind(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
    slot: usize,
    by_data: bool,
) -> Option<WeaponKind> {
    use survarium::v026g::loadouts::BotRole;
    let role = survarium::v026g::loadouts::bot_role_of(profile);
    if let Some(role) = role.filter(|role| *role != BotRole::Rusher && !by_data) {
        return WeaponKind::of_role(role.name());
    }
    weapon_in(profile, kit, slot, by_data)
        .or_else(|| role.and_then(|role| WeaponKind::of_role(role.name())))
}

/// The kind of the item in slot `slot` of the profile's kit `kit`.
pub(super) fn weapon_in(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
    slot: usize,
    by_data: bool,
) -> Option<WeaponKind> {
    let kit = profile.kits.get(kit)?;
    let (index, _) = (*kit.slots.get(slot)?)?;
    let item = profile.items.get(usize::from(index))?;
    if by_data {
        let weapon = survarium::v026g::weapons::weapon(item.dict_id)?;
        return Some(WeaponKind::of_weapon(weapon));
    }
    let kind = survarium::v026g::item_params::item_params(item.dict_id)?.kind;
    let category = survarium::v026g::dictionary::Dictionary::shared()
        .item(item.dict_id)?
        .category;
    if WeaponKind::by_fallback(kind, category) {
        log::info!(
            "weapon type {kind} (category {category}) is none the bots know: its band is its category's"
        );
    }
    WeaponKind::of_item(kind, category)
}

/// How far a shot of a place's weapon 1 (the item in slot 7 of the kit it
/// starts in) is heard, metres: the game's sound data per weapon config
/// ([`crate::v026g::bots::shot_reach`]); None where the item is not in the
/// table.
pub(super) fn shot_reach_of(profile: &survarium::v026g::match_msgs::static_info::MatchProfile) -> Option<f32> {
    shot_reach_in(profile, start_kit(profile), 7)
}

/// [Gap 6] [`shot_reach_of`] for the weapon in kit slot `slot` of kit `kit`.
pub(super) fn shot_reach_in(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
    slot: usize,
) -> Option<f32> {
    let kit = profile.kits.get(kit)?;
    let (index, _) = (*kit.slots.get(slot)?)?;
    let item = profile.items.get(usize::from(index))?;
    crate::v026g::bots::shot_reach::reach_of_item(survarium::v026g::dictionary::Dictionary::shared(), item.dict_id)
}

/// What a bot wears against a zone's hits (F2, `zone_cost.rs`): the armour among the items of its kit `kit` and that
/// kit's modifiers (`ZoneArmour::of_kit`), as `HazardTuning::zone_pools` reads it.
pub(crate) fn zone_armour_of(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
) -> crate::v026g::bots::zone_cost::ZoneArmour {
    crate::v026g::bots::zone_cost::ZoneArmour::of_profile(profile, kit)
}

/// Per-place rev 76-78 movement bonuses (`aim_sum`, `crouch_speed`, `backpedal_speed`) of `profile`'s `kit`.
pub(super) fn kit_speed_bonuses(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
) -> crate::v026g::bots::kin::SpeedBonuses {
    let Some(entry) = profile.kits.get(kit) else {
        return crate::v026g::bots::kin::SpeedBonuses::default();
    };
    let aim_skill = survarium::v026g::skills::modifier_index("movement_speed_when_aiming")
        .map_or(0.0, |idx| entry.modifiers[idx]);
    let mut bonuses = crate::v026g::bots::kin::SpeedBonuses {
        aim_sum: aim_skill,
        crouch_speed: 0.0,
        backpedal_speed: 0.0,
    };
    for &(index, _) in entry.slots.iter().flatten() {
        let Some(item) = profile.items.get(usize::from(index)) else {
            continue;
        };
        if survarium::v026g::weapons::weapon(item.dict_id).is_some() {
            continue;
        }
        bonuses.aim_sum += survarium::v026g::bot_skills::item_added(
            item.dict_id,
            &item.modifications,
            "movement_speed_when_aiming_modifier",
        );
        bonuses.crouch_speed += survarium::v026g::bot_skills::item_added(
            item.dict_id,
            &item.modifications,
            "srp_crouch_speed_modifier",
        );
        bonuses.backpedal_speed += survarium::v026g::bot_skills::item_added(
            item.dict_id,
            &item.modifications,
            "srp_backpedal_speed_modifier",
        );
    }
    let set = kit_set_lines(&entry.modifiers);
    bonuses.crouch_speed += set.get(srp_modifier_kinds::SrpModifier::CrouchSpeed);
    bonuses.backpedal_speed += set.get(srp_modifier_kinds::SrpModifier::BackpedalSpeed);
    bonuses
}

/// The srp modifiers of the whole armour set a kit's block carries (its modifier 37, as srp packed
/// it for the game: `survarium::v026g::armour_sets`); none for a kit in no whole set.
fn kit_set_lines(modifiers: &[f32]) -> srp_modifier_kinds::SetLines {
    modifiers
        .get(srp_modifier_kinds::SET_MODIFIER)
        .and_then(|&packed| srp_modifier_kinds::SetLines::parse(packed).ok())
        .unwrap_or_default()
}

/// Active kit's `srp_quiet_steps_modifier` (`#2937`, mods `1412..1414`, and a whole set's: the Nomad's), clamped `0.0..=0.5`.
pub(super) fn kit_quiet_steps(
    profile: &survarium::v026g::match_msgs::static_info::MatchProfile,
    kit: usize,
) -> f32 {
    let Some(entry) = profile.kits.get(kit) else {
        return 0.0;
    };
    let sum: f32 = entry
        .slots
        .iter()
        .flatten()
        .filter_map(|&(index, _)| profile.items.get(usize::from(index)))
        .map(|item| {
            survarium::v026g::bot_skills::item_added(
                item.dict_id,
                &item.modifications,
                "srp_quiet_steps_modifier",
            )
        })
        .sum::<f32>()
        + kit_set_lines(&entry.modifiers).get(srp_modifier_kinds::SrpModifier::QuietSteps);
    if sum.is_finite() { sum.clamp(0.0, 0.5) } else { 0.0 }
}
