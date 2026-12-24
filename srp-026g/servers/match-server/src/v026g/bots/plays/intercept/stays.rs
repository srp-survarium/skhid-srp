//! Intercept against a carrier who can shoot and does not come home. He could hold the prize until the clock ends the match, and the bots
//! would crouch ahead of him for ever; so they go for him where he is.
//!
//! - **He stays**: the side's one word on it is the knowledge's (`TeamKnowledge::stay_of`), from his dots.
//! - **He is late**: he walks about, so he does not stay, but a bot has held its point for [`n::WAIT_PAST_S`] past the time he was due there
//!   and he is hardly nearer his home. He is gone for until he does come nearer.
//!
//! How a bot comes at him is [`super::super::at_stay`]'s, as for a man alone: to a floor that sees his place, a look at it from there, then in
//! to him with the view on it; in sight, on to him as far as its gun likes. Into ground that is closed to it (his side's spawn area) it never
//! goes: it looks again from outside.

use super::super::at_stay::{AtStay, looking};
use super::super::search_area::walk_to;
use super::super::{Ctx, Step, prowl};
use super::armed::{Hunted, State};
use super::n;
use crate::v026g::bots::know::Stay;

/// A man who can shoot and did not come to the point the bot held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Late {
    since: u32,
    /// How far he was from his home then by his way, metres.
    home_m: f32,
}

/// The step against a man who stays or is late; none: he is on his way home, and the bot has its post.
pub(super) fn step(state: &mut State, him: &Hunted, cx: &Ctx) -> Option<Step> {
    let late = if him.stay.is_some() { None } else { late(state, him.home_m(), cx) };
    let stay = him.stay.or_else(|| late.map(|late| Stay { who: him.who, at: him.at, since: late.since }))?;
    let mut at_stay = match state {
        State::AtHim { at_stay, .. } => at_stay.clone(),
        State::Sent | State::Hold { .. } | State::Follow => Box::new(cx.bot.at_stay.cloned().unwrap_or_else(|| AtStay::of(stay))),
    };
    let step = attack(&mut at_stay, stay, cx);
    // With none he is on ground closed to the bot that no open floor sees: its post is the next best place to wait for him.
    if step.is_some() {
        *state = State::AtHim { at_stay, late };
    }
    step
}

/// Whether he is late now: he did not come to the point the bot held, and is hardly nearer his home since. A few metres nearer are no word
/// that he comes: he walks round the room he is in.
fn late(state: &State, home_m: f32, cx: &Ctx) -> Option<Late> {
    let no_nearer = |than_m: f32| home_m > than_m - cx.num(n::KEEP_M);
    match *state {
        State::AtHim { late: Some(late), .. } => no_nearer(late.home_m).then_some(late),
        State::Hold { held, .. } => {
            let awaited = held.awaited?;
            let past = cx.now >= awaited.due + (cx.num(n::WAIT_PAST_S) * 1000.0) as u32;
            (past && no_nearer(awaited.home_m)).then_some(Late { since: cx.now, home_m })
        }
        State::Sent | State::AtHim { late: None, .. } | State::Follow => None,
    }
}

/// One step of it. In sight of him it fights from where it watches his place, or closes in as Prowl does; else it comes to a floor that sees
/// his place and looks at it; else it goes in, or looks again if it may not. None: it may not go in, and no floor outside sees his place.
fn attack(at_stay: &mut AtStay, stay: Stay, cx: &Ctx) -> Option<Step> {
    let may_go_in = cx.tactics.fine_goal(stay.at, cx.now, cx.bot.map_side);
    let track = cx.memory.tracks().iter().find(|track| track.who == stay.who);
    if let Some(track) = track
        && cx.memory.seen(stay.who, cx.now, cx.view.clock).is_some()
        && let Some(step) = at_stay.fight(track, cx.me.feet).or_else(|| prowl::close_in(cx, track).filter(|_| may_go_in))
    {
        return Some(step);
    }
    if let Some(step) = at_stay.step(stay, cx) {
        return Some(step);
    }
    if may_go_in {
        return Some(looking(walk_to(cx, stay.at, cx.num(prowl::n::AT_STAY_LOOK_M)), stay, cx));
    }
    at_stay.again();
    at_stay.step(stay, cx)
}

#[cfg(test)]
mod tests;
