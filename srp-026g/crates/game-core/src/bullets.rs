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

/// The bullets in the air, the oldest first, and what the match does with one.
pub trait Air {
    type Bullet: Copy;

    /// How many there are.
    fn count(&self) -> usize;

    /// The bullet of a place under `count`.
    fn bullet(&self, place: usize) -> Self::Bullet;

    fn set_bullet(&mut self, place: usize, bullet: Self::Bullet);

    /// Leaves only the first `count`.
    fn keep_first(&mut self, count: usize);

    /// Flies it on to `now`.
    fn fly(&mut self, bullet: Self::Bullet, now: GameTime);

    /// Shows what they left on their way, once all have flown.
    fn show(&mut self);

    fn is_over(&self, bullet: Self::Bullet) -> bool;

    /// Gives up what it took of the match's.
    fn end(&mut self, bullet: Self::Bullet, goes: Goes);
}

/// Flies all on to `now`, and takes away those that are over then.
pub fn fly(air: &mut impl Air, now: GameTime) {
    let count = air.count();
    if count == 0 {
        return;
    }
    for place in 0..count {
        air.fly(air.bullet(place), now);
    }
    air.show();
    let mut kept = 0;
    for place in 0..count {
        let bullet = air.bullet(place);
        if air.is_over(bullet) {
            air.end(bullet, Goes::Over);
            continue;
        }
        if kept != place {
            air.set_bullet(kept, bullet);
        }
        kept += 1;
    }
    air.keep_first(kept);
}

/// Takes the oldest away, for a new one's room.
pub fn give_way(air: &mut impl Air) {
    if let Some(oldest) = take_oldest(air) {
        air.end(oldest, Goes::Over);
    }
}

/// Forgets them all.
pub fn forget(air: &mut impl Air) {
    while let Some(oldest) = take_oldest(air) {
        air.end(oldest, Goes::Forgotten);
    }
}

fn take_oldest<A: Air>(air: &mut A) -> Option<A::Bullet> {
    let last = air.count().checked_sub(1)?;
    let oldest = air.bullet(0);
    for place in 0..last {
        air.set_bullet(place, air.bullet(place + 1));
    }
    air.keep_first(last);
    Some(oldest)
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
        type Bullet = u32;
        fn count(&self) -> usize {
            self.bullets.len()
        }
        fn bullet(&self, place: usize) -> u32 {
            self.bullets[place]
        }
        fn set_bullet(&mut self, place: usize, bullet: u32) {
            self.bullets[place] = bullet;
        }
        fn keep_first(&mut self, count: usize) {
            self.bullets.truncate(count);
        }
        fn fly(&mut self, bullet: u32, now: GameTime) {
            self.now = now.0;
            self.done.push((bullet, "flies"));
        }
        fn show(&mut self) {
            self.done.push((0, "shows"));
        }
        fn is_over(&self, bullet: u32) -> bool {
            bullet <= self.now
        }
        fn end(&mut self, bullet: u32, goes: Goes) {
            self.done.push((bullet, if goes == Goes::Over { "is over" } else { "is forgotten" }));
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
