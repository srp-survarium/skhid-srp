//! What USE is pressed for where the mode has an artefact ([`PressFor`]): to take it where it lies, or to put it into a base. And the floors
//! from which the press does it ([`stands_for`]), made once for all the bots (`Memo::press_stands`): by the map's load for the map's own
//! places, at the first ask for one where the artefact was dropped. The ground at a base ([`base_ground`]) is one of them.

use mapdata::{NodeId, WalkGrid};

use super::{Vec3, collect};
use crate::v026g::bots::path;
use crate::v026g::bots::pitch::Pitch;
use crate::v026g::bots::side::TEAMS;
use crate::v026g::bots::tactics::{Tactics, WayTo};
use crate::v026g::bots::view::{PutRule, TakeRule, still_eye};

/// What USE is pressed for from a stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum PressFor {
    /// The artefact lying `at`: the press takes it.
    Take { at: Vec3, rule: TakeRule },
    /// A team's base: the press puts the artefact in.
    Put(PutRule),
}

/// The floors within this of the middle of what USE is pressed for, along x and along z, are looked at for a stand, metres. The key reaches a
/// lying artefact from none farther. A base it does, by the side of its box: those are left out, for a bot's view would not be on it there
/// ([`super::USE_LOOK_M`]).
const STANDS_WITHIN_M: f32 = TakeRule::REACH_M;

impl PressFor {
    /// What a map of `rule` has a press for wherever a match goes: the artefact at each place where it appears, and the teams' bases.
    pub(in super::super) fn of_map(rule: TakeRule) -> Vec<Self> {
        let takes = rule.places().into_iter().map(|at| Self::Take { at, rule });
        let puts = TEAMS.into_iter().filter_map(|team| rule.put_by(team)).map(Self::Put);
        takes.chain(puts).collect()
    }

    /// Its middle, at which a bot looks if it can.
    pub(in super::super) fn middle(self) -> Vec3 {
        match self {
            Self::Take { at, .. } => at,
            Self::Put(rule) => rule.middle(),
        }
    }

    /// Where a bot looks for it, metres to the right of its middle and up from it as the bot sees it, in this order: the level may hide its
    /// middle (the edge of the platform the bot stands on).
    fn parts_m(self) -> &'static [(f32, f32)] {
        match self {
            // The rule takes it by any part of its sphere (0.3 m).
            Self::Take { .. } => &[(0.0, 0.0), (0.0, 0.2), (0.2, 0.0), (-0.2, 0.0)],
            Self::Put(_) => &[(0.0, 0.0), (0.0, 0.4), (0.4, 0.0), (-0.4, 0.0)],
        }
    }

    /// Whether USE pressed with the view from `eye` along `forward` (unit) does it: the game's own test (exe patches `catch_battery` and
    /// `artefact_hunt`), the mode's rule with the walkers' level the view meets ([`WalkGrid::walkers_level_along`]). The ray is cast only for
    /// a view that enters what is pressed for.
    pub(in super::super) fn done_by(self, grid: &WalkGrid, eye: Vec3, forward: Vec3) -> bool {
        let does = |level: Option<f32>| match self {
            Self::Take { at, rule } => rule.takes(eye, forward, at, level),
            Self::Put(rule) => rule.puts(eye, forward, level),
        };
        does(None) && does(grid.walkers_level_along(eye, forward, TakeRule::REACH_M))
    }

    /// [`Self::done_by`], from `margin_m` behind `eye` and from as far to each side of it too.
    pub(in super::super) fn done_within(self, grid: &WalkGrid, eye: Vec3, forward: Vec3, margin_m: f32) -> bool {
        let across = forward.x.hypot(forward.z).max(1e-3);
        let back = Vec3::new(-forward.x, 0.0, -forward.z) * (margin_m / across);
        let side = Vec3::new(back.z, 0.0, -back.x);
        let eyes = [eye, eye + back, eye + side, eye - side];
        eyes.into_iter().take(if margin_m > 0.0 { eyes.len() } else { 1 }).all(|eye| self.done_by(grid, eye, forward))
    }

    /// What the log calls it.
    pub(in super::super) fn word(self) -> &'static str {
        match self {
            Self::Take { .. } => "artefact",
            Self::Put(_) => "base",
        }
    }

    /// Where a press for it is noted (`Bot::use_pressed`): where the artefact lies, or the base's place.
    pub(in super::super) fn place(self) -> Vec3 {
        match self {
            Self::Take { at, .. } => at,
            Self::Put(rule) => rule.base(),
        }
    }
}

/// A bot is at its stand within this, metres.
pub(super) const AT_STAND_M: f32 = 0.3;
/// Nearer than this two stands are one to a bot, metres.
pub(super) const STANDS_APART_M: f32 = 0.8;

/// A stand to press USE from: at the artefact, to take it, or at a base, to put it in ([`PressFor`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    pub(crate) feet: Vec3,
    pub(super) crouch: bool,
    /// The part of it the view goes to ([`PressFor::parts_m`]).
    pub(super) part: Vec3,
    /// The press does it from as far off as the walk to a stand may end ([`AT_STAND_M`]) too.
    pub(in super::super) sure: bool,
    /// Zones that are on all match lie on its floor, or on every way there: only a walk through them leads to it.
    pub(in super::super) through_zones: bool,
}

impl Stand {
    /// Whether they are one stand to a bot: where one failed it does not try the other.
    pub(super) fn is_by(&self, other: &Self) -> bool {
        self.crouch == other.crouch && self.feet.distance_xz(other.feet) < STANDS_APART_M
    }
}

/// The map's floors from which USE does `press`. No lip: the drive ends no walk there (`path::off_lip`). By another part than its middle only
/// where no floor gives the middle, and through zones only where nothing else leads to it. Of those through zones one of each neighbourhood,
/// for each is priced for each kit (`Ctx::walk_through`). For every bot (`Memo::press_stands`).
pub(in super::super) fn stands_for(tactics: &Tactics, press: PressFor) -> Vec<Stand> {
    let mut build = StandsBuild::begin(tactics, press);
    build.look(tactics, u64::MAX);
    build.done()
}

/// [`stands_for`] under way: the map's load makes those of the map's own places a few floors a poll (`memo::MapLoad`).
pub(in super::super) struct StandsBuild {
    pub(in super::super) press: PressFor,
    /// The floors in reach still to look at.
    floors: std::vec::IntoIter<Vec3>,
    all: Vec<Stand>,
}

impl StandsBuild {
    pub(in super::super) fn begin(tactics: &Tactics, press: PressFor) -> Self {
        let (grid, at, r) = (&tactics.world.grid, press.middle(), STANDS_WITHIN_M);
        let near = grid.floors_in([at.x - r, at.z - r, at.x + r, at.z + r]).filter(|&node| tactics.walkable(node));
        let floors: Vec<Vec3> = near.map(|node| grid.position(node)).filter(|&feet| path::off_lip(grid, feet).is_none()).collect();
        Self { press, floors: floors.into_iter(), all: Vec::new() }
    }

    /// Looks at `most` more floors; how many it did, fewer once there are no more.
    pub(in super::super) fn look(&mut self, tactics: &Tactics, most: u64) -> u64 {
        let mut looked = 0;
        while looked < most
            && let Some(feet) = self.floors.next()
        {
            self.all.extend([false, true].into_iter().filter_map(|crouch| stand(tactics, self.press, feet, crouch)));
            looked += 1;
        }
        looked
    }

    /// The stands of the floors it looked at.
    pub(in super::super) fn done(self) -> Vec<Stand> {
        best_of(self.all, self.press.middle())
    }
}

/// The ground at the base of `put`'s team, for everyone who asks where the artefact is brought: that one of the base's `stands` its men walk to
/// from their spawns, off the zones and sure before the others, standing before crouched, then the nearest to the box. None: they walk to
/// none of them. Not the floor nearest to the box: that may lie inside it, where no way leads.
pub(in super::super) fn base_ground(tactics: &Tactics, put: PutRule, stands: &[Stand]) -> Option<Vec3> {
    let side = Some(PutRule::side_of(put.team()));
    let reached: Vec<_> = spawn_floors(tactics, side).into_iter().map(|spawn| tactics.reach(spawn, side, false)).collect();
    let leads = |stand: &&Stand| {
        let floor = tactics.world.grid.locate(stand.feet, 0.1);
        floor.is_some_and(|floor| reached.iter().any(|from| from.way(floor) != WayTo::Never))
    };
    let from_box = |stand: &Stand| stand.feet.distance_xz(put.middle());
    let best = stands.iter().filter(leads).min_by(|a, b| {
        let last = |stand: &Stand| (stand.through_zones, !stand.sure, stand.crouch);
        last(a).cmp(&last(b)).then(from_box(a).total_cmp(&from_box(b)))
    });
    best.map(|stand| stand.feet)
}

/// The floors of `side`'s spawn points, found as the grid's build finds them: within this across, metres.
pub(in super::super) fn spawn_floors(tactics: &Tactics, side: Option<i32>) -> Vec<NodeId> {
    const FLOOR_M: f32 = 1.5;
    tactics.spawns.of_side(side).filter_map(|spawn| tactics.world.grid.locate(spawn.position, FLOOR_M)).collect()
}

/// Those of `all` the stands at one thing, whose middle is `middle`, that [`stands_for`] keeps.
fn best_of(mut all: Vec<Stand>, middle: Vec3) -> Vec<Stand> {
    if all.iter().any(|stand| stand.part == middle) {
        all.retain(|stand| stand.part == middle);
    }
    if all.iter().any(|stand| !stand.through_zones) {
        all.retain(|stand| !stand.through_zones);
        return all;
    }
    all.sort_by_key(|stand| (!stand.sure, stand.crouch));
    let mut apart: Vec<Stand> = Vec::new();
    for stand in all {
        if !apart.iter().any(|other| other.feet.distance_xz(stand.feet) < STANDS_APART_M) {
            apart.push(stand);
        }
    }
    apart
}

/// The stand at `feet`, standing or crouched, if `press` is done from there: by the first of its parts that does. The drive presses only with
/// the view on that part, which it turns there within [`super::USE_LOOK_M`] of the eye: the artefact is always so near, a base's box may not
/// be.
pub(in super::super) fn stand(tactics: &Tactics, press: PressFor, feet: Vec3, crouch: bool) -> Option<Stand> {
    let eye = still_eye(feet, crouch);
    let done = |eye: Vec3, part: Vec3, view: Vec3| {
        (part - eye).length() <= super::USE_LOOK_M && press.done_by(&tactics.world.grid, eye, view)
    };
    let (part, view) = parts(eye, press).map(|part| (part, view_on(eye, part))).find(|&(part, view)| done(eye, part, view))?;
    let sure = done(eye - view * AT_STAND_M, part, view);
    Some(Stand { feet, crouch, part, sure, through_zones: through_zones(tactics, feet) })
}

/// Whether only a walk through zones that are on all match leads to the floor at `feet`. One at their edge, a step from dry ground, needs no
/// crossing by a battery's rule, which asks of the ways to a floor; but no body stands there unhurt either.
fn through_zones(tactics: &Tactics, feet: Vec3) -> bool {
    let in_one = |node| tactics.hazards.only_fixed_at(node);
    collect::needs_crossing_at(tactics, feet) || tactics.world.grid.locate(feet, 0.1).is_some_and(in_one)
}

/// The parts of what `press` is for ([`PressFor::parts_m`]), for an eye at `eye`.
fn parts(eye: Vec3, press: PressFor) -> impl Iterator<Item = Vec3> {
    let at = press.middle();
    let to = at - eye;
    let (flat, far) = (to.x.hypot(to.z).max(1e-3), to.length());
    let right = Vec3::new(-to.z / flat, 0.0, to.x / flat);
    let up = Vec3::new(-to.y * to.x / (flat * far), flat / far, -to.y * to.z / (flat * far));
    press.parts_m().iter().map(move |&(right_m, up_m)| at + right * right_m + up * up_m)
}

/// The view (unit) from `eye` on `at`: straight at it, or as steep as a view goes.
pub(in super::super) fn view_on(eye: Vec3, at: Vec3) -> Vec3 {
    let to = at - eye;
    let flat = to.x.hypot(to.z).max(1e-3);
    let (up, along) = Pitch::of_elevation(to.y.atan2(flat)).elevation().sin_cos();
    Vec3::new(to.x / flat * along, up, to.z / flat * along)
}

#[cfg(test)]
mod tests;
