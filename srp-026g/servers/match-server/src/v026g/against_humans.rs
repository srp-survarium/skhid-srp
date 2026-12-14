//! What the humans of a public match against the server's bots did to each
//! other (`docs/notes/kd-balance.md`, "What a match counts"): the K/D the sides
//! are made with and the site's totals count those kills and deaths of it
//! alone, none of its bots' (the owner, 2026-12-14: "bots should almost not
//! exist in stats").
//!
//! A world's statistics count each place's kills and deaths, not whom they
//! were of. Between two trusted worlds (two seconds apart while the bots play,
//! `game/driven.rs`):
//!
//! - a place's new kills (and their headshots, melee and grenade kills) are of
//!   humans when every enemy that died in between is a human;
//! - its new deaths are at a human's hand when every enemy that killed in
//!   between is a human, and every death in between was an enemy's kill: none
//!   by a teammate or the world (a suicide is not a death at another's hand).
//!
//! What cannot be told so (a human and a bot died to two killers in the same
//! two seconds) counts for neither side.

use session::v026g::level_stats::AgainstHumans;
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, Statistics, event};

use super::registry::Place;

/// Who plays a roster place, and its side: its team in the game, its own in
/// a mode of each for himself (`registry::own_side`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fighter {
    Human {
        side: u8,
    },
    /// The server's own bot, or a test bot.
    Bot {
        side: u8,
    },
}

impl Fighter {
    pub(crate) fn of(place: &Place) -> Self {
        let side = place.team;
        if place.is_bot() {
            Self::Bot { side }
        } else {
            Self::Human { side }
        }
    }

    fn side(self) -> u8 {
        match self {
            Self::Human { side } | Self::Bot { side } => side,
        }
    }

    fn is_human(self) -> bool {
        matches!(self, Self::Human { .. })
    }
}

/// A place's counters that tell its fights, over its kits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    kills: u32,
    headshots: u32,
    melee_kills: u32,
    grenade_kills: u32,
    /// Its deaths but its suicides: at another's hand or the world's.
    deaths: u32,
}

impl Counts {
    fn of(player: &PlayerStatistics) -> Self {
        Self {
            kills: player.total(event::KILL),
            headshots: player.total(event::HEADSHOT_KILL),
            melee_kills: player.total(event::MELEE_KILL),
            grenade_kills: player.total(event::GRENADE_KILL),
            deaths: player
                .total(event::DEATH)
                .saturating_sub(player.total(event::SUICIDE)),
        }
    }

    /// What rose since `before`; a count that fell (a one-byte count wraps)
    /// rose by none.
    fn since(self, before: Self) -> Self {
        Self {
            kills: self.kills.saturating_sub(before.kills),
            headshots: self.headshots.saturating_sub(before.headshots),
            melee_kills: self.melee_kills.saturating_sub(before.melee_kills),
            grenade_kills: self.grenade_kills.saturating_sub(before.grenade_kills),
            deaths: self.deaths.saturating_sub(before.deaths),
        }
    }
}

/// The match's tally, by place: its counters in the last trusted world, and
/// what it did against humans so far.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    seen: Vec<Counts>,
    against: Vec<AgainstHumans>,
}

impl Tally {
    /// A trusted world's statistics, with who plays each place
    /// ([`Fighter::of`] of the roster, in its order).
    pub(crate) fn observe(&mut self, statistics: &Statistics, fighters: &[Fighter]) {
        let now: Vec<Counts> = statistics.players.iter().map(Counts::of).collect();
        let rose: Vec<Counts> = now
            .iter()
            .enumerate()
            .map(|(place, counts)| counts.since(self.seen.get(place).copied().unwrap_or_default()))
            .collect();
        self.seen = now;
        let kills: u32 = rose.iter().map(|rose| rose.kills).sum();
        let deaths: u32 = rose.iter().map(|rose| rose.deaths).sum();
        let every_death_a_kill = kills == deaths;
        self.against.resize(fighters.len(), Default::default());
        for ((&fighter, own), fights) in fighters.iter().zip(&rose).zip(&mut self.against) {
            let Fighter::Human { side } = fighter else {
                continue;
            };
            // Its enemies whose rise `by` takes: those that died, or killed.
            let enemies = |by: fn(&Counts) -> bool| {
                fighters
                    .iter()
                    .zip(&rose)
                    .filter(move |(other, rose)| other.side() != side && by(rose))
                    .map(|(enemy, _)| *enemy)
            };
            if own.kills > 0 && only_humans(enemies(|rose| rose.deaths > 0)) {
                fights.kills += own.kills;
                fights.headshots += own.headshots;
                fights.melee_kills += own.melee_kills;
                fights.grenade_kills += own.grenade_kills;
            }
            if own.deaths > 0 && every_death_a_kill && only_humans(enemies(|rose| rose.kills > 0)) {
                fights.deaths += own.deaths;
            }
        }
    }

    /// What the place did against humans; `None` for one that killed none
    /// and died at no human's hand, a bot's too.
    pub(crate) fn of(&self, place: usize) -> Option<AgainstHumans> {
        self.against
            .get(place)
            .copied()
            .filter(|fights| fights.kills > 0 || fights.deaths > 0)
    }
}

/// Whether there is any of `fighters`, and every one a human.
fn only_humans(mut fighters: impl Iterator<Item = Fighter>) -> bool {
    fighters.next().is_some_and(Fighter::is_human) && fighters.all(Fighter::is_human)
}

#[cfg(test)]
mod tests;
