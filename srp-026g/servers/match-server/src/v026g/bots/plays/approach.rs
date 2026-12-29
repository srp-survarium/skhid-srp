//! The way to a stand of `press` and the press from it ([`Approach`]): `grab`'s to the artefact, and `bring`'s with it to the base.
//!
//! - **Which stand**: one this bot can go to now ([`closed`]); first those the press does it from a step off too, then the nearest. The next
//!   one as the drive finds no way there, after a while at it without a press, or without getting nearer. Once all have failed each has one
//!   more turn.
//! - **The press** is the drive's, on the tick the view does it (`UseOn::Press`): the bot walks in looking at what it presses for and presses
//!   as it comes within reach, at a run; it never stands for it unless that failed. It reckons its own place between two worlds, so it presses
//!   only once the view would do it from a little beside that place too.

use super::collect::{WalkIn, WalkThrough};
use super::grab::n;
use super::press::{AT_STAND_M, PressFor, Stand};
use super::{Ctx, Intent, Look, Pace, UseOn, goals};

/// The stands a bot cannot go to now, by what shuts them ([`Closed`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct ShutStands {
    zone: u32,
    too_dear: u32,
    no_way_through: u32,
    unpriced: u32,
    way_home: u32,
    pocket: u32,
    no_way_ever: u32,
    own_proof: u32,
    crews_proof: u32,
    no_route: u32,
}

impl ShutStands {
    /// Counts what shuts a stand; whether nothing does.
    fn open(&mut self, closed: Option<Closed>) -> bool {
        match closed {
            None => return true,
            Some(Closed::Zone) => self.zone += 1,
            Some(Closed::TooDear) => self.too_dear += 1,
            Some(Closed::NoWayThrough) => self.no_way_through += 1,
            Some(Closed::Unpriced) => self.unpriced += 1,
            Some(Closed::WayHome) => self.way_home += 1,
            Some(Closed::Pocket) => self.pocket += 1,
            Some(Closed::NoWayEver) => self.no_way_ever += 1,
            Some(Closed::OwnProof) => self.own_proof += 1,
            Some(Closed::CrewsProof) => self.crews_proof += 1,
            Some(Closed::NoRoute) => self.no_route += 1,
        }
        false
    }

    /// Whether zones are among what shuts them: some of the stands, or of the ways there or home. A way with no price yet is none that a zone
    /// has shut.
    pub(super) fn for_zones(&self) -> bool {
        let Self { zone, too_dear, no_way_through, way_home, unpriced: _, pocket: _, no_way_ever: _, own_proof: _, crews_proof: _, no_route: _ } = self;
        zone + too_dear + no_way_through + way_home > 0
    }

    /// What shuts all of `stands`, those for `press`, to this bot now; none if one is open.
    pub(super) fn all(cx: &Ctx, press: PressFor, stands: &[Stand]) -> Option<Self> {
        let mut shut = Self::default();
        (!stands.iter().any(|stand| shut.open(closed(cx, press, stand)))).then_some(shut)
    }
}

#[cfg(test)]
impl ShutStands {
    /// Stands that a walk through zones leads to, which is more than the bot bears.
    pub(super) fn in_zones_for_test() -> Self {
        Self { too_dear: 1, ..Self::default() }
    }
}

impl std::fmt::Display for ShutStands {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { zone, too_dear, no_way_through, unpriced, way_home, pocket, no_way_ever, own_proof, crews_proof, no_route } = self;
        write!(f, "zones {zone}, a walk through zones too dear {too_dear}, none found {no_way_through}, not priced yet {unpriced}, ")?;
        write!(f, "zones on the way home {way_home}, in a pocket {pocket}, no way ever {no_way_ever}, ")?;
        write!(f, "no way by its own search {own_proof}, by its crew's {crews_proof}, no route {no_route}")
    }
}

/// What keeps a bot from a stand now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closed {
    /// A zone is on there as it comes, or its floor is no floor for it.
    Zone,
    /// Only a walk through zones that are on all match leads there, and it is more than the bot bears ([`Ctx::walk_through`]).
    TooDear,
    /// Only such a walk would lead there, and none was found.
    NoWayThrough,
    /// Such a walk leads there, and has no price yet.
    Unpriced,
    /// It bears that walk, and not the way home from there with the artefact, or that way is not searched yet ([`shuts_home`]).
    WayHome,
    /// It is in a pocket that a bot gets out of, and not with the artefact: by no sprint jump and no steep climb ([`Ctx::escape_known`]).
    Pocket,
    /// The floors have no way there for it, whatever a search found ([`Ctx::reachable`]).
    NoWayEver,
    /// A search of its own found none lately ([`Ctx::no_way_lately`]).
    OwnProof,
    /// None of its own did, but its crew keeps such a proof: a mate's, or its own of longer ago
    /// (`unreachable::TeamNoWays`; the bots of a mode without teams are one crew).
    CrewsProof,
    /// The drive's search would find none at once ([`Ctx::search_refuses`]).
    NoRoute,
}

/// What keeps this bot from `stand`, one for `press`, now; none: it can go there. The cheapest test first.
fn closed(cx: &Ctx, press: PressFor, stand: &Stand) -> Option<Closed> {
    zone_shuts(cx, stand)
        .or_else(|| shuts_home(cx, press, stand, &mut None))
        .or_else(|| no_way(cx, stand))
        .or_else(|| cx.search_refuses(stand.feet, true).then_some(Closed::NoRoute))
}

/// What the zones there say against this bot's walk in to `stand`.
fn zone_shuts(cx: &Ctx, stand: &Stand) -> Option<Closed> {
    if stand.through_zones {
        return match cx.walk_through(stand.feet) {
            WalkThrough::Borne => None,
            WalkThrough::TooDear => Some(Closed::TooDear),
            WalkThrough::NoWay => Some(Closed::NoWayThrough),
            WalkThrough::Unpriced => Some(Closed::Unpriced),
        };
    }
    let floor = cx.tactics.world.grid.locate(stand.feet, 0.1);
    let open = floor.is_some_and(|floor| cx.tactics.allowed_on_arrival(floor, cx.me.feet, cx.now, cx.bot.map_side, false));
    (!open).then_some(Closed::Zone)
}

/// What keeps this bot from getting home with the artefact once it has taken it at `stand`: the pocket there, or zones that are on all match
/// ([`Ctx::bears_carry_home`]). Nothing where none is brought home.
fn shuts_home(cx: &Ctx, press: PressFor, stand: &Stand, walk_in: &mut WalkIn) -> Option<Closed> {
    let PressFor::Take { .. } = press else { return None };
    let shut = if !cx.escape_known(stand.feet, true) {
        Closed::Pocket
    } else if stand.through_zones && !cx.bears_carry_home(stand.feet, walk_in) {
        Closed::WayHome
    } else {
        return None;
    };
    cx.home_of(cx.me.side).map(|_| shut)
}

/// What says that this bot has no way to `stand`; none: it has one ([`Ctx::can_go`]). In zones that go on and off by a known
/// clock (level_03's electric core: on for a second in every 21) a search that found none proves nothing: it met them on, though it be
/// another bot's, and the whole crew would leave the artefact there for a minute. What counts there is whether they are off as this bot
/// comes.
fn no_way(cx: &Ctx, stand: &Stand) -> Option<Closed> {
    let (feet, floor) = (stand.feet, cx.tactics.world.grid.locate(stand.feet, 0.1));
    if !stand.through_zones && !cx.reachable(feet, false) {
        Some(Closed::NoWayEver)
    } else if floor.is_some_and(|floor| cx.tactics.hazards.clock_known(floor)) || !cx.no_way_lately(feet) {
        None
    } else if goals::no_way_near(cx.bot.own_no_way_to, feet, cx.now) {
        Some(Closed::OwnProof)
    } else {
        Some(Closed::CrewsProof)
    }
}

/// The stands that gave a bot no press, or one that took nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Failed {
    stands: Vec<Stand>,
    /// All of them failed once before these.
    again: bool,
}

/// The stand to try after those that `failed`, of those this bot can go to now: a sure one before the others, standing before crouched, then
/// the nearest to the bot. With none left each has one more turn, for a press may be lost and somebody be in the way. They are asked in that
/// order, and none after the one it takes: there are hundreds at an open place.
fn next_stand(cx: &Ctx, press: PressFor, failed: &mut Failed) -> Option<Stand> {
    let mut stands = cx.memo.press_stands(cx.tactics, press).to_vec();
    // A walk through zones is priced in its turn (`Memo::crossing_in_turn`): every one asks for its own now.
    for stand in stands.iter().filter(|stand| stand.through_zones) {
        cx.walk_through(stand.feet);
    }
    let from = |stand: &Stand| stand.feet.distance_xz(cx.me.feet);
    stands.sort_by(|a, b| b.sure.cmp(&a.sure).then(a.crouch.cmp(&b.crouch)).then(from(a).total_cmp(&from(b))));
    let has_failed = |stand: &Stand| failed.stands.iter().any(|other| other.is_by(stand));
    let open = |stand: &&Stand| closed(cx, press, stand).is_none();
    let next = stands.iter().filter(|stand| !has_failed(stand)).find(open);
    if next.is_some() || failed.again {
        return next.copied();
    }
    let first = stands.iter().filter(|stand| has_failed(stand)).find(open).copied();
    *failed = Failed { stands: Vec::new(), again: true };
    first
}

/// The bot looks at what USE is pressed for from here on, metres: at a run half a second before the key reaches it.
const LOOK_M: f32 = 5.0;
/// A bot that has got no nearer for this long presses as soon as the rule alone does it, s.
const STILL_S: f32 = 0.6;

/// Whether what is pressed for is a few metres from the bot's eye ([`LOOK_M`]).
pub(super) fn near(cx: &Ctx, press: PressFor) -> bool {
    (press.middle() - cx.me.eye()).length() <= LOOK_M
}

/// How the walk to a stand gets on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Headway {
    /// The nearest the bot was to it, metres, and since when.
    nearest_m: f32,
    since: u32,
}

/// Nearer by this is headway, metres.
const HEADWAY_M: f32 = 0.3;

impl Headway {
    fn new(now: u32) -> Self {
        Self { nearest_m: f32::INFINITY, since: now }
    }

    /// The bot is `far_m` from its stand now; whether to give that stand up.
    fn given_up(&mut self, cx: &Ctx, far_m: f32) -> bool {
        // A long way there may lead away from it first: that is the drive's to judge.
        if far_m > LOOK_M || far_m < self.nearest_m - HEADWAY_M {
            *self = Self { nearest_m: far_m, since: cx.now };
        }
        let patience_s = if far_m <= AT_STAND_M * 2.0 { cx.num(n::STAND_S) } else { cx.num(n::STALLED_S) };
        self.waited_s(cx) > patience_s
    }

    /// Since it last got nearer, s.
    fn waited_s(&self, cx: &Ctx) -> f32 {
        cx.now.saturating_sub(self.since) as f32 / 1000.0
    }
}

/// The way to a stand, on which the drive presses USE as soon as the view does it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Approach {
    stand: Option<Stand>,
    failed: Failed,
    headway: Headway,
    /// The walk in through zones to `stand`, once begun ([`Ctx::bears_carry_home`]).
    walk_in: WalkIn,
}

impl Approach {
    /// To none: there is nothing to press for.
    pub(super) fn nowhere(cx: &Ctx) -> Self {
        Self { stand: None, failed: Failed::default(), headway: Headway::new(cx.now), walk_in: None }
    }

    /// To the first stand for `press`.
    pub(super) fn begin(cx: &Ctx, press: PressFor) -> Self {
        Self::after(cx, press, Failed::default())
    }

    /// To the next one after those that `failed`.
    pub(super) fn after(cx: &Ctx, press: PressFor, mut failed: Failed) -> Self {
        let stand = next_stand(cx, press, &mut failed);
        Self { stand, failed, headway: Headway::new(cx.now), walk_in: None }
    }

    /// The stand it goes to: another one if the drive found no way to it, or the zones and the enemies have left the bot too little for the way
    /// home from there. None: it can go to none that has not had its turns.
    pub(super) fn stand(&mut self, cx: &Ctx, press: PressFor) -> Option<Stand> {
        if let Some(stand) = self.stand
            && (no_way(cx, &stand).is_some() || shuts_home(cx, press, &stand, &mut self.walk_in).is_some())
        {
            *self = Self::after(cx, press, std::mem::take(&mut self.failed));
        }
        self.stand
    }

    /// Whether it has a stand to go to.
    pub(super) fn has_stand(&self) -> bool {
        self.stand.is_some()
    }

    /// Whether it is a few metres from what it presses for, on its way to a stand.
    pub(super) fn arrives(&self, cx: &Ctx, press: PressFor) -> bool {
        self.has_stand() && near(cx, press)
    }

    /// The drive pressed on the way to `stand`: the stands that failed if that press did nothing.
    pub(super) fn pressed(&mut self, stand: Stand) -> Failed {
        self.failed.stands.push(stand);
        std::mem::take(&mut self.failed)
    }

    /// On to `stand`, with the view on what is pressed for from a few metres off, and after a while without a press or headway to the next.
    pub(super) fn go(&mut self, cx: &Ctx, press: PressFor, stand: Stand) -> Intent {
        let given_up = self.headway.given_up(cx, cx.me.feet.distance_xz(stand.feet));
        // Nothing gained by waiting on: the rule alone.
        let margin_m = if self.headway.waited_s(cx) > STILL_S { 0.0 } else { cx.num(n::MARGIN_M) };
        if given_up {
            let failed = self.pressed(stand);
            *self = Self::after(cx, press, failed);
        }
        let near = near(cx, press);
        let go = Intent::to(stand.feet, Pace::Run).within(AT_STAND_M).using_on_meet(UseOn::Press { press, margin_m });
        let go = if near { go.looking(Look::Use(stand.part)) } else { go };
        let go = if stand.through_zones { go.zone_ok() } else { go };
        if near && stand.crouch { go.crouched() } else { go }
    }
}

#[cfg(test)]
mod tests;
