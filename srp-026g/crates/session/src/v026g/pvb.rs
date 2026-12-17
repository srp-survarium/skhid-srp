//! "Player vs Bots": the settings of the mode that more than one server
//! reads (the lobby, the match server, the rewards). The mode itself is the
//! lobby's (`lobby_server::v026g::pvb`, which documents every setting).
//!
//! - `SRP_PVB` (default on): whether the mode is offered at all;
//! - `SRP_PVB_MAX_MATCHES` (default 5, 1 to 20): the most matches against
//!   the server's bots at once; the match server keeps that many bots'
//!   maps in memory at most when the mode is on;
//! - `SRP_PVB_MIN_ACTIONS` (default 8, 0 to 1000; 0 disables): minimum
//!   `kills + assists + 2 * batteries` required in PvB for finish silver,
//!   floor top-up, and loot drops over the whole of play (a late joiner
//!   needs its share of play's, rounded up);

use std::collections::HashMap;
use std::sync::LazyLock;

use survarium::v026g::maps::{self, GameMode, MapId, MapMode};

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

/// Modes offered to players with bots. The match server also checks its objective rules (`bots::objective`), and
/// `bots::tests::pvb_modes` that every mode offered here is played there. Timed batteries and Research are offered on
/// their day projects only (`bot-projects.tsv`).
pub fn bots_play(mode: GameMode) -> bool {
    matches!(
        mode,
        GameMode::Batteries
            | GameMode::TimedBatteries
            | GameMode::TeamDeathmatch
            | GameMode::Blackout
            | GameMode::FactionWars
            | GameMode::Research
    )
}

/// A listed port can have a different level id. Its exact source must be
/// playable in the same place and mode.
pub static MAPS: LazyLock<Vec<MapId>> = LazyLock::new(|| {
    let mut choices: Vec<_> = maps::playable()
        .filter(|map| bots_play(map.mode))
        .filter(|map| {
            PROJECTS.get(map.project).is_some_and(|&source| {
                maps::playable_in(map.mode).any(|other| other.project == source && other.place() == map.place())
            })
        })
        .collect();
    // School v0.21 rain has ids 1 and 2. Keep the existing menu first for
    // older clients and group each new port's weathers in room menu order.
    choices.sort_by_key(|map| {
        (map.build == maps::Build::V021).then_some((map.level, maps::weather::list_place(map.weather)))
    });
    choices.into_iter().map(|map| map.id).collect()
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
/// `SRP_PVB_MIN_ACTIONS` when unset: minimum `kills + assists + 2 * batteries`
/// required in PvB for finish silver, floor top-up, and drops.
pub const DEFAULT_MIN_ACTIONS: u32 = 8;
/// Highest `SRP_PVB_MIN_ACTIONS` accepted.
pub const MOST_MIN_ACTIONS: u32 = 1000;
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

/// [`min_actions_from`] of the environment, read once.
pub fn min_actions() -> u32 {
    static VALUE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| min_actions_from(var("SRP_PVB_MIN_ACTIONS").as_deref()))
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
        assert_eq!(min_actions_from(None), DEFAULT_MIN_ACTIONS);
        assert_eq!(min_actions_from(Some("0")), 0);
        assert_eq!(min_actions_from(Some("5")), 5);
        assert_eq!(min_actions_from(Some("bad")), DEFAULT_MIN_ACTIONS);
        // The maps follow the cap only with the mode on.
        assert_eq!(maps_at_once(1, true, 5), 5);
        assert_eq!(maps_at_once(1, false, 5), 1);
        assert_eq!(maps_at_once(8, true, 5), 8);
    }
}
