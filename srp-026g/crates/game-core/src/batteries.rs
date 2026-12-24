//! Battery Hold and its kin (0.26g `gather_victory_items_rule_core`, 0x313A50 to 0x31424D, and
//! `match_time_vi_spawn_rule_core`, 0x3148A0 to 0x315FE2): each team carries batteries to its container, and all of them in one
//! end the match. They lie at some of the map's spawners from the start, or appear there one after the other.

use core::cmp::Ordering;

use engine_math::GameTime;

use crate::order::{Random, shuffle, sort};
use crate::tickets::{LAST_MOMENTS, Leader, Side};

/// How many batteries lie in each team's container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stored(pub [u8; 2]);

impl Stored {
    pub fn put_in(&mut self, side: Side) {
        self.0[side as usize] = self.0[side as usize].wrapping_add(1);
    }

    pub fn take_out(&mut self, side: Side) {
        self.0[side as usize] = self.0[side as usize].wrapping_sub(1);
    }

    pub fn leader(&self) -> Leader {
        match self.0[0].cmp(&self.0[1]) {
            Ordering::Greater => Leader::First,
            Ordering::Less => Leader::Second,
            Ordering::Equal => Leader::Neither,
        }
    }

    /// When the match ends, while one team has all the batteries.
    pub fn end(&self, all: usize, now: GameTime) -> Option<GameTime> {
        self.0.into_iter().any(|stored| usize::from(stored) == all).then(|| now.after(LAST_MOMENTS))
    }
}

/// Chooses the spawners the batteries lie at from the start, those of a higher priority first: they are in front then, in
/// their order. Says how many they are.
pub fn choose_first<T: Copy>(spawners: &mut [T], count: usize, priority: impl Fn(&T) -> u32, random: &mut Random) -> usize {
    sort(spawners, |a, b| priority(a) > priority(b));
    if count == 0 || count == spawners.len() {
        return spawners.len();
    }
    let least = priority(&spawners[count - 1]);
    if priority(&spawners[count]) != least {
        return count;
    }
    // Chance says which go of those that are the least. Where none is less than those, the last is not among them: the
    // original's search ends one early.
    let above = spawners.iter().take_while(|&spawner| priority(spawner) > least).count();
    let mut left = spawners.iter().position(|spawner| priority(spawner) < least).unwrap_or(spawners.len() - 1);
    while left > count {
        let gone = above + random.below((left - above) as u32) as usize;
        spawners.copy_within(gone + 1..left, gone);
        left -= 1;
    }
    shuffle(&mut spawners[..left], random);
    left
}

/// The parts of a map batteries appear in.
pub const AREAS: usize = 5;

/// No area in use has over two batteries more than another.
fn is_balanced(used: &[bool; AREAS], given: &[u8; AREAS]) -> bool {
    let given = || used.iter().zip(given).filter(|&(&used, _)| used).map(|(_, &given)| given);
    match (given().min(), given().max()) {
        (Some(least), Some(most)) => most - least <= 2,
        _ => true,
    }
}

/// Chooses the spawners batteries appear at, in their order: over and over the first ones that leave the areas balanced.
/// `area` is a spawner's, `chosen` hears of each. None when no more can be chosen.
pub fn choose_balanced<T: Copy>(
    spawners: &[T],
    count: usize,
    used: &[bool; AREAS],
    area: impl Fn(&T) -> usize,
    is_free: impl Fn(&T) -> bool,
    mut chosen: impl FnMut(T),
) -> Option<()> {
    let mut given = [0_u8; AREAS];
    let mut left = count;
    while left > 0 {
        let before = left;
        for spawner in spawners {
            if left == 0 {
                break;
            }
            if !is_free(spawner) {
                continue;
            }
            let area = area(spawner);
            given[area] = given[area].wrapping_add(1);
            if is_balanced(used, &given) {
                chosen(*spawner);
                left -= 1;
            } else {
                given[area] = given[area].wrapping_sub(1);
            }
        }
        if left == before {
            return None;
        }
    }
    Some(())
}

/// How often a battery appears, ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    pub every: u32,
    /// How much sooner or later than that by chance.
    pub variation: u32,
}

/// The batteries that appear during a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appearing {
    /// Since when the match is played.
    pub started: Option<GameTime>,
    pub next: GameTime,
    /// How many have.
    pub out: u32,
}

impl Appearing {
    /// The match is played from now on.
    pub fn start(&mut self, pace: Pace, now: GameTime) {
        self.started = Some(now);
        self.next = now.after(pace.every);
    }

    /// Whether the next of `all` appears in this step. The time it does is drawn at the one step that is the variation
    /// before it.
    pub fn is_due(&mut self, all: u32, pace: Pace, now: GameTime, random: &mut Random) -> bool {
        let Some(started) = self.started.filter(|_| self.out < all) else { return false };
        if pace.variation.wrapping_sub(started.0).wrapping_add(now.0) % pace.every == 0 {
            self.next = now.after(random.below(pace.variation.wrapping_mul(2)));
        }
        now.0 >= self.next.0
    }

    pub fn appeared(&mut self, pace: Pace) {
        self.out = self.out.wrapping_add(1);
        self.next = self.next.after(pace.every);
    }
}

#[cfg(test)]
mod tests {
    use std::vec::Vec;

    use super::*;

    #[test]
    fn all_the_batteries_of_a_team_end_the_match() {
        let mut stored = Stored([1, 2]);
        assert_eq!((stored.leader(), stored.end(3, GameTime(10))), (Leader::Second, None));
        stored.put_in(Side::Second);
        assert_eq!(stored.end(3, GameTime(10)), Some(GameTime(3_010)));
        stored.take_out(Side::Second);
        stored.put_in(Side::First);
        assert_eq!((stored.leader(), stored.end(3, GameTime(20))), (Leader::Neither, None));
    }

    #[test]
    fn a_spawner_of_a_higher_priority_is_always_chosen() {
        for seed in 0..200 {
            let mut spawners = [(0, 1), (1, 3), (2, 2), (3, 2), (4, 2), (5, 2), (6, 1)];
            let count = choose_first(&mut spawners, 3, |spawner| spawner.1, &mut Random(seed));
            assert_eq!(count, 3);
            let mut chosen: Vec<_> = spawners[..3].iter().map(|spawner| spawner.1).collect();
            chosen.sort();
            assert_eq!(chosen, [2, 2, 3]);
        }
    }

    #[test]
    fn the_last_of_the_least_is_never_chosen_where_none_is_less() {
        for seed in 0..200 {
            let mut spawners = [0, 1, 2, 3, 4];
            let count = choose_first(&mut spawners, 2, |_| 1, &mut Random(seed));
            assert!(!spawners[..count].contains(&4));
        }
    }

    #[test]
    fn the_areas_get_as_many() {
        // Four spawners in the first area come before two in the second.
        let spawners = [(0, 0), (1, 0), (2, 0), (3, 0), (4, 1), (5, 1)];
        let used = [true, true, false, false, false];
        let taken = core::cell::RefCell::new(Vec::new());
        let all = choose_balanced(&spawners, 5, &used, |spawner| spawner.1, |spawner| !taken.borrow().contains(spawner), |spawner| {
            taken.borrow_mut().push(spawner);
        });
        assert_eq!(all, Some(()));
        assert_eq!(taken.borrow().iter().map(|spawner| spawner.0).collect::<Vec<_>>(), [0, 1, 4, 5, 2]);
        let none = choose_balanced(&spawners[..3], 3, &used, |spawner| spawner.1, |spawner| spawner.0 > 5, |_| ());
        assert_eq!(none, None);
    }

    #[test]
    fn a_battery_appears_when_its_time_was_drawn() {
        let pace = Pace { every: 60_000, variation: 5_000 };
        let mut batteries = Appearing { started: None, next: GameTime(0), out: 0 };
        let mut random = Random(7);
        assert!(!batteries.is_due(2, pace, GameTime(100), &mut random));
        batteries.start(pace, GameTime(1_000));
        let mut at = Vec::new();
        for now in (1_050..200_000).step_by(50) {
            if batteries.is_due(2, pace, GameTime(now), &mut random) {
                batteries.appeared(pace);
                at.push(now);
            }
        }
        assert_eq!(at.len(), 2);
        assert!(at.iter().zip([61_000, 121_000]).all(|(&at, about): (&u32, u32)| at.abs_diff(about) <= 5_050), "{at:?}");
    }
}
