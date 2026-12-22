//! How long a bot takes to notice a man whom leaves hide, and when it loses him behind them ([`Noticing`]).
//!
//! A bot's rays and its bullets go through leaves, a player's eye does not (`leaves.rs`). How people do was read from 480 live
//! matches of December 2026 (13,485 fights): up to about a third of a man hidden they open fire at him as at one in the open, then
//! less and less, and at one hidden whole hardly ever. So does the gauge here: a man in a clear line is noticed when it is full, and
//! it fills the slower the less of him is to be seen.
//!
//! - The whole takes the delay every sight has (`sense::notice_ms`, the skill's factor in it) and `sense.leaves_s` seconds times
//!   `1 / seen - 1` on top, where `seen` is 1 up to [`FREE_HIDDEN`] hidden and falls straight to [`LEAST_SEEN`] for all of him. The
//!   second part is people's: the skill does not touch it.
//! - It fills from look to look, as he was seen at the look before, and stands still while the line is broken. In the open it is the
//!   plain delay, so what it holds counts as he steps into the leaves or out of them; a break over [`BREAK_MS`] empties it.
//! - He gives himself away ([`GivenAway`]): near by, by a hit, or by firing at this bot the leaves count for nothing; a shot at
//!   another, or a mate's death by his hand, halves their part for [`SHOT_MS`].
//! - A man once noticed stays so, unless leaves hide [`DEEP_HIDDEN`] of him for [`DEEP_MS`] with no break and he has not fired for
//!   [`QUIET_MS`]: then his sight ends, and he has to be noticed anew.
//!
//! He is a sight from the look on that leaves no more of the gauge than the plain delay, and noticed when that rest is over, as any
//! man seen. Until then he is no sight at all: no track, no callout, and his sounds are heard as those of a man out of sight.

use mapdata::Vec3;

use super::super::leaves::Leaves;
use super::super::view::{Place, still_eye};
use super::memory::SIGHT_UNTESTED_MS;

/// Up to this share of him hidden a man is seen as in the open.
const FREE_HIDDEN: f32 = 0.3;
/// How well a man is seen of whom leaves hide everything, against one in the open.
const LEAST_SEEN: f32 = 0.15;
/// A break of the line to him longer than this empties the gauge, ms; a man noticed no longer ago than this is still noticed.
const BREAK_MS: u32 = 1_000;
/// A man as near as this is noticed as in the open, metres: chosen, not measured (people at under 20 m see through leaves hardly
/// better).
pub(in super::super) const NEAR_M: f32 = 8.0;
/// How long a shot of his counts, ms.
pub(in super::super) const SHOT_MS: u32 = 1_000;
/// What is left of the leaves' part of the delay while a shot of his counts.
const SHOT_LEAVES: f32 = 0.5;
/// He fires at the bot when his view is this near the line to its chest, degrees.
pub(in super::super) const AIMED_DEG: f32 = 6.0;
/// A noticed man is lost when leaves hide this much of him and more...
const DEEP_HIDDEN: f32 = 0.85;
/// ...for this long with no break, ms...
const DEEP_MS: u32 = 2_000;
/// ...and his last shot is this long ago, ms.
const QUIET_MS: u32 = 5_000;

/// What gives a man behind leaves away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum GivenAway {
    Not,
    /// He fired, not at this bot, or killed a mate of it, a moment ago.
    ByAShot,
    /// He is near, has hit this bot or fires at it: the leaves count for nothing.
    Plainly,
}

/// One look at a man to whom the bot has a clear line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Look {
    pub(in super::super) who: Place,
    /// The information clock, ms (`MatchView::clock`).
    pub(in super::super) time: u32,
    /// The share of him leaves hide (`Leaves::hidden`), 0..=1.
    pub(in super::super) hidden: f32,
    /// How long he takes to be noticed in the open, ms (`sense::notice_ms`).
    pub(in super::super) open_ms: u32,
    pub(in super::super) given_away: GivenAway,
    /// His last shot, if the view still has one.
    pub(in super::super) fired: Option<u32>,
}

#[cfg(test)]
thread_local! {
    static ASKED: std::cell::Cell<[u64; 2]> = const { std::cell::Cell::new([0; 2]) };
}

/// The answer of `Leaves::hidden` to `ask`. The bench counts the questions, and their time.
pub(in super::super) fn asked(ask: impl FnOnce() -> f32) -> f32 {
    #[cfg(test)]
    let begun = std::time::Instant::now();
    let hidden = ask();
    #[cfg(test)]
    ASKED.with(|asked| {
        let [questions, ns] = asked.get();
        asked.set([questions + 1, ns + begun.elapsed().as_nanos() as u64]);
    });
    hidden
}

/// The questions asked so far, and the time their answers took, ns.
#[cfg(test)]
pub(in super::super) fn asks() -> [u64; 2] {
    ASKED.with(std::cell::Cell::get)
}

/// Whether leaves would keep a bot, its eye at `eye`, from noticing a man who stands at `feet` as soon as in the open: then its look
/// at the place does not say that nobody is there. `leaves_s`: `SenseTuning::leaves_s`.
pub(in super::super) fn would_hide(leaves: &Leaves, leaves_s: f32, eye: Vec3, feet: Vec3) -> bool {
    leaves_s > 0.0 && (still_eye(feet, false) - eye).length() > NEAR_M && hides(asked(|| leaves.hidden(eye, feet, false)))
}

/// How well a man is seen of whom leaves hide `hidden`, against one in the open.
fn seen_share(hidden: f32) -> f32 {
    1.0 - (1.0 - LEAST_SEEN) * ((hidden - FREE_HIDDEN) / (1.0 - FREE_HIDDEN)).clamp(0.0, 1.0)
}

/// Whether leaves that hide `hidden` of a man make him harder to notice at all.
fn hides(hidden: f32) -> bool {
    hidden > FREE_HIDDEN
}

/// What the leaves add to the noticing at `look`, ms, on the scale of `leaves_s` seconds.
fn leaves_ms(look: &Look, leaves_s: f32) -> f32 {
    let share = match look.given_away {
        GivenAway::Not => 1.0,
        GivenAway::ByAShot => SHOT_LEAVES,
        GivenAway::Plainly => return 0.0,
    };
    share * leaves_s * 1_000.0 * (1.0 / seen_share(look.hidden) - 1.0)
}

/// What the noticing of a man not noticed yet is to the rest of the bot.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sight {
    /// Nothing: he is not seen.
    None,
    /// A sight with the delay every sight has: no leaves had a part in it.
    Plain,
    /// A sight that has this much of the noticing left, ms.
    Left(u32),
}

/// Nearly all of a noticed man is hidden: since when, with no break, and his last shot known.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Deep {
    since: u32,
    fired: Option<u32>,
}

/// Where a bot is with one man it looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Not noticed: the share of the noticing done, and how long the whole takes as he was seen at the last look, ms.
    Filling { done: f32, full_ms: f32, sight: Sight },
    Noticed { deep: Option<Deep> },
}

impl Stage {
    /// What `look` makes of him, `before` being his last look and where the bot was with him then; `had`: his sight's delay is over.
    fn after(before: Option<(u32, Self)>, had: bool, look: &Look, leaves_s: f32) -> Self {
        let gap = before.map_or(0, |(at, _)| look.time.saturating_sub(at));
        // No look for longer than the thinks are apart: the line was broken.
        let unbroken = gap <= SIGHT_UNTESTED_MS;
        match before.map(|(_, stage)| stage).filter(|_| gap <= BREAK_MS) {
            Some(Self::Noticed { deep }) => Self::noticed(deep.filter(|_| unbroken), look, leaves_s),
            _ if had => Self::noticed(None, look, leaves_s),
            Some(Self::Filling { done, full_ms, sight }) => {
                let done = if unbroken { done + gap as f32 / full_ms.max(1.0) } else { done };
                if done >= 1.0 && sight != Sight::None {
                    return Self::noticed(None, look, leaves_s);
                }
                Self::filling(done, sight, look, leaves_s)
            }
            None => Self::filling(0.0, Sight::Plain, look, leaves_s),
        }
    }

    /// Not noticed yet, `done` of it done; `sight` what he was at the look before.
    fn filling(done: f32, sight: Sight, look: &Look, leaves_s: f32) -> Self {
        let leaves = leaves_ms(look, leaves_s);
        let (open_ms, full_ms) = (look.open_ms as f32, look.open_ms as f32 + leaves);
        let left_ms = (1.0 - done).max(0.0) * full_ms;
        let sight = if left_ms > open_ms {
            Sight::None
        } else if leaves <= 0.0 && sight == Sight::Plain {
            Sight::Plain
        } else {
            Sight::Left(left_ms.round() as u32)
        };
        Self::Filling { done, full_ms, sight }
    }

    /// Noticed, and lost again if he has been hidden and silent for long enough.
    fn noticed(deep: Option<Deep>, look: &Look, leaves_s: f32) -> Self {
        if look.hidden < DEEP_HIDDEN {
            return Self::Noticed { deep: None };
        }
        let Deep { since, fired } = deep.unwrap_or(Deep { since: look.time, fired: None });
        let fired = fired.max(look.fired);
        let quiet = fired.is_none_or(|fired| look.time.saturating_sub(fired) >= QUIET_MS);
        if quiet && look.given_away == GivenAway::Not && look.time.saturating_sub(since) >= DEEP_MS {
            return Self::filling(0.0, Sight::None, look, leaves_s);
        }
        Self::Noticed { deep: Some(Deep { since, fired }) }
    }
}

/// The men a bot looks at, for the leaves that may hide them ([module](self)).
#[derive(Clone, Debug, Default)]
pub(super) struct Noticing {
    /// Each with his last look.
    men: Vec<(Place, u32, Stage)>,
}

impl Noticing {
    /// Whether the man of `look` is seen; `had`: the bot has him in sight, his sight's delay over.
    pub(super) fn look(&mut self, look: &Look, had: bool, leaves_s: f32) -> bool {
        let place = self.men.iter().position(|(who, ..)| *who == look.who);
        let stage = Stage::after(place.map(|k| (self.men[k].1, self.men[k].2)), had, look, leaves_s);
        let man = (look.who, look.time, stage);
        match place {
            Some(k) => self.men[k] = man,
            None => self.men.push(man),
        }
        !matches!(stage, Stage::Filling { sight: Sight::None, .. })
    }

    /// What is left of the delay of the sight of `who` at `time`, ms, if leaves had a part in it.
    pub(super) fn left_ms(&self, who: Place, time: u32) -> Option<u32> {
        self.men.iter().find_map(|man| match *man {
            (man, at, Stage::Filling { sight: Sight::Left(left_ms), .. }) if man == who && at == time => Some(left_ms),
            _ => None,
        })
    }

    /// He died: whoever comes back in his place is another man.
    pub(super) fn forget(&mut self, who: Place) {
        self.men.retain(|(man, ..)| *man != who);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN_MS: u32 = 300;
    const S: f32 = 2.0;

    fn look(time: u32, hidden: f32) -> Look {
        Look { who: 1, time, hidden, open_ms: OPEN_MS, given_away: GivenAway::Not, fired: None }
    }

    /// Looks every `step` ms from 0 at a man of whom `hidden(t)` is hidden, each as `with` makes it: when he is a sight first, and
    /// when the bot has him, the rest of the delay over.
    fn noticed(step: u32, hidden: impl Fn(u32) -> f32, with: impl Fn(Look) -> Look) -> (u32, u32) {
        let mut noticing = Noticing::default();
        let seen = (0..300).map(|k| k * step).find(|&t| noticing.look(&with(look(t, hidden(t))), false, S)).unwrap();
        (seen, seen + noticing.left_ms(1, seen).unwrap_or(OPEN_MS))
    }

    fn whole_ms(hidden: f32) -> u32 {
        OPEN_MS + leaves_ms(&look(0, hidden), S).round() as u32
    }

    /// Up to 30 % hidden he is seen at the first look, with the delay every sight has, and so at every look after.
    #[test]
    fn a_man_behind_thin_leaves_is_seen_as_in_the_open() {
        for hidden in [0.0, 0.1, 0.3] {
            let mut noticing = Noticing::default();
            for time in (1_000..5_000).step_by(200) {
                assert!(noticing.look(&look(time, hidden), false, S), "{hidden}");
                assert_eq!(noticing.left_ms(1, time), None, "the sight asks its own delay");
            }
        }
    }

    /// The more leaves hide of him the longer it takes, by the numbers it was made with: half 0.6 s more, 70 % 1.9 s, 85 % 4 s, all
    /// of him 11.3 s; the same however far apart the looks are, but for the last of them.
    #[test]
    fn the_more_is_hidden_the_longer_it_takes() {
        for (hidden, more_ms) in [(0.31, 25.0), (0.5, 642.0), (0.7, 1_889.0), (0.85, 4_021.5), (1.0, 11_333.0)] {
            assert!((leaves_ms(&look(0, hidden), S) - more_ms).abs() < 2.0, "{hidden}: {}", leaves_ms(&look(0, hidden), S));
            for step in [100, 200, 300] {
                let (seen, had) = noticed(step, |_| hidden, |l| l);
                assert!(had.abs_diff(whole_ms(hidden)) <= 1, "{hidden}, looks {step} ms apart: at {had}, the whole takes {}", whole_ms(hidden));
                assert!(seen + OPEN_MS >= had, "{hidden}: a sight no sooner than the plain delay before");
            }
            let (_, had) = noticed(400, |_| hidden, |l| l);
            assert!((whole_ms(hidden) - 1..=whole_ms(hidden) + 100).contains(&had), "{hidden}: {had}");
        }
        assert_eq!(noticed(100, |_| 1.0, |l| Look { open_ms: 100, ..l }).1, 11_433, "the skill's part alone is shorter");
    }

    /// Switched off, leaves hide nobody.
    #[test]
    fn with_no_seconds_leaves_hide_nobody() {
        let mut noticing = Noticing::default();
        assert!(noticing.look(&look(0, 1.0), false, 0.0));
        assert_eq!(noticing.left_ms(1, 0), None);
    }

    /// Out of the leaves the gauge goes on as in the open with what it holds: half full, half the open delay is left.
    #[test]
    fn a_man_who_steps_out_of_the_leaves_is_noticed_with_what_the_gauge_holds() {
        let mut noticing = Noticing::default();
        let half = whole_ms(0.7) / 2;
        for t in [0, half / 3, 2 * half / 3] {
            assert!(!noticing.look(&look(t, 0.7), false, S));
        }
        assert!(noticing.look(&look(half, 0.0), false, S));
        let left = noticing.left_ms(1, half).unwrap();
        assert!(left.abs_diff(OPEN_MS / 2) <= 1, "{left}");
        assert_eq!(noticing.left_ms(1, half + 50), None, "of that look alone");
        assert!(noticing.look(&look(half + 200, 0.7), true, S), "and back behind them he stays noticed");
    }

    /// One look at him in the open does not make him noticed: hidden before the plain delay is over, he has the rest of the gauge
    /// before him; hidden after it he stays noticed.
    #[test]
    fn a_man_who_steps_into_the_leaves_keeps_what_the_gauge_holds() {
        let mut noticing = Noticing::default();
        assert!(noticing.look(&look(0, 0.0), false, S));
        assert!(!noticing.look(&look(200, 1.0), false, S), "a third is left, 3.9 s of it");
        let seen = (1..100).map(|k| 200 + k * 200).find(|&t| noticing.look(&look(t, 1.0), false, S)).unwrap();
        let (had, rest) = (seen + noticing.left_ms(1, seen).unwrap(), whole_ms(1.0) / 3);
        assert!(had.abs_diff(200 + rest) <= 2, "at {had}, {rest} ms after he stepped in");

        let mut noticing = Noticing::default();
        assert!(noticing.look(&look(0, 0.0), false, S));
        assert!(noticing.look(&look(200, 0.35), false, S), "little is left: he stays a sight");
        assert_eq!(noticing.left_ms(1, 200), Some(whole_ms(0.35).div_ceil(3)));

        let mut noticing = Noticing::default();
        assert!(noticing.look(&look(0, 0.0), false, S));
        assert!(noticing.look(&look(300, 1.0), false, S), "noticed by then");
        assert_eq!(noticing.left_ms(1, 300), None);
        assert!(noticing.look(&look(600, 1.0), false, S));
    }

    /// A break of the line of a second keeps the gauge, a longer one empties it.
    #[test]
    fn a_break_of_the_line_over_a_second_empties_the_gauge() {
        let had_after = |gap: u32| {
            let mut noticing = Noticing::default();
            for t in (0..=1_500).step_by(100) {
                assert!(!noticing.look(&look(t, 0.7), false, S));
            }
            let seen = (0..60).map(|k| 1_500 + gap + k * 100).find(|&t| noticing.look(&look(t, 0.7), false, S)).unwrap();
            seen + noticing.left_ms(1, seen).unwrap() - 1_500 - gap
        };
        assert!(had_after(1_000).abs_diff(whole_ms(0.7) - 1_500) <= 2, "the break added nothing: {}", had_after(1_000));
        assert!(had_after(1_100).abs_diff(whole_ms(0.7)) <= 2, "{}", had_after(1_100));
    }

    /// Near, or firing at the bot, he is noticed as in the open, no sooner; a shot at another halves the leaves' part.
    #[test]
    fn what_gives_him_away() {
        let mut noticing = Noticing::default();
        assert!(noticing.look(&Look { given_away: GivenAway::Plainly, ..look(0, 1.0) }, false, S));
        assert_eq!(noticing.left_ms(1, 0), None, "the delay every sight has");
        // A while behind the leaves, then his shot at the bot: what the gauge holds counts, and he is seen at once.
        assert!(!noticing.look(&look(5_000, 1.0), false, S));
        assert!(!noticing.look(&look(5_400, 1.0), false, S));
        assert!(noticing.look(&Look { given_away: GivenAway::Plainly, ..look(5_800, 1.0) }, false, S));
        assert!(noticing.left_ms(1, 5_800).unwrap() < OPEN_MS);

        let (_, quiet) = noticed(100, |_| 0.85, |l| l);
        let (_, shooting) = noticed(100, |_| 0.85, |l| Look { given_away: GivenAway::ByAShot, fired: Some(l.time), ..l });
        assert!(shooting.abs_diff(OPEN_MS + (quiet - OPEN_MS) / 2) <= 2, "{shooting} of {quiet}");
    }

    /// Looks every 200 ms at a noticed man of whom `hidden(t)` is hidden and who fired at `fired`: when he is lost.
    fn lost(hidden: impl Fn(u32) -> f32, fired: Option<u32>) -> Option<u32> {
        let mut noticing = Noticing::default();
        (0..60).map(|k| 10_000 + k * 200).find(|&t| {
            let shot = fired.filter(|&at| at <= t && t - at <= 3_000);
            !noticing.look(&Look { fired: shot, ..look(t, hidden(t)) }, true, S)
        })
    }

    /// A noticed man is lost after two seconds nearly wholly hidden, not behind less, not over a gap in the leaves, and not within
    /// five seconds of his last shot.
    #[test]
    fn a_noticed_man_is_lost_only_deep_in_the_leaves_and_quiet() {
        assert_eq!(lost(|_| 0.9, None), Some(12_000));
        assert_eq!(lost(|_| 0.84, None), None);
        assert_eq!(lost(|t| if t == 11_600 { 0.5 } else { 0.9 }, None), Some(13_800), "a gap starts it anew");
        assert_eq!(lost(|_| 0.9, Some(9_000)), Some(14_000), "his shot");
        assert_eq!(lost(|t| if t % 1_400 == 0 { 0.7 } else { 0.9 }, None), None);
    }

    /// Lost, he has to be noticed anew, whatever the bot saw of him a moment ago.
    #[test]
    fn a_lost_man_is_noticed_anew() {
        let mut noticing = Noticing::default();
        let gone = (0..60).map(|k| k * 200).find(|&t| !noticing.look(&look(t, 0.9), true, S)).unwrap();
        assert!(!noticing.look(&look(gone + 200, 0.9), false, S));
        assert!(noticing.look(&look(gone + 400, 0.0), false, S), "out of the leaves");
        assert!(noticing.left_ms(1, gone + 400).is_some_and(|left| left > OPEN_MS / 2 && left < OPEN_MS));
    }
}
