//! A player's favourite weapon, the Players page's column (the owner,
//! 2026-12-08, in the rating's place; 2026-12-14: "let's change from top
//! weapon in matches in leaderboards to highest weapon kills";
//! `docs/notes/match_history.md`, "Favourite weapon").
//!
//! - The favourite is the weapon the player killed the most with in its
//!   matches that ended in the last [`WINDOW_SECONDS`] (the history's per
//!   weapon `kills`, exe patch 165), the weapon of the most recent of them
//!   breaking a tie; its number is those kills. Only counted public matches
//!   count, as the site's favourites: no bot is in one, so every kill is of a
//!   human (a match with bots keeps its weapons' kills of bots and humans
//!   together). A player with no kill has no favourite.
//!
//! [`FavouriteWeapons`] keeps each account's kills of the window, read from
//! the history once at srp's start and added to as each match is settled, with
//! the favourite worked out when they change: a request reads it, and only a
//! match leaving the window makes it again.

use std::collections::{BTreeMap, HashMap, VecDeque};

use super::persist::history::{Eligibility, HeldMatch, MatchKind, MatchRecord, WeaponCounts};

/// How far back the matches count: 30 days.
pub const WINDOW_SECONDS: u64 = 30 * 24 * 60 * 60;

/// A player's favourite weapon: its items_dict id and its kills of the
/// window (at least 1), as the Players page's rows carry it.
pub use survarium::v026g::lobby::FavouriteWeapon as Favourite;

/// The weapons a player killed with in a match and their kills; id 0, what
/// the games counted under no weapon, is none.
fn match_kills(weapons: &BTreeMap<u16, WeaponCounts>) -> impl Iterator<Item = (u16, u64)> + '_ {
    weapons
        .iter()
        .filter(|&(&dict_id, counts)| dict_id != 0 && counts.kills > 0)
        .map(|(&dict_id, counts)| (dict_id, counts.kills))
}

/// One account's kills of the window and its favourite of them.
#[derive(Debug, Default)]
struct Recent {
    /// `(ended at, weapon, kills)` of each weapon that killed in a match, by
    /// the end, oldest first.
    kills: VecDeque<(u64, u16, u64)>,
    favourite: Option<Favourite>,
}

impl Recent {
    fn add(&mut self, ended_at: u64, weapon: u16, kills: u64) {
        let at = self.kills.partition_point(|&(other, ..)| other <= ended_at);
        self.kills.insert(at, (ended_at, weapon, kills));
        self.favourite = self.count();
    }

    /// Forgets the matches that ended before `since`.
    fn expire(&mut self, since: u64) {
        let before = self.kills.len();
        while self.kills.front().is_some_and(|&(ended_at, ..)| ended_at < since) {
            self.kills.pop_front();
        }
        if self.kills.len() != before {
            self.favourite = self.count();
        }
    }

    fn count(&self) -> Option<Favourite> {
        // Per weapon: its kills and the place of its latest match.
        let mut counts: HashMap<u16, (u64, usize)> = HashMap::new();
        for (index, &(_, weapon, kills)) in self.kills.iter().enumerate() {
            let entry = counts.entry(weapon).or_default();
            *entry = (entry.0 + kills, index);
        }
        counts
            .into_iter()
            .max_by_key(|&(_, count)| count)
            .map(|(weapon, (kills, _))| Favourite {
                weapon,
                kills: kills.min(u64::from(u16::MAX)) as u16,
            })
    }
}

/// Every account's kills of the window ([`WINDOW_SECONDS`]) and favourite.
#[derive(Debug, Default)]
pub struct FavouriteWeapons {
    by_account: HashMap<u32, Recent>,
}

impl FavouriteWeapons {
    /// The matches the history had at srp's start ([`super::persist::history::MatchHistory::held_since`]).
    pub fn of_history(held: &[HeldMatch]) -> Self {
        let mut favourites = Self::default();
        for line in held {
            for (weapon, kills) in match_kills(&line.weapons) {
                favourites.killed(line.account_id, line.ended_at, weapon, kills);
            }
        }
        favourites
    }

    /// `account_id` killed `kills` with `weapon` in its match that ended at
    /// `ended_at` (Unix seconds).
    pub fn killed(&mut self, account_id: u32, ended_at: u64, weapon: u16, kills: u64) {
        self.by_account
            .entry(account_id)
            .or_default()
            .add(ended_at, weapon, kills);
    }

    /// What a settled match adds: its players' kills by weapon, if it is a
    /// counted public one.
    pub fn record(&mut self, record: &MatchRecord) {
        if record.kind != MatchKind::Public(Eligibility::Counted) {
            return;
        }
        for player in &record.players {
            for (weapon, kills) in match_kills(&player.weapons) {
                self.killed(player.account_id, record.info.ended_at, weapon, kills);
            }
        }
    }

    /// `account_id`'s favourite at `now` (Unix seconds).
    pub fn of(&mut self, account_id: u32, now: u64) -> Option<Favourite> {
        let recent = self.by_account.get_mut(&account_id)?;
        recent.expire(now.saturating_sub(WINDOW_SECONDS));
        let favourite = recent.favourite;
        if recent.kills.is_empty() {
            self.by_account.remove(&account_id);
        }
        favourite
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(held_ms: u64, kills: u64) -> WeaponCounts {
        WeaponCounts {
            held_ms,
            kills,
            ..WeaponCounts::default()
        }
    }

    #[test]
    fn a_matchs_kills_are_its_weapons_that_killed() {
        let weapons = BTreeMap::from([(0, counts(90_000, 4)), (5, counts(10_000, 3)), (7, counts(80_000, 0))]);
        assert_eq!(match_kills(&weapons).collect::<Vec<_>>(), [(5, 3)]);
    }

    #[test]
    fn the_favourite_has_the_most_kills_of_the_window() {
        let day = 24 * 60 * 60;
        let now = 100 * day;
        let mut favourites = FavouriteWeapons::default();
        assert_eq!(favourites.of(1, now), None);
        // Older than the window: never counted.
        favourites.killed(1, now - 31 * day, 9, 50);
        favourites.killed(1, now - 29 * day, 5, 4);
        favourites.killed(1, now - 2 * day, 7, 3);
        favourites.killed(1, now - 3 * day, 5, 2);
        favourites.killed(1, now - day, 7, 3);
        // A tie: the weapon of the latest match.
        assert_eq!(favourites.of(1, now), Some(Favourite { weapon: 7, kills: 6 }));
        favourites.killed(1, now - day, 5, 1);
        assert_eq!(favourites.of(1, now), Some(Favourite { weapon: 5, kills: 7 }));
        // Two days on, the match of 29 days ago is out.
        assert_eq!(favourites.of(1, now + 2 * day), Some(Favourite { weapon: 7, kills: 6 }));
        // No match in the window: nothing, and nothing kept.
        assert_eq!(favourites.of(1, now + 40 * day), None);
        assert!(favourites.by_account.is_empty());
    }
}
