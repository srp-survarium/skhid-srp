//! Carry the mode's artefact home and put it into the base (Artifact Hunt, `docs/notes/artefact_hunt.md`).
//!
//! His dot is on everyone's map and he cannot sprint, so he neither hides nor waits: he goes straight home. His gun is in his hands, so the
//! reflex fights whoever he meets, and the play only says where the legs go.
//!
//! - **Whether** ([`candidates`]): always, for nobody else can bring what he has. An alarm, as a battery's carrier has it: no other play
//!   takes him, neither to fight nor to heal. No failure of his way sets it aside.
//! - **Where**: a stand at his base from which USE puts it in, as `grab` finds those to take it from ([`PressFor::Put`], [`Approach`]). While
//!   every one of them is shut to him, towards the ground there ([`Ctx::home_of`]).
//! - **Out of zones** that are on all match, where he may have taken it, the drive walks him, towards home where the zone is mild
//!   (`Tactics::escape_way`), and across those on his way (`crossing.rs`). Whether he bears that was asked before he took it
//!   ([`Ctx::bears_carry_home`]).
//! - **The press** is the drive's, on the tick the view does it by the mode's own rule: it is the delivery, and no time passes. He stays at it
//!   and the drive presses again until a world shows him without it, for a press may be lost; after a while from another stand.
//! - **In his last metres** nothing takes him from it but his own life ([`finishing`]).
//! - **He lets go of it** where he cannot get home with it: in a pocket once his escape is given up (`escape.rs`), and where every search for
//!   his way home has failed for as long as a battery's carrier waits ([`Strand`]). With it he would stay there for good, and the round with
//!   him. For a while he leaves it to the others then ([`NO_WAY_HOME`]), and one that nobody takes is gone.
//! - **On his way** he keeps it (`ObjectiveMap::keeps_way`): no cover, no rush, no stop for a trap; and in a fight he walks on and fires as
//!   he goes (`drive::Gates::stand_yields`). In recorded matches the men who carried it stood still in 3 % of their steps.

use super::approach::Approach;
use super::collect::{LET_GO_AGAIN_MS, Strand, no_way_home};
use super::press::PressFor;
use super::{Candidate, Ctx, Family, Has, Intent, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3};
use crate::v026g::bots::curve::{Explain, Score};
use crate::v026g::drive::key;

fn tuning() -> PlayTuning {
    PlayTuning { rank: Rank::Alarm, considerations: Vec::new(), numbers: Default::default() }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Bring,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    needs: Has::Base,
    tuning,
    numbers: &[],
};

/// The press that puts the artefact into the base of the bot's side; none in a mode that brings it to no base.
fn base(cx: &Ctx) -> Option<PressFor> {
    cx.view.put_by(cx.me.side.team()?).map(PressFor::Put)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if !cx.view.objective().carries(cx.me) {
        return;
    }
    let home = base(cx).and_then(|_| cx.home_of(cx.me.side));
    out.extend(home.map(|home| Candidate {
        kind: PlayKind::Bring,
        target: TargetRef::Point(home),
        rank: Rank::Alarm,
        score: Score::ONE,
        why: Explain::default(),
        slot: None,
    }));
}

/// The failure of a carrier who let go of it, for no way led home with it. For a while he is not sent for it ([`super::left_ms`]).
pub(super) const NO_WAY_HOME: &str = "let go of it: no way home with it";

/// His way: to a stand at the base, or at it; the drive presses on the way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Way(Approach);

impl Way {
    /// On his way. `grab` asks it from its press on, before a world shows the bot with the artefact.
    pub(super) fn begin(cx: &Ctx) -> Self {
        Self(base(cx).map_or_else(|| Approach::nowhere(cx), |base| Approach::begin(cx, base)))
    }

    /// Where he goes now; none where his side has no base.
    pub(super) fn go(&mut self, cx: &Ctx) -> Option<Intent> {
        let (base, home) = (base(cx)?, cx.home_of(cx.me.side)?);
        let Some(stand) = self.0.stand(cx, base) else {
            // Each had its turns, or all are shut to him now: from the first again, at the next think.
            self.0 = Approach::begin(cx, base);
            // A goal that the regions rule out ends the play at once (`think`), and with it his wait for a way.
            return Some(if cx.search_refuses(home, false) { Intent::stay() } else { Intent::to(home, Pace::Run) });
        };
        Some(self.0.go(cx, base, stand))
    }

    /// Whether no stand is open to him and there is no way to the ground at his base.
    fn is_shut(&self, cx: &Ctx) -> bool {
        !self.0.has_stand() && ground_is_shut(cx)
    }
}

/// Whether the searches for a way to the ground at his base fail, or would: his way home leads through no spawn ground of the enemies.
fn ground_is_shut(cx: &Ctx) -> bool {
    cx.home_of(cx.me.side).is_some_and(|home| no_way_home(cx, home) || cx.search_refuses(home, false))
}

/// A carrier who waits for a way home: where he stood as he found none, and how long he waits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stranded {
    at: Vec3,
    strand: Strand,
}

/// He has found a way once he is this far from where he began to wait, metres: more than a step aside in a fight. GUESS.
const GOT_AWAY_M: f32 = 3.0;

impl Stranded {
    fn begin(cx: &Ctx, wait_ms: u32) -> Option<Self> {
        cx.home_of(cx.me.side).map(|home| Self { at: cx.me.feet, strand: Strand::of(cx, home, wait_ms) })
    }

    /// Whether he has found none yet: he is where he was, and a search has failed lately, to the ground or to a stand. A failed search shuts a
    /// stand for a while only (`search::NO_WAY_KEEP_MS`); then he tries it again, one after another, and that is no way found.
    fn goes_on(&self, cx: &Ctx) -> bool {
        let stand_fails = || base(cx).is_some_and(|base| cx.memo.press_stands(cx.tactics, base).iter().any(|stand| no_way_home(cx, stand.feet)));
        cx.me.feet.distance_xz(self.at) <= GOT_AWAY_M && (ground_is_shut(cx) || stand_fails())
    }
}

/// The play's state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    /// On his way. `stranded`: every search for it fails, and he waits for one.
    Home { way: Way, stranded: Option<Stranded> },
    /// He pressed Drop at `pressed`; no world shows him without it yet.
    LetGo { pressed: u32 },
}

/// Whether the carrier in `state` is a few metres from his base: he puts the artefact in before another play has him
/// (`team::Commit::Finish`).
pub(super) fn finishing(state: &State, cx: &Ctx) -> bool {
    match state {
        State::Home { way: Way(approach), .. } => base(cx).is_some_and(|base| approach.arrives(cx, base)),
        State::LetGo { .. } => false,
    }
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    State::Home { way: Way::begin(cx), stranded: None }
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let carries = cx.view.objective().carries(cx.me);
    match state {
        State::LetGo { .. } if !carries => Step::Failed(NO_WAY_HOME),
        // The press may be lost.
        State::LetGo { pressed } if cx.now < *pressed + LET_GO_AGAIN_MS => Step::Continue(Intent::stay()),
        State::LetGo { .. } => let_go(state, cx),
        State::Home { .. } if !carries => Step::Done("it has the artefact no more"),
        State::Home { .. } if cx.trapped().is_some_and(|trapped| trapped.gave_up) => let_go(state, cx),
        State::Home { way, stranded } => {
            let Some(intent) = way.go(cx) else { return Step::Failed("no base of ours") };
            *stranded = match (*stranded, cx.tuning.unstick.home_no_way_ms) {
                (Some(waits), Some(wait_ms)) if waits.goes_on(cx) => match waits.strand.next(cx.now, wait_ms) {
                    Some(strand) => Some(Stranded { strand, ..waits }),
                    None => return let_go(state, cx),
                },
                (None, Some(wait_ms)) if way.is_shut(cx) => Stranded::begin(cx, wait_ms),
                _ => None,
            };
            Step::Continue(intent)
        }
    }
}

/// He drops it where he stands.
fn let_go(state: &mut State, cx: &Ctx) -> Step {
    *state = State::LetGo { pressed: cx.now };
    Step::Continue(Intent::stay().pressing(key::DROP))
}

#[cfg(test)]
mod tests;
