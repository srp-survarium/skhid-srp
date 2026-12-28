//! When a group that is elsewhere takes it that a friendly group is in a fight, and what each such group does about it.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::{Spot, is_within};

/// Shots that are this close together in time are one burst of shooting.
const EXCHANGE_MS: u32 = 8_000;
/// Shooting that lasts no longer than this from its first shot to its last is one press of a trigger, not a fight.
const SUSTAINED_MS: u32 = 2_000;

/// How far a group hears a fight, and how much shooting it takes to be one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hearing {
    pub far_m: f32,
    pub shots: usize,
}

impl Default for Hearing {
    /// A choice: a gun with no silencer carries farther than any place on a mission's map that is near enough to walk over
    /// from, and a shot or two may be a man who shoots at a dog.
    fn default() -> Self {
        Self { far_m: 200.0, shots: 6 }
    }
}

/// A group goes home once nothing has been heard of the fight for so long.
const OVER_MS: u32 = 60_000;
/// They plan anew only when they take the enemy to be this far from where they planned for, metres.
const MOVED_M: f32 = 15.0;
/// How far to the side of the enemy a group goes to shoot at him, when it can close in and when it has to stand off.
const CLOSE_M: f32 = 22.0;
const STANDS_OFF_M: f32 = 32.0;
/// How far beyond him, as seen from the camp: the place is at his side, a little behind.
const BEHIND_M: f32 = 6.0;
/// How far behind him the group stands that watches his way out.
const WAY_OUT_M: f32 = 30.0;
/// How far to the side of the straight way the point lies by which they go.
const WIDE_M: f32 = 15.0;

/// What a group has heard of a fight elsewhere. Who fires does not matter: one side alone that goes on and on is a camp
/// under a sniper whom it cannot answer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ears {
    /// When each loud shot was.
    shots: VecDeque<u32>,
    blast_ms: Option<u32>,
}

impl Ears {
    /// A gun with no silencer. A silenced one is no noise of a fight: a quiet kill brings nobody.
    pub fn hears_shot(&mut self, at_ms: u32) {
        while self.shots.front().is_some_and(|&first| !is_within(at_ms, first, EXCHANGE_MS)) {
            self.shots.pop_front();
        }
        self.shots.push_back(at_ms);
    }

    pub fn hears_blast(&mut self, at_ms: u32) {
        self.blast_ms = Some(at_ms);
    }

    pub fn hears_a_fight(&self, now_ms: u32, hearing: Hearing) -> bool {
        let fresh = || self.shots.iter().copied().filter(move |&at_ms| is_within(now_ms, at_ms, EXCHANGE_MS));
        let lasts = fresh().next().zip(fresh().next_back()).map_or(0, |(first, last)| last.saturating_sub(first));
        let is_sustained = fresh().count() >= hearing.shots && lasts >= SUSTAINED_MS;
        let is_blown_at = self.blast_ms.is_some_and(|at_ms| is_within(now_ms, at_ms, EXCHANGE_MS) && fresh().next().is_some());
        is_sustained || is_blown_at
    }
}

/// How an author has a group come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Flank,
    Watch,
}

/// A group that may come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helper {
    pub id: usize,
    pub at: Spot,
    /// How many of it can walk and fight.
    pub men: usize,
    pub way: Way,
    /// How long it takes them to make up their mind.
    pub after_ms: u32,
    /// It hears a fight itself, or is told of one over the radio.
    pub knows: bool,
}

/// What they take the fight to be. Nothing of it is the truth: it is what they hear and are told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// The camp of the friends.
    pub camp: Spot,
    /// Where the enemy is taken to be; None: nobody knows.
    pub enemy: Option<Spot>,
    /// How many enemies they believe there are.
    pub foes: usize,
    /// Where the friends are falling back to, if they are.
    pub refuge: Option<Spot>,
}

/// What a group that has set out does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// By `via`, if there is one, to `to`, and fights from there.
    Goes { via: Option<Spot>, to: Spot },
    /// In to the friends where they have fallen back to.
    Joins { refuge: Spot },
}

/// The help that one camp gets.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rescue {
    /// Since when each group has known of the fight.
    knows_since: BTreeMap<usize, u32>,
    trouble_ms: u32,
    /// What the roles were made for.
    planned: Option<(Threat, BTreeSet<usize>)>,
    roles: BTreeMap<usize, Role>,
}

impl Rescue {
    /// What each group that has set out does now, and which of them set out just now: one of each says so.
    pub fn step(&mut self, now_ms: u32, threat: Threat, helpers: &[Helper]) -> (&BTreeMap<usize, Role>, Vec<usize>) {
        for helper in helpers.iter().filter(|helper| helper.knows) {
            self.knows_since.entry(helper.id).or_insert(now_ms);
            self.trouble_ms = now_ms;
        }
        if !self.knows_since.is_empty() && !is_within(now_ms, self.trouble_ms, OVER_MS) {
            *self = Self::default();
        }
        let is_out = |helper: &&Helper| {
            helper.men > 0
                && self.knows_since.get(&helper.id).is_some_and(|&since| now_ms.saturating_sub(since) >= helper.after_ms)
        };
        let out: Vec<&Helper> = helpers.iter().filter(is_out).collect();
        let ids: BTreeSet<usize> = out.iter().map(|helper| helper.id).collect();
        let is_as_planned = self.planned.as_ref().is_some_and(|(then, groups)| *groups == ids && is_much_the_same(then, &threat));
        if is_as_planned {
            return (&self.roles, Vec::new());
        }
        let fresh = ids.iter().copied().filter(|id| !self.roles.contains_key(id)).collect();
        self.roles = roles(&threat, &out);
        self.planned = Some((threat, ids));
        (&self.roles, fresh)
    }
}

fn is_much_the_same(then: &Threat, now: &Threat) -> bool {
    let is_near = |one: Option<Spot>, other: Option<Spot>| match (one, other) {
        (Some(one), Some(other)) => one.metres_to(other) < MOVED_M,
        (one, other) => one.is_none() && other.is_none(),
    };
    is_near(then.enemy, now.enemy) && then.refuge == now.refuge && then.foes == now.foes
}

/// The groups take opposite sides of the line from the camp to the enemy, a further one watches the way out: no two go the
/// same way.
fn roles(threat: &Threat, helpers: &[&Helper]) -> BTreeMap<usize, Role> {
    let Some(enemy) = threat.enemy else {
        // Nobody knows where he is: they go to their friends.
        let to = threat.refuge.unwrap_or(threat.camp);
        return helpers.iter().map(|helper| (helper.id, Role::Goes { via: None, to })).collect();
    };
    // From the camp out to the enemy, and the side to the left of that.
    let out = unit(threat.camp, enemy);
    let side = Spot::new(-out.z, out.x);
    let along = |from: Spot, way: Spot, metres: f32| Spot::new(from.x + way.x * metres, from.z + way.z * metres);
    let lies_left_of = |at: Spot| (at.x - enemy.x) * side.x + (at.z - enemy.z) * side.z >= 0.0;
    let mut nearest: Vec<&Helper> = helpers.to_vec();
    nearest.sort_by(|a, b| a.at.metres_to(enemy).total_cmp(&b.at.metres_to(enemy)).then(a.id.cmp(&b.id)));
    // The side that the first took, and how many go round.
    let mut taken: Option<(bool, u32)> = None;
    let mut roles = BTreeMap::new();
    for helper in nearest {
        let is_behind_the_camp =
            (helper.at.x - threat.camp.x) * out.x + (helper.at.z - threat.camp.z) * out.z < 0.0;
        if let Some(refuge) = threat.refuge.filter(|_| is_behind_the_camp) {
            roles.insert(helper.id, Role::Joins { refuge });
            continue;
        }
        let flank = (helper.way == Way::Flank).then(|| match taken {
            None => Some(lies_left_of(helper.at)),
            Some((left, 1)) => Some(!left),
            Some(_) => None,
        });
        let Some(left) = flank.flatten() else {
            let to = along(enemy, out, WAY_OUT_M);
            roles.insert(helper.id, Role::Goes { via: None, to });
            continue;
        };
        taken = Some((left, taken.map_or(1, |(_, count)| count + 1)));
        let towards = Spot::new(side.x * if left { 1.0 } else { -1.0 }, side.z * if left { 1.0 } else { -1.0 });
        // A few do not charge more: they stand off and shoot. Nor does anybody while the friends are giving ground.
        let off_m = if helper.men >= threat.foes && threat.refuge.is_none() { CLOSE_M } else { STANDS_OFF_M };
        let to = along(along(enemy, towards, off_m), out, BEHIND_M);
        let midway = Spot::new((helper.at.x + to.x) / 2.0, (helper.at.z + to.z) / 2.0);
        roles.insert(helper.id, Role::Goes { via: Some(along(midway, towards, WIDE_M)), to });
    }
    roles
}

/// One metre from `from` towards `to`; along x where the two are one place.
fn unit(from: Spot, to: Spot) -> Spot {
    let metres = from.metres_to(to);
    if metres > 0.0 { Spot::new((to.x - from.x) / metres, (to.z - from.z) / metres) } else { Spot::new(1.0, 0.0) }
}
