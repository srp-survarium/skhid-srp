//! Take the mode's artefact while it lies: Catch the Artifact's (`docs/notes/catch-the-battery.md`).
//!
//! Everyone's map shows where it lies, so everyone may come.
//!
//! - **Whether** ([`candidates`]): how much the bot needs it ([`need`], the Tab list's held times) times its chance to be there
//!   first ([`first`], its walk against that of each enemy it knows of). A bot far behind another leaves it: under the bar of an
//!   objective (`team::Bands`) the play gives way to the fights, and the taker is hunted by his dot. Not offered where its walk
//!   takes longer than the artefact still lies there, or where it can get to no stand.
//! - **By a team** it is a job of so many (`tuning::Jobs::take`), a slot each: the best placed go, and the others fight. Who goes is
//!   held to it (`team::held_kind`), and from a few metres off he finishes the take before anything but his own life ([`finishing`]).
//! - **Taking it** is the mode's own rule, asked by the drive on every tick ([`PressFor::done_within`], `drive::press_on_meet`): USE with the
//!   view entering its sphere within the key's reach, nothing of the walkers' level before it. No time passes: the press is the take.
//! - **After the press** it goes as the carrier goes ([`After`]), for a world that shows who has the artefact comes up to 2 s
//!   later. One that shows it lying there still sends the bot back, to another stand. A team's taker stays at it for a second press first
//!   ([`PRESSES_MS`]).
//! - **The stand** ([`super::press`], [`Approach`]): a floor from which the rule takes it (it may lie on a shelf, on a crate no way leads onto,
//!   or at the foot of a platform) and to which this bot can go. Once all have failed twice the play fails.
//! - **Through a zone** that is on all match, where nothing else leads to it: at the price a battery there is taken at, the walk in and out
//!   with no stay ([`Ctx::walk_through`]), and the way home with it where it is brought home ([`Ctx::bears_carry_home`]). Asked again at
//!   each think on the way: who has lost too much for it leaves it to a mate.
//! - **Why not** ([`Refusal`]): the test that kept the play from the bot, for the log's line about an artefact that nobody is offered
//!   (`holds`).

use super::approach::{Approach, Failed, ShutStands, near};
use super::collect::{UsePresses, use_seen};
use super::press::PressFor;
use super::{
    Candidate, Ctx, Family, Has, Intent, Play, PlayKind, PlayTuning, Rank, Rng, SlotKey, Step, TargetRef, Vec3, bring, considerations, evade,
};
use crate::v026g::bots::curve::Score;
use crate::v026g::bots::objective::Progress;
use crate::v026g::bots::view::{ArtefactOnMap, TakeRule};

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
    needs: Has::Itself,
    tuning,
    numbers: NUMBERS,
};

/// The artefact where it lies.
#[derive(Clone, Copy)]
struct Lying {
    at: Vec3,
    /// Left alone it is gone from there then, match ms.
    until: u32,
    /// What takes it.
    rule: TakeRule,
}

/// [`Lying`]; none in a mode without an artefact, before it is in the world and while someone has it.
fn lying(cx: &Ctx) -> Option<Lying> {
    match cx.view.artefact()? {
        ArtefactOnMap::Lying { at, until, take } => Some(Lying { at, until, rule: take }),
        ArtefactOnMap::Carried { .. } => None,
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
    /// It gave this artefact up lately, its way there proved shut, or let go of one with which it found no way home ([`Ctx::set_aside`]).
    SetAside,
    /// Out of rounds, or another test of every play ([`Ctx::candidate`]).
    Unfit,
    /// No floor of the bots takes it by the view straight at it ([`super::press::stands_for`]).
    NoStand,
    /// It can go to none of them now.
    Shut(ShutStands),
    /// Its worth to it is nothing.
    Worthless,
}

impl Refusal {
    /// Whether zones keep the bot from it, which it does not bear in what it wears.
    pub(in super::super) fn for_zones(&self) -> bool {
        matches!(self, Self::Shut(shut) if shut.for_zones())
    }

    #[cfg(test)]
    pub(in super::super) fn for_zones_for_test() -> Self {
        Self::Shut(ShutStands::in_zones_for_test())
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooFar { walk_s, left_s } => write!(f, "a walk of {walk_s:.0} s and it lies there {left_s:.0} s more"),
            Self::SetAside => write!(f, "given up lately"),
            Self::Unfit => write!(f, "fit for no such play"),
            Self::NoStand => write!(f, "no floor takes it"),
            Self::Shut(shut) => write!(f, "every stand shut ({shut})"),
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
    let slots = slots(cx);
    let offer = offer(cx, lying, if slots.is_some() { 1.0 } else { need(cx) });
    cx.grab.set(Some(match offer {
        Ok(_) => Answer::Offered,
        Err(why) => Answer::Refused(why),
    }));
    let Ok(candidate) = offer else {
        return;
    };
    match slots {
        None => out.push(candidate),
        Some(slots) => out.extend((0..slots).map(|key| Candidate { slot: Some(SlotKey { kind: PlayKind::Grab, key: key.into() }), ..candidate.clone() })),
    }
}

/// How many bots of the side go for it, a slot each: a team's job. None for a player alone, who goes for himself.
fn slots(cx: &Ctx) -> Option<u8> {
    cx.view.objective().jobs(cx.view, cx.me.scope(), &cx.tuning.hunt.jobs).map(|jobs| jobs.take)
}

/// The play for this bot, which `needs` the artefact so much (`[0, 1]`), or the test that keeps it from it.
fn offer(cx: &Ctx, Lying { at, until, rule }: Lying, needs: f32) -> Result<Candidate, Refusal> {
    // The walk to it takes longer than it lies there.
    let (walk_ms, left_ms) = (cx.path_dist(at) / cx.tuning.kin.walk[0] * 1000.0, until.saturating_sub(cx.now) as f32);
    if walk_ms > left_ms {
        return Err(Refusal::TooFar { walk_s: walk_ms / 1000.0, left_s: left_ms / 1000.0 });
    }
    let target = TargetRef::Point(at);
    if cx.home_of(cx.me.side).is_some_and(|home| cx.set_aside(PlayKind::Bring, TargetRef::Point(home))) {
        return Err(Refusal::SetAside);
    }
    let Some(mut candidate) = cx.candidate(PlayKind::Grab, target, None) else {
        return Err(if cx.set_aside(PlayKind::Grab, target) { Refusal::SetAside } else { Refusal::Unfit });
    };
    // The way there last: it costs the most.
    let press = PressFor::Take { at, rule };
    let all = cx.memo.press_stands(cx.tactics, press);
    if all.is_empty() {
        return Err(Refusal::NoStand);
    }
    if let Some(shut) = ShutStands::all(cx, press, &all) {
        return Err(Refusal::Shut(shut));
    }
    candidate.score = Score::new(candidate.score.get() * needs * first(cx, at));
    if candidate.score.is_zero() { Err(Refusal::Worthless) } else { Ok(candidate) }
}

/// How much a bot alone needs the artefact, `[NEED_LEAST, 1]`: by how far the longest holder is ahead of it, or by its own held time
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

/// The play's state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// To a stand, or at it; the drive presses on the way.
    Take(Approach),
    /// Pressed at `at_ms`; no world after it yet.
    Pressed { at_ms: u32, failed: Failed, after: After },
}

/// Where the legs go from the press on, before a world shows who has the artefact: as its carrier's go, by what wins the mode
/// (`ObjectiveMap::prize_is_held`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum After {
    /// It is held: away from everyone.
    Away(evade::State),
    /// It is brought home.
    Home(bring::Way),
}

/// A team's taker goes this long after his first press, ms: the drive has pressed once more by then (`drive::PRESS_AGAIN_MS`). A lost press
/// costs him the way there again, and his mates are with him. A player alone goes at once, for everyone comes to where he took it.
const PRESSES_MS: u32 = 600;

impl After {
    fn new(cx: &Ctx) -> Self {
        if cx.view.objective().prize_is_held() { Self::Away(evade::State::default()) } else { Self::Home(bring::Way::begin(cx)) }
    }

    /// Whether the bot, which has `pressed`, goes now. A press is its step's, a little ahead of the think that reads it.
    fn goes(&self, cx: &Ctx, pressed: UsePresses) -> bool {
        match self {
            Self::Away(_) => true,
            Self::Home(_) => cx.now >= pressed.first + PRESSES_MS,
        }
    }

    fn legs(&mut self, cx: &Ctx) -> Intent {
        match self {
            Self::Away(away) => away.away(cx),
            // The drive presses for nothing yet: a world may still show the artefact lying there.
            Self::Home(home) => home.go(cx).map_or_else(Intent::stay, |intent| Intent { use_on_meet: None, ..intent }),
        }
    }
}

pub(super) fn start(target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    State::Take(match (target, lying(cx)) {
        (TargetRef::Point(at), Some(Lying { rule, .. })) => Approach::begin(cx, PressFor::Take { at, rule }),
        _ => Approach::nowhere(cx),
    })
}

/// Whether the bot in `state` is about to take the artefact it goes for, or has pressed and no world shows yet what came of it: a team's
/// taker finishes that before another play (`team::Commit::Finish`). A mate who dies is an alarm, and an alarm takes a held play.
pub(super) fn finishing(state: &State, target: TargetRef, cx: &Ctx) -> bool {
    match state {
        State::Pressed { .. } => true,
        State::Take(approach) => lying(cx)
            .filter(|lying| target == TargetRef::Point(lying.at))
            .is_some_and(|Lying { at, rule, .. }| approach.arrives(cx, PressFor::Take { at, rule })),
    }
}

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
    let press = PressFor::Take { at, rule };
    if let State::Pressed { at_ms, failed, after } = state {
        if !use_seen(cx, *at_ms, 0) {
            return Step::Continue(after.legs(cx));
        }
        *state = State::Take(Approach::after(cx, press, std::mem::take(failed)));
    }
    let State::Take(approach) = state else {
        return Step::Failed("no stand takes it");
    };
    let Some(stand) = approach.stand(cx, press) else {
        return Step::Failed("no stand takes it");
    };
    if let Some(pressed) = cx.bot.use_pressed.filter(|pressed| pressed.were_at(at)) {
        let mut after = After::new(cx);
        if after.goes(cx, pressed) {
            let intent = after.legs(cx);
            *state = State::Pressed { at_ms: pressed.last, failed: approach.pressed(stand), after };
            return Step::Continue(intent);
        }
    }
    let go = approach.go(cx, press, stand);
    let fight = if near(cx, press) { None } else { evade::fights(cx, cx.num(n::FIGHT_M)) };
    Step::Continue(fight.unwrap_or(go))
}

#[cfg(test)]
mod tests;
