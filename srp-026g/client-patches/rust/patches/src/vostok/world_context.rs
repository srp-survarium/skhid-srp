//! Native rule objects become owned match parameters before bytes are parsed.
use super::world::read;
use crate::raw;
use crate::world_check::{Match, Rule};
use srp_validate::mode;

/// `arms_race`: the options name Arms Race (patch 142's ladder entry): the rule of type 7 is then
/// patch 279's (mode 20), told apart from Catch the Artifact's by the options alone.
pub(super) fn from_client(client: raw::NetworkClient, freeze_tag: bool, arms_race: bool) -> Option<Match> {
    // SAFETY: WorldLoad owns this synchronous load boundary. The match core
    // and its rule vector remain alive and unmodified until it returns.
    unsafe { from_core(client.pvp_match()?.core(), freeze_tag, arms_race) }
}

/// The same of the match whose world `core` is: where a world is read with no network client at hand (a replay's key
/// frame, `world_load.read`).
///
/// # Safety
/// `core` is a live match's world, on its own thread.
pub(super) unsafe fn from_core(core: raw::CoreWorld, freeze_tag: bool, arms_race: bool) -> Option<Match> {
    // SAFETY: the caller's: the rule vector is alive and unmodified while the world is read.
    unsafe {
        let begin = core.rules_begin()?;
        let count = core.rules_end()?.index_from(begin)?;
        if count > 64 { return None; }
        let mut rules = [Rule::Other; 64];
        for (index, target) in rules.iter_mut().take(count).enumerate() {
            let rule = begin.at(index).rule()?;
            let vtable = read(rule.vtable());
            *target = match vtable {
                raw::image::GATHER_RULE_VTABLE | raw::image::GATHER_CLIENT_RULE_VTABLE =>
                    Rule::Mode { game_mode: mode::BATTERIES, batteries: batteries(rule)? },
                raw::image::VI_SPAWN_RULE_VTABLE | raw::image::VI_SPAWN_CLIENT_RULE_VTABLE =>
                    Rule::Mode { game_mode: mode::TIMED_BATTERIES, batteries: batteries(rule)? },
                raw::image::TDM_RULE_VTABLE | raw::image::TDM_CLIENT_RULE_VTABLE =>
                    Rule::Mode { game_mode: mode::TEAM_DEATHMATCH, batteries: 0 },
                raw::image::RESPAWN_RULE_VTABLE | raw::image::RESPAWN_CLIENT_RULE_VTABLE => {
                    let team_2 = read(rule.respawn2());
                    let points = read(rule.respawn0()).checked_add(read(rule.respawn1()))?
                        .checked_add(team_2)? as usize;
                    Rule::Respawn { points, team_2: team_2 as usize }
                }
                // Research owns native rule type 5. Reading the base type
                // avoids a fixed address for its relocated arena vtable.
                _ if read(rule.rule_type()) == 5 => Rule::Mode { game_mode: mode::RESEARCH, batteries: 0 },
                // Artifact Hunt (patch 171) makes its rule of native type 6.
                _ if read(rule.rule_type()) == super::artefact_hunt::RULE_TYPE =>
                    Rule::Mode { game_mode: mode::ARTEFACT_HUNT, batteries: 0 },
                // Catch the Battery (patch 270) makes its rule of native type 7:
                // a gather rule object, its batteries the same vector.
                _ if read(rule.rule_type()) == super::catch_battery::RULE_TYPE => match arms_race {
                    // Arms Race (patch 279) shares the class: one battery a place.
                    true => Rule::Mode { game_mode: mode::ARMS_RACE, batteries: batteries_up_to(rule, srp_validate::arms_race_rule::PLACES)? },
                    false => Rule::Mode { game_mode: mode::CATCH_THE_BATTERY, batteries: batteries(rule)? },
                },
                _ => Rule::Other,
            };
        }
        Match::of(rules.into_iter().take(count).chain(freeze_tag.then_some(Rule::Mode { game_mode: mode::FREEZE_TAG, batteries: 0 })))
    }
}

/// # Safety
/// `rule` is a live gather/vi_spawn rule, identified by its concrete vtable,
/// or patch 270's (a gather rule object), by its type.
unsafe fn batteries(rule: raw::MatchRule) -> Option<usize> {
    // SAFETY: as the caller's.
    unsafe { batteries_up_to(rule, 16) }
}

/// [`batteries`] with at most `most` of them (Arms Race's one a place).
///
/// # Safety
/// As [`batteries`].
unsafe fn batteries_up_to(rule: raw::MatchRule, most: usize) -> Option<usize> {
    // SAFETY: the caller proved the concrete layout. Read vector bounds
    // without following any battery pointer.
    let (begin, end) = unsafe { (rule.batteries_begin() as usize, rule.batteries_end() as usize) };
    let bytes = end.checked_sub(begin)?;
    (bytes.is_multiple_of(4) && bytes / 4 <= most).then_some(bytes / 4)
}
