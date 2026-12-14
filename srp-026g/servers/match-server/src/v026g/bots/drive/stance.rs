use std::ops::ControlFlow;

use super::ctx::{DriveCtx, LIFT_WANTS};
use super::{
    Decision, Pace, apply_calm_sprint_gate, carrier_keys, crossing_held_line, held_line_dash_override, key, pace,
    pace_gate,
};

/// The stance and the pace: what of the sprint the crouch, the calm gate, a battery or a tight walk takes off.
pub(super) fn run(ctx: &mut DriveCtx<'_>) -> ControlFlow<Decision> {
    let DriveCtx { ref mut bot, ref me, tuning, time, threat, intent, over, pose, tight, ref mut decision, .. } = *ctx;
    // The stance and pace.
    if intent.crouch || intent.pace == Pace::Sneak {
        decision.keys |= key::CROUCH;
        decision.keys &= !key::SPRINT;
    }
    bot.keying.key_tick.after(super::super::key_sources::Stage::Stance, decision.keys);
    bot.effort.pace.saw(intent.pace);
    match intent.pace {
        Pace::Run | Pace::Escape(_) => bot.effort.pace.unasked(),
        Pace::Cruise | Pace::Arrive => {
            let raw_gate = pace_gate(bot, me.feet, &intent, tuning, time);
            let dash_held_line = !intent.crouch
                && !over.fire
                && over.keys & (key::AIM | key::RELOAD | key::GRENADE | key::CROUCH) == 0
                && pose.sprint_block.is_none()
                && crossing_held_line(
                    threat,
                    me.feet,
                    bot.routing.route.as_ref().map(|(r, _)| (r, bot.motor.heights())),
                );
            let gate = held_line_dash_override(raw_gate, dash_held_line);
            if dash_held_line && matches!(raw_gate, pace::Gate::Walk(_)) {
                log::trace!(
                    "drive: bot {} overrides calm_sprint Gate::Walk to dash across held-line danger",
                    bot.place
                );
            }
            let stripped = apply_calm_sprint_gate(&mut decision.keys, gate, bot.motor.keeps_sprint());
            bot.effort.pace.caused(stripped, bot.motor.released_by_bar());
        }
        Pace::Walk | Pace::Sneak => {
            decision.keys &= !key::SPRINT;
            bot.effort.pace.unasked();
        }
    }
    // [A331] A battery carrier does not sprint (the owner: "battery cariers cant sprint"; `can_sprint` 0x2DBF40 refuses while the
    // hands' item byte +0x388 != 0, fx-review A332; PROVEN: the battery item's `can_sprint` returns false, vtable 0xA13DBC,
    // and carrying rows sprinting 0 of 56,753 and 0 of 44,093, grid/aim-gates/FINDINGS.md, exactness 2026-11-12T16:20Z): the
    // bot does not ask for it while it carries.
    decision.keys = carrier_keys(decision.keys, me.carrying.is_some());
    // [#2081] On a fallback route by a team trap, no sprint: the tight walk (`traps::walks_tight`).
    if tight {
        decision.keys &= !key::SPRINT;
    }
    let lift_paced = decision.keys & LIFT_WANTS == LIFT_WANTS;
    ctx.lift.paced = lift_paced;
    ControlFlow::Continue(())
}
