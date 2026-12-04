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
//!   floor top-up, and loot drops;
//! - `SRP_PVB_DROP_CHANCE` (default 1: every qualifying match drops, the owner 2026-12-03; 0 to 1): probability that a
//!   qualifying PvB match rolls the end-of-match drop table;
//! - `SRP_PVB_MAX_REWARD_LEVEL` (default 11, 1 to 15) and
//!   `SRP_PVB_MAX_DROP_LEVEL` (default 11, 1 to 15): level caps for PvB
//!   reward multipliers and drops.

use survarium::v026g::maps::MapId;

use super::match_kind::PaidAs;

/// The maps offered against the server's bots, by `maps_dict` id (the owner's
/// list of 2026-10-16): the day of each of the eight levels in batteries (mode
/// 2: 61 Rudnya to 103) and in Team Deathmatch (mode 4: 117 to 138). No timed
/// batteries (mode 3), no Research (mode 5), no Free for All, no Artifact Hunt
/// (mode 13), no evening/rain, no London (level 9), no 0.21 or STALKER maps,
/// and no level 88. Both Player vs Bots and private rooms with bots are
/// restricted to these 16 maps.
pub const MAPS: [MapId; 16] = [
    MapId::new(61),
    MapId::new(67),
    MapId::new(73),
    MapId::new(79),
    MapId::new(85),
    MapId::new(91),
    MapId::new(97),
    MapId::new(103),
    MapId::new(117),
    MapId::new(120),
    MapId::new(123),
    MapId::new(126),
    MapId::new(129),
    MapId::new(132),
    MapId::new(135),
    MapId::new(138),
];

/// `SRP_PVB_MAX_MATCHES` when unset.
pub const DEFAULT_MAX_MATCHES: usize = 5;
/// Highest reward-table level for PvE when `SRP_PVB_MAX_REWARD_LEVEL` is unset.
pub const MAX_REWARD_LEVEL: u16 = 11;
/// Highest drop-table level for PvE when `SRP_PVB_MAX_DROP_LEVEL` is unset.
pub const MAX_DROP_LEVEL: u16 = 11;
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
/// Highest level cap accepted by `SRP_PVB_MAX_REWARD_LEVEL` and `SRP_PVB_MAX_DROP_LEVEL`.
pub const MOST_LEVEL: u16 = 15;

/// The match level a match's drops are rolled at: the end-of-match drop and
/// a drop card used on its results screen. At most `cap` against bots.
pub fn drop_level_with(match_level: u16, paid_as: PaidAs, cap: u16) -> u16 {
    match paid_as {
        PaidAs::WithBots => match_level.min(cap),
        PaidAs::Normal | PaidAs::PrivateRoom => match_level,
    }
}

/// [`drop_level_with`] using `SRP_PVB_MAX_DROP_LEVEL` (default [`MAX_DROP_LEVEL`]).
pub fn drop_level(match_level: u16, paid_as: PaidAs) -> u16 {
    drop_level_with(match_level, paid_as, max_drop_level())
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

/// `SRP_PVB_MAX_DROP_LEVEL`: 1 to [`MOST_LEVEL`].
pub fn max_drop_level_from(value: Option<&str>) -> u16 {
    level_cap_from("SRP_PVB_MAX_DROP_LEVEL", value, MAX_DROP_LEVEL)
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

/// [`max_drop_level_from`] of the environment, read once.
pub fn max_drop_level() -> u16 {
    static VALUE: std::sync::OnceLock<u16> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| max_drop_level_from(var("SRP_PVB_MAX_DROP_LEVEL").as_deref()))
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
        assert_eq!(max_drop_level_from(None), MAX_DROP_LEVEL);
        assert_eq!(max_drop_level_from(Some("13")), 13);
        assert_eq!(max_drop_level_from(Some("20")), MAX_DROP_LEVEL);
        // The maps follow the cap only with the mode on.
        assert_eq!(maps_at_once(1, true, 5), 5);
        assert_eq!(maps_at_once(1, false, 5), 1);
        assert_eq!(maps_at_once(8, true, 5), 8);
    }
}
