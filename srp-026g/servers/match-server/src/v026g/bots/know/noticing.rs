//! How long a bot takes to notice a man whom leaves hide, and when it loses him behind them ([`Noticing`]).
//!
//! A bot's rays and its bullets go through leaves, a player's eye does not (`leaves.rs`). How people do was read from 480 live
//! matches of December 2026 (13,485 fights): up to about a third of a man hidden they open fire at him as at one in the open, then
//! less and less, and at one hidden whole hardly ever. So does the gauge here: a man in a clear line is noticed when it is full, and
//! it fills the slower the less of him is to be seen. With these times bots open fire at a man who has just come into line, and has not
//! fired, about as often as people do, however much of him is hidden.
//!
//! - The whole takes the delay every sight has (`sense::notice_ms`, the skill's factor in it) and on top what the leaves add: nothing
//!   up to [`FREE_HIDDEN`], `sense.leaves_s` seconds for a man half hidden, more for one hidden better ([`LEAVES_TIMES`]). The skill
//!   does not touch the second part.
//! - It fills from look to look, as he was seen at the look before, and stands still while the line is broken. In the open it is the
//!   plain delay, so what it holds counts as he steps into the leaves or out of them; a break over [`BREAK_MS`] empties it.
//! - He gives himself away ([`GivenAway`]): near by, by a hit, or by firing at this bot the leaves count for nothing; a shot at
//!   another, or a mate's death by his hand, halves their part for [`SHOT_MS`].
//! - A bush is no fort ([`Known`]): within [`KNOWN_M`] of the place where the bot itself noticed him or heard him the leaves' part is
//!   halved for [`KNOWN_MS`], and of the place where it saw him fire for [`NEST_MS`]; where he has fired [`NEST_BURSTS`] bursts it is
//!   quartered. A bot cannot always go to such a bush, and he could rest in it till he is forgotten. Who slips away behind leaves is
//!   hidden as before. What its mates call out does not count: they call out every sight, and nobody would be hidden from a team. What
//!   every map shows of him (Catch the Artifact's holder) counts as a place where the bot heard him.
//! - A man once noticed stays so, unless leaves hide [`DEEP_HIDDEN`] of him for [`DEEP_MS`] with no break and he has not fired for
//!   [`QUIET_MS`]: then his sight ends, and he has to be noticed anew.
//!
//! He is a sight from the look on that leaves no more of the gauge than the plain delay, and noticed when that rest is over, as any
//! man seen. Until then he is no sight at all: no track, no callout, and his sounds are heard as those of a man out of sight.
//!
//! To a bot that is not alarmed he is no sight before the whole is over ([`Open::Unseen`]). Half way it has a glimpse of him.

use std::time::Duration;

use mapdata::Vec3;

use super::super::leaves::Leaves;
use super::super::view::{Place, still_eye};
use super::memory::SIGHT_UNTESTED_MS;

/// Up to this share of him hidden a man is seen as in the open.
const FREE_HIDDEN: f32 = 0.3;
/// What the leaves add to the noticing of a man so much hidden, in `sense.leaves_s`; straight lines between.
const LEAVES_TIMES: [(f32, f32); 5] = [(FREE_HIDDEN, 0.0), (0.5, 1.0), (0.7, 2.0), (0.85, 4.0), (1.0, 6.0)];
/// A break of the line to him longer than this empties the gauge, ms; a man noticed no longer ago than this is still noticed.
const BREAK_MS: u32 = 1_000;
/// A man as near as this is noticed as in the open, metres: chosen, not measured (people at under 20 m see through leaves hardly
/// better).
pub(in super::super) const NEAR_M: f32 = 5.0;
/// How long a shot of his counts, ms.
pub(in super::super) const SHOT_MS: u32 = 1_000;
/// What is left of the leaves' part of the delay while a shot of his counts.
const SHOT_LEAVES: f32 = 0.5;
/// He fires at the bot when his view is this near the line to its chest, degrees.
pub(in super::super) const AIMED_DEG: f32 = 6.0;
/// A man is at a place the bot knows of within this of it, metres...
pub(super) const KNOWN_M: f32 = 8.0;
/// ...and this long after it learned of it, ms, where it saw or heard him...
const KNOWN_MS: u32 = 20_000;
/// ...and where it saw him fire...
const NEST_MS: u32 = 60_000;
/// ...and then this much of the leaves' part of the delay is left...
const KNOWN_LEAVES: f32 = 0.5;
/// ...or this much, once he has fired so many bursts from there.
const NEST_LEAVES: f32 = 0.25;
const NEST_BURSTS: u32 = 2;
/// Shots farther apart than this are two bursts, ms.
const BURST_MS: u32 = 1_000;
/// A noticed man is lost when leaves hide this much of him and more...
const DEEP_HIDDEN: f32 = 0.7;
/// ...for this long with no break, ms...
const DEEP_MS: u32 = 2_000;
/// ...and his last shot is this long ago, ms.
const QUIET_MS: u32 = 5_000;

/// This much of the noticing done is a glimpse.
const GLIMPSE: f32 = 0.5;

/// How long a man takes to be noticed in the open, ms, and what he is to the bot until then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Open {
    /// A sight, whose delay runs (`sense::notice_ms`).
    Delay(u32),
    /// Nobody: the bot is not sure that there is a man (`alert::Eyes::sure_after`).
    Unseen(u32),
}

impl Open {
    pub(in super::super) fn unseen(after: Duration) -> Self {
        Self::Unseen(u32::try_from(after.as_millis()).unwrap_or(u32::MAX))
    }

    fn ms(self) -> u32 {
        match self {
            Self::Delay(ms) | Self::Unseen(ms) => ms,
        }
    }
}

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
    /// Where he stands.
    pub(in super::super) at: Vec3,
    /// The information clock, ms (`MatchView::clock`).
    pub(in super::super) time: u32,
    /// The share of him leaves hide (`Leaves::hidden`), 0..=1.
    pub(in super::super) hidden: f32,
    pub(in super::super) open: Open,
    pub(in super::super) given_away: GivenAway,
    /// Every map shows him about here ([`super::TeamKnowledge::shown_at`]).
    pub(in super::super) expected: bool,
    /// His last shot, if the view still has one: when, and where he stood.
    pub(in super::super) fired: Option<(u32, Vec3)>,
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

/// What the leaves add for a man of whom they hide `hidden`, in `sense.leaves_s` ([`LEAVES_TIMES`]).
fn leaves_times(hidden: f32) -> f32 {
    let mut below = LEAVES_TIMES[0];
    for point in LEAVES_TIMES {
        if hidden <= point.0 {
            let part = if point.0 > below.0 { (hidden - below.0) / (point.0 - below.0) } else { 0.0 };
            return below.1 + (point.1 - below.1) * part;
        }
        below = point;
    }
    below.1
}

/// Whether leaves that hide `hidden` of a man make him harder to notice at all.
fn hides(hidden: f32) -> bool {
    hidden > FREE_HIDDEN
}

/// What the leaves add to the noticing at `look`, ms, on the scale of `leaves_s` seconds; `known`: how much of it what the bot knows of
/// him leaves ([`Known::leaves`]).
/// For unalarmed mission guards (`Open::Unseen`): hold suspicion for this long out of LOS before decaying smoothly.
const UNSEEN_HOLD_MS: u32 = 500;
/// Suspicion decay per second after `UNSEEN_HOLD_MS` for `Open::Unseen` (PvP `Open::Delay` keeps `BREAK_MS` untouched).
const UNSEEN_DECAY_PER_S: f32 = 0.18;
/// Initial fraction credited on the first think of `Open::Unseen` (ms equivalent, capped below glimpse).
const UNSEEN_FIRST_LOOK_MS: f32 = 100.0;
/// Maximum leaves-only extra delay for unalarmed mission guards, ms.
const UNSEEN_LEAVES_CAP_MS: f32 = 4_000.0;

fn leaves_ms(look: &Look, known: f32, leaves_s: f32) -> f32 {
    let share = match look.given_away {
        GivenAway::Not => known,
        GivenAway::ByAShot => known.min(SHOT_LEAVES),
        GivenAway::Plainly => return 0.0,
    };
    let ms = share * leaves_s * 1_000.0 * leaves_times(look.hidden);
    match look.open {
        Open::Unseen(_) => ms.min(UNSEEN_LEAVES_CAP_MS),
        Open::Delay(_) => ms,
    }
}

/// Where a bot knew a man to be last, and where he fires from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Known {
    who: Place,
    at: Vec3,
    time: u32,
    nest: Option<Nest>,
}

/// The place of a man's bursts, each no farther from the first and no longer after the one before than a known place counts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Nest {
    at: Vec3,
    bursts: u32,
    /// His last shot there.
    fired: u32,
}

/// Whether a man at `at` at `time` is at the place `known`, of which the bot learned at `since` and which counts for `long`, ms.
fn is_there((known, since): (Vec3, u32), long: u32, at: Vec3, time: u32) -> bool {
    (at - known).length() <= KNOWN_M && time.saturating_sub(since) <= long
}

impl Known {
    /// How much of the leaves' part of the delay is left for the man of `look`.
    fn leaves(&self, look: &Look) -> f32 {
        match self.nest.filter(|nest| is_there((nest.at, nest.fired), NEST_MS, look.at, look.time)) {
            Some(nest) if nest.bursts >= NEST_BURSTS => NEST_LEAVES,
            Some(_) => KNOWN_LEAVES,
            None if is_there((self.at, self.time), KNOWN_MS, look.at, look.time) => KNOWN_LEAVES,
            None => 1.0,
        }
    }

    /// Takes in a shot of his at `fired` from `at`.
    fn shot(&mut self, at: Vec3, fired: u32) {
        self.nest = Some(match self.nest {
            Some(nest) if fired <= nest.fired => nest,
            Some(nest) if is_there((nest.at, nest.fired), NEST_MS, at, fired) => {
                let another = fired - nest.fired > BURST_MS;
                Nest { bursts: nest.bursts + u32::from(another), fired, ..nest }
            }
            _ => Nest { at, bursts: 1, fired },
        });
    }
}

/// What the noticing of a man not noticed yet is to the rest of the bot.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sight {
    /// Nothing: he is not seen.
    None,
    /// Nothing yet, but with this look he is half noticed.
    Glimpse,
    /// A sight with the delay every sight has: no leaves had a part in it.
    Plain,
    /// A sight that has this much of the noticing left, ms.
    Left(u32),
}

impl Sight {
    fn is_one(self) -> bool {
        matches!(self, Self::Plain | Self::Left(_))
    }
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
    /// What `look` makes of him, `before` being his last look and where the bot was with him then; `had`: his sight's delay is over;
    /// `leaves`: what the leaves add to the noticing at this look, ms.
    fn after(before: Option<(u32, Self)>, had: bool, look: &Look, leaves: f32) -> Self {
        let gap = before.map_or(0, |(at, _)| look.time.saturating_sub(at));
        let is_unseen = matches!(look.open, Open::Unseen(_));
        // For PvP (`Open::Delay`), keep the exact 480-match calibrated BREAK_MS = 1_000 ms leaves gauge untouched.
        let unbroken = gap <= SIGHT_UNTESTED_MS;
        let kept = before.map(|(_, stage)| stage).filter(|_| is_unseen || gap <= BREAK_MS);
        match kept {
            Some(Self::Noticed { deep: _ }) if is_unseen && gap > BREAK_MS => {
                let start = (UNSEEN_FIRST_LOOK_MS / (look.open.ms() as f32 + leaves).max(1.0)).min(0.25);
                Self::filling((0.0, start), Sight::None, look, leaves)
            }
            Some(Self::Noticed { deep }) => Self::noticed(deep.filter(|_| unbroken), look, leaves),
            _ if had => Self::noticed(None, look, leaves),
            Some(Self::Filling { done: before, full_ms, sight }) if is_unseen => {
                let decayed = if gap > UNSEEN_HOLD_MS {
                    (before - ((gap - UNSEEN_HOLD_MS) as f32 / 1_000.0) * UNSEEN_DECAY_PER_S).max(0.0)
                } else {
                    before
                };
                // Only add elapsed time on an unbroken look; after a real break (> SIGHT_UNTESTED_MS) keep decayed
                // suspicion without awarding phantom sight credit during the absence.
                let done = if unbroken {
                    decayed + gap as f32 / full_ms.max(1.0)
                } else if decayed <= 0.0 {
                    (UNSEEN_FIRST_LOOK_MS / full_ms.max(1.0)).min(0.25)
                } else {
                    decayed
                };
                if done >= 1.0 && sight.is_one() {
                    return Self::noticed(None, look, leaves);
                }
                Self::filling((decayed, done), sight, look, leaves)
            }
            Some(Self::Filling { done: before, full_ms, sight }) => {
                let done = if unbroken { before + gap as f32 / full_ms.max(1.0) } else { before };
                if done >= 1.0 && sight.is_one() {
                    return Self::noticed(None, look, leaves);
                }
                Self::filling((before, done), sight, look, leaves)
            }
            None if is_unseen => {
                let start = (UNSEEN_FIRST_LOOK_MS / (look.open.ms() as f32 + leaves).max(1.0)).min(0.25);
                Self::filling((0.0, start), Sight::Plain, look, leaves)
            }
            None => Self::filling((0.0, 0.0), Sight::Plain, look, leaves),
        }
    }

    /// Not noticed yet, `done` of it done, and `before` of it at the look before; `sight` what he was then.
    fn filling((before, done): (f32, f32), sight: Sight, look: &Look, leaves: f32) -> Self {
        let full_ms = look.open.ms() as f32 + leaves;
        let left_ms = (1.0 - done).max(0.0) * full_ms;
        let sight = match look.open {
            Open::Delay(open_ms) if left_ms > open_ms as f32 => Sight::None,
            Open::Delay(_) if leaves <= 0.0 && sight == Sight::Plain => Sight::Plain,
            Open::Unseen(_) if done < 1.0 && before < GLIMPSE && done >= GLIMPSE => Sight::Glimpse,
            Open::Unseen(_) if done < 1.0 => Sight::None,
            Open::Delay(_) | Open::Unseen(_) => Sight::Left(left_ms.round() as u32),
        };
        Self::Filling { done, full_ms, sight }
    }

    /// Noticed, and lost again if he has been hidden and silent for long enough.
    fn noticed(deep: Option<Deep>, look: &Look, leaves: f32) -> Self {
        if look.hidden < DEEP_HIDDEN {
            return Self::Noticed { deep: None };
        }
        let Deep { since, fired } = deep.unwrap_or(Deep { since: look.time, fired: None });
        let fired = fired.max(look.fired.map(|(fired, _)| fired));
        let quiet = fired.is_none_or(|fired| look.time.saturating_sub(fired) >= QUIET_MS);
        if quiet && look.given_away == GivenAway::Not && look.time.saturating_sub(since) >= DEEP_MS {
            return Self::filling((0.0, 0.0), Sight::None, look, leaves);
        }
        Self::Noticed { deep: Some(Deep { since, fired }) }
    }
}

/// The men a bot looks at, for the leaves that may hide them ([module](self)).
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Noticing {
    /// Each with his last look.
    men: Vec<(Place, u32, Stage)>,
    /// The places it knows of them.
    known: Vec<Known>,
}

impl Noticing {
    /// Whether the man of `look` is seen; `had`: the bot has him in sight, his sight's delay over.
    pub(in super::super) fn look(&mut self, look: &Look, had: bool, leaves_s: f32) -> bool {
        // An older one the bot may have had no line to.
        if let Some((fired, at)) = look.fired.filter(|&(fired, _)| look.time.saturating_sub(fired) <= SHOT_MS) {
            self.known_at(look.who, at, fired).shot(at, fired);
        }
        let known = self.known.iter().find(|known| known.who == look.who).map_or(1.0, |known| known.leaves(look));
        let known = if look.expected { known.min(KNOWN_LEAVES) } else { known };
        let place = self.men.iter().position(|(who, ..)| *who == look.who);
        let stage = Stage::after(place.map(|k| (self.men[k].1, self.men[k].2)), had, look, leaves_ms(look, known, leaves_s));
        if matches!(stage, Stage::Noticed { .. }) {
            self.knows(look.who, look.at, look.time);
        }
        let man = (look.who, look.time, stage);
        match place {
            Some(k) => self.men[k] = man,
            None => self.men.push(man),
        }
        match stage {
            Stage::Filling { sight, .. } => sight.is_one(),
            Stage::Noticed { .. } => true,
        }
    }

    /// Whether the look at `who` at `time` gave the bot a glimpse of him: one each time he gets half noticed.
    pub(in super::super) fn glimpsed(&self, who: Place, time: u32) -> bool {
        self.men.iter().any(|man| matches!(*man, (man, at, Stage::Filling { sight: Sight::Glimpse, .. }) if man == who && at == time))
    }

    /// The bot learned at `time` that `who` is at `at`: it noticed him, heard him or saw him fire there.
    pub(super) fn knows(&mut self, who: Place, at: Vec3, time: u32) {
        self.known_at(who, at, time);
    }

    /// What it knows of `who`, with this place unless it knows a later one.
    fn known_at(&mut self, who: Place, at: Vec3, time: u32) -> &mut Known {
        let k = self.known.iter().position(|known| known.who == who).unwrap_or_else(|| {
            self.known.push(Known { who, at, time, nest: None });
            self.known.len() - 1
        });
        let known = &mut self.known[k];
        if time >= known.time {
            (known.at, known.time) = (at, time);
        }
        known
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
        self.known.retain(|known| known.who != who);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN_MS: u32 = 300;
    const S: f32 = 2.0;

    fn look(time: u32, hidden: f32) -> Look {
        Look { who: 1, at: Vec3::default(), time, hidden, open: Open::Delay(OPEN_MS), given_away: GivenAway::Not, expected: false, fired: None }
    }

    /// Looks every `step` ms from 0 at a man of whom `hidden(t)` is hidden, each as `with` makes it: when he is a sight first, and
    /// when the bot has him, the rest of the delay over.
    fn noticed(step: u32, hidden: impl Fn(u32) -> f32, with: impl Fn(Look) -> Look) -> (u32, u32) {
        let mut noticing = Noticing::default();
        let seen = (0..300).map(|k| k * step).find(|&t| noticing.look(&with(look(t, hidden(t))), false, S)).unwrap();
        (seen, seen + noticing.left_ms(1, seen).unwrap_or(OPEN_MS))
    }

    fn whole_ms(hidden: f32) -> u32 {
        OPEN_MS + leaves_ms(&look(0, hidden), 1.0, S).round() as u32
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

    /// The more leaves hide of him the longer it takes: half 2 s more, 70 % 4 s, 85 % 8 s, all of him 12 s, even steps between; the same
    /// however far apart the looks are, but for the last of them.
    #[test]
    fn the_more_is_hidden_the_longer_it_takes() {
        for (hidden, more_ms) in [(0.31, 100.0), (0.4, 1_000.0), (0.5, 2_000.0), (0.6, 3_000.0), (0.7, 4_000.0), (0.85, 8_000.0), (1.0, 12_000.0)] {
            let leaves = leaves_ms(&look(0, hidden), 1.0, S);
            assert!((leaves - more_ms).abs() < 2.0, "{hidden}: {leaves}");
            for step in [100, 200, 300] {
                let (seen, had) = noticed(step, |_| hidden, |l| l);
                assert!(had.abs_diff(whole_ms(hidden)) <= 1, "{hidden}, looks {step} ms apart: at {had}, the whole takes {}", whole_ms(hidden));
                assert!(seen + OPEN_MS >= had, "{hidden}: a sight no sooner than the plain delay before");
            }
            let (_, had) = noticed(400, |_| hidden, |l| l);
            assert!((whole_ms(hidden) - 1..=whole_ms(hidden) + 100).contains(&had), "{hidden}: {had}");
        }
        assert_eq!(noticed(100, |_| 1.0, |l| Look { open: Open::Delay(100), ..l }).1, 12_100, "the skill's part alone is shorter");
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
        for t in (0..half).step_by(400) {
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
        assert!(!noticing.look(&look(200, 1.0), false, S), "a third is left, 4.1 s of it");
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
        let (_, shooting) = noticed(100, |_| 0.85, |l| Look { given_away: GivenAway::ByAShot, fired: Some((l.time, l.at)), ..l });
        assert!(shooting.abs_diff(OPEN_MS + (quiet - OPEN_MS) / 2) <= 2, "{shooting} of {quiet}");
    }

    /// Looks every 200 ms at a noticed man of whom `hidden(t)` is hidden and who fired at `fired`: when he is lost.
    fn lost(hidden: impl Fn(u32) -> f32, fired: Option<u32>) -> Option<u32> {
        let mut noticing = Noticing::default();
        (0..60).map(|k| 10_000 + k * 200).find(|&t| {
            let shot = fired.filter(|&at| at <= t && t - at <= 3_000);
            !noticing.look(&Look { fired: shot.map(|at| (at, Vec3::default())), ..look(t, hidden(t)) }, true, S)
        })
    }

    /// A noticed man is lost after two seconds hidden 70 % and more, not behind less, not over a gap in the leaves, and not within five
    /// seconds of his last shot.
    #[test]
    fn a_noticed_man_is_lost_only_deep_in_the_leaves_and_quiet() {
        assert_eq!(lost(|_| 0.9, None), Some(12_000));
        assert_eq!(lost(|_| 0.7, None), Some(12_000));
        assert_eq!(lost(|_| 0.69, None), None);
        assert_eq!(lost(|t| if t == 11_600 { 0.5 } else { 0.9 }, None), Some(13_800), "a gap starts it anew");
        assert_eq!(lost(|_| 0.9, Some(9_000)), Some(14_000), "his shot");
        assert_eq!(lost(|t| if t % 1_400 == 0 { 0.6 } else { 0.9 }, None), None);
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

    /// How long the bot takes to have a man again from `from` on, who is hidden 85 % at `at`, by what `noticing` knows of him.
    fn found_after(noticing: &Noticing, from: u32, at: Vec3) -> u32 {
        let mut noticing = noticing.clone();
        let there = |t| Look { at, ..look(t, 0.85) };
        let seen = (0..300).map(|k| from + k * 100).find(|&t| noticing.look(&there(t), false, S)).unwrap();
        seen + noticing.left_ms(1, seen).unwrap_or(OPEN_MS) - from
    }

    fn meters(x: f32) -> Vec3 {
        Vec3::new(x, 0.0, 0.0)
    }

    /// Where the bot knew him a moment ago he is found in half the time, however it knew; not farther off, not for ever.
    #[test]
    fn a_man_at_a_place_the_bot_knows_of_is_found_sooner() {
        let (whole, half) = (OPEN_MS + 8_000, OPEN_MS + 4_000);
        let mut heard = Noticing::default();
        assert_eq!(found_after(&heard, 5_000, meters(0.0)), whole, "nothing known");
        heard.knows(1, meters(0.0), 1_000);
        assert!(found_after(&heard, 5_000, meters(7.9)).abs_diff(half) <= 2, "heard");
        assert_eq!(found_after(&heard, 5_000, meters(8.1)), whole, "slipped away");
        assert_eq!(found_after(&heard, 21_100, meters(0.0)), whole, "too long ago");
        heard.knows(1, meters(40.0), 500);
        assert!(found_after(&heard, 5_000, meters(0.0)).abs_diff(half) <= 2, "an older report changes nothing");
        heard.forget(1);
        assert_eq!(found_after(&heard, 5_000, meters(0.0)), whole, "he died");

        let mut lost = Noticing::default();
        let gone = (0..60).map(|k| k * 200).find(|&t| !lost.look(&look(t, 0.9), true, S)).unwrap();
        assert!(found_after(&lost, gone + 2_000, meters(0.0)).abs_diff(half) <= 2, "lost where he was noticed");
        assert_eq!(found_after(&lost, gone + 2_000, meters(9.0)), whole);

        let mut glimpsed = Noticing::default();
        assert!(glimpsed.look(&look(0, 0.0), false, S));
        assert_eq!(found_after(&glimpsed, 2_000, meters(0.0)), whole, "a glimpse is no knowing");
    }

    /// Who fires from one bush again and again is found there sooner each time; from the next bush he starts anew.
    #[test]
    fn a_bush_he_keeps_firing_from_hides_him_less_each_time() {
        let mut noticing = Noticing::default();
        let fires = |noticing: &mut Noticing, from: u32, at: Vec3| {
            for fired in [from, from + 100, from + 200] {
                noticing.look(&Look { at, given_away: GivenAway::ByAShot, fired: Some((fired, at)), ..look(fired, 0.85) }, false, S);
            }
            // He rests: the gauge is empty again after the break.
            found_after(noticing, from + 5_000, at) - OPEN_MS
        };
        assert!(fires(&mut noticing, 10_000, meters(0.0)).abs_diff(4_000) <= 2, "the first burst");
        assert!(fires(&mut noticing, 20_000, meters(1.0)).abs_diff(2_000) <= 2, "the second");
        assert!(fires(&mut noticing, 30_000, meters(0.5)).abs_diff(2_000) <= 2, "and every one after");
        assert!(fires(&mut noticing, 40_000, meters(15.0)).abs_diff(4_000) <= 2, "the next bush");
        assert!(found_after(&noticing, 70_000, meters(15.0)).abs_diff(OPEN_MS + 4_000) <= 2, "half a minute of rest is not enough");
        assert_eq!(found_after(&noticing, 100_300, meters(15.0)), OPEN_MS + 8_000, "a minute is");
    }

    /// The view keeps a shot for three seconds: the place it tells of is where he fired, not where he has run to since.
    #[test]
    fn who_fires_and_runs_leaves_the_known_place_behind() {
        let mut noticing = Noticing::default();
        let fired = Some((10_000, meters(0.0)));
        for (time, x) in [(10_100, 0.0), (11_400, 7.0), (12_700, 14.0)] {
            assert!(!noticing.look(&Look { at: meters(x), fired, ..look(time, 0.85) }, false, S));
        }
        assert_eq!(found_after(&noticing, 14_000, meters(14.0)), OPEN_MS + 8_000, "the next bush hides him whole");
        assert!(found_after(&noticing, 14_000, meters(0.0)).abs_diff(OPEN_MS + 4_000) <= 2, "the first is known");
        // One burst from the next bush is his first there.
        noticing.look(&Look { at: meters(14.0), fired: Some((13_000, meters(14.0))), ..look(13_000, 0.85) }, false, S);
        assert!(found_after(&noticing, 15_000, meters(14.0)).abs_diff(OPEN_MS + 4_000) <= 2);
    }

    /// A look of a bot that is not alarmed and takes 950 ms to be sure of him.
    fn unalarmed(time: u32, hidden: f32) -> Look {
        Look { open: Open::Unseen(950), ..look(time, hidden) }
    }

    /// Such looks every 100 ms from `from` on: when the bot has a glimpse of him, and when he is a sight, his delay over.
    fn made_out(noticing: &mut Noticing, from: u32, hidden: f32) -> (Vec<u32>, u32) {
        let mut glimpses = Vec::new();
        let seen = (from..).step_by(100).find(|&t| {
            let seen = noticing.look(&unalarmed(t, hidden), false, S);
            glimpses.extend(noticing.glimpsed(1, t).then_some(t - from));
            seen
        });
        let seen = seen.unwrap();
        assert_eq!(noticing.left_ms(1, seen), Some(0));
        (glimpses, seen - from)
    }

    #[test]
    fn to_a_bot_that_is_not_alarmed_a_man_is_nobody_until_it_is_sure() {
        // First-look credit starts at 100 ms (capped 0.25) inside Open::Unseen (`S-04`).
        assert_eq!(made_out(&mut Noticing::default(), 0, 0.0), (vec![400], 900));
        assert_eq!(made_out(&mut Noticing::default(), 0, 0.5), (vec![1_400], 2_900), "the leaves' two seconds come on top");
    }

    /// Brief loss of sight preserves suspicion via smooth decay (`0.5 s` hold + `-0.18/s`); long loss resets cleanly (`S-04`).
    #[test]
    fn a_man_half_made_out_who_is_gone_for_a_while_is_made_out_anew() {
        let mut noticing = Noticing::default();
        for time in (0..=700).step_by(100) {
            assert!(!noticing.look(&unalarmed(time, 0.0), false, S));
        }
        let (_, brief_ms) = made_out(&mut noticing.clone(), 1_800, 0.0);
        assert!(brief_ms < 500, "1.1 s duck behind cover must retain suspicion ({brief_ms} ms)");
        let (_, long_ms) = made_out(&mut noticing, 7_000, 0.0);
        assert_eq!(long_ms, 900, "6.3 s absence must decay fully and start fresh");
    }

    /// Alarmed in the middle of it, the bot goes on with what it has, by the shorter delay it has now.
    #[test]
    fn a_man_half_made_out_is_noticed_soon_by_a_bot_that_is_alarmed() {
        let mut noticing = Noticing::default();
        for time in (0..=400).step_by(100) {
            assert!(!noticing.look(&unalarmed(time, 0.0), false, S));
        }
        assert!(noticing.look(&look(500, 0.0), false, S));
        assert!(noticing.left_ms(1, 500).is_some_and(|left_ms| left_ms < OPEN_MS / 2));
    }
}
