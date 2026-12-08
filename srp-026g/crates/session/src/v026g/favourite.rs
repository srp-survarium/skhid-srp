//! A player's favourite weapon, the Players page's column (the owner,
//! 2026-12-08, in the rating's place: "just number of games with most
//! favourite weapon, sorted by this"; `docs/notes/match_history.md`,
//! "Favourite weapon").
//!
//! - A match's weapon is the one the player held longest in it, alive
//!   ([`match_weapon`]: the history's `held_ms`, exe patch 165; more kills,
//!   then the lower id, break a tie). Only counted public matches count, as
//!   the site's favourites.
//! - The favourite is the weapon of the most of the player's matches that
//!   ended in the last [`WINDOW_SECONDS`], the most recent of them breaking a
//!   tie; its number is those matches. A player with none has no favourite.
//!
//! [`FavouriteWeapons`] keeps each account's matches of the window, read from
//! the history once at srp's start and added to as each match is settled, with
//! the favourite worked out when they change: a request reads it, and only a
//! match leaving the window makes it again.

use std::collections::{BTreeMap, HashMap, VecDeque};

use super::persist::history::{Eligibility, HeldMatch, MatchKind, MatchRecord, WeaponCounts};

/// How far back the matches count: 30 days.
pub const WINDOW_SECONDS: u64 = 30 * 24 * 60 * 60;

/// A player's favourite weapon: its items_dict id and the matches of the
/// window it was the weapon of (at least 1), as the Players page's rows
/// carry it.
pub use survarium::v026g::lobby::FavouriteWeapon as Favourite;

/// The weapon of a player's match: the one it held longest (more kills, then
/// the lower id, break a tie); `None` when it held none. Id 0 is what the games
/// counted under no weapon.
pub fn match_weapon(weapons: &BTreeMap<u16, WeaponCounts>) -> Option<u16> {
    weapons
        .iter()
        .filter(|&(&dict_id, counts)| dict_id != 0 && counts.held_ms > 0)
        .max_by(|(a_id, a), (b_id, b)| {
            (a.held_ms, a.kills)
                .cmp(&(b.held_ms, b.kills))
                .then(b_id.cmp(a_id))
        })
        .map(|(&dict_id, _)| dict_id)
}

/// One account's matches of the window and its favourite of them.
#[derive(Debug, Default)]
struct Recent {
    /// `(ended at, weapon)`, by the end, oldest first.
    games: VecDeque<(u64, u16)>,
    favourite: Option<Favourite>,
}

impl Recent {
    fn add(&mut self, ended_at: u64, weapon: u16) {
        let at = self.games.partition_point(|&(other, _)| other <= ended_at);
        self.games.insert(at, (ended_at, weapon));
        self.favourite = self.count();
    }

    /// Forgets the matches that ended before `since`.
    fn expire(&mut self, since: u64) {
        let before = self.games.len();
        while self.games.front().is_some_and(|&(ended_at, _)| ended_at < since) {
            self.games.pop_front();
        }
        if self.games.len() != before {
            self.favourite = self.count();
        }
    }

    fn count(&self) -> Option<Favourite> {
        // Per weapon: its matches and the place of its latest.
        let mut counts: HashMap<u16, (u32, usize)> = HashMap::new();
        for (index, &(_, weapon)) in self.games.iter().enumerate() {
            let entry = counts.entry(weapon).or_default();
            *entry = (entry.0 + 1, index);
        }
        counts
            .into_iter()
            .max_by_key(|&(_, count)| count)
            .map(|(weapon, (games, _))| Favourite {
                weapon,
                games: games.min(u32::from(u16::MAX)) as u16,
            })
    }
}

/// Every account's matches of the window ([`WINDOW_SECONDS`]) and favourite.
#[derive(Debug, Default)]
pub struct FavouriteWeapons {
    by_account: HashMap<u32, Recent>,
}

impl FavouriteWeapons {
    /// The matches the history had at srp's start ([`super::persist::history::MatchHistory::held_since`]).
    pub fn of_history(held: &[HeldMatch]) -> Self {
        let mut favourites = Self::default();
        for line in held {
            if let Some(weapon) = match_weapon(&line.weapons) {
                favourites.played(line.account_id, line.ended_at, weapon);
            }
        }
        favourites
    }

    /// `account_id`'s match that ended at `ended_at` (Unix seconds) was of
    /// `weapon`.
    pub fn played(&mut self, account_id: u32, ended_at: u64, weapon: u16) {
        self.by_account
            .entry(account_id)
            .or_default()
            .add(ended_at, weapon);
    }

    /// What a settled match adds: its players' weapons, if it is a counted
    /// public one.
    pub fn record(&mut self, record: &MatchRecord) {
        if record.kind != MatchKind::Public(Eligibility::Counted) {
            return;
        }
        for player in &record.players {
            if let Some(weapon) = match_weapon(&player.weapons) {
                self.played(player.account_id, record.info.ended_at, weapon);
            }
        }
    }

    /// `account_id`'s favourite at `now` (Unix seconds).
    pub fn of(&mut self, account_id: u32, now: u64) -> Option<Favourite> {
        let recent = self.by_account.get_mut(&account_id)?;
        recent.expire(now.saturating_sub(WINDOW_SECONDS));
        let favourite = recent.favourite;
        if recent.games.is_empty() {
            self.by_account.remove(&account_id);
        }
        favourite
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(held_ms: u64, kills: u64) -> WeaponCounts {
        WeaponCounts {
            held_ms,
            kills,
            ..WeaponCounts::default()
        }
    }

    #[test]
    fn a_matchs_weapon_is_the_one_held_longest() {
        let weapons = BTreeMap::from([(0, held(90_000, 0)), (5, held(10_000, 3)), (7, held(20_000, 0))]);
        assert_eq!(match_weapon(&weapons), Some(7));
        let tied = BTreeMap::from([(5, held(20_000, 1)), (7, held(20_000, 2)), (9, held(20_000, 2))]);
        assert_eq!(match_weapon(&tied), Some(7));
        let none = BTreeMap::from([(0, held(90_000, 0)), (5, held(0, 0))]);
        assert_eq!(match_weapon(&none), None);
    }

    #[test]
    fn the_favourite_is_of_the_most_matches_of_the_window() {
        let day = 24 * 60 * 60;
        let now = 100 * day;
        let mut favourites = FavouriteWeapons::default();
        assert_eq!(favourites.of(1, now), None);
        // Older than the window: never counted.
        for _ in 0..5 {
            favourites.played(1, now - 31 * day, 9);
        }
        favourites.played(1, now - 29 * day, 5);
        favourites.played(1, now - 2 * day, 7);
        favourites.played(1, now - 3 * day, 5);
        favourites.played(1, now - day, 7);
        // A tie: the weapon of the latest match.
        assert_eq!(favourites.of(1, now), Some(Favourite { weapon: 7, games: 2 }));
        favourites.played(1, now - day, 5);
        assert_eq!(favourites.of(1, now), Some(Favourite { weapon: 5, games: 3 }));
        // Two days on, the match of 29 days ago is out: a tie again, the
        // latest match's weapon.
        assert_eq!(favourites.of(1, now + 2 * day), Some(Favourite { weapon: 5, games: 2 }));
        // No match in the window: nothing, and nothing kept.
        assert_eq!(favourites.of(1, now + 40 * day), None);
        assert!(favourites.by_account.is_empty());
    }
}
