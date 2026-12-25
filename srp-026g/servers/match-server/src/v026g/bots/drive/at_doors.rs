//! A man at a shut door on his way: he stands before its leaf, and asks for it to be opened if he may. While his hands
//! are at its handle he stands, faces it and holds his fire.

use super::super::apart::intended_dir;
use super::super::doors::{DoorWork, Doors};
use super::super::{geom, kin};
use super::super::route_end::RouteEnd;
use super::{Bot, Decision, PlaceView, key};

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

/// What a man does not press while a hand is at a handle: nothing that moves him or that takes a hand.
const BUSY: u32 = MOVES | key::JUMP | key::FIRE | key::RELOAD | key::AIM | key::MELEE | key::GRENADE | key::QUICK_ALL | key::WEAPON_1 | key::WEAPON_2;

/// So far he turns to the door in one tick at most, radians: the half turn takes him a third of a second.
const TURN_RAD: f32 = 0.3;

/// Holds him at the handle that his hands are at, whatever else he wants.
pub(super) fn work(bot: &mut Bot, me: &PlaceView, clock: u32, decision: &mut Decision) {
    let Some(DoorWork { at, until }) = bot.walking.door_work else {
        return;
    };
    if clock >= until {
        bot.walking.door_work = None;
        return;
    }
    decision.keys &= !BUSY;
    let turn = kin::wrap(geom::yaw_to(me.feet, at) - me.yaw);
    decision.turn = (turn.clamp(-TURN_RAD, TURN_RAD), 0.0);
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
