//! A man at a shut door on his way: he stands before its leaf, and asks for it to be opened if he may. One who is to take
//! it walks to the exact place that the server names and turns square to the leaf, and while his hands are at it he
//! stands, faces it and holds his fire. A calm man comes to his place of a motion of two by the same presses.

use mapdata::Vec3;

use super::super::apart::intended_dir;
use super::super::doors::{AT_PLACE_FAR_M as FAR_M, AT_PLACE_NEAR_M as NEAR_M, DoorWork, Doors};
use super::super::kin;
use super::super::plays::duty::Duty;
use super::super::route_end::RouteEnd;
use super::{Bot, Decision, PlaceView, STANDS_MPS, key};

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

/// What a man does not press while a hand is at a door: nothing that moves him or that takes a hand.
const BUSY: u32 = MOVES | key::JUMP | key::FIRE | key::RELOAD | key::AIM | key::MELEE | key::GRENADE | key::QUICK_ALL | key::WEAPON_1 | key::WEAPON_2;

/// So fast he turns to the door at most, radians a second: the half turn takes him half a second.
const TURN_RAD_PER_S: f32 = 6.0;

/// One press of a tick, the shortest there is, moves a body that stands so far on, metres. Its speed rises and falls
/// along the client's blend of six steps, which makes 14/9 of a step of the one that the key is down: that long at the
/// pace of a walk, 3.71 m/s.
const TAP_M: f32 = 3.71 * kin::TICK_S * 14.0 / 9.0;

/// So long after a press his body has come to rest, and the view of it says so, ms.
const SETTLES_MS: u32 = 400;

/// Walks him to his place at a door and holds him at it, whatever else he wants.
pub(super) fn work(bot: &mut Bot, me: &PlaceView, clock: u32, decision: &mut Decision) {
    match bot.walking.door_work {
        None => meet(bot, me, clock, decision),
        Some(DoorWork::Steps { to, yaw, pressed }) => {
            if comes_to(me, to, yaw, pressed, clock, decision) {
                bot.walking.door_work = Some(DoorWork::Steps { to, yaw, pressed: Some(clock) });
            }
        }
        Some(DoorWork::Works { until, .. }) if clock >= until => bot.walking.door_work = None,
        Some(DoorWork::Works { yaw, .. }) => {
            turns(me, yaw, decision);
        }
    }
}

/// The last stretch of a calm man to his place of a motion of two. The route's walk would go round it: by the legs of a
/// calm man who steps to an exact place ([`mission_rule::CalmPace::Exact`]) he is too fast to turn onto it.
fn meet(bot: &mut Bot, me: &PlaceView, clock: u32, decision: &mut Decision) {
    let Some(Duty::Meet(ref post)) = bot.playing.duty else {
        return;
    };
    let is_calm = bot.reckoning.reckoned.is_some_and(|(body, _)| body.is_calm());
    if !is_calm || me.feet.distance_xz(post.at) > FAR_M {
        return;
    }
    let (at, yaw) = (post.at, post.looks.first().map_or(me.yaw, |&look| kin::yaw_of([look.x - post.at.x, look.z - post.at.z])));
    if comes_to(me, at, yaw, bot.walking.meet_pressed, clock, decision) {
        bot.walking.meet_pressed = Some(clock);
    }
}

/// Turns him toward `heading` as far as a tick takes him, and lets go of all that moves him or takes a hand. Whether he
/// looks that way now.
fn turns(me: &PlaceView, heading: f32, decision: &mut Decision) -> bool {
    let most = TURN_RAD_PER_S * kin::TICK_S;
    let left = kin::wrap(heading - me.yaw);
    let turn = left.clamp(-most, most);
    decision.turn = (turn, 0.0);
    decision.keys &= !BUSY;
    turn == left
}

/// This tick's keys and turn of a man on his way to the exact place `to`, where he is to look along `yaw`. Whether a key
/// has gone down.
fn comes_to(me: &PlaceView, to: Vec3, yaw: f32, pressed: Option<u32>, clock: u32, decision: &mut Decision) -> bool {
    let (heading, presses) = step(me, to, yaw, pressed.is_none_or(|at| clock >= at.saturating_add(SETTLES_MS)));
    let looks_there = turns(me, heading, decision);
    // He walks upright: the motion is one of a man who stands.
    decision.keys &= !key::CROUCH;
    // A key goes down once he looks the way that it is to lead.
    let goes = presses && looks_there;
    if goes {
        decision.keys |= key::FORWARD;
    }
    goes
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
