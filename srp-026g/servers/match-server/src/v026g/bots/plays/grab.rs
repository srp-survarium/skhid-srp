//! Catch the Artifact: take the artefact while it lies (`docs/notes/catch-the-battery.md`).
//!
//! Everyone's map shows where it lies, so everyone may come.
//!
//! - **Whether** ([`candidates`]): how much the bot needs it ([`need`], the Tab list's held times) times its chance to be there
//!   first ([`first`], its walk against that of each enemy it knows of). A bot far behind another leaves it: under the bar of an
//!   objective (`team::Bands`) the play gives way to the fights, and the taker is hunted by his dot. Not offered where its walk
//!   takes longer than the artefact still lies there, or where it can get to no stand.
//! - **Taking it** is the mode's own rule, asked by the drive on every tick ([`view_takes`], `drive::press_on_meet`): USE with the
//!   view entering its sphere within the key's reach, nothing of the walkers' level before it. No time passes: the press is the take. So the
//!   bot walks in looking at it and presses as it comes within reach, at a run; it never stands for it unless that failed. It
//!   reckons its own place between two worlds, so it presses only once the view would take it from a little beside that place too.
//! - **After the press** it goes as the carrier goes ([`super::evade`]), for a world that shows who has the artefact comes up to 2 s
//!   later. One that shows it lying there still sends the bot back, to another stand.
//! - **The stand** ([`stands`], [`open_stands`]): a floor from which the rule takes it (it may lie on a shelf or a crate no way leads
//!   onto) and to which this bot can go, the nearest first. The next one as the drive finds no way there, after a while at it
//!   without a press, or without getting nearer.
//! - **Why not** ([`Refusal`]): the test that kept the play from the bot, for the log's line about an artefact that nobody is offered
//!   (`holds`).

use catch_battery_rule::{Params, Position, REACH, View};
use mapdata::WalkGrid;

use super::collect::use_seen;
use super::{
    Candidate, Ctx, Family, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, UseOn, Vec3,
    considerations, evade, goals,
};
use crate::v026g::bots::curve::Score;
use crate::v026g::bots::objective::Progress;
use crate::v026g::bots::path;
use crate::v026g::bots::pitch::Pitch;
use crate::v026g::bots::tactics::Tactics;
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
    /// On the way to the artefact, until it is a few metres off, an enemy the bot sees within this is fought where it stands, metres (0:
    /// it walks on).
    FIGHT_M = 0.0,
    /// On the way the press waits until the view takes it from this far behind the eye and to each side of it too, metres: a body at a
    /// run is a few decimetres off where it is reckoned to be.
    MARGIN_M = 0.2,
    /// A stand is given up this long after it is reached without a press, s ...
    STAND_S = 1.5,
    /// ... and this long after the bot last got nearer to it, a few metres off, s.
    STALLED_S = 5.0,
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

/// What a bot was told when it was asked whether it goes for the lying artefact. For the log alone (`holds`): no decision reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum Answer {
    Offered,
    Refused(Refusal),
}

/// The test that kept the play from a bot, the first that did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum Refusal {
    /// Its walk there takes longer than the artefact still lies there.
    TooFar { walk_s: f32, left_s: f32 },
    /// It gave this artefact up lately, its way there proved shut ([`Ctx::set_aside`]).
    SetAside,
    /// Out of rounds, or another test of every play ([`Ctx::candidate`]).
    Unfit,
    /// No floor of the bots takes it by the view straight at it ([`stands`]).
    NoStand,
    /// It can go to none of them now.
    Shut(ShutStands),
    /// Its worth to it is nothing.
    Worthless,
}

/// The stands a bot cannot go to now, by what shuts them ([`Closed`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in super::super) struct ShutStands {
    zone: u32,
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
            Some(Closed::NoWayEver) => self.no_way_ever += 1,
            Some(Closed::OwnProof) => self.own_proof += 1,
            Some(Closed::CrewsProof) => self.crews_proof += 1,
            Some(Closed::NoRoute) => self.no_route += 1,
        }
        false
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFar { walk_s, left_s } => write!(f, "a walk of {walk_s:.0} s and it lies there {left_s:.0} s more"),
            Self::SetAside => write!(f, "given up lately"),
            Self::Unfit => write!(f, "fit for no such play"),
            Self::NoStand => write!(f, "no floor takes it"),
            Self::Shut(ShutStands { zone, no_way_ever, own_proof, crews_proof, no_route }) => {
                write!(f, "every stand shut (zones {zone}, no way ever {no_way_ever}, no way by its own search {own_proof}, ")?;
                write!(f, "by its crew's {crews_proof}, no route {no_route})")
            }
            Self::Worthless => write!(f, "worth nothing to it"),
        }
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.num(n::ON) <= 0.0 {
        return;
    }
    let Some(lying) = lying(cx) else {
        return;
    };
    let offer = offer(cx, lying);
    cx.grab.set(Some(match offer {
        Ok(_) => Answer::Offered,
        Err(why) => Answer::Refused(why),
    }));
    out.extend(offer);
}

/// The play for this bot, or the test that keeps it from it.
fn offer(cx: &Ctx, Lying { at, returns_at, rule }: Lying) -> Result<Candidate, Refusal> {
    // The walk to it takes longer than it lies there.
    let (walk_ms, left_ms) = (cx.path_dist(at) / cx.tuning.kin.walk[0] * 1000.0, returns_at.saturating_sub(cx.now) as f32);
    if walk_ms > left_ms {
        return Err(Refusal::TooFar { walk_s: walk_ms / 1000.0, left_s: left_ms / 1000.0 });
    }
    let target = TargetRef::Point(at);
    let Some(mut candidate) = cx.candidate(PlayKind::Grab, target, None) else {
        return Err(if cx.set_aside(PlayKind::Grab, target) { Refusal::SetAside } else { Refusal::Unfit });
    };
    // The way there last: it costs the most.
    let all = cx.memo.artefact_stands(cx.tactics, rule, at);
    if all.is_empty() {
        return Err(Refusal::NoStand);
    }
    let mut shut = ShutStands::default();
    if !all.iter().any(|stand| shut.open(closed(cx, stand.feet))) {
        return Err(Refusal::Shut(shut));
    }
    candidate.score = Score::new(candidate.score.get() * need(cx) * first(cx, at));
    if candidate.score.is_zero() { Err(Refusal::Worthless) } else { Ok(candidate) }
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
        let lead = cx.walk_of(enemy, at) - mine;
        1.0 / (1.0 + 3f32.powf(-lead / cx.num(n::ODDS_M)))
    };
    let known = cx.threats().into_iter().filter(|track| cx.now.saturating_sub(track.time) <= known_ms);
    known.map(|track| odds(track.at)).fold(1.0, f32::min)
}

/// A stand to take the artefact from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    pub(crate) feet: Vec3,
    crouch: bool,
}

/// The map's floors the artefact lying at `at` is taken from by the view straight at it, from as far off as the walk to a stand may
/// end ([`AT_STAND_M`]) too. No lip: the drive ends no walk there (`path::off_lip`). For every bot (`Memo::artefact_stands`).
pub(in super::super) fn stands(tactics: &Tactics, rule: &Params, at: Vec3) -> Vec<Stand> {
    let (grid, r) = (&tactics.world.grid, REACH);
    // The steepest the view goes down.
    let steepest = Pitch::new(-1.0).elevation();
    let takes = |stand: &Stand| {
        let eye = still_eye(stand.feet, stand.crouch);
        let to = at - eye;
        let forward = to * (1.0 / to.length());
        let takes_from = |eye: Vec3| view_takes(rule, &tactics.world.grid, eye, forward, at);
        to.y.atan2(to.x.hypot(to.z)) > steepest && takes_from(eye) && takes_from(eye - forward * AT_STAND_M)
    };
    grid.floors_in([at.x - r, at.z - r, at.x + r, at.z + r])
        .filter(|&node| tactics.walkable(node))
        .map(|node| grid.position(node))
        .filter(|&feet| path::off_lip(grid, feet).is_none())
        .flat_map(|feet| [false, true].map(|crouch| Stand { feet, crouch }))
        .filter(takes)
        .collect()
}

/// Those of [`stands`] this bot can go to now.
fn open_stands<'a>(cx: &'a Ctx, rule: &Params, at: Vec3) -> impl Iterator<Item = Stand> + 'a {
    let all = cx.memo.artefact_stands(cx.tactics, rule, at);
    (0..all.len()).map(move |k| all[k]).filter(move |stand| closed(cx, stand.feet).is_none())
}

/// What keeps a bot from a stand now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closed {
    /// A zone is on there as it comes, or its floor is no floor for it.
    Zone,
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

/// What keeps this bot from the stand at `feet` now; none: it can go there. The cheapest test first.
fn closed(cx: &Ctx, feet: Vec3) -> Option<Closed> {
    let floor = cx.tactics.world.grid.locate(feet, 0.1);
    if !floor.is_some_and(|floor| cx.tactics.allowed_on_arrival(floor, cx.me.feet, cx.now, cx.bot.map_side, false)) {
        Some(Closed::Zone)
    } else {
        no_way(cx, feet).or_else(|| cx.search_refuses(feet, true).then_some(Closed::NoRoute))
    }
}

/// What says that this bot has no way to the stand at `feet`; none: it has one ([`Ctx::can_go`]). In zones that go on and off by a known
/// clock (level_03's electric core: on for a second in every 21) a search that found none proves nothing: it met them on, though it be
/// another bot's, and the whole crew would leave the artefact there for a minute. What counts there is whether they are off as this bot
/// comes.
fn no_way(cx: &Ctx, feet: Vec3) -> Option<Closed> {
    let floor = cx.tactics.world.grid.locate(feet, 0.1);
    if !cx.reachable(feet, false) {
        Some(Closed::NoWayEver)
    } else if floor.is_some_and(|floor| cx.tactics.hazards.clock_known(floor)) || !cx.no_way_lately(feet) {
        None
    } else if goals::no_way_near(cx.bot.own_no_way_to, feet, cx.now) {
        Some(Closed::OwnProof)
    } else {
        Some(Closed::CrewsProof)
    }
}

/// Those of [`open_stands`] to try, in this order: standing before crouched, then the nearest to the bot; one of each neighbourhood,
/// for the next is tried because this one failed.
fn stands_to_try(cx: &Ctx, rule: &Params, at: Vec3) -> Vec<Stand> {
    let mut stands: Vec<Stand> = open_stands(cx, rule, at).collect();
    let from = |stand: &Stand| stand.feet.distance_xz(cx.me.feet);
    stands.sort_by(|a, b| a.crouch.cmp(&b.crouch).then(from(a).total_cmp(&from(b))));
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

/// Whether a USE pressed with the view from `eye` along `forward` (unit) takes the artefact lying at `at`: the game's own test (exe patch
/// `catch_battery`, `in_view`), the mode's rule ([`Params::takes`]) with the walkers' level the view meets
/// ([`WalkGrid::walkers_level_along`]). The ray is cast only for a view that enters the artefact.
pub(in super::super) fn view_takes(rule: &Params, grid: &WalkGrid, eye: Vec3, forward: Vec3, at: Vec3) -> bool {
    let view = View { eye: eye.to_array(), forward: forward.to_array() };
    Position::from_metres(at.to_array())
        .is_some_and(|at| rule.takes(&view, at, None) && rule.takes(&view, at, grid.walkers_level_along(eye, forward, REACH)))
}

/// [`view_takes`], from `margin_m` behind `eye` and from as far to each side of it too.
pub(in super::super) fn view_takes_within(
    rule: &Params,
    grid: &WalkGrid,
    eye: Vec3,
    forward: Vec3,
    at: Vec3,
    margin_m: f32,
) -> bool {
    let across = forward.x.hypot(forward.z).max(1e-3);
    let back = Vec3::new(-forward.x, 0.0, -forward.z) * (margin_m / across);
    let side = Vec3::new(back.z, 0.0, -back.x);
    let eyes = [eye, eye + back, eye + side, eye - side];
    eyes.into_iter().take(if margin_m > 0.0 { eyes.len() } else { 1 }).all(|eye| view_takes(rule, grid, eye, forward, at))
}

/// The play's state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// To the stand `tried` stands down the list, or at it; the drive presses on the way.
    Take { stand: Option<Stand>, tried: usize, headway: Headway },
    /// Pressed at `at_ms`; no world after it yet.
    Pressed { at_ms: u32, tried: usize, away: evade::State },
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

impl State {
    /// To the next stand after `tried` of them, round and round: the artefact returns elsewhere within a minute.
    fn take(cx: &Ctx, rule: &Params, at: Vec3, tried: usize) -> Self {
        let stands = stands_to_try(cx, rule, at);
        let stand = (!stands.is_empty()).then(|| stands[tried % stands.len()]);
        Self::Take { stand, tried, headway: Headway::new(cx.now) }
    }
}

pub(super) fn start(target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    match (target, lying(cx)) {
        (TargetRef::Point(at), Some(lying)) => State::take(cx, lying.rule, at, 0),
        _ => State::Take { stand: None, tried: 0, headway: Headway::new(cx.now) },
    }
}

/// The bot looks at the artefact from here on, metres: at a run half a second before the key reaches it.
const LOOK_M: f32 = 5.0;
/// It is at its stand within this, metres.
const AT_STAND_M: f32 = 0.3;
/// A bot that has got no nearer for this long presses as soon as the rule alone takes it, s.
const STILL_S: f32 = 0.6;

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
    // The drive found no way to it: those it can go to now, from the first.
    if let State::Take { stand: Some(stand), .. } = *state
        && no_way(cx, stand.feet).is_some()
    {
        *state = State::take(cx, rule, at, 0);
    }
    let State::Take { stand: Some(stand), tried, ref mut headway } = *state else {
        return Step::Failed("no stand takes it");
    };
    if let Some(press) = cx.bot.use_pressed.filter(|press| press.at == at) {
        let mut away = evade::State::default();
        let intent = away.away(cx);
        *state = State::Pressed { at_ms: press.last, tried, away };
        return Step::Continue(intent);
    }
    let given_up = headway.given_up(cx, cx.me.feet.distance_xz(stand.feet));
    // Nothing gained by waiting on: the rule alone.
    let margin_m = if headway.waited_s(cx) > STILL_S { 0.0 } else { cx.num(n::MARGIN_M) };
    if given_up {
        *state = State::take(cx, rule, at, tried + 1);
    }
    let near = (at - cx.me.eye()).length() <= LOOK_M;
    if !near && let Some(fight) = evade::fights(cx, cx.num(n::FIGHT_M)) {
        return Step::Continue(fight);
    }
    let go = Intent::to(stand.feet, Pace::Run).within(AT_STAND_M).using_on_meet(UseOn::Artefact { at, rule, margin_m });
    let go = if near { go.looking(Look::Use(at)) } else { go };
    Step::Continue(if near && stand.crouch { go.crouched() } else { go })
}

#[cfg(test)]
mod tests;
