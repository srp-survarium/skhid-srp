//! [A324] The camper trap job's play (`traps.camper_job`): the team sent this bot to put a trap on the way in of a place an
//! enemy holds (`traps::camper_tick`); it walks there and stays on it, crouched, while the trap habit looks down and presses
//! (`traps::think`, with the job's own gate). It never aims or shoots: the reflex fires on sight. The team ends it (the trap
//! down, the point's time over, the bot let go), not the play.

use super::{
    Candidate, Ctx, Family, Has, Intent, Pace, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, Vec3, considerations,
};

/// The slot keys of the camper trap jobs start here: one a held spot.
const JOB_KEY: u32 = 4_000_000;
/// A job's bot goes above this health (a flanker's gate).
const JOB_HEALTH: f32 = 0.4;

super::num::numbers! { TrapSpot {
    /// At its point within this, metres: the habit then plans the trap there (its look lands about 1.3 m out).
    REACH_M = 1.0,
    /// A play this old is given up, seconds (the team lets the bot go after `camper_job.give_up_s` first).
    GIVE_UP_S = 60.0,
}}

fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![considerations::health_above(JOB_HEALTH), considerations::runtime(60.0)],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::TrapSpot,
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

pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    if cx.tuning.traps.camper_job.is_none() {
        return;
    }
    let Some(point) = crate::v026g::bots::traps::camper_point(cx.team, cx.me.place) else {
        return;
    };
    out.extend(cx.job_candidate(PlayKind::TrapSpot, TargetRef::ThreatSpot(point.spot), JOB_KEY + point.spot, JOB_HEALTH));
}

/// The play keeps nothing of its own: the team's point is its state.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum State {
    Going,
}

pub(super) fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State::Going
}

pub(super) fn step(_state: &mut State, target: TargetRef, cx: &Ctx, _rng: &mut Rng) -> Step {
    let num = |number| cx.num(number);
    if let Some((_, _, started)) = cx.bot.current
        && cx.now > started + (num(n::GIVE_UP_S) * 1000.0) as u32
    {
        return Step::Failed("trapped too long");
    }
    let Some(point) = crate::v026g::bots::traps::camper_point(cx.team, cx.me.place).filter(|p| target == TargetRef::ThreatSpot(p.spot)) else {
        return Step::Done("the camper trap job ended");
    };
    let reach = num(n::REACH_M);
    if cx.me.feet.distance_xz(point.at) <= reach {
        // On the point: the habit looks down and presses; the body stays, crouched, the pose the point was found out of his
        // sight for (`traps::way_in`).
        return Step::Continue(Intent::stay().crouched());
    }
    // On the way: crouched (`Pace::Sneak`, the CROUCH key) where that hides it from him (`traps::hidden_by_crouching`), here or
    // where its walk takes it by its next think at the latest (`ThinkTuning::think_ms`, the longer gap): the crouch is down
    // before it comes into his sight standing.
    let sight = &cx.tactics.world.sight;
    let ahead_s = cx.tuning.think.think_ms.1 as f32 / 1000.0;
    let ahead = cx.me.feet + Vec3::new(cx.me.velocity[0] * ahead_s, 0.0, cx.me.velocity[1] * ahead_s);
    let crouch = [cx.me.feet, ahead].iter().any(|&at| crate::v026g::bots::traps::hidden_by_crouching(sight, point.held, at));
    Step::Continue(Intent::to(point.at, if crouch { Pace::Sneak } else { Pace::Run }).within(reach))
}
