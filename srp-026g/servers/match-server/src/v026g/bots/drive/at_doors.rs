//! A man at a shut door on his way: he stands before its leaf, and asks for it to be opened if he may.

use super::super::apart::intended_dir;
use super::super::doors::Doors;
use super::super::route_end::RouteEnd;
use super::{Bot, Decision, PlaceView, key};

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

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
