//! What the mission draws of its own, written to the log at each shot of a scene and as the scene ends: one line for
//! each model, with whose it is and where it is, so that a thing that a film shows wrongly has a name. Each patch that
//! draws says its own from what it keeps anyway; nothing is done between shots.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::Thread;
use crate::vostok::log::{self, Piece, Piece::Dec, Piece::Text};
use crate::vostok::world::GameWorld;
use crate::{mission_goggles, mission_hands, mission_rule, mission_scenery};

/// A position in the world as a line says it: whole centimetres, each with its sign.
fn centimetres(at: [f32; 3]) -> [Piece<'static>; 6] {
    let [x, y, z] = at.map(|metres| (metres * 100.0) as i32);
    let sign = |cm: i32| Text(if cm < 0 { " -" } else { " " });
    [sign(x), Dec(x.unsigned_abs()), sign(y), Dec(y.unsigned_abs()), sign(z), Dec(z.unsigned_abs())]
}

/// One line: `model`, then `number` of what `owner` names, then where.
pub fn line(model: &CStr, owner: &str, number: u32, at: [f32; 3]) {
    let [a, b, c, d, e, f] = centimetres(at);
    let model = model.to_str().unwrap_or("?");
    log::line(&[Text("mission draws: "), Text(model), Text(owner), Dec(number), Text(", at cm"), a, b, c, d, e, f]);
}

/// All that the mission draws now.
pub fn log_all(world: &GameWorld<'_>, thread: &Thread) {
    mission_scenery::log_drawn(thread);
    mission_hands::log_drawn(thread);
    mission_goggles::log_drawn(thread);
    carried_thing(world, thread);
}

/// The thing that the mission has carried: the game draws it, so it is said by where the rule has it.
fn carried_thing(world: &GameWorld<'_>, thread: &Thread) {
    let had = mission_rule::with_rule(thread, |rule, tables| {
        let lies = rule.thing_lies().and_then(|row| tables.point(row)).map(|point| point.position());
        (rule.carrier().map(|place| place.get()), lies)
    });
    let Some((carrier, lies)) = had else { return };
    let case = c"the carried thing";
    if let Some(place) = carrier {
        let man = srp_validate::Place::new(place).and_then(|place| world.player(place));
        let at = man.and_then(|man| crate::ragdoll::pose_of(&man.transform())).map(|pose| pose.position);
        if let Some(at) = at {
            line(case, ", carried by the man at place ", u32::from(place), [at.x, at.y, at.z]);
        }
    } else if let Some(at) = lies {
        line(case, ", put down, number ", 0, at);
    }
}
