//! Patch 633: a player who is an actor of a mission's short scene moves as its rule says (docs/notes/client_patch.md).
//! What he is told is the rule's (`mission_rule::Direction`), what that is in a frame's input the crate
//! `scene_camera::Walker`'s. Only the player's own game writes it, into the input that it sends like any other, so
//! every game sees him walk and turn. In any other match, and for one who is no actor, this patch does nothing.
//!
//! The frame's input is worked out once, at the start of the game's handling of the frame's keys, and written where
//! the game has done with it: after the input builder in the first and third person, and at the end of the handling
//! under the camera from outside. There the game builds no input, and takes the turn that stands in the input for
//! that camera's own, so nothing written before it would be sent.
#![forbid(unsafe_code)]

use mission_rule::{Aim, Place};
use ragdoll::math::{PI, Vec3, sin_cos};
use scene_camera::{Body, Mark, Steer, Walker};

use crate::mission_rule::with_rule;
use crate::this_match::ThisMatch;
use crate::vostok::clock::RealTime;
use crate::vostok::world::Playback;
use crate::vostok::{ActionMask, Context, Flow, GameCell, InputHandler, NoExit, Rotation, Thread};

/// The longest step of one frame's turn: after a hitch he turns on, and does not jump.
const FRAME_AT_MOST_MS: u32 = 100;

/// An actor's input as the frame that is being made has it.
#[derive(Clone, Copy)]
struct Frame {
    walker: Walker,
    at: RealTime,
    actions: ActionMask,
    turn: Steer,
}

static FRAME: GameCell<ThisMatch<Frame>> = GameCell::new(ThisMatch::NONE);

/// The frame's keys are there: what this frame's input is to be.
pub fn on_keys(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(handler) = InputHandler::at_frame_keys_done(ctx) else { return Flow::Continue };
    let frame = next(thread, &handler);
    FRAME.set(thread, frame.map_or(ThisMatch::NONE, |frame| ThisMatch::now(thread, frame)));
    Flow::Continue
}

/// The input builder's frame is built, and patch 616 has let the held player's keys go.
pub fn on_input_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(handler) = InputHandler::at_builder_end(ctx) {
        write(ctx.thread(), handler);
    }
    Flow::Continue
}

/// The end of a frame's handling under a camera that builds no input, the camera from outside among them: what the game
/// sends is what stands here.
pub fn on_unbuilt_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(handler) = InputHandler::at_frame_unbuilt(ctx) {
        write(ctx.thread(), handler);
    }
    Flow::Continue
}

fn write(thread: &Thread, mut handler: InputHandler<'_>) {
    let Some(Frame { actions, turn, .. }) = FRAME.get(thread).of(thread) else { return };
    handler.let_go();
    handler.set_actions(actions);
    handler.set_turn(Rotation::of(turn.yaw, turn.pitch));
}

/// The next frame's input of the player here, while he is an actor.
fn next(thread: &Thread, handler: &InputHandler<'_>) -> Option<Frame> {
    let world = handler.game_world().filter(|world| world.playback() == Playback::Match)?;
    let own = world.network_client()?.local_place().and_then(Place::new)?;
    let (direction, mark) = with_rule(thread, |rule, tables| {
        let direction = rule.direction(own)?;
        let mark = match direction.aim {
            Aim::Walk(row) => tables.point(row).map(|point| {
                let [x, y, z] = point.position();
                Mark { position: Vec3::new(x, y, z), yaw: point.yaw() }
            }),
            Aim::Stay | Aim::Look(_) => None,
        };
        Some((direction, mark))
    })??;
    let player = handler.live_player()?;
    let (_, [x, _, z]) = player.carry_eye();
    // Derive pitch from scalar simulation look_pitch (+0x48C) rather than carry_eye()'s m[9],
    // whose feedback sign diverges when crouched (driving the weapon straight up into the ceiling).
    let look_pitch = player.look_pitch();
    let pitch_deg = if look_pitch >= 0.0 { look_pitch * 60.0 } else { look_pitch * 67.5 };
    let (sin_p, cos_p) = sin_cos(pitch_deg * PI / 180.0);
    let flat = Vec3::new(x, 0.0, z);
    let flat_len = flat.length();
    let (hx, hz) = if flat_len > 1e-5 { (x / flat_len * cos_p, z / flat_len * cos_p) } else { (0.0, cos_p) };
    let [fx, fy, fz] = player.feet();
    let body = Body { feet: Vec3::new(fx, fy, fz), ahead: Vec3::new(hx, sin_p, hz) };
    let now = RealTime::now(thread);
    let before = FRAME.get(thread).of(thread);
    let ms = before.map_or(0, |frame| now.since(frame.at).min(FRAME_AT_MOST_MS));
    let mut walker = before.map_or_else(Walker::default, |frame| frame.walker);
    let turn = walker.steer(direction.aim, mark, body, ms);
    let mut actions = if turn.forward { ActionMask::FORWARD } else { ActionMask::NONE };
    if direction.crouched {
        actions = actions.union(ActionMask::CROUCH);
    }
    Some(Frame { walker, at: now, actions, turn })
}
