//! What a man says while he fights, of itself: a shout now and then, and that he reloads as he begins to.

use mission::words::Bark;

/// How often a fighting man has something to shout. How often he is heard is the match's to say.
const EVERY_MS: u32 = 5_000;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Shouts {
    /// When he has something to shout next. None: he does not fight.
    next: Option<u32>,
    /// When the reload that he has said last began.
    said_of: Option<u32>,
}

impl Shouts {
    /// What he says at `now`. `reload`: when his last reload began and when it is over.
    pub(super) fn step(&mut self, now: u32, is_fighting: bool, reload: Option<(u32, u32)>) -> Option<Bark> {
        if !is_fighting {
            self.next = None;
            return None;
        }
        // The first shout stands off the call with which the fight began.
        let next = *self.next.get_or_insert(now.saturating_add(EVERY_MS));
        let begun = reload.filter(|&(at, until)| (at..until).contains(&now) && self.said_of != Some(at));
        if let Some((at, _)) = begun {
            self.said_of = Some(at);
            return Some(Bark::Reloading);
        }
        (now >= next).then(|| {
            self.next = Some(now.saturating_add(EVERY_MS));
            Bark::Shout
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fighting_man_shouts_now_and_then() {
        let mut shouts = Shouts::default();
        let said = (0..=2 * EVERY_MS).step_by(100).filter_map(|now| shouts.step(now, true, None).map(|what| (now, what)));
        assert_eq!(said.collect::<Vec<_>>(), [(EVERY_MS, Bark::Shout), (2 * EVERY_MS, Bark::Shout)]);
    }

    #[test]
    fn a_reload_is_said_once_as_it_begins_and_only_in_a_fight() {
        let mut shouts = Shouts::default();
        assert_eq!(shouts.step(100, false, Some((50, 2_000))), None);
        assert_eq!(shouts.step(200, true, Some((50, 2_000))), Some(Bark::Reloading));
        assert_eq!(shouts.step(300, true, Some((50, 2_000))), None);
        assert_eq!(shouts.step(2_500, true, Some((50, 2_000))), None);
        assert_eq!(shouts.step(3_000, true, Some((2_900, 4_000))), Some(Bark::Reloading));
    }
}
