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
//! - **On his way** he keeps it (`ObjectiveMap::keeps_way`): no cover, no rush, no stop for a trap; and in a fight he walks on and fires as
//!   he goes (`drive::Gates::stand_yields`). In recorded matches the men who carried it stood still in 3 % of their steps.

use super::approach::Approach;
use super::press::PressFor;
use super::{Candidate, Ctx, Family, Intent, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef};
use crate::v026g::bots::curve::{Explain, Score};

super::num::numbers! { Bring {
    /// The play's switch, for the bench alone: 1 on, 0 off (the carrier plays on as any bot).
    ON = 1.0,
}}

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
    lone: false,
    tuning,
    numbers: NUMBERS,
};

/// The press that puts the artefact into the base of the bot's side; none in a mode that brings it to no base.
fn base(cx: &Ctx) -> Option<PressFor> {
    cx.view.put_by(cx.me.side.team()?).map(PressFor::Put)
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.num(n::ON) <= 0.0 || !cx.view.objective().carries(cx.me) {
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

/// The play's state: to a stand at the base, or at it; the drive presses on the way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State(Approach);

impl State {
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
            return Some(Intent::to(home, Pace::Run));
        };
        Some(self.0.go(cx, base, stand))
    }
}

/// Whether the carrier in `state` is a few metres from his base: he puts the artefact in before another play has him
/// (`team::Commit::Finish`).
pub(super) fn finishing(State(approach): &State, cx: &Ctx) -> bool {
    base(cx).is_some_and(|base| approach.arrives(cx, base))
}

pub(super) fn start(_target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> State {
    State::begin(cx)
}

pub(super) fn step(state: &mut State, _target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    if !cx.view.objective().carries(cx.me) {
        return Step::Done("it has the artefact no more");
    }
    state.go(cx).map_or(Step::Failed("no base of ours"), Step::Continue)
}

#[cfg(test)]
mod tests;
