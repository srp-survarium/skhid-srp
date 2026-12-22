//! Catch the Artifact: carry the artefact and stay alive (`docs/notes/catch-the-battery.md`).
//!
//! The carrier's dot is on everyone's map, so he cannot hide and does not try to: he keeps moving, from one place far from
//! everyone he knows of to the next. He keeps his gun and his sprint, so the reflex fights whoever he meets; the play only says
//! where the legs go.
//!
//! - **Where** ([`pick`]): within a leg's walk, the place farthest by the walk from the nearest enemy he knows of, less his own walk to
//!   it, more for walls about it ([`shelter`]); one he reaches before that enemy before any other. By the map's regions
//!   ([`ground`]): his walk and the enemies' are one search each, for the one carrier and only when he picks.
//! - **Two ways out** ([`ground::two_ways_out`]): never a place whose ways to the ground beyond all pass one spot (a room of one
//!   door, the end of a corridor), while the leg has another.
//! - **Again** as he gets there, without a stop, and on a proof: no way leads there, or an enemy he knows of is nearer it than he.

use super::{Candidate, Ctx, Family, Intent, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3};
use crate::v026g::bots::{path, rays, view};

mod ground;

super::num::numbers! { Evade {
    /// The play's switch, for the bench alone: 1 on, 0 off (the carrier prowls and roams as any bot).
    ON = 1.0,
    /// A leg's walk, metres: a shorter one turns about on one spot, on a longer the enemies have moved before it ends (GUESS, as
    /// the numbers below).
    LEG_MIN_M = 15.0,
    LEG_MAX_M = 60.0,
    /// He gets to a place before an enemy who has this much more to walk, metres.
    LEAD_M = 8.0,
    /// An enemy's walk past this counts no more, metres: out of a rifle's fight, and a quarter of a minute off.
    FAR_M = 90.0,
    /// What a metre of his own walk costs, in metres of the enemy's.
    WALK_COST = 0.3,
    /// What walls all about a place are worth, metres of the enemy's walk.
    SHELTER_M = 20.0,
    /// The ground beyond a place, where its ways out lead, begins at this walk from it, metres.
    BEYOND_M = 30.0,
    /// An enemy counts where he was known this long ago, s.
    KNOWN_S = 15.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Objective, considerations: Vec::new(), numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Evade,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: true,
    attacks_container: false,
    lone: true,
    tuning,
    numbers: NUMBERS,
};

/// Whether this bot has the artefact, as every map shows it.
pub(super) fn carries(cx: &Ctx) -> bool {
    cx.view.standing.artefact_carrier() == Some(cx.me.place)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.num(n::ON) > 0.0 && carries(cx) {
        out.extend(cx.candidate(PlayKind::Evade, TargetRef::None, None));
    }
}

/// A leg of the carrier's way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leg {
    to: Vec3,
    /// He gets there before every enemy he knew of: one nearer it than he is a proof against it. Of a leg taken for want of such
    /// a place he knew it.
    first: bool,
}

/// The leg he is on; none before the first pick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct State {
    leg: Option<Leg>,
}

pub(super) fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State::default()
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    if !carries(cx) {
        return Step::Done("it has the artefact no more");
    }
    Step::Continue(state.away(cx))
}

/// A place is reached within this, metres: the next leg begins without a stop.
const REACHED_M: f32 = 3.0;

impl State {
    /// Where the carrier's legs go now. `grab` asks it from its press on, before a world shows the bot carrying.
    pub(super) fn away(&mut self, cx: &Ctx) -> Intent {
        if self.leg.is_none_or(|leg| over(cx, leg)) {
            self.leg = pick(cx);
        }
        // Nowhere to go (off the grid, shut in): the reflex alone.
        self.leg.map_or_else(Intent::stay, |leg| Intent::to(leg.to, Pace::Run).within(REACHED_M * 0.5))
    }
}

/// Whether `leg` is over: he is there, no way leads there, or an enemy he knows of is nearer it than he.
fn over(cx: &Ctx, leg: Leg) -> bool {
    cx.me.feet.distance_xz(leg.to) < REACHED_M || !cx.can_go(leg.to) || (leg.first && enemy_nearer(cx, leg.to))
}

/// Whether an enemy he knows of is nearer `to` than he, by the ground between: cheap enough for every step.
fn enemy_nearer(cx: &Ctx, to: Vec3) -> bool {
    let mine = cx.me.feet.distance_xz(to);
    enemies(cx).any(|at| at.distance_xz(to) < mine)
}

/// Where the enemies he knows of are, however he knows.
fn enemies(cx: &Ctx) -> impl Iterator<Item = Vec3> {
    let known_ms = (cx.num(n::KNOWN_S) * 1000.0) as u32;
    cx.memory.tracks().iter().filter(move |track| cx.now.saturating_sub(track.time) <= known_ms).map(|track| track.at)
}

/// The places looked at closely each pick (walls, ways out, a way there), the best by the walks alone.
const LOOKED_AT: usize = 24;

/// A place a leg may end at.
struct End {
    region: u32,
    /// He is there before every enemy he knows of, by the walk.
    first: bool,
    /// Metres of the nearest enemy's walk to it, and what else counts for it in them.
    worth: f32,
}

impl End {
    /// The best first; of two alike the lower region.
    fn best(&self, other: &Self) -> std::cmp::Ordering {
        other.first.cmp(&self.first).then(other.worth.total_cmp(&self.worth)).then(self.region.cmp(&other.region))
    }
}

/// The next leg (the module's doc).
fn pick(cx: &Ctx) -> Option<Leg> {
    let (tactics, regions) = (cx.tactics, cx.tactics.regions());
    let grid = &tactics.world.grid;
    let region_of = |at: Vec3| path::goal_floor(grid, at).map(|node| regions.of(node));
    let open = |region: u32| {
        let floor = regions.middle(region);
        tactics.walkable(floor) && tactics.allowed(floor, cx.now, cx.bot.map_side, false)
    };
    let ways = |region: u32| regions.out(region).iter().copied().filter(move |&(to, _)| open(to));
    let far = cx.num(n::FAR_M);
    let mine = ground::walks(regions.len(), region_of(cx.me.feet), cx.num(n::LEG_MAX_M), ways);
    let theirs = ground::walks(regions.len(), enemies(cx).filter_map(region_of), far, ways);
    let mut ends: Vec<End> = (0u32..)
        .zip(mine.iter().zip(&theirs))
        .filter(|&(_, (walk, _))| (cx.num(n::LEG_MIN_M)..=cx.num(n::LEG_MAX_M)).contains(walk))
        .map(|(region, (&walk, &enemy))| {
            let enemy = enemy.min(far);
            End { region, first: enemy >= walk + cx.num(n::LEAD_M), worth: enemy - cx.num(n::WALK_COST) * walk }
        })
        .collect();
    ends.sort_by(End::best);
    ends.truncate(LOOKED_AT);
    let place = |end: &End| grid.position(regions.middle(end.region));
    for end in &mut ends {
        end.worth += cx.num(n::SHELTER_M) * shelter(cx, place(end));
    }
    ends.sort_by(End::best);
    let goes = |end: &&End| cx.can_go(place(end));
    let open_ended = |end: &&End| ground::two_ways_out(regions.len(), end.region, cx.num(n::BEYOND_M), ways);
    let end = ends.iter().filter(open_ended).find(goes).or_else(|| ends.iter().find(goes))?;
    // First by the walk, and by the ground between too, which is what the leg is held to on the way.
    let to = place(end);
    Some(Leg { to, first: end.first && !enemy_nearer(cx, to) })
}

/// The bearings a place's walls are felt for on, and how far, metres.
const BEARINGS: usize = 8;
const WALL_M: f32 = 12.0;

/// How shut in the standing eye at `feet` is, `[0, 1]`: the share of the bearings on which a wall ends a shot within [`WALL_M`].
fn shelter(cx: &Ctx, feet: Vec3) -> f32 {
    let eye = view::still_eye(feet, false);
    let walls = (0..BEARINGS).filter(|&k| {
        let bearing = k as f32 * std::f32::consts::TAU / BEARINGS as f32;
        rays::ray_hits(&cx.tactics.world.sight, eye, Vec3::new(bearing.cos(), 0.0, bearing.sin()), WALL_M)
    });
    walls.count() as f32 / BEARINGS as f32
}

#[cfg(test)]
mod tests;
