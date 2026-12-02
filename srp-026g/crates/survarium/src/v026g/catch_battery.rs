//! Catch the Battery (mode 19, `docs/notes/catch-the-battery.md`): a free-for-all around the
//! battery modes' battery, whoever first held one for the map's `seconds_to_win` in all wins.
//!
//! The rule is the crate `catch_battery_rule`'s, the one definition of its state and its bytes for
//! the game, the world check and srp. Here: what srp reads of it. A config's parameters, parsed once
//! ([`params_of_mode`], `maps::MapMode::catch_battery`); the rule's state in a trusted snapshot
//! ([`read_back`], `snapshot::Rules::catch_the_battery`), on which the end, the winners, the ranking
//! and the results are built; and the ranking of a mode of each for himself ([`SoloRank`]).

use std::cmp::{Ordering, Reverse};

use binary_config_parser::tree::{ConfigError, ConfigValue};
pub use catch_battery_rule::{HeldMs, Limits, Params, Rule, Spawners};

/// The rule's resource class (`docs/notes/catch-the-battery.md`, "The exe"): its cook is a copy of
/// the gather rule's with three slots of the patch's.
pub const RULE_CLASS: u16 = 482;

/// The rule classes a Catch the Battery config loads (`mode.rules`), in its world's order: the
/// timelimit (93), the respawn rule (91), the rule ([`RULE_CLASS`]), the kd stats (94). The one
/// place the server keeps them ([`super::maps::RuleMode::rule_classes`]); the configs' are
/// `scripts/mode-maps/make.py`'s `CTB_RULES`, and the server refuses data whose differ.
pub const RULE_CLASSES: &[u16] = &[93, 91, RULE_CLASS, 94];

/// Free for all's spawn history (exe patch 142), which the respawn rule writes before the rule in
/// mode 19 too: the respawn rule's points end this many bytes before the rule.
pub const SPAWN_HISTORY_LEN: usize = srp_validate::world::SpawnHistory::LEN;

/// A Catch the Battery config's `mode.parameters`, as its cook parses them (a config it cannot
/// parse stops the game, and the server's data). Its spawners too ([`spawners_of_mode`]), which
/// the server only checks: it puts no battery.
pub fn params_of_mode(mode: &ConfigValue) -> Result<Params, ConfigError> {
    spawners_of_mode(mode)?;
    let parameters = mode.req("parameters")?;
    let int = |key: &str| -> Result<u32, ConfigError> {
        parameters
            .req(key)?
            .as_i32()
            .and_then(|value| u32::try_from(value).ok())
            .ok_or_else(|| ConfigError(format!("`parameters.{key}` is no count")))
    };
    let raw = catch_battery_rule::RawParams {
        seconds_to_win: int("seconds_to_win")?,
        victory_items_count: int("victory_items_count")?,
        players_per_battery: int("players_per_battery")?,
        return_after_s: int("return_after_s")?,
    };
    Params::new(raw).map_err(|why| ConfigError(format!("Catch the Battery's parameters {raw:?}: {why:?}")))
}

/// Where a config's batteries appear, as its cook reads it: `mode.catch_battery.spawners[]
/// {position, rotation}` (the level's battery search spawners); none without `catch_battery`
/// (Free for all's points).
pub fn spawners_of_mode(mode: &ConfigValue) -> Result<Option<Spawners>, ConfigError> {
    let Some(catch) = mode.get("catch_battery") else { return Ok(None) };
    let raw = catch
        .req("spawners")?
        .children()
        .into_iter()
        .map(|spawner| {
            Ok(catch_battery_rule::RawSpawner {
                position: spawner.float3_at("position")?,
                rotation: spawner.float3_at("rotation")?,
            })
        })
        .collect::<Result<Vec<_>, ConfigError>>()?;
    Spawners::parse(&raw)
        .map(Some)
        .map_err(|why| ConfigError(format!("Catch the Battery's `catch_battery.spawners`: {why:?}")))
}

/// The score marks a whole win counts (12 at 120 s): the most event 20 a place counts in a match
/// (a mark each [`catch_battery_rule::MARK_MS`] held, none past the goal).
pub const fn marks(limits: Limits) -> u32 {
    limits.target().ms() / catch_battery_rule::MARK_MS
}

/// The limits a trusted snapshot's rule is read with where the map's are not at hand: the widest a
/// config can give. The world check holds every world to its map's own; the server checks the held
/// times against them where it has the map ([`plausible`]).
fn widest() -> Limits {
    Limits::new(3600, catch_battery_rule::MAX_BATTERIES as u32).expect("an hour and the most batteries")
}

/// The rule's state from a rules section's bytes between the timelimit and the kd stats
/// (`middle`), read from its end ([`Rule::read_back`]): where the respawn rule's points end (Free
/// for all's spawn history lies between them and the rule), the spawn history's bytes, and the
/// rule; `None` when they do not read.
pub fn read_back(middle: &[u8]) -> Option<(usize, &[u8], Rule)> {
    let read = Rule::read_back(widest(), middle).ok()?;
    let points_end = read.at.checked_sub(SPAWN_HISTORY_LEN)?;
    Some((points_end, &middle[points_end..read.at], read.rule))
}

/// Whether a rule could have come from play `played_ms` long on a map of `params`: no more
/// batteries in play than the map has, no place held longer than the match was played, nor than
/// the goal (the rule counts no further).
pub fn plausible(rule: &Rule, played_ms: u32, params: Params) -> Result<(), String> {
    let limits = params.limits();
    if rule.batteries() > limits.batteries() {
        return Err(format!("{} batteries in play of {}", rule.batteries(), limits.batteries()));
    }
    match rule
        .held_all()
        .iter()
        .enumerate()
        .find(|(_, held)| held.ms() > played_ms || **held > limits.target())
    {
        Some((place, held)) => Err(format!(
            "place {place} held {} ms after {played_ms} ms of a {} ms goal",
            held.ms(),
            limits.target().ms()
        )),
        None => Ok(()),
    }
}

/// The winners' held time: the longest anyone of `held` has, the winners all who have it (equal
/// times share the win); `None` when nobody held a battery for a step.
pub fn top_held(held: impl IntoIterator<Item = HeldMs>) -> Option<HeldMs> {
    held.into_iter().max().filter(|&most| most != HeldMs::ZERO)
}

/// What a place ranks by in a match of each place for himself
/// ([`super::maps::Sides::Own`]): its held time (Catch the Battery's; a free-for-all's is none),
/// then kills, score, fewer deaths, the roster place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoloRank {
    pub held: HeldMs,
    pub kills: u32,
    pub score: u32,
    pub deaths: u32,
    pub place: u32,
}

impl SoloRank {
    /// The ranking's order: the first ahead.
    pub fn order(&self, other: &Self) -> Ordering {
        let key = |rank: &Self| {
            (Reverse(rank.held), Reverse(rank.kills), Reverse(rank.score), rank.deaths, rank.place)
        };
        key(self).cmp(&key(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A held time of whole seconds (the crate makes no other outside a rule).
    fn held(seconds: u32) -> HeldMs {
        Limits::new(seconds, 1).map_or(HeldMs::ZERO, Limits::target)
    }

    #[test]
    fn the_longest_hold_wins_and_equal_times_share() {
        assert_eq!(top_held([held(0), held(40), held(120), held(120)]), Some(held(120)));
        assert_eq!(top_held([held(0), held(0)]), None);
        assert_eq!(top_held([]), None);
        assert_eq!(marks(Limits::new(120, 3).unwrap()), 12);
    }

    #[test]
    fn held_time_ranks_before_kills() {
        let rank = |seconds, kills, score, deaths, place| SoloRank {
            held: held(seconds),
            kills,
            score,
            deaths,
            place,
        };
        let mut rows = [
            rank(0, 9, 90, 0, 0),
            rank(5, 1, 10, 3, 1),
            rank(5, 1, 10, 2, 2),
            rank(5, 2, 0, 9, 3),
        ];
        rows.sort_by(SoloRank::order);
        assert_eq!(rows.map(|row| row.place), [3, 2, 1, 0]);
    }
}
