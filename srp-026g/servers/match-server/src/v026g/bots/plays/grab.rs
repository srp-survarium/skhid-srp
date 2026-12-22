//! Catch the Artifact: take the artefact while it lies (`docs/notes/catch-the-battery.md`).
//!
//! Everyone's map shows where it lies, so everyone may come.
//!
//! - **Whether** ([`candidates`]): how much the bot needs it ([`need`], the Tab list's held times) times its chance to be there
//!   first ([`first`], its walk against that of each enemy it knows of). A bot far behind another leaves it: under the bar of an
//!   objective (`team::Bands`) the play gives way to the fights, and the taker is hunted by his dot. Not offered where its walk
//!   takes longer than the artefact still lies there.
//! - **Taking it** is the mode's own rule, asked by the drive on every tick ([`view_takes`], `drive::press_on_meet`): USE with the
//!   view entering its sphere within the key's reach, nothing of the level before it. No time passes: the press is the take. So the
//!   bot walks in looking at it and presses as it comes within reach, at a run; it never stands for it unless that failed.
//! - **After the press** it goes as the carrier goes ([`super::evade`]), for a world that shows who has the artefact comes up to 2 s
//!   later. One that shows it lying there still sends the bot back, to another stand.
//! - **The stand** ([`stands`]): a floor from which the rule takes it (it may lie on a shelf or a crate), the nearest first.

use catch_battery_rule::{Params, Position, REACH, View};

use super::collect::use_seen;
use super::{
    Candidate, Ctx, Family, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, UseOn, Vec3,
    considerations, evade, goals,
};
use crate::v026g::bots::curve::Score;
use crate::v026g::bots::objective::Progress;
use crate::v026g::bots::pitch::Pitch;
use crate::v026g::bots::rays;
use crate::v026g::bots::view::{ArtefactShown, LoneShown, Standing, still_eye};

super::num::numbers! { Grab {
    /// The play's switch, for the bench alone: 1 on, 0 off (nobody goes for the artefact but by chance).
    ON = 1.0,
    /// How much a bot needs the artefact that is neither behind on held time nor near the goal; 1 at the goal's whole time behind or
    /// about to win (GUESS, as the numbers below).
    NEED_LEAST = 0.6,
    /// An enemy level with the bot by the walk is there first one time in two; one this much nearer three times in four, metres.
    ODDS_M = 8.0,
    /// An enemy known this long ago still counts where he was, s.
    KNOWN_S = 6.0,
    /// A stand is given up this long after it is reached without a press, s.
    STAND_S = 1.5,
}}

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Objective, considerations: vec![considerations::near(400.0)], numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Grab,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    lone: true,
    tuning,
    numbers: NUMBERS,
};

/// The artefact where it lies.
#[derive(Clone, Copy)]
struct Lying {
    at: Vec3,
    /// It appears elsewhere then, match ms.
    returns_at: u32,
    /// What takes it.
    rule: &'static Params,
}

/// [`Lying`]; none in another mode, before play begins and while someone has it.
fn lying(cx: &Ctx) -> Option<Lying> {
    match cx.view.standing {
        Standing::Lone(LoneShown::Catch { artefact: ArtefactShown::Lying { at, returns_at, rule }, .. }) => {
            Some(Lying { at, returns_at, rule })
        }
        Standing::Lone(LoneShown::Catch { .. } | LoneShown::Kills { .. } | LoneShown::Race { .. }) | Standing::Teams { .. } => None,
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.num(n::ON) <= 0.0 {
        return;
    }
    let Some(Lying { at, returns_at, .. }) = lying(cx) else {
        return;
    };
    // The walk to it takes longer than it lies there.
    let walk_ms = cx.path_dist(at) / cx.tuning.kin.walk[0] * 1000.0;
    if walk_ms > returns_at.saturating_sub(cx.now) as f32 {
        return;
    }
    let Some(mut candidate) = cx.candidate(PlayKind::Grab, TargetRef::Point(at), None) else {
        return;
    };
    // The way there last: it costs the most.
    if !goals::drive_goal(&cx.tactics.world.grid, at).is_some_and(|floor| cx.can_go(floor)) {
        return;
    }
    candidate.score = Score::new(candidate.score.get() * need(cx) * first(cx, at));
    if !candidate.score.is_zero() {
        out.push(candidate);
    }
}

/// How much this bot needs the artefact, `[NEED_LEAST, 1]`: by how far the longest holder is ahead of it, or by its own held time
/// when it is the one about to win.
fn need(cx: &Ctx) -> f32 {
    let objective = cx.view.objective();
    let held = |place| objective.progress(cx.view, place).map_or(0.0, Progress::share);
    let own = held(cx.me.place);
    let most = cx.view.places.iter().filter(|body| body.present).map(|body| held(body.place)).fold(own, f32::max);
    let least = cx.num(n::NEED_LEAST);
    least + (1.0 - least) * own.max(most - own).min(1.0)
}

/// The bot's odds to be at `at` before the enemy it knows of who has them best, `(0, 1]`; 1: it knows of none.
fn first(cx: &Ctx, at: Vec3) -> f32 {
    let known_ms = (cx.num(n::KNOWN_S) * 1000.0) as u32;
    let mine = cx.path_dist(at);
    let odds = |enemy: Vec3| {
        let lead = enemy.distance_xz(at) * DETOUR - mine;
        1.0 / (1.0 + 3f32.powf(-lead / cx.num(n::ODDS_M)))
    };
    let known = cx.memory.tracks().iter().filter(|track| cx.now.saturating_sub(track.time) <= known_ms);
    known.map(|track| odds(track.at)).fold(1.0, f32::min)
}

/// A walk's length over the ground between its ends (`Ctx::path_dist`'s own, which is the bot's alone).
const DETOUR: f32 = 1.25;

/// A stand to take the artefact from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    feet: Vec3,
    crouch: bool,
}

/// The stands the artefact lying at `at` is taken from by the view straight at it, from as far off as the walk to a stand may end
/// ([`AT_STAND_M`]) too; the bot's best first: standing before crouched, then the nearest to it.
fn stands(cx: &Ctx, rule: &Params, at: Vec3) -> Vec<Stand> {
    let (tactics, r) = (cx.tactics, REACH);
    let grid = &tactics.world.grid;
    // The steepest the view goes down.
    let steepest = Pitch::new(-1.0).elevation();
    let takes = |stand: &Stand| {
        let eye = still_eye(stand.feet, stand.crouch);
        let to = at - eye;
        let forward = to * (1.0 / to.length());
        let takes_from = |eye: Vec3| view_takes(rule, &tactics.world.sight, eye, forward, at);
        to.y.atan2(to.x.hypot(to.z)) > steepest && takes_from(eye) && takes_from(eye - forward * AT_STAND_M)
    };
    let mut stands: Vec<Stand> = grid
        .floors_in([at.x - r, at.z - r, at.x + r, at.z + r])
        .filter(|&node| tactics.walkable(node) && tactics.allowed(node, cx.now, cx.bot.map_side, false))
        .flat_map(|node| [false, true].map(|crouch| Stand { feet: grid.position(node), crouch }))
        .filter(takes)
        .collect();
    let from = |stand: &Stand| stand.feet.distance_xz(cx.me.feet);
    stands.sort_by(|a, b| a.crouch.cmp(&b.crouch).then(from(a).total_cmp(&from(b))));
    // One of each neighbourhood: the next stand is tried because this one failed.
    let mut apart: Vec<Stand> = Vec::new();
    for stand in stands {
        if !apart.iter().any(|other| other.crouch == stand.crouch && other.feet.distance_xz(stand.feet) < STANDS_APART_M) {
            apart.push(stand);
        }
    }
    apart
}

/// Two stands of one stance are no nearer than this, metres.
const STANDS_APART_M: f32 = 0.8;

/// Whether a USE pressed with the view from `eye` along `forward` (unit) takes the artefact lying at `at`: the mode's own rule
/// ([`Params::takes`]), with the level the view meets. The ray is cast only for a view that enters the artefact.
pub(in super::super) fn view_takes(rule: &Params, sight: &mapdata::RayTree, eye: Vec3, forward: Vec3, at: Vec3) -> bool {
    let view = View { eye: eye.to_array(), forward: forward.to_array() };
    Position::from_metres(at.to_array())
        .is_some_and(|at| rule.takes(&view, at, None) && rule.takes(&view, at, rays::ray_cast(sight, eye, forward, REACH)))
}

/// The play's state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum State {
    /// To the stand `tried` stands down the list, or at it since `there`; the drive presses on the way.
    Take { stand: Option<Stand>, tried: usize, there: Option<u32> },
    /// Pressed at `at_ms`; no world after it yet.
    Pressed { at_ms: u32, tried: usize, away: evade::State },
}

impl State {
    /// To the next stand after `tried` of them, round and round: the artefact returns elsewhere within a minute.
    fn take(cx: &Ctx, rule: &Params, at: Vec3, tried: usize) -> Self {
        let stands = stands(cx, rule, at);
        let stand = (!stands.is_empty()).then(|| stands[tried % stands.len()]);
        Self::Take { stand, tried, there: None }
    }
}

pub(super) fn start(target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    match (target, lying(cx)) {
        (TargetRef::Point(at), Some(lying)) => State::take(cx, lying.rule, at, 0),
        _ => State::Take { stand: None, tried: 0, there: None },
    }
}

/// The bot looks at the artefact from here on, metres: at a run half a second before the key reaches it.
const LOOK_M: f32 = 5.0;
/// It is at its stand within this, metres.
const AT_STAND_M: f32 = 0.3;

pub(super) fn step(state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    if evade::carries(cx) {
        return Step::Done("it has the artefact");
    }
    let TargetRef::Point(at) = target else {
        return Step::Failed("no artefact to take");
    };
    // A world a second or two old still shows it where it was taken: only one that does not ends the play.
    let Some(Lying { rule, .. }) = lying(cx).filter(|lying| lying.at == at) else {
        return Step::Done("it lies there no more");
    };
    if let State::Pressed { at_ms, tried, ref mut away } = *state {
        if !use_seen(cx, at_ms, 0) {
            return Step::Continue(away.away(cx));
        }
        *state = State::take(cx, rule, at, tried + 1);
    }
    let State::Take { stand: Some(stand), tried, ref mut there } = *state else {
        return Step::Failed("no stand takes it");
    };
    if let Some(press) = cx.bot.use_pressed.filter(|press| press.at == at) {
        let mut away = evade::State::default();
        let intent = away.away(cx);
        *state = State::Pressed { at_ms: press.last, tried, away };
        return Step::Continue(intent);
    }
    if cx.me.feet.distance_xz(stand.feet) <= AT_STAND_M * 2.0 {
        let since = *there.get_or_insert(cx.now);
        if cx.now.saturating_sub(since) > (cx.num(n::STAND_S) * 1000.0) as u32 {
            *state = State::take(cx, rule, at, tried + 1);
        }
    }
    let near = (at - cx.me.eye()).length() <= LOOK_M;
    let go = Intent::to(stand.feet, Pace::Run).within(AT_STAND_M).using_on_meet(UseOn::Artefact { at, rule });
    let go = if near { go.looking(Look::Use(at)) } else { go };
    Step::Continue(if near && stand.crouch { go.crouched() } else { go })
}

#[cfg(test)]
mod tests;
