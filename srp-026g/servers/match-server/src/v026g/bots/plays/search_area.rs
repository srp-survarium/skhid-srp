//! Searching an area of the map for an enemy: the look spots round a place he was known at, walked nearest first, each on a floor
//! the drive can search. Shared by the plays that go looking for someone (`hunt.rs`, Team Deathmatch's endgame; `prowl.rs`, a player
//! alone). What each looks for when nobody is known is its own.

use super::{Ctx, Intent, Pace, Place, Step, Vec3, goals};
use crate::v026g::bots::know::Track;
use crate::v026g::bots::nav_log;

/// The radius of a search round a place known this well or better, metres: a sight's or a sound's place is a body's
/// few steps off by the time the bot is there.
pub(super) const SEARCH_MIN_M: f32 = 5.0;
/// The radius of a search at most, metres: a stale track's error grows 0.5 m a think (`Memory::update`); the radar's
/// blur (15 m) and a few steps of the enemy's walk are inside it.
pub(super) const SEARCH_MAX_M: f32 = 20.0;
/// The look spots' spacing on and between the rings round the known place, metres.
const SPOT_STEP_M: f32 = 7.0;
/// Two look spots whose floors are nearer than this are one, metres.
pub(super) const SPOT_APART_M: f32 = 3.0;
/// A look spot is reached within this, metres (the old Seek's arrival).
pub(super) const SPOT_REACH_M: f32 = 2.0;
/// A ring point's floor is looked for this far across, metres (`WalkGrid::locate`).
const SPOT_LOCATE_M: f32 = 2.0;
/// A search goes on to another known enemy only when his place is nearer the bot than the searched place by this, metres
/// (or he was sensed after the searched one and is nearer): a hunter walking the search's rings passes the midpoint
/// between two known places, and the nearer one changes there; going by the nearer alone, the search would go to the
/// other with its first spot and back again at the same midpoint, and neither area would be walked. Over the search's widest ring (20 m), so a
/// place on the far side of a search never takes it over. Another enemy left is hunted once the search is through.
const SWITCH_MARGIN_M: f32 = 10.0;

/// A sensing of an enemy: who, and when it was last sensed (`Track::time`).
pub(super) type Sensed = (Place, u32);

/// A search round a known place `centre` (the enemy `sensed` there), out to `radius_m`: walking `spots` (nearest first),
/// `spots[next]` the one it goes to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Search {
    pub(super) centre: Vec3,
    pub(super) radius_m: f32,
    pub(super) sensed: Sensed,
    pub(super) spots: Vec<Vec3>,
    pub(super) next: usize,
}

impl Search {
    /// Whether `track`, a sensing of the man searched for, takes the search off its area: it is outside the area, or much sharper than it
    /// (a sight, a sound: its own area is a ring step smaller).
    pub(super) fn left_by(&self, track: &Track) -> bool {
        track.at.distance_xz(self.centre) > self.radius_m || search_radius(track) + SPOT_STEP_M < self.radius_m
    }

    /// Takes out the spots still to walk that `done` says need no look any more.
    pub(super) fn drop_spots(&mut self, done: impl Fn(Vec3) -> bool) {
        let mut k = 0;
        let next = self.next;
        self.spots.retain(|&at| {
            k += 1;
            k <= next || !done(at)
        });
    }
}

/// The radius a search round `track`'s place takes: its error, within [`SEARCH_MIN_M`] and [`SEARCH_MAX_M`].
pub(super) fn search_radius(track: &Track) -> f32 {
    track.error_m.clamp(SEARCH_MIN_M, SEARCH_MAX_M)
}

/// The point a look spot near `point` is walked to, if a hunter may go there: the point the drive searches for it
/// ([`goals::drive_goal`]: its floor, off a lip, so a no-way proof of the drive's is at the spot itself and the spot is
/// skipped, [`next_spot`]), walkable, open to it (its zones now; the enemy's spawn area is open: in Hunt's endgame they cannot respawn,
/// and a player alone has no side's area to keep out of; `Intent::into_base`), a way may ever lead there with their spawn area open ([`Ctx::way_ever`]) and no search of its own
/// proved none lately ([`Ctx::no_way_lately`]).
pub(super) fn spot_floor(cx: &Ctx, point: Vec3) -> Option<Vec3> {
    let grid = &cx.tactics.world.grid;
    let at = goals::drive_goal(grid, point)?;
    let node = grid.locate(at, SPOT_LOCATE_M)?;
    (cx.tactics.walkable(node)
        && cx.tactics.allowed(node, cx.now, cx.bot.map_side, true)
        && cx.way_ever(at, true)
        && !cx.no_way_lately(at))
    .then_some(at)
}

/// `points` in the order a walk from `from` takes them: each the nearest to the one before (the greedy tour).
pub(super) fn nearest_first(from: Vec3, mut points: Vec<Vec3>) -> Vec<Vec3> {
    let mut out = Vec::with_capacity(points.len());
    let mut at = from;
    while !points.is_empty() {
        let k = (0..points.len())
            .min_by(|&a, &b| {
                points[a]
                    .distance_xz(at)
                    .total_cmp(&points[b].distance_xz(at))
            })
            .unwrap_or(0);
        at = points.swap_remove(k);
        out.push(at);
    }
    out
}

/// The look spots of a search round `centre` out to `radius_m`: the centre and rings every [`SPOT_STEP_M`] out to the
/// radius, a spot every [`SPOT_STEP_M`] round each, each on its floor ([`spot_floor`]; none there: left out), one per
/// [`SPOT_APART_M`], in the order a walk from the bot takes them ([`nearest_first`]).
fn search_spots(cx: &Ctx, centre: Vec3, radius_m: f32) -> Vec<Vec3> {
    let rings = (radius_m / SPOT_STEP_M).ceil().max(1.0) as usize;
    let mut points = vec![centre];
    for ring in 1..=rings {
        let r = radius_m * ring as f32 / rings as f32;
        let n = ((std::f32::consts::TAU * r / SPOT_STEP_M).round() as usize).max(3);
        // Each ring turned half a step against the one inside it, so the spots of two rings do not line up.
        let turn = if ring % 2 == 0 { 0.5 } else { 0.0 };
        points.extend((0..n).map(|k| {
            let yaw = (k as f32 + turn) * std::f32::consts::TAU / n as f32;
            Vec3::new(centre.x + r * yaw.cos(), centre.y, centre.z + r * yaw.sin())
        }));
    }
    let mut spots: Vec<Vec3> = Vec::new();
    for at in points.into_iter().filter_map(|p| spot_floor(cx, p)) {
        if spots.iter().all(|s| (*s - at).length() >= SPOT_APART_M) {
            spots.push(at);
        }
    }
    nearest_first(cx.me.feet, spots)
}

/// The next of `spots` from `*next` on that is not reached ([`SPOT_REACH_M`]) and that no search of its own proved no
/// way to lately (skipped: a goal so proved ends the play, `goal_shut`); `*next` moved to it. None: all walked.
pub(super) fn next_spot(cx: &Ctx, spots: &[Vec3], next: &mut usize) -> Option<Vec3> {
    while let Some(&at) = spots.get(*next) {
        if cx.me.feet.distance_xz(at) > SPOT_REACH_M && !cx.no_way_lately(at) {
            return Some(at);
        }
        *next += 1;
    }
    None
}

/// The log's line for a spot set: `nav: <play>: <what> spot K of N at (..)` (a nav line: the bench's decision hash leaves it
/// out, `nav_log::PREFIX`).
pub(super) fn spot_line(cx: &Ctx, play: &str, what: &str, k: usize, n: usize, at: Vec3) {
    cx.lines.push(
        nav_log::Kind::Play,
        None,
        format!(
            "{}{play}: {what} spot {} of {n} at {}",
            nav_log::PREFIX,
            k + 1,
            nav_log::at(at)
        ),
    );
}

/// The walk to a look spot or a known place: quiet within `near_m` (the enemy may be round the next corner), a run farther;
/// the enemy's spawn area open.
pub(super) fn walk_to(cx: &Ctx, at: Vec3, near_m: f32) -> Step {
    Step::Continue(walk(cx, at, near_m).into_base())
}

/// [`walk_to`] for a play that goes at one man: through the enemy's spawn area only if [`through_spawns`].
pub(super) fn walk_at(cx: &Ctx, at: Vec3, near_m: f32) -> Step {
    let walk = walk(cx, at, near_m);
    Step::Continue(if through_spawns(cx) { walk.into_base() } else { walk })
}

/// Whether a walk at a man may lead through the enemy's spawn area: a player alone has no side's area to keep out of, a team's bot has.
pub(super) fn through_spawns(cx: &Ctx) -> bool {
    cx.me.side.team().is_none()
}

fn walk(cx: &Ctx, at: Vec3, near_m: f32) -> Intent {
    let pace = if cx.me.feet.distance_xz(at) < near_m {
        Pace::Walk
    } else {
        Pace::Run
    };
    Intent::to(at, pace).within(SPOT_REACH_M)
}

/// What a hunt does about a known enemy ([`go_after`]).
pub(super) enum Plan {
    /// Walk (or run) to his place, where the drive searches it.
    Walk(Vec3),
    /// Search the area his place stands for.
    Search(Search),
    /// No floor to look from round his place: searched as far as it can be.
    Searched(Sensed),
}

/// The hunt after `track`: far from his place, it goes there; inside the area the place stands for ([`search_radius`]),
/// or with no way to the place itself (the radar's blur can put it over a floor no walk gets to), it walks the area's look
/// spots ([`search_spots`]).
pub(super) fn go_after(cx: &Ctx, track: &Track) -> Plan {
    let radius_m = search_radius(track);
    if let Some(at) = spot_floor(cx, track.at)
        && cx.me.feet.distance_xz(track.at) > radius_m
    {
        return Plan::Walk(at);
    }
    let sensed = (track.who, track.time);
    let spots = search_spots(cx, track.at, radius_m);
    if spots.is_empty() {
        return Plan::Searched(sensed);
    }
    Plan::Search(Search {
        centre: track.at,
        radius_m,
        sensed,
        spots,
        next: 0,
    })
}

/// The known enemy that takes over `search`, nearest first:
/// - the same enemy sensed again outside the area, or much sharper than it (a sight, a sound: its own area is a ring
///   step smaller);
/// - another enemy whose place is nearer the bot than `centre` by [`SWITCH_MARGIN_M`], or sensed after `sensed` and
///   nearer than `centre`.
///
/// None: the search goes on.
pub(super) fn takes_over<'a>(cx: &'a Ctx, search: &Search) -> Option<&'a Track> {
    let &Search { centre, sensed, .. } = search;
    let to_centre = cx.me.feet.distance_xz(centre);
    cx.threats().into_iter().find(|t| {
        if (t.who, t.time) == sensed {
            return false;
        }
        if t.who == sensed.0 {
            return search.left_by(t);
        }
        let to_him = cx.me.feet.distance_xz(t.at);
        to_him + SWITCH_MARGIN_M < to_centre || (t.time > sensed.1 && to_him < to_centre)
    })
}
