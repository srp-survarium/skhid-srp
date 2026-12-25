//! Who of the players fired on his own on purpose: the friend whom the story needs dies, and whoever took half of
//! his health or more off him has a strike. The first strike of a player counts as an accident; with the second he
//! is out of the mission.
//!
//! What counts: what struck the friend, a bullet or a blow, always; what only burst near him, a grenade or a trap,
//! only when no living enemy was near him, since one thrown into a fight is no deed against him. It does not matter
//! who or what killed him in the end. A strike stays with its player for the whole match: no checkpoint takes it back.

use std::collections::BTreeMap;

use mission::Name;
use mission_rule::{FRIENDLY_PLAYERS, Friendly, PAIN_UNITS, Pain};

/// An enemy this near to a friend, in metres, makes what bursts there part of the fight.
pub const ENEMY_NEAR_M: f64 = 15.0;

/// So many strikes put a player out.
const OUT_AT: u32 = 2;

/// A friend whom the story needs, as a trusted world shows him.
#[derive(Clone, Debug, PartialEq)]
pub struct NeededFriend {
    pub name: Name,
    /// His body's place in the match.
    pub place: usize,
    pub stands: Stands,
    /// A living enemy is within [`ENEMY_NEAR_M`] of him, or of where he fell.
    pub enemy_near: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stands {
    /// `life` differs from one of his lives to the next; `health`: what is left of the pool that kills, 0 to 1.
    Lives { life: u32, health: f32 },
    Dead,
}

/// What a trusted world shows of the players' fire on their own.
pub struct Fire<'a> {
    /// The rule's sums.
    pub sums: &'a Friendly,
    /// The places of the players, in the order of the sums' ranks.
    pub players: [Option<usize>; FRIENDLY_PLAYERS],
    pub friends: &'a [NeededFriend],
}

/// A player has a strike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strike {
    /// His place in the match.
    pub by: usize,
    pub victim: Name,
    /// It is his second: he is out of the mission.
    pub is_out: bool,
}

#[derive(Default)]
pub struct Blame {
    /// The sums as last heard, of every body: whoever comes to be a friend's body has sums from before.
    heard: Friendly,
    lives: BTreeMap<Name, Life>,
    /// By the player's place.
    strikes: BTreeMap<usize, u32>,
}

/// One life of a friend.
struct Life {
    id: u32,
    health: f32,
    healed: f32,
    /// What each player has taken off him that counts, in pools.
    taken: BTreeMap<usize, f32>,
    /// An enemy stood by at the last look.
    enemy_was_near: bool,
    is_over: bool,
}

impl Blame {
    /// Takes what a world shows, and gives the strikes that it brings.
    pub fn hear(&mut self, fire: &Fire) -> Vec<Strike> {
        let mut strikes = Vec::new();
        for friend in fire.friends {
            let Some(new) = self.newly_taken(fire, friend.place) else { continue };
            match friend.stands {
                Stands::Lives { life, health } => self.lives_on(friend, life, health, &new),
                Stands::Dead => strikes.extend(self.dies(friend, &new)),
            }
        }
        self.heard = *fire.sums;
        strikes
    }

    /// What each player has taken off the body at `place` since the last look, by the player's place; none for a
    /// place that the match has not.
    fn newly_taken(&self, fire: &Fire, place: usize) -> Option<Vec<(usize, Pain)>> {
        let (now, then) = (fire.sums.get(place)?, self.heard.get(place)?);
        let ranks = fire.players.iter().zip(now.iter().zip(then));
        let grown = |now: &Pain, then: &Pain| Pain {
            struck: now.struck.wrapping_sub(then.struck),
            burst: now.burst.wrapping_sub(then.burst),
        };
        Some(ranks.filter_map(|(player, (now, then))| Some(((*player)?, grown(now, then)))).collect())
    }

    fn lives_on(&mut self, friend: &NeededFriend, id: u32, health: f32, new: &[(usize, Pain)]) {
        let life = self.lives.entry(friend.name.clone()).or_insert_with(|| Life::begun(id));
        if life.id != id {
            *life = Life::begun(id);
        }
        // What he has healed: what his health has risen by, and what was taken off him in between.
        let dealt: f32 = new.iter().map(|(_, pain)| pools(pain.struck) + pools(pain.burst)).sum();
        life.healed += (health - life.health + dealt).max(0.0);
        life.health = health;
        life.count(new, friend.enemy_near);
    }

    fn dies(&mut self, friend: &NeededFriend, new: &[(usize, Pain)]) -> Vec<Strike> {
        let Some(life) = self.lives.get_mut(&friend.name).filter(|life| !life.is_over) else { return Vec::new() };
        life.count(new, friend.enemy_near);
        life.is_over = true;
        // His full health and what he healed is what it took to kill him.
        let half = (1.0 + life.healed) / 2.0;
        let culprits = life.taken.iter().filter(|&(_, &taken)| taken >= half);
        let culprits: Vec<usize> = culprits.map(|(&by, _)| by).collect();
        culprits.into_iter().map(|by| self.strike(by, friend.name.clone())).collect()
    }

    fn strike(&mut self, by: usize, victim: Name) -> Strike {
        let strikes = self.strikes.entry(by).or_default();
        *strikes += 1;
        Strike { by, victim, is_out: *strikes >= OUT_AT }
    }
}

impl Life {
    fn begun(id: u32) -> Life {
        Life { id, health: 1.0, healed: 0.0, taken: BTreeMap::new(), enemy_was_near: false, is_over: false }
    }

    /// Adds what counts of what was newly taken. What burst counts only if no enemy stood by at this look or at the
    /// one before.
    fn count(&mut self, new: &[(usize, Pain)], enemy_near: bool) {
        let is_quiet = !enemy_near && !self.enemy_was_near;
        self.enemy_was_near = enemy_near;
        for &(by, pain) in new {
            let burst = if is_quiet { pools(pain.burst) } else { 0.0 };
            *self.taken.entry(by).or_default() += pools(pain.struck) + burst;
        }
    }
}

fn pools(units: u16) -> f32 {
    f32::from(units) / PAIN_UNITS
}

#[cfg(test)]
mod tests;
