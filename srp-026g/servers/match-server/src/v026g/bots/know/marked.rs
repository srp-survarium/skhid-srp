//! The man whose dot every player's map shows with the prize (Catch the Artifact's carrier, Artifact Hunt's: `HUD-LEDGER.md`,
//! `ArtefactOnMap`), as one side knows him ([`Marked`]), the one rule of when a man stays where he is ([`Trail`]), and that of when one who
//! is to bring the prize home does not come ([`Homeward`]). A side reads him at every world, whether its bot lives or not: a dead player
//! still has the map before him.

use std::collections::VecDeque;

use mapdata::Vec3;

use super::super::side::Side;
use super::super::view::{ArtefactOnMap, MatchView, Place, PlaceView};

/// A man stays from when he was within this of where he is now for [`STAY_MS`], metres ...
const STAY_M: f32 = 5.0;
const STAY_MS: u32 = 10_000;
/// ... or within [`LEAVE_M`] of it for so long (he goes from corner to corner of one room) ...
const LONG_MS: u32 = 20_000;
/// ... until he is farther than this from where he was then, metres.
const LEAVE_M: f32 = 10.0;

/// A place on the map, which shows no height: x and z, metres.
type Dot = [f32; 2];

fn apart_m(a: Dot, b: Dot) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Where a man was in each world, and whether he stays there.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Trail {
    /// By the world's time: the last [`LONG_MS`], and the one before them.
    dots: VecDeque<(u32, Dot)>,
    /// Where he was when his stay began, and when that was, while it lasts.
    home: Option<(Dot, u32)>,
}

impl Trail {
    /// The world of `now` has him at `dot`.
    pub(in super::super) fn world(&mut self, now: u32, dot: Dot) {
        self.dots.push_back((now, dot));
        while self.dots.get(1).is_some_and(|&(at, _)| at + LONG_MS <= now) {
            self.dots.pop_front();
        }
        let left = self.home.is_some_and(|(home, _)| apart_m(home, dot) > LEAVE_M);
        if self.home.is_none() || left {
            let begins = self.kept_within(STAY_M, STAY_MS) || self.kept_within(LEAVE_M, LONG_MS);
            self.home = begins.then_some((dot, now));
        }
    }

    /// Whether he was within `metres` of his last dot for `span_ms` and more.
    fn kept_within(&self, metres: f32, span_ms: u32) -> bool {
        self.dots.back().is_some_and(|&(now, last)| {
            let near = self.dots.iter().rev().take_while(|(_, dot)| apart_m(*dot, last) < metres).last();
            near.is_some_and(|&(first, _)| first + span_ms <= now)
        })
    }

    /// Whether he stayed at the last world.
    pub(in super::super) fn stays(&self) -> bool {
        self.home.is_some()
    }
}

/// A man who brings the prize home has this much less of his way left than ever before, metres ...
const NEARER_M: f32 = 5.0;
/// ... within this time, in which he walks as far as forty: one who has not is late, whether he stays somewhere or walks to and fro
/// (GUESS).
const COMES_MS: u32 = 15_000;

/// How a man who has the prize gets on with it to his home: by the way he has left, for one who goes round a building comes no nearer across.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Homeward {
    /// He had `nearest_m` left `at`, and no less since.
    Comes { nearest_m: f32, at: u32 },
    /// He is late, `since` then.
    Late { nearest_m: f32, since: u32 },
}

impl Homeward {
    /// At `now` he has `left_m` left. `stays_since`: since when he stays where he is, if he does; his lateness is taken for the rest of that
    /// stay.
    fn walked(self, left_m: f32, now: u32, stays_since: Option<u32>) -> Self {
        let (Self::Comes { nearest_m, .. } | Self::Late { nearest_m, .. }) = self;
        match self {
            _ if left_m <= nearest_m - NEARER_M => Self::Comes { nearest_m: left_m, at: now },
            Self::Comes { at, .. } if at + COMES_MS <= now => Self::Late { nearest_m, since: stays_since.unwrap_or(now) },
            Self::Comes { .. } | Self::Late { .. } => self,
        }
    }
}

/// Two heights this near each other at one place on the map are one floor, metres.
const ONE_FLOOR_M: f32 = 1.5;
/// A floor seen empty is looked at again after so long, ms: a man behind a crate on it is missed by one look (GUESS).
const EMPTY_MS: u32 = 15_000;

pub(in super::super) fn one_floor(a: f32, b: f32) -> bool {
    (a - b).abs() < ONE_FLOOR_M
}

/// Whether `feet` are at this spot: so near it across the ground, and on its floor. Whoever is right under it is not.
pub(in super::super) fn is_at(feet: Vec3, spot: Vec3, within_m: f32) -> bool {
    feet.distance_xz(spot) <= within_m && one_floor(feet.y, spot.y)
}

/// The marked man as a side knows him.
#[derive(Clone, Debug)]
pub(super) struct Marked {
    pub(super) who: Place,
    trail: Trail,
    /// How he gets on with it to his home; none where the prize is brought to none.
    homeward: Option<Homeward>,
    /// The height the side has him at: where he took the prize, if the world before showed it lying; since then where its bot sensed
    /// him, and its guesses ([`Self::floor`]).
    height: Option<f32>,
    /// The floor its bot looks at and does not see him on, and since when.
    bare: Option<(f32, u32)>,
    /// The floors it saw empty, and when.
    empty: Vec<(f32, u32)>,
}

impl Marked {
    /// What `own` makes of the world of `now`, whose worlds till now gave `last` and showed the prize as `before`. A new man, and one
    /// whose dot was gone, starts afresh.
    pub(super) fn world(last: Option<Self>, own: Side, before: Option<ArtefactOnMap>, view: &MatchView, now: u32) -> Option<Self> {
        let man = marked_man(view, own)?;
        let mut marked = last.filter(|last| last.who == man.place).unwrap_or_else(|| Self {
            who: man.place,
            trail: Trail::default(),
            homeward: None,
            height: match before {
                Some(ArtefactOnMap::Lying { at, .. }) => Some(at.y),
                Some(ArtefactOnMap::Carried { .. }) | None => None,
            },
            bare: None,
            empty: Vec::new(),
        });
        let feet = man.fix_feet.unwrap_or(man.feet);
        marked.trail.world(now, [feet.x, feet.z]);
        Some(marked)
    }

    /// What he has left of his way home at `now`, metres, as `left_m` tells it of a man and where he is; nothing where the prize is brought
    /// nowhere, and while no way is known.
    pub(super) fn way_home(&mut self, now: u32, left_m: impl FnOnce(Place, Vec3) -> Option<f32>) {
        let Some(left_m) = self.found(now).and_then(|found| left_m(found.who, found.at)) else {
            return;
        };
        let till_now = self.homeward.unwrap_or(Homeward::Comes { nearest_m: left_m, at: now });
        self.homeward = Some(till_now.walked(left_m, now, self.trail.home.map(|(_, since)| since)));
    }

    /// The side's bot saw or heard him at `height`: he is there, whatever it took for empty.
    pub(super) fn sensed(&mut self, height: f32) {
        self.height = Some(height);
        self.bare = None;
        self.empty.retain(|&(floor, _)| !one_floor(floor, height));
    }

    /// His floor among the heights `floors` one can walk on where his dot is, as the side takes it at `now`: the nearest to where it had
    /// him last (so the guess goes up a stair with him), with nothing known the lowest, where one looks first; not one it saw empty
    /// while there is another. With no floor there, where it had him last.
    pub(super) fn floor(&mut self, floors: &[f32], now: u32) -> Option<f32> {
        self.empty.retain(|&(_, seen)| now.saturating_sub(seen) < EMPTY_MS);
        let away = |floor: f32| self.height.map_or(floor, |last| (floor - last).abs());
        let is_empty = |floor: f32| self.empty.iter().any(|&(empty, _)| one_floor(empty, floor));
        let first = floors.iter().copied().min_by(|&a, &b| is_empty(a).cmp(&is_empty(b)).then(away(a).total_cmp(&away(b))));
        self.height = first.or(self.height);
        self.height
    }

    /// The side's bot does not see him at `now`, and has `floor` before its eyes (`in_sight`) or not. In sight for `notice_ms`, the time
    /// it takes to notice a man there, that floor is empty.
    pub(super) fn looked(&mut self, floor: f32, in_sight: bool, notice_ms: u32, now: u32) {
        let since = self.bare.filter(|&(bare, _)| one_floor(bare, floor)).map_or(now, |(_, since)| since);
        self.bare = in_sight.then_some((floor, since));
        if in_sight && now.saturating_sub(since) >= notice_ms {
            self.bare = None;
            self.empty.push((floor, now));
        }
    }

    /// Whether the map shows him within `metres` of `at`, whatever its height: the floor is the side's guess.
    pub(super) fn is_near(&self, at: Vec3, metres: f32) -> bool {
        self.trail.dots.back().is_some_and(|&(_, dot)| apart_m(dot, [at.x, at.z]) <= metres)
    }

    /// None while he does not stay, or the side has no height for him.
    pub(super) fn stay(&self) -> Option<Stay> {
        self.trail.home.and_then(|(_, since)| self.found(since))
    }

    /// Where he is gone for: he is late with the prize, or stays ([`Self::stay`]).
    pub(super) fn gone_for(&self) -> Option<Stay> {
        match self.homeward {
            Some(Homeward::Late { since, .. }) => self.found(since),
            Some(Homeward::Comes { .. }) | None => self.stay(),
        }
    }

    /// His dot now, as a place he is found at `since` then; none while the side has no height for him.
    fn found(&self, since: u32) -> Option<Stay> {
        let &(_, [x, z]) = self.trail.dots.back()?;
        self.height.map(|y| Stay { who: self.who, at: Vec3::new(x, y, z), since })
    }
}

/// The marked man stays, or is late with the prize and gone for wherever he walks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Stay {
    pub(in super::super) who: Place,
    /// His dot now, at the height the side has him at.
    pub(in super::super) at: Vec3,
    /// When it began.
    pub(in super::super) since: u32,
}

/// The man whose dot marks him to `side`: he has the prize, and is none of its own.
pub(super) fn marked_man(view: &MatchView, side: Side) -> Option<&PlaceView> {
    let man = view.place(view.artefact_carrier()?)?;
    (man.present && man.alive && view.is_foe(side, man)).then_some(man)
}

#[cfg(test)]
mod tests;
