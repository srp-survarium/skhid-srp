//! A man at a shut door on his way: he stands before its leaf, and asks for it to be opened if he may. One who is to take
//! it walks to the exact place that the server names and turns square to the leaf, and while his hands are at it he
//! stands, faces it and holds his fire.

use mapdata::Vec3;

use super::super::apart::intended_dir;
use super::super::doors::{DoorWork, Doors};
use super::super::kin;
use super::super::route_end::RouteEnd;
use super::{Bot, Decision, PlaceView, key};

const MOVES: u32 = key::FORWARD | key::BACK | key::LEFT | key::RIGHT | key::SPRINT;

/// What a man does not press while a hand is at a door: nothing that moves him or that takes a hand.
const BUSY: u32 = MOVES | key::JUMP | key::FIRE | key::RELOAD | key::AIM | key::MELEE | key::GRENADE | key::QUICK_ALL | key::WEAPON_1 | key::WEAPON_2;

/// So fast he turns to the door at most, radians a second: the half turn takes him half a second.
const TURN_RAD_PER_S: f32 = 6.0;

/// A walking body whose keys are let go comes on by its speed times this, seconds: its stop takes 300 ms, in which the speed
/// falls evenly.
const COASTS_S: f32 = 0.125;

/// Nearer than this to his place along either of his ways, metres, he presses no key of that way.
const NEAR_M: f32 = 0.03;

/// Walks him to his place at a door and holds him at it, whatever else he wants.
pub(super) fn work(bot: &mut Bot, me: &PlaceView, clock: u32, decision: &mut Decision) {
    let Some(work) = bot.walking.door_work else {
        return;
    };
    let (yaw, to) = match work {
        DoorWork::Steps { to, yaw } => (yaw, Some(to)),
        DoorWork::Works { until, .. } if clock >= until => {
            bot.walking.door_work = None;
            return;
        }
        DoorWork::Works { yaw, .. } => (yaw, None),
    };
    let most = TURN_RAD_PER_S * kin::TICK_S;
    let turn = kin::wrap(yaw - me.yaw).clamp(-most, most);
    decision.turn = (turn, 0.0);
    decision.keys &= !BUSY;
    if let Some(to) = to {
        // He walks upright: the motion is one of a man who stands.
        decision.keys &= !key::CROUCH;
        decision.keys |= step_keys(me, me.yaw + turn, to);
    }
}

/// The keys with which a man who looks `yaw` after this tick's turn comes to rest at `to`.
fn step_keys(me: &PlaceView, yaw: f32, to: Vec3) -> u32 {
    let rests = [me.feet.x + me.velocity[0] * COASTS_S, me.feet.z + me.velocity[1] * COASTS_S];
    let short = [to.x - rests[0], to.z - rests[1]];
    let [ahead_x, ahead_z] = kin::forward(yaw);
    let ahead = short[0] * ahead_x + short[1] * ahead_z;
    let left = short[1] * ahead_x - short[0] * ahead_z;
    let ways = [(ahead, key::FORWARD), (-ahead, key::BACK), (left, key::LEFT), (-left, key::RIGHT)];
    ways.into_iter().filter(|&(far, _)| far > NEAR_M).fold(0, |keys, (_, key)| keys | key)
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
