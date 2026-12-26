//! How men cross to safety under fire: from cover to cover by what the shooters can see of the way, by turns, and behind
//! a smoke where there is no other way. The match measures what is seen of each stretch from where the shooters are believed
//! to be; what to do with that is decided here.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use crate::Spot;

/// A cover that a man makes for is no farther than this, metres.
pub const BOUND_M: f32 = 14.0;
/// The most of one stretch that a man crosses in a shooter's sight, metres: less than two seconds of running.
pub const OPEN_M: f32 = 8.0;
/// A stretch brings him this much nearer, or it is no stretch of his way.
const GAINS_M: f32 = 2.0;
/// So many metres walked round weigh as one metre in sight.
const SEEN_WEIGHT: f32 = 6.0;
/// Under so little open ground a smoke is not worth throwing, metres.
const NO_SMOKE_M: f32 = 3.0;
/// Those who cover are covered for at least so long, and at most so long, before the others move, in milliseconds.
const TURN_LEAST_MS: u32 = 1_500;
const TURN_MOST_MS: u32 = 8_000;

/// A place to make for, and how much of the straight way to it a shooter sees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub to: Spot,
    pub seen_m: f32,
}

/// Where a man at `at` goes next on the way to `goal`: by little in sight first and a short way after that. None: no way is
/// covered enough, and he holds where he is and fights rather than run over open ground.
pub fn next_bound(at: Spot, goal: Spot, stretches: impl IntoIterator<Item = Stretch>) -> Option<Spot> {
    let cost = |stretch: &Stretch| stretch.seen_m * SEEN_WEIGHT + at.metres_to(stretch.to) + stretch.to.metres_to(goal);
    let is_open_to_him = |stretch: &Stretch| {
        stretch.seen_m <= OPEN_M
            && at.metres_to(stretch.to) <= BOUND_M
            && stretch.to.metres_to(goal) <= at.metres_to(goal) - GAINS_M
    };
    let best = stretches.into_iter().filter(is_open_to_him).min_by(|one, other| cost(one).total_cmp(&cost(other)));
    best.map(|stretch| stretch.to)
}

/// Whether a man throws a smoke before he crosses: only one who has one, and none while his group's last still stands.
pub fn throws_smoke(open_m: f32, is_under_fire: bool, is_hurt: bool, has_smoke: bool, smoke_is_out: bool) -> bool {
    has_smoke && !smoke_is_out && open_m > NO_SMOKE_M && (is_under_fire || is_hurt)
}

/// A man who is giving ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounder {
    pub id: usize,
    pub is_hurt: bool,
    /// How far from him the shooter is taken to be, metres.
    pub from_m: f32,
    /// He is where no shooter sees him, and stands there.
    pub is_resting: bool,
}

/// Whose turn it is: one half moves while the other covers it, then they change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turns {
    movers: BTreeSet<usize>,
    since_ms: u32,
}

impl Turns {
    /// Who moves now. The hurt and then those farthest from the shooter move first.
    pub fn step(&mut self, now_ms: u32, men: &[Bounder]) -> &BTreeSet<usize> {
        let lasted_ms = now_ms.saturating_sub(self.since_ms);
        let mut moving = men.iter().filter(|man| self.movers.contains(&man.id)).peekable();
        let is_none_left = moving.peek().is_none();
        let is_over = lasted_ms >= TURN_MOST_MS || lasted_ms >= TURN_LEAST_MS && moving.all(|man| man.is_resting);
        if is_none_left || is_over {
            let mut next: Vec<&Bounder> = men.iter().filter(|man| !self.movers.contains(&man.id)).collect();
            if next.is_empty() {
                next = men.iter().collect();
            }
            next.sort_by(|a, b| {
                b.is_hurt.cmp(&a.is_hurt).then(b.from_m.total_cmp(&a.from_m)).then(a.id.cmp(&b.id))
            });
            // Half of them, so that as many stay to cover; a man alone just goes.
            self.movers = next.iter().take(men.len().div_ceil(2)).map(|man| man.id).collect();
            self.since_ms = now_ms;
        }
        &self.movers
    }
}
