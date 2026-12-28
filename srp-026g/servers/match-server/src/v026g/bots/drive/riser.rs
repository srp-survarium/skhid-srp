//! The gait at a riser the walking body is held by: sprinted into, jumped or refused ([`riser_gait`]), the face it is held at
//! ([`RiserFace`]), and the look that yields to it ([`sights_yield`]).

use super::gait::sprint_block;
use super::super::{Bot, PlaceView, Tuning, Vec3, key, motor, path, reflex};

/// [C2 riser] Where a body meets a riser's face, its top's floor is at most this far (flat, m): the capsule's radius (half of
/// `stand_capsule_width` 0.76, PROVEN: `mapdata::Body::radius`) to the face, and the top's floor at its cell's centre at most a
/// cell (`mapdata::CELL`, 0.25) past the face.
const RISER_FACE_M: f32 = 0.38 + mapdata::CELL;
/// [C2 riser] One input's walk: the walk cap 3.5 m/s (PROVEN, `kin`) over a tick (50 ms).
pub(super) const RISER_TICK_WALK_M: f32 = RISER_WALK_MPS * super::super::kin::TICK_S;
/// The walk cap, m/s: 3.71 (rev 76, `kin`).
pub(super) const RISER_WALK_MPS: f32 = mapdata::controller::jump::WALK_CAP_MS;
/// [C2 riser] A walking jump is pressed this near the top (0.805 m): the press moves the body a tick later (the held-back input,
/// `StepInput::Previous`, PROVEN), so it is pressed a tick's walk before the face, where the body is held and jumps up.
const RISER_JUMP_M: f32 = RISER_FACE_M + RISER_TICK_WALK_M;
/// [C2 riser] The sprint is held from this near (0.98 m): its keys reach the step a tick later as a jump's do, and the sprint
/// state's flag one input AHEAD of the walk vector (A364 P10, PROVEN: 99.5 % of 220,994 steps) wants them on the input before
/// the face's step: two ticks' walk before the face.
pub(super) const RISER_SPRINT_M: f32 = RISER_FACE_M + 2.0 * RISER_TICK_WALK_M;
/// A riser's jump is not pressed again within the jump's own air and landing (the bot's last jump watched): [`jumping`]'s gate
/// drops a press made in it (F3).
const RISER_JUMP_AGAIN_MS: u32 = super::super::body::JUMP_AIR_MS;
/// [fix-move S284] A sprint held at a riser's face this long, ms, and not up is one the client does not lift: the motor's give-up
/// of the same lift ([`motor::LIFT_WAIT_S`], PROVEN on the exe: every lift came within 0.85 s at the face, none later).
pub(super) const RISER_LIFT_WAIT_MS: u32 = (motor::LIFT_WAIT_S * 1000.0) as u32;

/// [fix-move S284] A riser the body sprints into at its face (within [`RISER_JUMP_M`] of its top, the top still over the feet,
/// [`path::Route::riser_ahead`]): its top and the tick it was first there ([`riser_gait`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RiserFace {
    top: Vec3,
    since: u32,
}

impl RiserFace {
    /// The face after this tick: kept while the body sprints at the same riser's face, begun where it first does, none otherwise
    /// (away from it, not sprinting into it, or a riser that is gone: climbed, or the route changed).
    fn next(was: Option<Self>, top: Vec3, sprinting_at_face: bool, time: u32) -> Option<Self> {
        match (was, sprinting_at_face) {
            (_, false) => None,
            (Some(face), true) if face.top == top => Some(face),
            (_, true) => Some(Self { top, since: time }),
        }
    }

    /// How long it has sprinted at this face, ms.
    pub(super) fn held_ms(self, time: u32) -> u32 {
        time.wrapping_sub(self.since)
    }
}

pub(super) fn riser_gait(
    bot: &mut Bot,
    me: &PlaceView,
    keys: &mut u32,
    time: u32,
    grid: Option<&mapdata::WalkGrid>,
    _tuning: &Tuning,
) -> Option<RiserStep> {
    let riser = bot.routing.route.as_ref().and_then(|(route, _)| route.riser_ahead(me.feet, RISER_SPRINT_M));
    let Some(riser) = riser.filter(|_| *keys & key::FORWARD != 0) else {
        bot.jumping.riser_face = None;
        return None;
    };
    let top = riser.top;
    let leg_free = bot.hits.hurt.leg_damage.at(time) == super::super::legs::LegGate::Free;
    let block = sprint_block(bot, me, time, true);
    let mut held = *keys & (key::CROUCH | key::AIM | key::FIRE | key::BACK);
    // On a standable floor, clear a crouch key so the body stands and sprints cleanly up the riser instead of
    // stalling crouched at its face; crouch-only floors (`!can_stand`) keep crouching and refuse.
    let can_stand = grid.is_none_or(|g| g.locate(me.feet, 1.5).is_none_or(|node| g.can_stand(node)));
    if block.is_none() && leg_free && held == key::CROUCH && can_stand {
        *keys &= !key::CROUCH;
        held = 0;
    }
    let may_sprint = block.is_none() && leg_free && held == 0;
    bot.jumping.riser_face = RiserFace::next(bot.jumping.riser_face, top, may_sprint && top.distance_xz(me.feet) <= RISER_JUMP_M, time);
    let held_ms = bot.jumping.riser_face.map_or(0, |face| face.held_ms(time));
    if may_sprint && held_ms < RISER_LIFT_WAIT_MS {
        *keys |= key::SPRINT;
        bench!(riser_counts::note(0));
        return None;
    }
    let why = match block {
        Some(motor::SprintBlock::Carrying) => "a battery carried".to_string(),
        Some(block) => format!("sprint refused: {block:?}"),
        None if !leg_free => "sprint refused: a leg wound".to_string(),
        None if may_sprint => {
            bench!(riser_counts::note(6));
            format!("the sprint held at its face {held_ms} ms, not lifted")
        }
        None => format!("sprint refused: keys {held:#x} held"),
    };
    let may_jump = bot.may_leap() && bot.hits.hurt.may_jump(time) && bot.effort.stamina.may_jump();
    let refused = |no: &str| {
        Some(RiserStep::Refused {
            top,
            line: format!("nav: riser up to {} refused ({why}; {no}): planned again without it", super::super::nav_log::at(top)),
        })
    };
    let near = match riser.press {
        path::RiserPress::Unflown => top.distance_xz(me.feet) <= RISER_JUMP_M,
        path::RiserPress::Flown(path::Leap::Gap(path::GapPress { lead, walk: path::WalkPress::Cap, .. })) => {
            let (dx, dz) = (top.x - riser.take_off.x, top.z - riser.take_off.z);
            let len = dx.hypot(dz);
            if len < 1e-3 {
                return None;
            }
            let way = [dx / len, dz / len];
            let before = (riser.take_off.x - me.feet.x) * way[0] + (riser.take_off.z - me.feet.z) * way[1];
            let along = me.velocity[0] * way[0] + me.velocity[1] * way[1];
            // [A386] The press the grid flew is the one on its line, at its height, facing its way and at its lead, within the
            // neighbourhood it scored the share over ([`motor::cap_press_off`]), as the gap presses are; a press off it is a flight
            // the grid never tried.
            let side = ((me.feet.x - riser.take_off.x) * way[1] - (me.feet.z - riser.take_off.z) * way[0]).abs();
            let turn = super::super::kin::wrap(me.yaw - super::super::kin::yaw_of(way)).abs();
            let due = motor::press_due(before, lead.metres(), along);
            // [F3] Its stored window (F1b) on the lead where it has width ([`motor::cap_press_off`]).
            let window = match riser.press {
                path::RiserPress::Flown(leap) => leap.window(),
                _ => None,
            };
            let pinned = before <= 0.1 && along < 0.5;
            match (due, motor::cap_press_off(before, side, me.feet.y - riser.take_off.y, along, turn, lead.metres(), window)) {
                (true, Some(off)) => {
                    riser_window::off(off);
                    if held_ms >= RISER_LIFT_WAIT_MS || pinned {
                        log::debug!(
                            "player {} at {} ms: riser Flown(Cap) refused at face (held_ms={}, before={:.2}, along={:.2}, off={:?})",
                            me.place,
                            time,
                            held_ms,
                            before,
                            along,
                            off
                        );
                        bot.jumping.riser_face = None;
                        return refused("pinned at face off its flown cap press window");
                    }
                    false
                }
                (_, None) if held_ms >= RISER_LIFT_WAIT_MS && pinned => {
                    log::debug!(
                        "player {} at {} ms: riser Flown(Cap) refused pinned after lift wait (held_ms={}, before={:.2}, along={:.2})",
                        me.place,
                        time,
                        held_ms,
                        before,
                        along
                    );
                    bot.jumping.riser_face = None;
                    return refused("pinned at face after lift wait with no walk-cap speed");
                }
                (due, _) => due,
            }
        }
        path::RiserPress::Flown(_) => {
            bench!(riser_counts::note(3));
            return refused("its flown press not one it makes here");
        }
        path::RiserPress::NoPress => {
            bench!(riser_counts::note(4));
            return refused("no press flown");
        }
    };
    let again = bot.jumping.jump_watch.as_ref().is_some_and(|watch| time < watch.at + RISER_JUMP_AGAIN_MS);
    if !may_jump {
        bench!(riser_counts::note(2));
        refused("no jump now")
    } else if near && !again && bot.jumping.jump_hold == 0 {
        bench!(riser_counts::note(1));
        let press = match riser.press {
            path::RiserPress::Flown(path::Leap::Gap(path::GapPress { lead, .. })) => format!("its flown walking press at {:.2} m", lead.metres()),
            _ => "the jump at its face".to_string(),
        };
        Some(RiserStep::Press(format!("nav: riser up to {} pressed by {press} ({why})", super::super::nav_log::at(top))))
    } else {
        None
    }
}

/// [C2 riser, fix-move] What the riser gait does at a riser it does not sprint into: its walking jump (the log's line), or a
/// refusal (its top, the log's line).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum RiserStep {
    Press(String),
    Refused { top: Vec3, line: String },
}

/// [fix-move, owner-16 rows 1-3] Why the reflex's quiet look (no target seen) yields this tick ([`reflex::SightsYield`]): the motor
/// lined up for a route jump or on its line ([`motor::Motor::lining_up`], [`motor::Motor::on_jump_line`]); a riser or a sprint climb
/// of the route whose top is within the riser gait's sprint reach ([`RISER_SPRINT_M`]) plus the way the aim needs to come down;
/// a route jump whose take-off is within the motor's line-up ([`motor::SPRINT_LINE_UP_FROM_M`]) plus that way. The way: the held
/// gun's aim transition (`aim_time`: the client's hands refuse the sprint until it is back at exactly 0, `can_sprint` 0x2E3A10,
/// `sprint_gates.rs`) at the walk cap, and a tick's walk for the key that reaches the step a tick later (as [`RISER_SPRINT_M`]'s).
pub(super) fn sights_yield(bot: &Bot, me: &PlaceView) -> Option<reflex::SightsYield> {
    if bot.motor.lining_up() || bot.motor.on_jump_line() {
        return Some(reflex::SightsYield::Jump);
    }
    let route = &bot.routing.route.as_ref()?.0;
    let lower_m = bot.reflex.held_gun().aim_ms as f32 / 1000.0 * RISER_WALK_MPS + RISER_TICK_WALK_M;
    if route.riser_ahead(me.feet, RISER_SPRINT_M + lower_m).is_some() {
        return Some(reflex::SightsYield::Riser);
    }
    let reach = motor::SPRINT_LINE_UP_FROM_M + lower_m;
    let points = route.points();
    let (mut walked, mut last) = (0.0, me.feet);
    for point in points.iter().skip(route.segment() + 1) {
        // A jump's waypoint is its landing: its take-off is the corner before, `walked` from the feet.
        if point.jump.is_some() {
            return (walked <= reach).then_some(reflex::SightsYield::Jump);
        }
        walked += last.distance_xz(point.at);
        if walked > reach {
            break;
        }
        last = point.at;
    }
    None
}

/// [C2 riser] The bench's counts: ticks a riser was sprinted at, walking jumps pressed at one, ticks at one the body could do
/// neither; [A386] ticks at one whose flown press the body cannot make here (slow, or the sprint jump), ticks at one no flown
/// press gets up; [fix-move] risers refused and planned again without ([`RiserStep::Refused`]); [fix-move S284] ticks at a face whose
/// sprint was held there past [`super::RISER_LIFT_WAIT_MS`] and is given up ([`super::RiserFace`]).
#[cfg(test)]
pub(crate) mod riser_counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];

    pub(crate) fn note(kind: usize) {
        COUNTS[kind].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 7] {
        std::array::from_fn(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// [A386] The flown riser presses due but held back as off the window the grid flew them over ([`motor::cap_press_off`]): off the
/// height, the line, the heading, the lead (the match-end line). Decides nothing.
mod riser_window {
    use super::super::super::counters::here;

    pub(super) fn off(why: super::motor::CapPressOff) {
        here(|c| c.riser_window[why as usize].add(1));
    }
}
