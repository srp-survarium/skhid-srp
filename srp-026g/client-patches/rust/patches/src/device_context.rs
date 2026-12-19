//! Patch 423: the device context of our own (docs/notes/frame-warp.md, "Our
//! device context"). With SKHID_FRAME_WARP=on (patch 419's switch, read once)
//! the engine's device holds, from its creation, a context of ours in place
//! of Direct3D's immediate context: every method passes the call on to the
//! real one, and every Draw* and Dispatch* asks first whether a picture is due
//! (vostok::device_context): the check point ([`on_due`]) is one of the places
//! patch 420 draws its pictures between frames.
//!
//! Off (the default), the device's site keeps the game's bytes and the game
//! holds Direct3D's context exactly as before; nothing is logged.

#![forbid(unsafe_code)]

use crate::mouse_stream::{frame_warp, FrameWarp};
use crate::vostok::device_context::{self as context, DueCall, PlaceRefused, Placed, StartRefused};
use crate::vostok::log::{line, Piece::*};
use crate::vostok::{Context, Flow, InstallRefused, NoExit};

/// `memory.arenas_ready` (the process's start): with the switch on, the
/// device's site written.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if frame_warp(ctx.thread()) == FrameWarp::Off {
        return Flow::Continue;
    }
    if let Err(refused) = context::start(ctx) {
        let head = Text("device context: SKHID_FRAME_WARP=on, Direct3D's own kept: ");
        match refused {
            StartRefused::NotTheStart => line(&[head, Text("not the start")]),
            StartRefused::Site(InstallRefused::Changed { site }) => line(&[head, Text("its site is not the game's, "), Hex(site)]),
            StartRefused::Site(InstallRefused::Protect { site }) => line(&[head, Text("its site's page refused, "), Hex(site)]),
            StartRefused::Site(InstallRefused::TooMany) => line(&[head, Text("too many sites")]),
        }
    }
    Flow::Continue
}

/// `device.created`: the device just made; ours in its place.
pub fn on_created(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match context::install(ctx) {
        Ok(Placed { real, ours, render }) => line(&[
            Text("device context: ours "), Hex(ours), Text(" in place of Direct3D's "), Hex(real),
            Text(" (SKHID_FRAME_WARP=on); the device made on thread "), Hex(render.id()),
        ]),
        Err(refused) => {
            let why = match refused {
                PlaceRefused::NoDevice => "no device at the site",
                PlaceRefused::NoContext => "the device has no context",
                PlaceRefused::Twice => "placed already",
                PlaceRefused::Unlinked => "ours is not linked",
            };
            line(&[Text("device context: Direct3D's own kept: "), Text(why)]);
        }
    }
    Flow::Continue
}

/// The check point: a Draw* or Dispatch* of our context while a picture is
/// due, before it is passed on: the frame warp's pictures between frames
/// (patch 420, `frame_warp::show`), drawn here only when the caller is the
/// render thread (`Caller::Render`, the real context's handle), with the
/// game's state saved (`Real::save`) and set again.
pub fn on_due(call: &DueCall<'_>) {
    crate::frame_warp::show::on_due(call);
}
