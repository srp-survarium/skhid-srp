//! The bullets in the air of a match: which of them fly on, and which are over.

use engine_math::GameTime;

/// Why a bullet goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    /// It is over, which the match counts.
    Over,
    /// Its world is another's now.
    Forgotten,
}

/// The bullets in the air, the oldest first, each by its place among them, and what the match does with one.
pub trait Air {
    /// How many there are.
    fn count(&self) -> usize;

    /// Flies the bullet at a place on to `now`.
    fn fly(&mut self, place: usize, now: GameTime);

    /// Shows what they left on their way, once all have flown.
    fn show(&mut self);

    fn is_over(&self, place: usize) -> bool;

    /// The bullet at a place gives up what it took of the match's. It keeps its place until another takes it.
    fn end(&mut self, place: usize, goes: Goes);

    /// The bullet at `from` takes the place `to`, which is before it.
    fn move_to(&mut self, to: usize, from: usize);

    /// Leaves only the first `count`.
    fn keep_first(&mut self, count: usize);
}

/// Flies all on to `now`, and takes away those that are over then.
pub fn fly(air: &mut impl Air, now: GameTime) {
    let count = air.count();
    if count == 0 {
        return;
    }
    for place in 0..count {
        air.fly(place, now);
    }
    air.show();
    let mut kept = 0;
    for place in 0..count {
        if air.is_over(place) {
            air.end(place, Goes::Over);
            continue;
        }
        if kept != place {
            air.move_to(kept, place);
        }
        kept += 1;
    }
    air.keep_first(kept);
}

/// Takes the oldest away, for a new one's room.
pub fn give_way(air: &mut impl Air) {
    if air.count() != 0 {
        air.end(0, Goes::Over);
        drop_oldest(air);
    }
}

/// Forgets them all, the oldest first.
pub fn forget(air: &mut impl Air) {
    for place in 0..air.count() {
        air.end(place, Goes::Forgotten);
    }
    air.keep_first(0);
}

/// The others each take the place before theirs.
fn drop_oldest(air: &mut impl Air) {
    let last = air.count() - 1;
    for place in 0..last {
        air.move_to(place, place + 1);
    }
    air.keep_first(last);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bullets that are over at a time of their own, and what was done with them.
    #[derive(Default)]
    struct Sky {
        bullets: Vec<u32>,
        now: u32,
        done: Vec<(u32, &'static str)>,
    }

    impl Air for Sky {
        fn count(&self) -> usize {
            self.bullets.len()
        }
        fn fly(&mut self, place: usize, now: GameTime) {
            self.now = now.0;
            self.done.push((self.bullets[place], "flies"));
        }
        fn show(&mut self) {
            self.done.push((0, "shows"));
        }
        fn is_over(&self, place: usize) -> bool {
            self.bullets[place] <= self.now
        }
        fn end(&mut self, place: usize, goes: Goes) {
            self.done.push((self.bullets[place], if goes == Goes::Over { "is over" } else { "is forgotten" }));
        }
        fn move_to(&mut self, to: usize, from: usize) {
            self.bullets[to] = self.bullets[from];
        }
        fn keep_first(&mut self, count: usize) {
            self.bullets.truncate(count);
        }
    }

    #[test]
    fn those_that_are_over_go_and_the_others_keep_their_order() {
        let mut sky = Sky { bullets: vec![90, 10, 80, 20, 70], ..Sky::default() };
        fly(&mut sky, GameTime(50));
        assert_eq!(sky.bullets, [90, 80, 70]);
        assert_eq!(sky.done[5..], [(0, "shows"), (10, "is over"), (20, "is over")]);
        sky.done.clear();
        give_way(&mut sky);
        assert_eq!((&sky.bullets[..], &sky.done[..]), (&[80, 70][..], &[(90, "is over")][..]));
        forget(&mut sky);
        assert_eq!(sky.done[1..], [(80, "is forgotten"), (70, "is forgotten")]);
        sky.done.clear();
        fly(&mut sky, GameTime(60));
        give_way(&mut sky);
        assert_eq!(sky.done, []);
    }
}
