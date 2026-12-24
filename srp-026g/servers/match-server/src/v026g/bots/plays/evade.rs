//! Carry the artefact and stay alive, in a mode won by holding it (`ObjectiveMap::prize_is_held`): Catch the Artifact
//! (`docs/notes/catch-the-battery.md`).
//!
//! The carrier's dot is on everyone's map, so he cannot hide and does not try to: he keeps moving, from one place far from
//! everyone he knows of to the next. He keeps his gun and his sprint, so the reflex fights whoever he meets; the play only says
//! where the legs go.
//!
//! - **In a fight** ([`fights`]) they go nowhere: a man who walks off from an enemy who sees him near by is shot in the back, or aims
//!   worse than the other.
//!
//! - **Where** ([`pick`]): within a leg's walk, the place farthest by the walk from the nearest enemy he knows of, less his own walk to
//!   it, more for walls about it ([`shelter`]); before any other one he comes to by a way on which he is everywhere before those
//!   enemies. Ground he left a short while ago is worth less ([`State::stale`]): to and fro between two rooms is no way to keep
//!   moving. By the map's regions ([`ground`]): three searches, for the one carrier and only when he picks.
//! - **Two ways out** ([`ground::two_ways_out`]): never a place whose ways to the ground beyond all pass one spot (a room of one
//!   door, the end of a corridor), while the leg has another.
//! - **Again** as he gets there, without a stop, and on a proof: no way leads there, or an enemy he knows of is nearer it than he. That
//!   proof waits till the leg is [`n::HOLD_S`] old: a man who turns about at every sound gets nowhere.

use super::{Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3};
use super::{goals, ground};
use crate::v026g::bots::{path, rays, view};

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
    /// A leg is kept this long against an enemy nearer its end, s.
    HOLD_S = 3.0,
    /// An enemy he sees within this is fought where he stands, metres; one farther off or only heard he walks away from (0: all).
    FIGHT_M = 25.0,
    /// What going back to ground he has just left costs, metres of the enemy's walk; it wears off over [`n::STALE_S`].
    STALE_M = 40.0,
    STALE_S = 60.0,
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
    needs: Has::Itself,
    tuning,
    numbers: NUMBERS,
};

/// Whether this bot has the artefact, as every map shows it.
pub(super) fn carries(cx: &Ctx) -> bool {
    cx.view.artefact_carrier() == Some(cx.me.place)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.num(n::ON) > 0.0 && cx.view.objective().prize_is_held() && carries(cx) {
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
    /// When he took it.
    since: u32,
}

/// The leg he is on, and the ground he left.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct State {
    /// None before the first pick.
    leg: Option<Leg>,
    /// Where his last legs began ([`LEFT_KEPT`] of them), and when he left there.
    left: Vec<(Vec3, u32)>,
}

/// The legs' beginnings he remembers: those of the last minute, by [`n::LEG_MIN_M`] and a run's speed.
const LEFT_KEPT: usize = 16;
/// He was at a place whose floor is this near one he left, metres: a region's width.
const LEFT_NEAR_M: f32 = 10.0;

pub(super) fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State::default()
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    if !carries(cx) {
        return Step::Done("it has the artefact no more");
    }
    let away = state.away(cx);
    Step::Continue(fights(cx, cx.num(n::FIGHT_M)).unwrap_or(away))
}

/// The bot stands and faces the nearest enemy it sees, if he is within `within_m` and it has a round left; the reflex fights.
pub(super) fn fights(cx: &Ctx, within_m: f32) -> Option<Intent> {
    if cx.bot.dry {
        return None;
    }
    let seen = cx.threats().into_iter().find(|track| cx.memory.seen(track.who, cx.now, cx.view.clock).is_some())?;
    (seen.at.distance_xz(cx.me.feet) <= within_m).then(|| Intent::stay().looking(Look::At(seen.at)))
}

/// A place is reached within this, metres: the next leg begins without a stop.
const REACHED_M: f32 = 3.0;

impl State {
    /// Where the carrier's legs go now. `grab` asks it from its press on, before a world shows the bot carrying.
    pub(super) fn away(&mut self, cx: &Ctx) -> Intent {
        if self.leg.is_none_or(|leg| over(cx, leg)) {
            self.leg = self.pick(cx);
            if self.left.len() == LEFT_KEPT {
                self.left.remove(0);
            }
            self.left.push((cx.me.feet, cx.now));
        }
        // Nowhere to go (off the grid, shut in): the reflex alone.
        self.leg.map_or_else(Intent::stay, |leg| Intent::to(leg.to, Pace::Run).within(REACHED_M * 0.5))
    }

    /// How lately he left the ground at `at`, `[0, 1]`: 1 just now, 0 longer ago than [`n::STALE_S`] or never.
    fn stale(&self, cx: &Ctx, at: Vec3) -> f32 {
        let wears_off_ms = cx.num(n::STALE_S) * 1000.0;
        let left = self.left.iter().filter(|(feet, _)| feet.distance_xz(at) <= LEFT_NEAR_M);
        left.map(|&(_, when)| 1.0 - cx.now.saturating_sub(when) as f32 / wears_off_ms).fold(0.0, f32::max)
    }

    /// The next leg (the module's doc).
    fn pick(&self, cx: &Ctx) -> Option<Leg> {
        let (tactics, regions) = (cx.tactics, cx.tactics.regions());
        let grid = &tactics.world.grid;
        let region_of = |at: Vec3| path::goal_floor(grid, at).map(|node| regions.of(node));
        let open = |region: u32| {
            let floor = regions.middle(region);
            tactics.walkable(floor) && tactics.allowed(floor, cx.now, cx.bot.map_side, false)
        };
        let ways = |region: u32| regions.out(region).iter().copied().filter(move |&(to, _)| open(to));
        let (far, lead) = (cx.num(n::FAR_M), cx.num(n::LEAD_M));
        let (from, longest) = (region_of(cx.me.feet), cx.num(n::LEG_MAX_M));
        let theirs = ground::walks(regions.len(), enemies(cx).filter_map(region_of), far, |region, _| ways(region));
        // Only where he is before every one of them, all the way.
        let before = |region, so_far: f32| {
            let theirs = &theirs;
            ways(region).filter(move |&(to, step)| so_far + step + lead <= theirs[to as usize].min(far))
        };
        let ahead = ground::walks(regions.len(), from, longest, before);
        let any = ground::walks(regions.len(), from, longest, |region, _| ways(region));
        let mut ends: Vec<End> = (0u32..)
            .zip(ahead.iter().zip(&any))
            .filter_map(|(region, (&ahead, &any))| {
                let first = ahead.is_finite();
                let walk = if first { ahead } else { any };
                (cx.num(n::LEG_MIN_M)..=longest).contains(&walk).then(|| {
                    let to = grid.position(regions.middle(region));
                    let worth = theirs[region as usize].min(far) - cx.num(n::WALK_COST) * walk - cx.num(n::STALE_M) * self.stale(cx, to);
                    End { region, to, first, worth }
                })
            })
            .collect();
        ends.sort_by(End::best);
        ends.truncate(LOOKED_AT);
        ends.retain_mut(|end| goals::drive_goal(grid, end.to).map(|floor| end.to = floor).is_some());
        for end in &mut ends {
            end.worth += cx.num(n::SHELTER_M) * shelter(cx, end.to);
        }
        ends.sort_by(End::best);
        let goes = |end: &&End| cx.can_go(end.to);
        let open_ended = |end: &&End| ground::two_ways_out(regions.len(), end.region, cx.num(n::BEYOND_M), ways);
        let end = ends.iter().filter(open_ended).find(goes).or_else(|| ends.iter().find(goes))?;
        // First by the walk, and by the ground between too, which is what the leg is held to on the way.
        Some(Leg { to: end.to, first: end.first && !enemy_nearer(cx, end.to), since: cx.now })
    }
}

/// Whether `leg` is over: he is there, no way leads there, or an enemy he knows of is nearer it than he.
fn over(cx: &Ctx, leg: Leg) -> bool {
    let held_ms = (cx.num(n::HOLD_S) * 1000.0) as u32;
    cx.me.feet.distance_xz(leg.to) < REACHED_M
        || !cx.can_go(leg.to)
        || (leg.first && cx.now.saturating_sub(leg.since) >= held_ms && enemy_nearer(cx, leg.to))
}

/// Whether an enemy he knows of is nearer `to` than he, by the ground between: cheap enough for every step.
fn enemy_nearer(cx: &Ctx, to: Vec3) -> bool {
    let mine = cx.me.feet.distance_xz(to);
    enemies(cx).any(|at| at.distance_xz(to) < mine)
}

/// Where the enemies he knows of are, however he knows.
fn enemies(cx: &Ctx) -> impl Iterator<Item = Vec3> {
    let known_ms = (cx.num(n::KNOWN_S) * 1000.0) as u32;
    cx.threats().into_iter().filter(move |track| cx.now.saturating_sub(track.time) <= known_ms).map(|track| track.at)
}

/// The places looked at closely each pick (walls, ways out, a way there), the best by the walks alone.
const LOOKED_AT: usize = 24;

/// A place a leg may end at.
struct End {
    region: u32,
    /// The region's middle; of a place looked at closely where the drive takes it (`goals::drive_goal`).
    to: Vec3,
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

/// The bearings a place's walls are felt for on, and how far, metres.
const BEARINGS: usize = 8;
const WALL_M: f32 = 12.0;

/// How shut in the standing eye at `feet` is, `[0, 1]`: the share of the bearings on which a wall ends a shot within [`WALL_M`].
pub(super) fn shelter(cx: &Ctx, feet: Vec3) -> f32 {
    let eye = view::still_eye(feet, false);
    let walls = (0..BEARINGS).filter(|&k| {
        let bearing = k as f32 * std::f32::consts::TAU / BEARINGS as f32;
        rays::ray_hits(&cx.tactics.world.sight, eye, Vec3::new(bearing.cos(), 0.0, bearing.sin()), WALL_M)
    });
    walls.count() as f32 / BEARINGS as f32
}

#[cfg(test)]
mod tests;
