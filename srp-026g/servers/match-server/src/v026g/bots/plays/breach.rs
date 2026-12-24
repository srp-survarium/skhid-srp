//! The crossers' play of a Breach (`bots/breach.rs`, design-p1c §1): the team's job gives this bot crosser `k` of the Breach on a
//! held spot; the play walks it by the job's phase: to its gather point out of his lanes and out of his sight, and waits there
//! crouched; on the go, the run to its cover point (picked before the go, from a bearing out of his lanes); there, it holds,
//! looking at his spot. It never aims or shoots: the reflex fires on sight. The job ends it (his death, a failure, the spot no
//! longer held), not the play.

use super::{
    Candidate, Ctx, Family, Has, Intent, Look, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3,
    considerations,
};
use crate::v026g::bots::breach::{self, BreachRole, Phase};
use crate::v026g::bots::threat::Role;

/// The slot keys of a Breach's crossers start here: two a held spot.
const JOB_KEY: u32 = 3_000_000;
/// A crosser goes above this health: the play's own gate (as a flanker's).
const JOB_HEALTH: f32 = 0.4;

super::num::numbers! { Breach {
    /// At a point within this, metres.
    REACH_M = 1.0,
    /// A play this old is given up, seconds (the job's own times end it first: gather 8, go 6, hold 10).
    GIVE_UP_S = 45.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![considerations::health_above(JOB_HEALTH), considerations::runtime(45.0)],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Breach,
    family: Family::Push,
    seeks_fight: true,
    holds_angle: false,
    takes_post: false,
    keeps_alive: false,
    attacks_container: false,
    // Mates go together: two cross while one keeps the holder down.
    needs: Has::Mates,
    tuning,
    numbers: NUMBERS,
};

/// The crosser's job: its Breach and its number there, while the job runs.
fn crosser<'a>(cx: &Ctx<'a>) -> Option<(&'a breach::Breach, usize)> {
    match breach::role_in(&cx.team.orders.breaches, cx.me.place) {
        Some((b, BreachRole::Crosser(k))) if !b.phase.ended() => Some((b, k)),
        _ => None,
    }
}

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.tuning.threat.breach.is_none() {
        return;
    }
    let Some((b, k)) = crosser(cx) else {
        return;
    };
    out.extend(cx.job_offer(Role::Crosser, PlayKind::Breach, TargetRef::ThreatSpot(b.spot), JOB_KEY + b.spot * 2 + k as u32, JOB_HEALTH, true));
}

/// How far along its way to `to` an objective player looks for a Breach's held lane, metres, in steps of [`WAIT_STEP_M`].
const WAIT_AHEAD_M: f32 = 20.0;
const WAIT_STEP_M: f32 = 2.0;

/// [threat.breach] §13, §14: whether this objective player (a carrier on its way home, a collector to a battery) waits: a Breach
/// of the team gathers or goes on a held spot whose lanes lie on its way toward `to` (the straight line, the next
/// [`WAIT_AHEAD_M`]) while it stands out of them. It crosses once the crossers hold (or the job ends): last, behind them.
pub(super) fn waits_for_breach(cx: &Ctx, to: Vec3) -> bool {
    if cx.tuning.threat.breach.is_none() {
        return false;
    }
    let feet = cx.me.feet;
    let d = feet.distance_xz(to).min(WAIT_AHEAD_M);
    let len = feet.distance_xz(to).max(0.01);
    let dir = [(to.x - feet.x) / len, (to.z - feet.z) / len];
    let waits = cx
        .team
        .orders.breaches
        .iter()
        .filter(|b| matches!(b.phase, Phase::Gather { .. } | Phase::Go { .. }))
        .filter_map(|b| cx.team.orders.threat.line(b.spot))
        .any(|line| {
            !line.covers(feet)
                && (1..=(d / WAIT_STEP_M) as u32).any(|k| {
                    let m = k as f32 * WAIT_STEP_M;
                    line.covers(Vec3::new(feet.x + dir[0] * m, feet.y, feet.z + dir[1] * m))
                })
        });
    #[cfg(test)]
    if waits {
        breach::tally::add(cx.me.side, breach::tally::OBJECTIVE_WAITS, 1);
    }
    waits
}

/// The play keeps nothing of its own: the job's phase and points are its state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Crossing,
}

pub(super) fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State::Crossing
}

pub(super) fn step(_state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Failed("crossed too long");
    }
    let Some((b, k)) = crosser(cx).filter(|(b, _)| target == TargetRef::ThreatSpot(b.spot)) else {
        return Step::Done("the breach ended");
    };
    let c = b.crossers[k];
    // His spot, at his chest.
    let him = b.at + Vec3::new(0.0, 1.3, 0.0);
    let reach = num(n::REACH_M);
    let flush_active = cx
        .team
        .orders.threat
        .line(b.spot)
        .is_some_and(|l| l.flush_active(cx.now));
    match b.phase {
        // Out of his sight: crouched, facing the way it will go.
        Phase::Gather { .. } if cx.me.feet.distance_xz(c.gather) <= breach::AT_GATHER_M => {
            Step::Continue(Intent::stay().crouched().looking(Look::At(c.cover + Vec3::new(0.0, 1.3, 0.0))))
        }
        Phase::Gather { .. } => {
            let pace = if flush_active { Pace::Run } else { Pace::Cruise };
            Step::Continue(Intent::to(c.gather, pace).within(reach))
        }
        // The go: the run to its cover point, his spot in view.
        Phase::Go { .. } => Step::Continue(Intent::to(c.cover, Pace::Run).within(reach).looking(Look::At(him))),
        Phase::Hold { .. } if cx.me.feet.distance_xz(c.cover) <= breach::AT_COVER_M => Step::Continue(Intent::stay().looking(Look::At(him))),
        Phase::Hold { .. } => Step::Continue(Intent::to(c.cover, Pace::Run).within(reach).looking(Look::At(him))),
        Phase::Done { .. } | Phase::Failed { .. } => Step::Done("the breach ended"),
    }
}
