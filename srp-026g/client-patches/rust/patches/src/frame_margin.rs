//! Patch 424: the frame warp's margin (issue #3864, docs/notes/frame-warp.md,
//! "The margin"). With `SKHID_FRAME_WARP=on` and `SKHID_FRAME_WARP_MARGIN` 1
//! to 50 (25 unset) the frame is drawn wider and taller than the picture
//! shown, which is its middle (render scale's sizes, `hud_options`), so that
//! a turn at the present stage brings in picture that was drawn
//! (`frame_warp`'s crop and turn, `present.ps`).
//!
//! The camera's projection is widened where it reaches the render thread
//! (`projection.arrived`: its tangents by the frame's size over the
//! picture's, per axis); the logic's copy (+4Ch: name tags, markers, the
//! warp's own `Sight`) stays the picture's. What the wider projection would
//! change in what is drawn in the picture is measured as the picture's
//! projection measures it: a static model's and a grass model's LOD and a
//! surface's screen factor (shader LOD, shadow casters, rain, LPV) get their
//! extents times the widening, the sun's cascades are placed by the
//! picture's frustum's corners, and the texture streamer is given the
//! picture's size. Everything else reads the frame as one picture (the
//! culling, the Hi-Z, the eye rays, the jitter, the first person's
//! projection but patch 161's lens).
//!
//! Off (the switch, or a margin of 0), none of its sites is written.
#![forbid(unsafe_code)]

use crate::frame_warp::margin::{Crop, Margin, NotAPercent};
use crate::vostok::frame_margin::{self as game, Extents, StartRefused, ViewProjection};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::{Context, Flow, InstallRefused, Lock, NoExit, Thread};

/// The camera's view-projection (the render context's, the same all run):
/// the measures given it are the camera's.
static CAMERA: Lock<Option<ViewProjection>> = Lock::new(None);

/// The frame warp's start (`memory.arenas_ready`, after its own sites): the
/// margin asked for read, its sites and render scale's written, the scene's
/// size taken with it (`hud_options::start_margin`). A refusal leaves the
/// frame the picture, as without the margin.
pub fn start(ctx: &Context<'_>) {
    let thread = ctx.thread();
    let asked = game::asked(thread);
    let margin = match Margin::parse(asked.as_ref().map(game::Room::text)) {
        Ok(Margin::None) => {
            line(&[Text("frame warp margin: none (SKHID_FRAME_WARP_MARGIN=0): the frame is the picture")]);
            return;
        }
        Ok(margin) => margin,
        Err(NotAPercent) => {
            line(&[Text("frame warp margin: none: SKHID_FRAME_WARP_MARGIN is no percent of 0 to 50")]);
            return;
        }
    };
    let head = Text("frame warp margin: none, ");
    match game::start(ctx) {
        Ok(()) => {}
        Err(StartRefused::NotTheStart) => return line(&[head, Text("not the start")]),
        Err(StartRefused::Site(InstallRefused::Changed { site })) => return line(&[head, Text("a site is not the game's, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::Protect { site })) => return line(&[head, Text("a site's page refused, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::TooMany)) => return line(&[head, Text("too many sites")]),
    }
    // the sites written first: a margin they did not take would draw the frame wide unwidened
    if crate::hud_options::start_margin(thread, margin).is_err() {
        line(&[head, Text("render scale's sites refused")]);
    }
}

/// The picture's place in the frame drawn now (the render thread's).
fn crop(thread: &Thread) -> Crop {
    crate::hud_options::scene_crop(thread)
}

/// `projection.arrived` (the render thread): the camera's projection the
/// frame is drawn with is the picture's widened by the margin.
pub fn on_projection(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let crop = crop(ctx.thread());
    if let Crop::Middle { .. } = crop {
        game::narrow_projection(ctx, |m00, m11| crop.narrow(m00, m11));
    }
    Flow::Continue
}

/// `render.streaming_size` (the render thread, every frame): the camera's
/// view-projection kept; the streamer, which turns a texture's distance and
/// the scene's width and height alone into a wanted size (a fixed field of
/// view), is given the picture's size: the wanted mips as without the
/// margin (render scale's own scene size included).
pub fn on_streaming(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let camera = game::frame_view_projection(ctx);
    CAMERA.with(thread, |kept| *kept = camera);
    if let Some(shown) = crop(thread).shown() {
        game::give_streamer(ctx, shown.width, shown.height);
    }
    Flow::Continue
}

/// A measure of a size on screen through the camera's projection: its two
/// extents as the picture's projection makes them (the frame's times the
/// widening), so a model's LOD, a grass model's and a surface's screen
/// factor are the ones without the margin for what the picture shows.
fn measure(ctx: &mut Context<'_>, site: Extents) -> Flow<NoExit> {
    let thread = ctx.thread();
    let crop = crop(thread);
    if crop == Crop::Whole {
        return Flow::Continue;
    }
    let camera = match site.view_projection(ctx) {
        None => true,
        Some(given) => CAMERA.with(thread, |kept| *kept == Some(given)),
    };
    let Some([x, y]) = site.read(ctx).filter(|_| camera) else { return Flow::Continue };
    site.write(ctx, crop.shown_extents(x, y));
    Flow::Skip
}

/// `lod.extents`: a static model's LOD of type 1 (select_lod), given the
/// camera's view-projection (the camera's selections and the sun cascades'
/// casters, which take the camera's LOD).
pub fn on_model_lod(ctx: &mut Context<'_>) -> Flow<NoExit> {
    measure(ctx, Extents::StaticModel)
}

/// `grass_lod.extents`: a grass patch's model LOD by its size on screen.
pub fn on_grass_lod(ctx: &mut Context<'_>) -> Flow<NoExit> {
    measure(ctx, Extents::GrassModel)
}

/// `screen_factor.extents`: a surface's screen factor (always the camera's).
pub fn on_screen_factor(ctx: &mut Context<'_>) -> Flow<NoExit> {
    measure(ctx, Extents::ScreenFactor)
}

/// `cascades.ray`: the sun's cascades placed by the picture's frustum, as
/// without the margin (the frame's corners would move each cascade's reach
/// about 3 % nearer); a margin pixel past them takes the next cascade.
pub fn on_cascade_ray(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let crop = crop(ctx.thread());
    if let Crop::Middle { .. } = crop {
        game::cascade_ray(ctx, |x, y| crop.shown_ray(x, y));
    }
    Flow::Continue
}
