//! A man who goes with the players and stands waiting for them looks back at the last of them now and then: not each time
//! that he stops, and never on a beat.

use std::time::Duration;

use crate::run::mixed;

/// How long he looks, in milliseconds.
const LASTS_MS: (u64, u64) = (600, 1200);
/// How long after he has stopped the first look comes, in milliseconds.
const FIRST_MS: (u64, u64) = (1200, 3500);
/// How long after one look the next comes, in milliseconds.
const NEXT_MS: (u64, u64) = (4000, 9000);
/// Of so many stops, he passes one without a look.
const STOPS_TO_ONE_WITHOUT: u64 = 3;

/// The looks of one man back at those whom he waits for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Backward {
    /// What the next draw is made from, while he waits.
    stop: Option<Stop>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stop {
    drawn: u64,
    /// When the next look begins; none where this stop has none.
    next: Option<Duration>,
    until: Duration,
}

impl Backward {
    /// Takes the looks on to `now`. `last`: the last of the players, while the man stands and waits for that one and nothing
    /// else has his attention. `seed`: what tells him from another man. Gives whom he looks at now.
    pub fn go_on<P: Copy>(&mut self, now: Duration, seed: u64, last: Option<P>) -> Option<P> {
        let Some(last) = last else {
            self.stop = None;
            return None;
        };
        let stop = self.stop.get_or_insert_with(|| {
            let drawn = mixed(seed ^ now.as_millis() as u64);
            let next = (!drawn.is_multiple_of(STOPS_TO_ONE_WITHOUT)).then(|| now + between(FIRST_MS, mixed(drawn)));
            Stop { drawn, next, until: Duration::ZERO }
        });
        if stop.next.is_some_and(|next| now >= next) {
            stop.drawn = mixed(stop.drawn);
            stop.until = now + between(LASTS_MS, mixed(stop.drawn));
            stop.next = Some(stop.until + between(NEXT_MS, stop.drawn));
        }
        (now < stop.until).then_some(last)
    }
}

fn between((least, most): (u64, u64), drawn: u64) -> Duration {
    Duration::from_millis(least + drawn % (most - least + 1))
}

#[cfg(test)]
mod tests;
