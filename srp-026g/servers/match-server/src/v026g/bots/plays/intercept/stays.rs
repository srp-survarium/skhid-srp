//! Intercept against a carrier who can shoot and does not come home. He could hold the prize until the clock ends the match, and the bots
//! would crouch ahead of him for ever; so they go for him where he is.
//!
//! - **He stays**: the side's one word on it is the knowledge's (`TeamKnowledge::stay_of`), from his dots.
//! - **He is late**: that too. He walks about, so he does not stay, but for a while he has had no less left of his way home than before. He is
//!   gone for wherever he walks until he does come nearer.
//!
//! How a bot comes at him is [`super::super::at_stay`]'s, as for a man alone: to a floor that sees his place, a look at it from there, then in
//! to him with the view on it; in sight, on to him as far as its gun likes. Into ground that is closed to it (his side's spawn area) it never
//! goes, nor through it: where no other way leads to him it looks again from outside.

use super::super::at_stay::{AtStay, can_go, looking};
use super::super::search_area::walk_at;
use super::super::{Ctx, Step, prowl};
use super::armed::{Hunted, State};
use crate::v026g::bots::know::Stay;

/// The step against a man who stays or is late; none: he is on his way home, or cannot be come at now, and the bot has its post.
pub(super) fn step(state: &mut State, him: &Hunted, cx: &Ctx) -> Option<Step> {
    let stay = him.stay?;
    let mut at_stay = match state {
        State::AtHim { at_stay } => at_stay.clone(),
        State::Sent | State::Hold { .. } | State::Follow => Box::new(cx.bot.at_stay.cloned().unwrap_or_else(|| AtStay::of(stay))),
    };
    let step = attack(&mut at_stay, stay, cx);
    // With none he is on ground closed to the bot that no open floor sees: its post is the next best place to wait for him.
    if step.is_some() {
        *state = State::AtHim { at_stay };
    }
    step
}

/// One step of it. In sight of him it fights from where it watches his place, or closes in as Prowl does; else it comes to a floor that sees
/// his place and looks at it, and goes in then, or looks on if it may not. None: it may not go in, and no floor outside sees his place.
fn attack(at_stay: &mut AtStay, stay: Stay, cx: &Ctx) -> Option<Step> {
    let may_go_in = cx.tactics.fine_goal(stay.at, cx.now, cx.bot.map_side) && can_go(cx, stay.at);
    let track = cx.memory.tracks().iter().find(|track| track.who == stay.who);
    if let Some(track) = track
        && cx.memory.seen(stay.who, cx.now, cx.view.clock).is_some()
        && let Some(step) = at_stay.fight(track, cx.me.feet).or_else(|| prowl::close_in(cx, track).filter(|_| may_go_in))
    {
        return Some(step);
    }
    if !may_go_in {
        return at_stay.look_from_outside(stay, cx);
    }
    let goes_in = || looking(walk_at(cx, stay.at, cx.num(prowl::n::AT_STAY_LOOK_M)), stay, cx);
    Some(at_stay.step(stay, cx).unwrap_or_else(goes_in))
}

#[cfg(test)]
mod tests;
