//! Who of the players fired on his own on purpose. A friend whom the story needs dies, and whoever took half of his
//! health or more off him has a strike; a thing of the squad's is destroyed, and whoever did half of its whole life or
//! more to it in quiet has one. The first strike of a player counts as an accident; with the second he is out of the
//! mission.
//!
//! What counts against a friend: what struck him, a bullet or a blow, always; what only burst near him, a grenade or a
//! trap, only when no living enemy was near him, since one thrown into a fight is no deed against him. A thing stands
//! where the fight is, so against it nothing counts while a living enemy is near it. It does not matter who or what
//! killed the friend or destroyed the thing in the end. A strike stays with its player for the whole match: no
//! checkpoint takes it back. What a player has done to a thing is of one run: a restart begins it at nothing.

use std::collections::BTreeMap;

use mission::Name;
use mission_rule::{Friendly, PAIN_UNITS, Pain, RANKED_PLAYERS, grown};

/// An enemy this near to a friend or a thing, in metres, makes what happens there part of the fight.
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

/// A thing of the squad's that bullets and grenades hurt, as a trusted world shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct SquadThing {
    pub name: Name,
    /// The rule's sums of the points of damage that each player has done to it, in the order of the players' ranks.
    pub points: [u16; RANKED_PLAYERS],
    /// The points of all its lives together.
    pub life: u16,
    /// A living enemy is within [`ENEMY_NEAR_M`] of it.
    pub enemy_near: bool,
}

/// What a trusted world shows of the players' fire on their own.
pub struct Fire<'a> {
    /// The rule's sums.
    pub sums: &'a Friendly,
    /// The places of the players, in the order of the sums' ranks.
    pub players: [Option<usize>; RANKED_PLAYERS],
    pub friends: &'a [NeededFriend],
    pub things: &'a [SquadThing],
    /// How often the run had begun anew: the things' sums are of that run.
    pub restarts: u8,
}

/// What a player has a strike for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Victim {
    /// The friend of this name is dead.
    Friend(Name),
    /// The thing of this name is destroyed.
    Thing(Name),
}

/// A player has a strike.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strike {
    /// His place in the match.
    pub by: usize,
    pub victim: Victim,
    /// It is his second: he is out of the mission.
    pub is_out: bool,
}

#[derive(Default)]
pub struct Blame {
    /// The sums as last heard, of every body: whoever comes to be a friend's body has sums from before.
    heard: Friendly,
    lives: BTreeMap<Name, Life>,
    things: BTreeMap<Name, Thing>,
    /// The run that `things` is of.
    restarts: u8,
    /// By the player's place.
    strikes: BTreeMap<usize, u32>,
}

/// What one run has seen done to a thing.
#[derive(Default)]
struct Thing {
    /// The sums as last heard.
    heard: [u16; RANKED_PLAYERS],
    /// The points that each player has done to it while no enemy was near, by the player's place.
    quiet: BTreeMap<usize, u32>,
    life: u16,
    /// An enemy stood by at the last look.
    enemy_was_near: bool,
    /// Its destruction has been judged.
    is_judged: bool,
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
        self.hear_things(fire);
        let taken = self.newly_taken(fire);
        let mut strikes = Vec::new();
        for friend in fire.friends {
            let Some(new) = taken.get(friend.place) else { continue };
            match friend.stands {
                Stands::Lives { life, health } => self.lives_on(friend, life, health, new),
                Stands::Dead => strikes.extend(self.dies(friend, new)),
            }
        }
        strikes
    }

    /// The strikes for the things that are destroyed by now, each thing once in a run. Asked at every step of the
    /// story, since a restart may follow the destruction before another world is heard.
    pub fn judge_things(&mut self, is_destroyed: impl Fn(&Name) -> bool) -> Vec<Strike> {
        let mut culprits = Vec::new();
        for (name, thing) in &mut self.things {
            if thing.is_judged || !is_destroyed(name) {
                continue;
            }
            thing.is_judged = true;
            let half_or_more = thing.quiet.iter().filter(|&(_, &points)| 2 * points >= u32::from(thing.life));
            culprits.extend(half_or_more.map(|(&by, _)| (by, name.clone())));
        }
        culprits.into_iter().map(|(by, name)| self.strike(by, Victim::Thing(name))).collect()
    }

    fn hear_things(&mut self, fire: &Fire) {
        // A world of a run that is over tells nothing of the one that is played.
        if fire.restarts < self.restarts {
            return;
        }
        if fire.restarts > self.restarts {
            self.restarts = fire.restarts;
            self.things.clear();
        }
        for seen in fire.things {
            let thing = self.things.entry(seen.name.clone()).or_default();
            // Quiet only if no enemy stood by at this look or at the one before.
            let is_quiet = !seen.enemy_near && !thing.enemy_was_near;
            thing.enemy_was_near = seen.enemy_near;
            thing.life = seen.life;
            for ((player, heard), now) in fire.players.iter().zip(&mut thing.heard).zip(seen.points) {
                let new = grown(heard, now);
                if let Some(by) = player.filter(|_| is_quiet) {
                    *thing.quiet.entry(by).or_default() += u32::from(new);
                }
            }
        }
    }

    /// What each player has taken off each body since the last look, by the body's place and then the player's.
    fn newly_taken(&mut self, fire: &Fire) -> Vec<Vec<(usize, Pain)>> {
        let bodies = self.heard.iter_mut().zip(fire.sums);
        let by_body = bodies.map(|(heard, now)| {
            let ranks = fire.players.iter().zip(heard.iter_mut().zip(now));
            let new = ranks.map(|(player, (heard, now))| {
                let new = Pain { struck: grown(&mut heard.struck, now.struck), burst: grown(&mut heard.burst, now.burst) };
                (*player, new)
            });
            new.filter_map(|(player, new)| Some((player?, new))).collect()
        });
        by_body.collect()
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
        culprits.into_iter().map(|by| self.strike(by, Victim::Friend(friend.name.clone()))).collect()
    }

    fn strike(&mut self, by: usize, victim: Victim) -> Strike {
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
