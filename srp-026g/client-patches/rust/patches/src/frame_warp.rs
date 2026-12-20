//! Patch 420: the frame warp's turn at the present stage (issue #3864,
//! docs/notes/frame-warp.md, "Turn at the present stage"): each frame shown
//! turned to the newest mouse reading, once a frame. Everything behind
//! `SKHID_FRAME_WARP=on` (`mouse_stream::frame_warp`): off, none of its sites
//! is written and nothing here runs.
//!
//! - The logic thread, at game::tick's draw of the frame (`game.draw`): what
//!   the frame is drawn from ([`FrameView`], read once from the game's
//!   memory): the stream's mark the frame's poll read up to, the local
//!   player's look after the frame's step, the factors the next poll turns
//!   counts by, the scene's projection; or why the frame is shown as drawn
//!   ([`Fixed`]: only the first person is turned). It waits for the render
//!   by its frame's number (`by_frame`).
//! - The render thread, at the screen image's draw (`screen.warp`, its
//!   program applied): the frame's view, the stream's newest mark; the turn
//!   the counts since the frame's poll make (`look::turn`), the look it
//!   shows (`look::apply`) and the matrix between the two views
//!   (`homography::warp`) set as `srp_frame_warp`, the scene's depth bound as
//!   `t_srp_frame_depth` (present.ps keeps the first person, depth below
//!   0.12, as drawn); the identity for every other frame.
//! - The record of each picture ([`shown`]), its Present's return
//!   (`renderer.present_kept`) with the stream's newest event then: which
//!   picture was on screen at a press ([`on_screen_at`], the click split's).
//! - Between two frames, the newest published frame turned again to the
//!   newest reading whenever the mouse moved and the display can show
//!   another picture ([`show`]: on the render thread, at its draw calls and
//!   in its waits).
//!
//! The maths are pure: [`look`] the turn a mouse's counts make and the look
//! the simulation makes of it, exactly as the game; [`homography`] the
//! matrix the warp shader turns a frame's picture by; [`half`] the game's
//! half floats the inputs carry. Nothing a match computes changes: the
//! picture alone.
#![forbid(unsafe_code)]

pub mod glass;
pub mod half;
pub mod homography;
pub mod layers;
pub mod look;
pub mod margin;
pub mod show;
pub mod shown;
pub mod split;

pub use layers::{on_blend_mode, on_interface, on_lay_over, on_post_interface};
pub(crate) use show::Pictures;
pub use show::{on_frame_swap, on_game_present, on_logic_wait};

use crate::by_frame::{self, ByFrame};
use crate::mouse_stream::{FrameWarp, Mark, Reader, Seq, frame_warp};
use crate::vostok::frame_warp::{self as present, Bound, Draw, Host, SceneDepth, Screen, StartRefused};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::mouse_stream as stream;
use crate::vostok::{Context, Flow, GameCell, InstallRefused, Lock, NoExit, Thread};
use homography::{Projection, Warp, warp};
use margin::Crop;
use look::{Factors, Look, Turn, apply, turn, view_angles};
use shown::{Picture, Showing, Shown};

/// Why a frame is shown as the game drew it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixed {
    /// The match's world is not the scene (the lobby, a load, the login).
    NotInMatch,
    /// A `.sur` replay.
    Replay,
    /// The camera not the first person: third person, the warmup's orbit,
    /// the free camera, a spectator (the handler's mode not 0).
    NotFirstPerson,
    /// No local player.
    NoPlayer,
    /// The local player dead (patch 46's death camera turns otherwise).
    Dead,
    /// The camera on another player than the local one.
    NotOnPlayer,
    /// A cursor on screen (the hud's, the menu over the match).
    Cursor,
    /// `r_foreground_pass` off: the frame has no first-person depth slice.
    NoForeground,
    /// A held item whose look methods are neither weapon_core's nor
    /// active_object's.
    HeldItem,
    /// The frame's first-person glass or marks (forward surfaces: no depth of
    /// their own) were not made first person, so they would turn with the
    /// world (frame-warp.md, "Aimed optics"). The render thread's finding, at
    /// the screen image: the logic thread never sends it.
    Glass(glass::Unkept),
    /// The scene's projection is none a picture has.
    Projection,
    /// The mouse is not the stream's (DirectInput, the stream refused).
    NoStream,
}

impl Fixed {
    fn why(self) -> &'static str {
        match self {
            Fixed::NotInMatch => "not in a match",
            Fixed::Replay => "a replay",
            Fixed::NotFirstPerson => "not the first person",
            Fixed::NoPlayer => "no local player",
            Fixed::Dead => "the player dead",
            Fixed::NotOnPlayer => "the camera on another player",
            Fixed::Cursor => "a cursor on screen",
            Fixed::NoForeground => "r_foreground_pass off",
            Fixed::HeldItem => "a held item of unknown look",
            Fixed::Glass(_) => "a first-person glass or mark not kept",
            Fixed::Projection => "no projection",
            Fixed::NoStream => "the mouse not the stream's",
        }
    }
}

/// What a turnable frame was drawn from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// The stream's mark the frame's poll read up to: the look below has the
    /// mouse's counts through it.
    pub mark: Mark,
    /// The local player's look after the frame's step (its camera's).
    pub look: Look,
    /// What the next poll turns counts by (the zoom as this frame's camera
    /// left it, the sensitivity, patch 112's pitch, the invert).
    pub factors: Factors,
    /// The scene's projection as the logic made it: the picture shown's (the
    /// frame is drawn with it widened by the margin, `margin::Crop`).
    pub projection: Projection,
}

/// What a frame was drawn from, as the logic thread sends it with the frame:
/// parsed once from the game's memory (`vostok::frame_warp::Draw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameView {
    Turnable(Sight),
    Fixed(Fixed),
}

/// A frame turned to a newer mark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turned {
    /// The halves the counts since the frame's poll make.
    pub turn: Turn,
    /// The look shown.
    pub look: Look,
    pub warp: Warp,
}

impl Sight {
    /// The picture turned to the stream's `newest` mark: the turn the counts
    /// since the frame's mark make, the look the simulation makes of it, the
    /// matrix from the shown view to the frame's, drawn with `crop`'s margin.
    pub fn turned(&self, newest: Mark, crop: Crop) -> Turned {
        let moved = newest.moved_since(self.mark);
        let turn = turn(look::Counts { x: moved.x, y: moved.y }, &self.factors);
        let shown = apply(self.look, turn);
        Turned { turn, look: shown, warp: warp(self.projection, crop, view_angles(self.look), view_angles(shown)) }
    }
}

/// The frames' views, from the logic's draw to the render's.
static DRAWN: Lock<ByFrame<FrameView>> = Lock::new(ByFrame::EMPTY);

/// The pictures drawn.
static SHOWN: Lock<Shown> = Lock::new(Shown::EMPTY);

/// Where the first turned picture is.
#[derive(Clone, Copy)]
enum First {
    /// None turned yet.
    Waiting,
    /// Said, with whether its program took the depth.
    Told,
}

/// The present stage's own.
struct Present {
    /// srp_frame_warp's host, once the screen image's stage registered it.
    host: Option<Host>,
    /// The stream's reader, once a turnable frame came.
    reader: Option<Reader>,
    first: First,
}

static PRESENT: Lock<Present> = Lock::new(Present { host: None, reader: None, first: First::Waiting });

/// What the log said of the frames' views last (the logic thread's).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Told {
    Nothing,
    Turned,
    Fixed(Fixed),
}

/// The view lines a run writes, at most (aiming in and out makes two).
const VIEW_LINES: u32 = 500;

#[derive(Clone, Copy)]
struct Views {
    told: Told,
    lines: u32,
}

static VIEWS: GameCell<Views> = GameCell::new(Views { told: Told::Nothing, lines: 0 });

/// `memory.arenas_ready` (the process's start, order 7): with the switch on,
/// the sites written.
pub fn on_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !present::at_start(ctx) || frame_warp(ctx.thread()) == FrameWarp::Off {
        return Flow::Continue;
    }
    let head = Text("frame warp: SKHID_FRAME_WARP=on, no picture turned: ");
    match present::start(ctx) {
        Ok(()) => {
            layers::start(ctx.thread());
            glass::start(ctx.thread());
            show::start(ctx.thread());
            line(&[Text("frame warp: on (SKHID_FRAME_WARP=on): each first-person picture turned at the present \
                         stage to the newest mouse reading")]);
            // the frame drawn around the picture (patch 424): its size decided here, before the device
            crate::frame_margin::start(ctx);
            // the gun layer (patch 425), with its own switch: its sites written here
            crate::frame_gun::start(ctx);
        }
        Err(StartRefused::NotTheStart) => line(&[head, Text("not the start")]),
        Err(StartRefused::Site(InstallRefused::Changed { site })) => line(&[head, Text("a site is not the game's, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::Protect { site })) => line(&[head, Text("a site's page refused, "), Hex(site)]),
        Err(StartRefused::Site(InstallRefused::TooMany)) => line(&[head, Text("too many sites")]),
    }
    Flow::Continue
}

/// `game.draw` (the logic thread): what the frame is drawn from, for its
/// draw at the present stage.
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(draw) = Draw::at(ctx) else { return Flow::Continue };
    let Some(ticked) = draw.frames_ticked() else { return Flow::Continue };
    let view = draw.view(crate::raw_mouse::polled_to(thread));
    DRAWN.with(thread, |drawn| drawn.put(by_frame::ticking(ticked), view));
    tell(thread, view);
    Flow::Continue
}

/// A line when the frames' views change between turned and why not.
fn tell(thread: &Thread, view: FrameView) {
    let mut views = VIEWS.get(thread);
    let now = match view {
        FrameView::Turnable(_) => Told::Turned,
        FrameView::Fixed(why) => Told::Fixed(why),
    };
    if now == views.told || views.lines > VIEW_LINES {
        return;
    }
    views = Views { told: now, lines: views.lines + 1 };
    VIEWS.set(thread, views);
    match (now, views.lines > VIEW_LINES) {
        (_, true) => line(&[Text("frame warp: no more lines of the views")]),
        (Told::Turned, false) => line(&[Text("frame warp: the pictures turned")]),
        (Told::Fixed(why), false) => line(&[Text("frame warp: the pictures as drawn: "), Text(why.why())]),
        (Told::Nothing, false) => {}
    }
}

/// `screen_image.constructed`: srp_frame_warp's host registered.
pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let host = present::register_host(ctx);
    if host.is_none() {
        line(&[Text("frame warp: no host srp_frame_warp: every picture as drawn")]);
    }
    PRESENT.with(ctx.thread(), |present| present.host = host);
    Flow::Continue
}

/// `screen.warp` (the render thread): the frame's picture turned to the
/// newest mouse reading, or as drawn.
pub fn on_screen(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    // with the pictures between frames, the frame limit's wait (pictures drawn in it) before the turn
    show::before_screen_image(thread);
    // the gun layer's late first person: rt 9's view the engine's again
    crate::frame_gun::screen_image(thread);
    let Some(screen) = Screen::at(ctx) else { return Flow::Continue };
    let frame = by_frame::drawing(thread);
    let view = frame.and_then(|frame| DRAWN.with(thread, |drawn| drawn.take(frame)));
    let view = with_glass(thread, frame, view);
    let (host, reader) = PRESENT.with(thread, |present| {
        if present.reader.is_none() && matches!(view, Some(FrameView::Turnable(_))) {
            present.reader = stream::reader(thread);
        }
        (present.host, present.reader)
    });
    let depth = crate::hud_options::scene_depth(thread);
    // where the picture is in the frame drawn (the margin), for every frame: a frame with a margin is
    // drawn wide in the lobby and the menus too
    let crop = crate::hud_options::scene_crop(thread);
    // the frame's world picture (the gun layer's), drawn into the layers' set before this screen image
    let world = crate::frame_gun::world_of(thread, frame);
    let record = |showing| layers::Record { frame, view, showing, crop, behind: layers::Behind::Nothing };
    let Some(host) = host else {
        layers::keep(thread, &screen, depth, record(Showing::Unturned), world);
        return Flow::Continue;
    };
    let (showing, rows) = match (view, reader, depth) {
        (Some(FrameView::Turnable(sight)), Some(reader), Some(depth)) => {
            let newest = reader.newest();
            let turned = sight.turned(newest, crop);
            let bound = screen.bind_depth(depth);
            first_turned(thread, newest, depth, bound);
            // the newest packet's age is the reading's while the mouse moves
            // (a still mouse sends none: its newest is as old as the stillness)
            if newest.seq() > sight.mark.seq() {
                crate::frame_warp_stats::turned(thread, newest.stamp());
            }
            (Showing::Turned { mark: newest, turn: turned.turn, look: turned.look }, turned.warp.constant(crop))
        }
        _ => (Showing::Unturned, Warp::Unturned.constant(crop)),
    };
    if let Some(frame) = frame {
        SHOWN.with(thread, |shown| shown.drawn(frame, showing));
    }
    // the layers keep the frame (and bind its world picture: where it holds the world goes into the rows)
    let kept = layers::keep(thread, &screen, depth, record(showing), world);
    screen.set_warp(host, &kept.behind.in_rows(rows));
    if kept.world == Some(present::WorldBound::Undeclared) {
        // a present.ps without the world picture (render-scale@5 or older): the gun layer stood down
        crate::frame_gun::refuse(thread);
    }
    Flow::Continue
}

/// A turnable frame whose first-person glass or marks were met and not made
/// first person (`glass`) is shown as drawn: they would turn with the world.
fn with_glass(thread: &Thread, frame: Option<by_frame::Frame>, view: Option<FrameView>) -> Option<FrameView> {
    let Some(FrameView::Turnable(_)) = view else { return view };
    match frame.and_then(|frame| glass::of(thread, frame)) {
        Some(glass::Glass::Unkept(why)) => {
            glass::tell(thread, Some(why));
            Some(FrameView::Fixed(Fixed::Glass(why)))
        }
        None | Some(glass::Glass::Kept) => {
            glass::tell(thread, None);
            view
        }
    }
}

/// The first turned picture's line: whether the program took the depth.
fn first_turned(thread: &Thread, newest: Mark, depth: SceneDepth, bound: Bound) {
    let first = PRESENT.with(thread, |present| core::mem::replace(&mut present.first, First::Told));
    if let First::Told = first {
        return;
    }
    let depth = match depth {
        SceneDepth::Output => "the render output's",
        SceneDepth::Own(_) => "the scene's own (render scale's or the margin's)",
    };
    let bound = match bound {
        Bound::Taken => "taken",
        Bound::NotTaken => "not taken (no t_srp_frame_depth in present.ps: is the pack render-scale@5 in this game?)",
    };
    line(&[Text("frame warp: the first turned picture, to the stream's event "), Dec(newest.seq().get() as u32),
           Text("; the depth "), Text(depth), Text(", "), Text(bound)]);
}

/// `renderer.present_kept` (the render thread): the newest picture's Present
/// returned, with the stream's newest event then.
pub fn on_presented(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    layers::presented(thread);
    let reader = PRESENT.with(thread, |present| present.reader);
    let newest = reader.map(|reader| reader.newest().seq());
    // a frame held for its slot is not on screen: the picture that first shows it has its own record
    if show::presented(thread)
        && let Some(newest) = newest
    {
        SHOWN.with(thread, |shown| shown.presented(newest));
    }
    Flow::Continue
}

/// The picture on screen when the stream's event `press` came (the click
/// split's question, the logic thread): the last whose Present had returned
/// before it.
pub fn on_screen_at(thread: &Thread, press: Seq) -> Option<Picture> {
    SHOWN.with(thread, |shown| shown.on_screen_at(press))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_warp::look::{Climb, Invert};
    use crate::mouse_pitch::Pitch;
    use crate::mouse_stream::testing::{Stream, moved};
    use crate::vostok::mouse::View;

    fn sight(mark: Mark) -> Sight {
        Sight {
            mark,
            look: Look { yaw: 1.0, pitch: 0.25, climb: Climb::Rested(0.0) },
            factors: Factors { sensitivity: 1.0, fov_factor: 1.0, invert: Invert::Off, pitch: Pitch::Same, view: View::Up },
            projection: Projection::of_fov(65f32.to_radians(), 16.0 / 9.0).unwrap(),
        }
    }

    #[test]
    fn no_move_since_the_poll_is_the_frame_as_drawn() {
        let mut stream = Stream::new();
        stream.push(moved(40, -3));
        let frame = sight(stream.newest());
        let turned = frame.turned(stream.newest(), Crop::Whole);
        assert_eq!((turned.turn, turned.look, turned.warp), (Turn::ZERO, frame.look, Warp::Unturned));
    }

    /// The counts since the frame's mark, and only those, turn the picture,
    /// as the next poll's single on_mouse_move would.
    #[test]
    fn the_counts_since_the_frames_poll_turn_it() {
        let mut stream = Stream::new();
        stream.push(moved(500, 500));
        let frame = sight(stream.newest());
        stream.push(moved(7, -2));
        stream.push(moved(3, 0));
        let turned = frame.turned(stream.newest(), Crop::Whole);
        let want = turn(look::Counts { x: 10, y: -2 }, &frame.factors);
        assert_eq!(turned.turn, want);
        assert_eq!(turned.look, apply(frame.look, want));
        // to the right (less yaw) and up: the centre shows the frame's pixel right of and above its centre
        assert!(turned.look.yaw < frame.look.yaw && turned.look.pitch > frame.look.pitch);
        let centre = turned.warp.map(Crop::Whole, [0.5, 0.5]).unwrap();
        assert!(centre[0] > 0.5 && centre[1] < 0.5, "{centre:?}");
    }
}
