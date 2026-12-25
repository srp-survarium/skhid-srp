//! A man at a shut door on his way: he stands before its leaf, and asks for it to be opened if he may. One who is to take
//! it walks to the exact place that the server names and turns square to the leaf, and while his hands are at it he
//! stands, faces it and holds his fire.

use mapdata::Vec3;

use super::super::apart::intended_dir;
use super::super::doors::{DoorWork, Doors};
use super::super::kin;
use super::super::route_end::RouteEnd;
use super::{Bot, Decision, PlaceView, STANDS_MPS, key};

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

/// What a man does not press while a hand is at a door: nothing that moves him or that takes a hand.
const BUSY: u32 = MOVES | key::JUMP | key::FIRE | key::RELOAD | key::AIM | key::MELEE | key::GRENADE | key::QUICK_ALL | key::WEAPON_1 | key::WEAPON_2;

/// So fast he turns to the door at most, radians a second: the half turn takes him half a second.
const TURN_RAD_PER_S: f32 = 6.0;

/// A walking body whose keys are let go comes on by its speed times this, seconds: its stop takes 300 ms, in which the
/// speed falls evenly.
const COASTS_S: f32 = 0.125;

/// One press of a tick moves a body that stands so far on, metres: its speed rises and falls along the blend of its
/// steps, and no press is shorter.
const TAP_M: f32 = 0.29;

/// Nearer than this to his place, metres, he is there.
const NEAR_M: f32 = 0.03;

/// Farther than this from his place, metres, he walks on; nearer he comes to it by single presses.
const FAR_M: f32 = 1.0;

/// So long after a press his body has come to rest, and the view of it says so, ms.
const SETTLES_MS: u32 = 500;

/// Walks him to his place at a door and holds him at it, whatever else he wants.
pub(super) fn work(bot: &mut Bot, me: &PlaceView, clock: u32, decision: &mut Decision) {
    let Some(work) = bot.walking.door_work else {
        return;
    };
    let (heading, presses) = match work {
        DoorWork::Steps { to, yaw, pressed } => step(me, to, yaw, pressed.is_none_or(|at| clock >= at.saturating_add(SETTLES_MS))),
        DoorWork::Works { until, .. } if clock >= until => {
            bot.walking.door_work = None;
            return;
        }
        DoorWork::Works { yaw, .. } => (yaw, false),
    };
    let most = TURN_RAD_PER_S * kin::TICK_S;
    let left = kin::wrap(heading - me.yaw);
    let turn = left.clamp(-most, most);
    decision.turn = (turn, 0.0);
    decision.keys &= !BUSY;
    let DoorWork::Steps { to, yaw, .. } = work else {
        return;
    };
    // He walks upright: the motion is one of a man who stands.
    decision.keys &= !key::CROUCH;
    // A key goes down once he looks the way that it is to lead.
    if presses && turn == left {
        decision.keys |= key::FORWARD;
        bot.walking.door_work = Some(DoorWork::Steps { to, yaw, pressed: Some(clock) });
    }
}

/// The way that he is to look this tick, and whether he is to walk on that way. `rested`: his last press has run out.
///
/// From far off he walks toward the place. From near by he comes to it by single presses, each of which takes him
/// [`TAP_M`] on: two that lead aside from the place by the same angle end on it, whatever is left of the way.
fn step(me: &PlaceView, to: Vec3, yaw: f32, rested: bool) -> (f32, bool) {
    let short = [to.x - me.feet.x, to.z - me.feet.z];
    let far = short[0].hypot(short[1]);
    let toward = kin::yaw_of(short);
    if far > FAR_M {
        return (toward, true);
    }
    if !rested || me.speed() > STANDS_MPS {
        return (me.yaw, false);
    }
    if far <= NEAR_M {
        return (yaw, false);
    }
    let is_one_press = (far - TAP_M).abs() <= NEAR_M || far >= 2.0 * TAP_M;
    let aside = if is_one_press { 0.0 } else { (far / (2.0 * TAP_M)).acos() };
    (kin::wrap(toward + aside), true)
}

/// Holds him at a leaf that his keys of this tick would walk him into. Whoever may not open it gives up his way through it.
pub(super) fn hold(bot: &mut Bot, me: &PlaceView, doors: &Doors, now: u32, decision: &mut Decision) {
    let way = intended_dir(me.yaw, decision.keys);
    let Some(door) = way.and_then(|way| doors.in_the_way(me.feet, way)) else {
        return;
    };
    decision.keys &= !MOVES;
    if door.may_be_opened_by(bot.place) {
        bot.walking.door_ask = Some(door.row);
    } else {
        bot.end_route(RouteEnd::ZoneShut, now);
    }
}

#[cfg(test)]
mod tests;
