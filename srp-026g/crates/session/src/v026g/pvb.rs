//! "Player vs Bots": the settings of the mode that more than one server
//! reads (the lobby, the match server, the rewards). The mode itself is the
//! lobby's (`lobby_server::v026g::pvb`, which documents every setting).
//!
//! - `SRP_PVB` (default on): whether the mode is offered at all;
//! - `SRP_PVB_MAX_MATCHES` (default 5, 1 to 20): the most matches against
//!   the server's bots at once; the match server keeps that many bots'
//!   maps in memory at most when the mode is on;
//! - `SRP_PVB_PAY` (default 0.35, 0 to 1): what a match against bots pays
//!   of a match's silver and experience; and only a match that came to its
//!   own end with its player in it pays at all
//!   (`super::rewards::Reward::forfeited`);
//! - `SRP_PVB_FINISH_SILVER` (default 20000, 0 to 100000): flat silver paid
//!   for finishing a qualifying PvB match;
//! - `SRP_PVB_MIN_ACTIONS` (default 8, 0 to 1000; 0 disables): minimum
//!   `kills + assists + 2 * batteries` required in PvB for finish silver,
//!   floor top-up, and loot drops over the whole of play (a late joiner
//!   needs its share of play's, rounded up);
//! - `SRP_PVB_DROP_CHANCE` (default 1: every qualifying match drops, the owner 2026-12-03; 0 to 1): probability that a
//!   qualifying PvB match rolls the end-of-match drop table;
//! - `SRP_PVB_MAX_REWARD_LEVEL` (default 11, 1 to 15): the level cap of PvB
//!   reward multipliers (silver and experience);
//! - `SRP_PVB_DROP_LEVELS` (default `12:40,13:40,14:20`, the owner
//!   2026-12-12): the item levels a PvB drop and a drop card used on a PvB
//!   match's results are drawn among, by weight ([`DropLevels`]), in place
//!   of the drop table's row of the match level. `SRP_PVB_MAX_DROP_LEVEL`,
//!   the match-level cap it replaced, is read no more: set, it is a warning.

use std::collections::HashMap;
use std::sync::LazyLock;

use survarium::v026g::drops::{DropTable, ItemLevels};
use survarium::v026g::maps::{self, GameMode, MapId, MapMode};

use super::match_kind::PaidAs;

/// Each project belongs to exactly one group. Every member points directly
/// at the first project, including the first itself. No chains or cycles.
static PROJECTS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let mut projects = HashMap::new();
    for row in include_str!("bot-projects.tsv").lines() {
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        let source = row.split_once('\t').map_or(row, |(first, _)| first);
        for project in row.split('\t') {
            assert!(!project.is_empty(), "empty bot project in {row}");
            let previous = projects.insert(project, source);
            assert!(previous.is_none(), "repeated bot project {project}");
        }
    }
    projects
});

/// Resolve only bot assets. The game, room, ballot and match history all
/// retain the selected map. Unlisted projects used in local runs stand alone.
pub fn bot_project(map: &MapMode) -> &'static str {
    PROJECTS.get(map.project).copied().unwrap_or(map.project)
}

/// Modes offered to players with bots. The match server also checks its objective rules.
pub fn bots_play(mode: GameMode) -> bool {
    matches!(mode, GameMode::Batteries | GameMode::TeamDeathmatch | GameMode::Blackout)
}

/// Bot choices in dictionary order. Require a playable source on this level
/// in this mode too. Batteries and Blackout share project names and files.
pub static MAPS: LazyLock<Vec<MapId>> = LazyLock::new(|| {
    maps::playable()
        .filter(|map| bots_play(map.mode))
        .filter(|map| {
            PROJECTS.get(map.project).is_some_and(|&source| {
                maps::playable_in(map.mode).any(|other| other.level == map.level && other.project == source)
            })
        })
        .map(|map| map.id)
        .collect()
});

/// Player choices, retaining each weather and mode's actual dictionary entry.
pub fn offered_maps() -> impl Iterator<Item = &'static MapMode> {
    MAPS.iter().filter_map(|&id| maps::map_mode(id))
}

/// All source projects needed by the server and offline updater, once each.
pub fn bot_projects() -> Vec<&'static str> {
    let mut sources: Vec<_> = offered_maps().map(bot_project).collect();
    sources.sort_unstable();
    sources.dedup();
    sources
}

/// `SRP_PVB_MAX_MATCHES` when unset.
pub const DEFAULT_MAX_MATCHES: usize = 5;
/// Highest reward-table level for PvE when `SRP_PVB_MAX_REWARD_LEVEL` is unset.
pub const MAX_REWARD_LEVEL: u16 = 11;
/// `SRP_PVB_FINISH_SILVER` when unset: flat silver paid for finishing a
/// qualifying match against bots.
pub const DEFAULT_FINISH_SILVER: u32 = 20_000;
/// Highest `SRP_PVB_FINISH_SILVER` accepted.
pub const MOST_FINISH_SILVER: u32 = 100_000;
/// `SRP_PVB_MIN_ACTIONS` when unset: minimum `kills + assists + 2 * batteries`
/// required in PvB for finish silver, floor top-up, and drops.
pub const DEFAULT_MIN_ACTIONS: u32 = 8;
/// Highest `SRP_PVB_MIN_ACTIONS` accepted.
pub const MOST_MIN_ACTIONS: u32 = 1000;
/// `SRP_PVB_DROP_CHANCE` when unset: probability a qualifying PvB match rolls
/// the end-of-match drop table.
pub const DEFAULT_DROP_CHANCE: f64 = 1.0;
/// Highest level cap accepted by `SRP_PVB_MAX_REWARD_LEVEL`, and the highest
/// item level of [`DropLevels`].
pub const MOST_LEVEL: u16 = 15;

/// The item levels a drop against bots is drawn among, by weight (the index
/// is the item level, 0 to [`MOST_LEVEL`]): `SRP_PVB_DROP_LEVELS`. Some
/// weight is above 0, and they sum within a `u32`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropLevels([u32; MOST_LEVEL as usize + 1]);

impl DropLevels {
    /// `SRP_PVB_DROP_LEVELS` when unset: item levels 12, 13 and 14 at 40 %,
    /// 40 % and 20 %, never 15 (the owner, 2026-12-12: "increase bot rewards
    /// to lvl13 (so that they can rarely give lvl14, but not 15)", and 14
    /// more often than a drop table row's 10 %).
    pub const DEFAULT: Self = {
        let mut weights = [0; MOST_LEVEL as usize + 1];
        weights[12] = 40;
        weights[13] = 40;
        weights[14] = 20;
        Self(weights)
    };

    /// `level:weight` pairs separated by commas, e.g. `12:40,13:40,14:20`:
    /// levels 0 to [`MOST_LEVEL`], none twice.
    pub fn parse(value: &str) -> Result<Self, String> {
        let mut weights = [None; MOST_LEVEL as usize + 1];
        for pair in value.split(',').map(str::trim) {
            let (level, weight) = pair
                .split_once(':')
                .ok_or_else(|| format!("`{pair}` is no level:weight"))?;
            let level = level
                .trim()
                .parse::<usize>()
                .ok()
                .filter(|&level| level <= usize::from(MOST_LEVEL))
                .ok_or_else(|| format!("`{level}` is no level of 0 to {MOST_LEVEL}"))?;
            let weight = weight
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("`{weight}` is no weight"))?;
            if weights[level].replace(weight).is_some() {
                return Err(format!("level {level} is given twice"));
            }
        }
        let weights = weights.map(|weight| weight.unwrap_or(0));
        match weights
            .iter()
            .try_fold(0u32, |sum, &weight| sum.checked_add(weight))
        {
            Some(0) => Err("no level has a weight above 0".into()),
            Some(_) => Ok(Self(weights)),
            None => Err(format!("the weights sum past {}", u32::MAX)),
        }
    }

    /// The weights by item level, as a drop table's row has them.
    pub fn weights(&self) -> &[u32] {
        &self.0
    }
}

/// The item-level weights a match's drops are drawn by (the end-of-match
/// drop and a drop card used on its results screen): `pvb` against bots,
/// bounded so that a category with no item of the level drawn never gives
/// one above the highest weighted level (the owner: "not 15"); `table`'s row
/// of the match level otherwise, as the game rolls it.
pub fn drop_weights<'a>(
    table: &'a DropTable,
    match_level: u16,
    paid_as: PaidAs,
    pvb: &'a DropLevels,
) -> Option<ItemLevels<'a>> {
    match paid_as {
        PaidAs::WithBots => Some(ItemLevels::AtMost(pvb.weights())),
        PaidAs::Normal | PaidAs::PrivateRoom => table
            .row(u8::try_from(match_level).unwrap_or(u8::MAX))
            .map(ItemLevels::Row),
    }
}
/// `SRP_PVB_PAY` when unset: 0.35 (half until 2026-11-29: at the level-11
/// cap, experience about as at level 7 with half, silver a third more).
pub const DEFAULT_PAY: f64 = 0.35;
/// The most `SRP_PVB_MAX_MATCHES` may be.
pub const MOST_MATCHES: usize = 20;

/// `SRP_PVB` when unset or empty: on, so that a deployment that loses the
/// variable keeps the mode the release was benched with.
pub const DEFAULT_ENABLED: bool = true;

/// `SRP_PVB`: `on`/`off` (and 1/0, true/false, yes/no); unset or empty is
/// [`DEFAULT_ENABLED`]; anything else is an error in the log and off.
pub fn enabled_from(value: Option<&str>) -> bool {
    match value
        .map(|value| value.trim().to_ascii_lowercase())
        .as_deref()
    {
        None | Some("") => DEFAULT_ENABLED,
        Some("on" | "1" | "true" | "yes") => true,
        Some("off" | "0" | "false" | "no") => false,
        Some(other) => {
            log::error!("SRP_PVB is `{other}`; it must be on or off. Using off");
            false
        }
    }
}
/// `SRP_PVB_MAX_MATCHES`: 1 to [`MOST_MATCHES`].
pub fn max_matches_from(value: Option<&str>) -> usize {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_MAX_MATCHES;
    };
    match value.parse::<usize>() {
        Ok(count) if (1..=MOST_MATCHES).contains(&count) => count,
        _ => {
            log::error!(
                "SRP_PVB_MAX_MATCHES is `{value}`; it must be 1 to {MOST_MATCHES}. Using \
                 {DEFAULT_MAX_MATCHES}"
            );
            DEFAULT_MAX_MATCHES
        }
    }
}

/// `SRP_PVB_PAY`: 0 to 1.
pub fn pay_from(value: Option<&str>) -> f64 {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_PAY;
    };
    match value.parse::<f64>() {
        Ok(pay) if pay.is_finite() && (0.0..=1.0).contains(&pay) => pay,
        _ => {
            log::error!("SRP_PVB_PAY is `{value}`; it must be 0 to 1. Using {DEFAULT_PAY}");
            DEFAULT_PAY
        }
    }
}

/// `SRP_PVB_FINISH_SILVER`: 0 to [`MOST_FINISH_SILVER`].
pub fn finish_silver_from(value: Option<&str>) -> u32 {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_FINISH_SILVER;
    };
    match value.parse::<u32>() {
        Ok(silver) if silver <= MOST_FINISH_SILVER => silver,
        _ => {
            log::error!(
                "SRP_PVB_FINISH_SILVER is `{value}`; it must be 0 to {MOST_FINISH_SILVER}. \
                 Using {DEFAULT_FINISH_SILVER}"
            );
            DEFAULT_FINISH_SILVER
        }
    }
}

/// `SRP_PVB_MIN_ACTIONS`: 0 to [`MOST_MIN_ACTIONS`] (0 disables).
pub fn min_actions_from(value: Option<&str>) -> u32 {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_MIN_ACTIONS;
    };
    match value.parse::<u32>() {
        Ok(actions) if actions <= MOST_MIN_ACTIONS => actions,
        _ => {
            log::error!(
                "SRP_PVB_MIN_ACTIONS is `{value}`; it must be 0 to {MOST_MIN_ACTIONS}. \
                 Using {DEFAULT_MIN_ACTIONS}"
            );
            DEFAULT_MIN_ACTIONS
        }
    }
}

/// `SRP_PVB_DROP_CHANCE`: 0 to 1.
pub fn drop_chance_from(value: Option<&str>) -> f64 {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DEFAULT_DROP_CHANCE;
    };
    match value.parse::<f64>() {
        Ok(chance) if chance.is_finite() && (0.0..=1.0).contains(&chance) => chance,
        _ => {
            log::error!(
                "SRP_PVB_DROP_CHANCE is `{value}`; it must be 0 to 1. Using {DEFAULT_DROP_CHANCE}"
            );
            DEFAULT_DROP_CHANCE
        }
    }
}

fn level_cap_from(name: &str, value: Option<&str>, default: u16) -> u16 {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return default;
    };
    match value.parse::<u16>() {
        Ok(level) if (1..=MOST_LEVEL).contains(&level) => level,
        _ => {
            log::error!("{name} is `{value}`; it must be 1 to {MOST_LEVEL}. Using {default}");
            default
        }
    }
}

/// `SRP_PVB_MAX_REWARD_LEVEL`: 1 to [`MOST_LEVEL`].
pub fn max_reward_level_from(value: Option<&str>) -> u16 {
    level_cap_from("SRP_PVB_MAX_REWARD_LEVEL", value, MAX_REWARD_LEVEL)
}

/// `SRP_PVB_DROP_LEVELS` ([`DropLevels::parse`]); unset or empty is
/// [`DropLevels::DEFAULT`], and so is a bad value, with an error in the log.
pub fn drop_levels_from(value: Option<&str>) -> DropLevels {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return DropLevels::DEFAULT;
    };
    DropLevels::parse(value).unwrap_or_else(|why| {
        log::error!("SRP_PVB_DROP_LEVELS is `{value}`: {why}. Using 12:40,13:40,14:20");
        DropLevels::DEFAULT
    })
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// [`enabled_from`] of the environment (on when unset: [`DEFAULT_ENABLED`]).
pub fn enabled() -> bool {
    enabled_from(var("SRP_PVB").as_deref())
}

/// [`max_matches_from`] of the environment.
pub fn max_matches() -> usize {
    max_matches_from(var("SRP_PVB_MAX_MATCHES").as_deref())
}

/// [`pay_from`] of the environment, read once.
pub fn pay() -> f64 {
    static PAY: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *PAY.get_or_init(|| pay_from(var("SRP_PVB_PAY").as_deref()))
}

/// [`finish_silver_from`] of the environment, read once.
pub fn finish_silver() -> u32 {
    static VALUE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| finish_silver_from(var("SRP_PVB_FINISH_SILVER").as_deref()))
}

/// [`min_actions_from`] of the environment, read once.
pub fn min_actions() -> u32 {
    static VALUE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| min_actions_from(var("SRP_PVB_MIN_ACTIONS").as_deref()))
}

/// [`drop_chance_from`] of the environment, read once.
pub fn drop_chance() -> f64 {
    static VALUE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| drop_chance_from(var("SRP_PVB_DROP_CHANCE").as_deref()))
}

/// [`max_reward_level_from`] of the environment, read once.
pub fn max_reward_level() -> u16 {
    static VALUE: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| max_reward_level_from(var("SRP_PVB_MAX_REWARD_LEVEL").as_deref()))
}

/// [`drop_levels_from`] of the environment, read once.
pub fn drop_levels() -> DropLevels {
    static VALUE: std::sync::OnceLock<DropLevels> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        if var("SRP_PVB_MAX_DROP_LEVEL").is_some() {
            log::warn!(
                "SRP_PVB_MAX_DROP_LEVEL is read no more: SRP_PVB_DROP_LEVELS gives the levels"
            );
        }
        drop_levels_from(var("SRP_PVB_DROP_LEVELS").as_deref())
    })
}

/// How many bots' maps the match server may keep in memory at once: what
/// `SRP_MAPDATA_AT_ONCE` asks for, and with the mode on at least one for
/// each match against bots that may run (`SRP_PVB_MAX_MATCHES`).
pub fn maps_at_once(at_once: usize, enabled: bool, max_matches: usize) -> usize {
    if enabled {
        at_once.max(max_matches)
    } else {
        at_once
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_read_as_documented() {
        assert!(enabled_from(None) && enabled_from(Some("")) && enabled_from(Some("  ")));
        assert!(!enabled_from(Some("off")) && !enabled_from(Some("0")) && !enabled_from(Some(" No ")));
        assert!(enabled_from(Some(" ON ")));
        assert!(!enabled_from(Some("maybe")));
        assert_eq!(max_matches_from(None), 5);
        assert_eq!(max_matches_from(Some("3")), 3);
        assert_eq!(max_matches_from(Some("0")), 5);
        assert_eq!(max_matches_from(Some("21")), 5);
        assert_eq!(pay_from(None), DEFAULT_PAY);
        assert_eq!(pay_from(Some("0.25")), 0.25);
        assert_eq!(pay_from(Some("0")), 0.0);
        assert_eq!(pay_from(Some("2")), DEFAULT_PAY);
        assert_eq!(pay_from(Some("NaN")), DEFAULT_PAY);
        assert_eq!(finish_silver_from(None), DEFAULT_FINISH_SILVER);
        assert_eq!(finish_silver_from(Some("0")), 0);
        assert_eq!(finish_silver_from(Some("15000")), 15_000);
        assert_eq!(finish_silver_from(Some("999999")), DEFAULT_FINISH_SILVER);
        assert_eq!(min_actions_from(None), DEFAULT_MIN_ACTIONS);
        assert_eq!(min_actions_from(Some("0")), 0);
        assert_eq!(min_actions_from(Some("5")), 5);
        assert_eq!(min_actions_from(Some("bad")), DEFAULT_MIN_ACTIONS);
        assert_eq!(drop_chance_from(None), DEFAULT_DROP_CHANCE);
        assert_eq!(drop_chance_from(Some("1")), 1.0);
        assert_eq!(drop_chance_from(Some("0.5")), 0.5);
        assert_eq!(drop_chance_from(Some("-0.1")), DEFAULT_DROP_CHANCE);
        assert_eq!(max_reward_level_from(None), MAX_REWARD_LEVEL);
        assert_eq!(max_reward_level_from(Some("15")), 15);
        assert_eq!(max_reward_level_from(Some("0")), MAX_REWARD_LEVEL);
        assert_eq!(drop_levels_from(None), DropLevels::DEFAULT);
        assert_eq!(
            drop_levels_from(Some(" 12:40, 13:40 ,14:20 ")),
            DropLevels::DEFAULT
        );
        assert_eq!(drop_levels_from(Some("15:1,0:0")).weights()[15], 1);
        for bad in [
            "14",
            "16:1",
            "12:1,12:2",
            "12:0",
            "12:-1",
            "12:4294967295,13:1",
        ] {
            assert_eq!(drop_levels_from(Some(bad)), DropLevels::DEFAULT, "{bad}");
        }
        // The maps follow the cap only with the mode on.
        assert_eq!(maps_at_once(1, true, 5), 5);
        assert_eq!(maps_at_once(1, false, 5), 1);
        assert_eq!(maps_at_once(8, true, 5), 8);
    }
}
