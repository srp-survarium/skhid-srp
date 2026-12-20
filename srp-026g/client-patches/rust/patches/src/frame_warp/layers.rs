//! The frame warp's layers (docs/notes/frame-warp.md, "Layers"): each frame
//! kept as textures the game no longer writes (its picture before the warp,
//! its depth, its HUD), and the frame's own picture composed from them, the
//! same picture as without them. The show thread's pictures (the next piece)
//! borrow the newest published frame ([`with_published`]) and ask where the
//! frame is ([`moment`]).
//!
//! The frame's tail, at the render thread's sites (`vostok::frame_layers`):
//!
//! - the screen image's draw (`screen.warp`, patch 420's turn set): the
//!   frame's picture and depth copied into the set being built, the HUD layer
//!   cleared (and the set's multiply layer, when something multiplied on it);
//! - render_flash_ui before its flush (`flash_ui.flush`): slot 0 the HUD
//!   layer, and Scaleform's stack[0] (where its filters return) at it; with
//!   no tail the back buffer, as the game has it;
//! - Scaleform's blend mode (`scaleform.blend_mode`): its Multiply draws go to
//!   the set's multiply layer (white), every other mode's to the HUD layer;
//! - the post-interface pass (`render.post_ui`): its base target the HUD
//!   layer, so the editor's selections and the debug lines stay over the HUD;
//! - before the Present (`render.layers_over`): the multiply layer laid over
//!   the back buffer (dest x it), then the HUD layer (premultiplied, ONE /
//!   INV_SRC_ALPHA), the HUD layer copied into the set, the backend's targets
//!   the back buffer's again;
//! - the Present returned (`renderer.present_kept`): the set published, the
//!   other one built next.
//!
//! Off (the switch), none of it is installed. A layer that cannot be made,
//! or a device removed, stands the layers down ([`Life::Lost`]): every
//! picture drawn as without them.
#![forbid(unsafe_code)]

use super::FrameView;
use super::margin::Crop;
use super::shown::Showing;
use crate::by_frame::Frame;
use crate::vostok::device_context::{self, ShaderResourceView};
use crate::vostok::frame_layers::{HalTarget, Interface, LayOver, Made, Mode, Refused, Set, Shape, Sources, Switch,
                                  Unkept, WorldLayer, post_interface};
use crate::vostok::frame_warp::{SceneDepth, Screen, WorldBound};
use crate::vostok::log::{Piece::*, line};
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, ThreadBound};

pub use crate::vostok::device_context::Child;

/// One of the two sets of kept layers: a frame is built in one while the
/// newest published frame is the other's, so no published layer is written
/// while it may be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetId {
    First,
    Second,
}

impl SetId {
    pub fn other(self) -> SetId {
        match self {
            SetId::First => SetId::Second,
            SetId::Second => SetId::First,
        }
    }

    fn index(self) -> usize {
        match self {
            SetId::First => 0,
            SetId::Second => 1,
        }
    }
}

/// What a frame was shown from (patch 420's): its number, what it was drawn
/// from (the warp's inputs: the look, the factors, the projection and the
/// poll's mark), how its own picture was turned, where the picture is in
/// the frame drawn (the margin's crop), and where its world picture holds
/// the world (the gun layer's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Record {
    pub frame: Option<Frame>,
    pub view: Option<FrameView>,
    pub showing: Showing,
    pub crop: Crop,
    pub behind: Behind,
}

/// Where a frame's world picture (patch 425's: the frame's world without its
/// first person, post-processed as the frame, in its set's world layer)
/// holds the world, for present.ps (the warp constant's row 2 w).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behind {
    /// No world picture: present.ps walks past the first person.
    Nothing,
    /// Behind the first person's glass and marks (the aimed optics' cover,
    /// depth 0): its forward surfaces are drawn after the world picture.
    Glass,
    /// Behind every first-person pixel (the late first person).
    Everything,
}

impl Behind {
    /// present.ps's `srp_frame_warp[2].w`.
    pub fn holds(self) -> f32 {
        match self {
            Behind::Nothing => 0.0,
            Behind::Glass => 1.0,
            Behind::Everything => 2.0,
        }
    }

    /// The warp's constant (`Warp::constant`'s rows) with this in row 2's w.
    pub fn in_rows(self, rows: [f32; 12]) -> [f32; 12] {
        let mut rows = rows;
        rows[11] = self.holds();
        rows
    }
}

/// A multiply layer's content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ink {
    /// White: multiplies nothing.
    White,
    /// Something multiplied on it since its last clear (or may have: a
    /// Multiply mode while a filter's target was bound draws nothing on it).
    Drawn,
}

/// Where Scaleform's draws go while it draws the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Hud,
    Multiply,
}

/// The HUD's part of a tail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hud {
    /// Before render_flash_ui.
    Waiting,
    /// Scaleform drawing (into the HUD layer, or the multiply layer).
    Drawing(Target),
    /// The post-interface draws (into the HUD layer).
    After,
}

/// A frame whose layers are all kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    set: SetId,
    record: Record,
    /// Its multiply layer holds a multiply (laid under the HUD).
    multiply: bool,
}

impl Kept {
    pub fn set(&self) -> SetId {
        self.set
    }

    pub fn record(&self) -> Record {
        self.record
    }

    pub fn multiplies(&self) -> bool {
        self.multiply
    }
}

/// Where the frame being built is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// No frame's tail under way: from a Present's return to the next screen
    /// image, the back buffer is not the game's.
    Between,
    /// The tail: the screen image has drawn on the back buffer, its picture
    /// and depth kept in `set`; the interface and the post-interface draws to
    /// come or under way.
    Tail { set: SetId, record: Record, hud: Hud },
    /// Laid over and kept: the frame's Present called, not returned (or it
    /// returned an error, so the frame is never shown: its set is built
    /// again by the next screen image).
    Presenting(Kept),
}

/// Where the frame is, for a picture of the show thread's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    /// The back buffer is free: a picture may be drawn and presented.
    BetweenFrames,
    /// From the screen image's draw to the Present's return: the back buffer
    /// holds the game's frame half drawn.
    InTail,
}

/// What a site tells the frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// The screen image drew a picture whose sources are there.
    ScreenImage(Record),
    /// render_flash_ui about to bind its target and draw the movies.
    Interface,
    /// Scaleform applying a blend mode.
    BlendMode(Mode),
    /// The post-interface pass about to bind its base target.
    PostInterface,
    /// Before the frame's Present.
    LayOver,
    /// The frame's Present returned (not removed, not reset).
    Presented,
}

/// What a site does for an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Nothing,
    /// The picture and the depth into `set`, the HUD layer cleared, and with
    /// `whiten` the set's multiply layer.
    Keep { set: SetId, whiten: bool },
    /// Slot 0 and Scaleform's stack[0] the HUD layer.
    Interface,
    /// Scaleform's stack[0] the back buffer (no tail: drawn as without layers).
    InterfaceAsDrawn,
    /// The HUD layer bound: `set`'s multiply layer in its place.
    ToMultiply(SetId),
    /// `set`'s multiply layer bound: the HUD layer in its place.
    ToHud(SetId),
    /// The post-interface pass's base target the HUD layer.
    PostInterface,
    /// The layers laid over (with `set`'s multiply when `multiply`), the HUD
    /// kept in `set`, the backend's targets back.
    LayOver { set: SetId, multiply: bool },
}

/// The frames' kept layers: which set is built, which is published.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames {
    stage: Stage,
    /// The set the next screen image keeps its frame in.
    next: SetId,
    published: Option<Kept>,
    ink: [Ink; 2],
}

impl Frames {
    pub const NEW: Frames = Frames { stage: Stage::Between, next: SetId::First, published: None, ink: [Ink::Drawn; 2] };

    pub fn published(&self) -> Option<Kept> {
        self.published
    }

    pub fn moment(&self) -> Moment {
        match self.stage {
            Stage::Between => Moment::BetweenFrames,
            Stage::Tail { .. } | Stage::Presenting(_) => Moment::InTail,
        }
    }

    /// The set the next screen image keeps its frame in (`step`'s choice at
    /// `Event::ScreenImage`): never the published one, so a frame's world
    /// layer can be drawn into it before its screen image.
    pub fn upcoming(&self) -> SetId {
        match self.stage {
            Stage::Presenting(kept) => kept.set,
            Stage::Tail { set, .. } => set,
            Stage::Between => self.next,
        }
    }

    /// A frame's Present called and not returned (a removed device's).
    fn unshown(&self) -> bool {
        matches!(self.stage, Stage::Presenting(_))
    }

    /// The frame laid over and kept, its Present under way: its record.
    pub fn presenting(&self) -> Option<Record> {
        match self.stage {
            Stage::Presenting(kept) => Some(kept.record),
            Stage::Between | Stage::Tail { .. } => None,
        }
    }

    /// The one transition: the frames after `event`, and what its site does.
    pub fn step(self, event: Event) -> (Frames, Action) {
        let mut next = self;
        let action = match (self.stage, event) {
            (Stage::Between | Stage::Presenting(_) | Stage::Tail { .. }, Event::ScreenImage(record)) => {
                // a frame never shown (its Present failed) is built again in its set; a second screen
                // image in one tail keeps its picture in the same set
                let set = match self.stage {
                    Stage::Presenting(kept) => kept.set,
                    Stage::Tail { set, .. } => set,
                    Stage::Between => self.next,
                };
                let whiten = self.ink[set.index()] == Ink::Drawn;
                next.ink[set.index()] = Ink::White;
                next.stage = Stage::Tail { set, record, hud: Hud::Waiting };
                Action::Keep { set, whiten }
            }
            (Stage::Tail { set, record, .. }, Event::Interface) => {
                next.stage = Stage::Tail { set, record, hud: Hud::Drawing(Target::Hud) };
                Action::Interface
            }
            (Stage::Between | Stage::Presenting(_), Event::Interface) => Action::InterfaceAsDrawn,
            (Stage::Tail { set, record, hud: Hud::Drawing(_) }, Event::BlendMode(Mode::Multiply)) => {
                next.ink[set.index()] = Ink::Drawn;
                next.stage = Stage::Tail { set, record, hud: Hud::Drawing(Target::Multiply) };
                Action::ToMultiply(set)
            }
            (Stage::Tail { set, record, hud: Hud::Drawing(Target::Multiply) }, Event::BlendMode(Mode::Other)) => {
                next.stage = Stage::Tail { set, record, hud: Hud::Drawing(Target::Hud) };
                Action::ToHud(set)
            }
            (_, Event::BlendMode(_)) => Action::Nothing,
            (Stage::Tail { set, record, .. }, Event::PostInterface) => {
                next.stage = Stage::Tail { set, record, hud: Hud::After };
                Action::PostInterface
            }
            (_, Event::PostInterface) => Action::Nothing,
            (Stage::Tail { set, record, .. }, Event::LayOver) => {
                let multiply = self.ink[set.index()] == Ink::Drawn;
                next.stage = Stage::Presenting(Kept { set, record, multiply });
                Action::LayOver { set, multiply }
            }
            (_, Event::LayOver) => Action::Nothing,
            (Stage::Presenting(kept), Event::Presented) => {
                next.published = Some(kept);
                next.next = kept.set.other();
                next.stage = Stage::Between;
                Action::Nothing
            }
            (_, Event::Presented) => Action::Nothing,
        };
        (next, action)
    }
}

/// Why the layers stood down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// The device holds Direct3D's context, not ours (patch 423 refused), or
    /// the screen image ran on another thread than the device's.
    NoContext,
    /// The device refused to make a layer.
    Refused(Refused),
    /// The device was removed (GetDeviceRemovedReason's answer).
    Removed(u32),
}

/// The layers' life.
pub enum Life {
    /// The switch is off: nothing of the layers is installed.
    Off,
    /// On, nothing made yet: the first frame with a picture makes it.
    Waiting,
    /// Made (the render thread's) at its shape.
    Ready(ThreadBound<Made>, Frames),
    /// Stood down: every picture drawn as without layers.
    Lost(Lost),
}

static LIFE: Lock<Life> = Lock::new(Life::Off);

/// Patch 420's start with the switch on: the layers wait for the first frame.
pub fn start(thread: &Thread) {
    LIFE.with(thread, |life| {
        if let Life::Off = life {
            *life = Life::Waiting;
        }
    });
}

/// Whether a frame's world picture (the gun layer's, patch 425) was drawn
/// into the world layer of the set its screen image keeps it in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    Absent,
    /// Drawn before the first person's forward surfaces, the G-buffer's first
    /// person in it (step 1): the world behind its glass and marks.
    BehindGlass,
    /// Drawn before any of the first person (step 2's late first person):
    /// the world behind every first-person pixel.
    Whole,
}

/// What [`keep`] made of a frame: where its world picture holds the world
/// (the warp's row 2 w), and what the screen image's program answered to the
/// world picture (None when none was bound: none drawn, or the layers made at
/// this frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameKept {
    pub behind: Behind,
    pub world: Option<WorldBound>,
}

impl FrameKept {
    const NOTHING: FrameKept = FrameKept { behind: Behind::Nothing, world: None };
}

/// `screen.warp` (from patch 420's `on_screen`, its turn set): the frame's
/// picture and depth kept, the HUD layer cleared; made first, or made again
/// for another shape, or stood down. With its world picture `world` drawn
/// into the set's world layer, that layer bound as present.ps's
/// `t_srp_frame_world`: where the frame's world picture holds the world
/// (none for layers made at this frame, or a program without the name).
pub fn keep(thread: &Thread, screen: &Screen<'_>, depth: Option<SceneDepth>, record: Record, world: World) -> FrameKept {
    let Some(real) = device_context::real(thread) else {
        LIFE.with(thread, |life| {
            if let Life::Waiting | Life::Ready(..) = life {
                *life = Life::Lost(Lost::NoContext);
                said_lost(Lost::NoContext);
            }
        });
        return FrameKept::NOTHING;
    };
    let worlds = crate::frame_gun::worlds(thread);
    let sources = depth.ok_or(Unkept::NoDepth).and_then(|depth| Sources::at(screen, depth)).map(|s| s.with_worlds(worlds));
    LIFE.with(thread, |life| {
        let sources = match (&*life, sources) {
            (Life::Off | Life::Lost(_), _) => return FrameKept::NOTHING,
            (_, Err(why)) => {
                unkept(thread, why);
                return FrameKept::NOTHING;
            }
            (_, Ok(sources)) => sources,
        };
        if let Life::Ready(made, frames) = life
            && frames.unshown()
            && let Some(code) = made.get(thread).and_then(Made::removed)
        {
            *life = Life::Lost(Lost::Removed(code));
            said_lost(Lost::Removed(code));
            return FrameKept::NOTHING;
        }
        let shape = sources.shape();
        let fits = match life {
            Life::Ready(made, _) => made.get(thread).map(Made::shape) == Some(shape),
            _ => false,
        };
        if !fits {
            // the old layers go first: their video memory back before the new is asked
            let again = matches!(core::mem::replace(life, Life::Waiting), Life::Ready(..));
            *life = match Made::make(thread, shape) {
                Ok(made) => {
                    said_made(shape, again);
                    Life::Ready(ThreadBound::new(thread, made), Frames::NEW)
                }
                Err(refused) => {
                    said_lost(Lost::Refused(refused));
                    Life::Lost(Lost::Refused(refused))
                }
            };
        }
        let Life::Ready(made, frames) = life else { return FrameKept::NOTHING };
        let Some(made) = made.get(thread) else { return FrameKept::NOTHING };
        // the world picture was drawn into the layers there were before this frame's: none if they were made now
        let bound = match (world, fits, made.set(frames.upcoming().index()).world()) {
            (World::BehindGlass | World::Whole, true, Some(layer)) => Some(screen.bind_world(layer)),
            _ => None,
        };
        let behind = match (bound, world) {
            (Some(WorldBound::Taken), World::Whole) => Behind::Everything,
            (Some(WorldBound::Taken), _) => Behind::Glass,
            (Some(WorldBound::Undeclared | WorldBound::NoTexture) | None, _) => Behind::Nothing,
        };
        let (after, action) = frames.step(Event::ScreenImage(Record { behind, ..record }));
        *frames = after;
        if let Action::Keep { set, whiten } = action {
            made.keep(&real, set.index(), &sources);
            made.clear_hud(&real);
            if whiten {
                made.whiten(&real, set.index());
            }
        }
        FrameKept { behind, world: bound }
    })
}

/// `f` with the world layer of the set the next screen image keeps its frame
/// in (the gun layer's encode draws the frame's world picture into it), on
/// the render thread: None without layers, or without world layers.
pub fn with_upcoming_world<R>(thread: &Thread, f: impl FnOnce(&WorldLayer) -> R) -> Option<R> {
    ready(thread, |made, frames| made.set(frames.upcoming().index()).world().map(f)).flatten()
}

/// The ready layers and their frames, on the render thread; None otherwise.
fn ready<R>(thread: &Thread, f: impl FnOnce(&Made, &mut Frames) -> R) -> Option<R> {
    LIFE.with(thread, |life| match life {
        Life::Ready(made, frames) => made.get(thread).map(|made| f(made, frames)),
        Life::Off | Life::Waiting | Life::Lost(_) => None,
    })
}

/// `flash_ui.flush`: the interface into the HUD layer, or (no tail, or no
/// layers) Scaleform's stack[0] the back buffer, as the game has it.
pub fn on_interface(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(interface) = Interface::at(ctx) else { return Flow::Continue };
    let into_hud = ready(thread, |made, frames| {
        let (after, action) = frames.step(Event::Interface);
        *frames = after;
        if action == Action::Interface {
            interface.draw_into(made);
            interface.point_hal(HalTarget::Hud(made));
        }
        action == Action::Interface
    });
    if into_hud != Some(true) {
        interface.point_hal(HalTarget::BackBuffer);
    }
    Flow::Continue
}

/// `scaleform.blend_mode`: Multiply into the multiply layer, any other mode
/// back into the HUD layer.
pub fn on_blend_mode(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(mode) = Mode::at(ctx) else { return Flow::Continue };
    ready(thread, |made, frames| {
        let (after, action) = frames.step(Event::BlendMode(mode));
        *frames = after;
        let switch = match action {
            Action::ToMultiply(set) => (set, Switch::ToMultiply),
            Action::ToHud(set) => (set, Switch::ToHud),
            _ => return,
        };
        if let Some(real) = device_context::real(thread) {
            made.switch(&real, switch.0.index(), switch.1);
        }
    });
    Flow::Continue
}

/// `render.post_ui`: the post-interface draws into the HUD layer.
pub fn on_post_interface(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    ready(thread, |made, frames| {
        let (after, action) = frames.step(Event::PostInterface);
        *frames = after;
        if action == Action::PostInterface {
            post_interface(thread, made);
        }
    });
    Flow::Continue
}

/// `render.layers_over`: the layers laid over the back buffer, the HUD kept,
/// the backend's targets the back buffer's.
pub fn on_lay_over(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(over) = LayOver::at(ctx) else { return Flow::Continue };
    ready(thread, |made, frames| {
        let (after, action) = frames.step(Event::LayOver);
        *frames = after;
        let Action::LayOver { set, multiply } = action else { return };
        if let Some(real) = device_context::real(thread) {
            made.lay_over(&real, &over, multiply.then_some(set.index()));
            made.keep_hud(&real, set.index());
        }
        over.targets_back();
    });
    Flow::Continue
}

/// `renderer.present_kept` (from patch 420's `on_presented`): the frame's set
/// published.
pub fn presented(thread: &Thread) {
    ready(thread, |_, frames| *frames = frames.step(Event::Presented).0);
}

/// The newest frame whose Present returned, its layers and its record.
pub struct Published<'a> {
    made: &'a Made,
    set: &'a Set,
    kept: Kept,
}

impl<'a> Published<'a> {
    /// Everything the layers are (their shape, their draw): what a picture
    /// lays them over with ([`Made::lay`]).
    pub fn made(&self) -> &'a Made {
        self.made
    }

    /// The frame's picture before the warp (rt 52's copy).
    pub fn picture(&self) -> Child<'a, ShaderResourceView> {
        self.set.picture()
    }

    /// The scene's depth (R24 view: the first person below 0.12).
    pub fn depth(&self) -> Child<'a, ShaderResourceView> {
        self.set.depth()
    }

    /// The HUD and the post-interface draws, premultiplied.
    pub fn hud(&self) -> Child<'a, ShaderResourceView> {
        self.set.hud()
    }

    /// The multiply layer, to lay under the HUD; None when nothing multiplied.
    pub fn multiply(&self) -> Option<Child<'a, ShaderResourceView>> {
        self.kept.multiply.then(|| self.set.multiply())
    }

    /// The frame's world picture (its set's world layer, the gun layer's),
    /// for present.ps's `t_srp_frame_world`: None where it holds no world
    /// (`Record::behind`).
    pub fn world(&self) -> Option<Child<'a, ShaderResourceView>> {
        match self.kept.record.behind {
            Behind::Nothing => None,
            Behind::Glass | Behind::Everything => self.set.world().and_then(WorldLayer::shader_view),
        }
    }

    pub fn record(&self) -> Record {
        self.kept.record
    }
}

/// `f` with the newest published frame (None before the first, after the
/// layers were made again or stood down, and off the render thread), borrowed
/// for its length: no frame is built in its set until the next one is
/// published, which needs the render thread to leave `f` first.
pub fn with_published<R>(thread: &Thread, f: impl FnOnce(Option<Published<'_>>) -> R) -> R {
    LIFE.with(thread, |life| {
        let published = match life {
            Life::Ready(made, frames) => made.get(thread).zip(frames.published())
                .map(|(made, kept)| Published { made, set: made.set(kept.set.index()), kept }),
            Life::Off | Life::Waiting | Life::Lost(_) => None,
        };
        f(published)
    })
}

/// Where the frame is: between frames, or in the game's frame tail (None
/// without layers).
pub fn moment(thread: &Thread) -> Option<Moment> {
    ready(thread, |_, frames| frames.moment())
}

/// The record of the frame whose Present is under way (laid over, kept, not
/// yet published); None outside that, or without layers.
pub fn presenting(thread: &Thread) -> Option<Record> {
    ready(thread, |_, frames| frames.presenting()).flatten()
}

fn said_made(shape: Shape, again: bool) {
    let (hud, picture, depth) = (shape.hud(), shape.picture(), shape.depth());
    let mib = shape.bytes().map_or(0, |bytes| (bytes >> 20) as u32);
    line(&[Text(if again { "frame layers: made again: the HUD " } else { "frame layers: ready: the HUD " }),
           Dec(hud.width), Text("x"), Dec(hud.height), Text(", the picture "), Dec(picture.width), Text("x"),
           Dec(picture.height), Text(", the depth "), Dec(depth.width), Text("x"), Dec(depth.height),
           Text("; "), Dec(shape.textures()), Text(" textures, "), Dec(mib), Text(" MiB of video memory")]);
}

fn said_lost(lost: Lost) {
    let head = Text("frame layers: stood down, every picture drawn as without them: ");
    match lost {
        Lost::NoContext => line(&[head, Text("the device's context is not ours")]),
        Lost::Removed(code) => line(&[head, Text("the device removed, "), Hex(code)]),
        Lost::Refused(Refused::NoDevice) => line(&[head, Text("no device")]),
        Lost::Refused(Refused::Call(object, code)) => {
            line(&[head, Text("the device made no "), Text(object_name(object)), Text(", "), Hex(code)])
        }
    }
}

pub(crate) fn object_name(object: crate::vostok::frame_layers::Object) -> &'static str {
    use crate::vostok::frame_layers::Object::*;
    match object {
        Texture => "texture",
        ShaderView => "shader view",
        TargetView => "render-target view",
        VertexShader => "vertex shader",
        PixelShader => "pixel shader",
        BlendState => "blend state",
        RasterizerState => "rasterizer state",
        DepthStencilState => "depth-stencil state",
    }
}

/// Whether a frame not kept has been said.
static UNKEPT_SAID: GameCell<bool> = GameCell::new(false);

/// A frame whose picture is not kept is drawn as without layers; said once a run.
fn unkept(thread: &Thread, why: Unkept) {
    if UNKEPT_SAID.get(thread) {
        return;
    }
    UNKEPT_SAID.set(thread, true);
    let why = match why {
        Unkept::NoPicture => "the screen image draws no texture",
        Unkept::NoDepth => "the scene has no depth texture",
        Unkept::NoOutput => "no render output",
        Unkept::Unusual => "a source of several samples or layers",
    };
    line(&[Text("frame layers: a frame drawn as without them ("), Text(why), Text("); said once")]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(n: u32) -> Record {
        Record { frame: Some(Frame(n)), view: None, showing: Showing::Unturned, crop: Crop::Whole, behind: Behind::Nothing }
    }

    /// The set a frame's world layer is drawn into before its screen image
    /// is the one that screen image keeps it in, and never the published one.
    #[test]
    fn the_upcoming_set_is_the_screen_images_and_never_the_published() {
        use Event::*;
        let mut frames = Frames::NEW;
        for (n, events) in [(1, &[ScreenImage(record(1)), Interface, LayOver, Presented][..]),
                            (2, &[ScreenImage(record(2)), LayOver][..]),
                            (3, &[ScreenImage(record(3)), LayOver, Presented][..])] {
            let upcoming = frames.upcoming();
            assert_ne!(Some(upcoming), frames.published().map(|kept| kept.set()), "frame {n}");
            let (after, action) = frames.step(events[0]);
            let Action::Keep { set, .. } = action else { panic!("frame {n}: {action:?}") };
            assert_eq!(set, upcoming, "frame {n}");
            frames = run(after, &events[1..]).0;
        }
        // frame 2's Present never returned: frame 3 was built in its set again
        assert_eq!(frames.published().map(|kept| kept.set()), Some(SetId::Second));
    }

    /// Where the world picture holds the world goes into the warp's row 2 w,
    /// and nothing else of the rows changes.
    #[test]
    fn behind_is_the_rows_last_word() {
        let rows = [1.0, 0.0, 0.0, 312.0, 0.0, 1.0, 0.0, 192.0, 0.0, 0.0, 1.0, 0.0];
        assert_eq!(Behind::Nothing.in_rows(rows), rows);
        let glass = Behind::Glass.in_rows(rows);
        assert_eq!((glass[..11].to_vec(), glass[11]), (rows[..11].to_vec(), 1.0));
    }

    fn run(frames: Frames, events: &[Event]) -> (Frames, [Action; 8]) {
        let mut actions = [Action::Nothing; 8];
        let mut frames = frames;
        for (event, action) in events.iter().zip(actions.iter_mut()) {
            (frames, *action) = frames.step(*event);
        }
        (frames, actions)
    }

    /// A frame's whole tail: kept, the interface, a multiply and back, the
    /// post-interface draws, laid over with its multiply, published.
    #[test]
    fn a_frame_is_kept_laid_over_and_published() {
        use Event::*;
        let (frames, actions) = run(Frames::NEW, &[ScreenImage(record(1)), Interface, BlendMode(Mode::Multiply),
                                                   BlendMode(Mode::Other), PostInterface, LayOver, Presented]);
        assert_eq!(actions[..7], [
            Action::Keep { set: SetId::First, whiten: true },
            Action::Interface,
            Action::ToMultiply(SetId::First),
            Action::ToHud(SetId::First),
            Action::PostInterface,
            Action::LayOver { set: SetId::First, multiply: true },
            Action::Nothing,
        ]);
        let published = frames.published().unwrap();
        assert_eq!((published.set(), published.record(), published.multiplies()), (SetId::First, record(1), true));
        assert_eq!(frames.moment(), Moment::BetweenFrames);
    }

    /// The next frame is built in the other set while the first stays
    /// published; the one after reuses the first, whitened only if it
    /// multiplied.
    #[test]
    fn the_sets_alternate_and_a_published_one_is_never_written() {
        use Event::*;
        let tail = |n| [ScreenImage(record(n)), Interface, PostInterface, LayOver, Presented];
        let (one, _) = run(Frames::NEW, &tail(1));
        let (two, actions) = run(one, &tail(2)[..4]);
        assert_eq!(actions[0], Action::Keep { set: SetId::Second, whiten: true });
        assert_eq!(two.published().unwrap().set(), SetId::First, "the first stays published through the second's tail");
        assert_eq!(two.moment(), Moment::InTail);
        let (two, _) = run(two, &[Presented]);
        assert_eq!(two.published().unwrap().set(), SetId::Second);
        let (_, actions) = run(two, &tail(3));
        assert_eq!(actions[0], Action::Keep { set: SetId::First, whiten: false }, "no multiply drew on it");
        assert_eq!(actions[3], Action::LayOver { set: SetId::First, multiply: false });
    }

    /// A Present that never returned leaves its frame unpublished: the next
    /// screen image builds it again in the same set.
    #[test]
    fn a_frame_never_shown_is_built_again_in_its_set() {
        use Event::*;
        let (frames, _) = run(Frames::NEW, &[ScreenImage(record(1)), Interface, PostInterface, LayOver]);
        assert!(frames.unshown());
        let (frames, actions) = run(frames, &[ScreenImage(record(2))]);
        assert_eq!(actions[0], Action::Keep { set: SetId::First, whiten: false });
        assert_eq!(frames.published(), None);
    }

    /// A frame with no screen image (no tail) draws its interface into the
    /// back buffer, and its other sites do nothing.
    #[test]
    fn without_a_tail_everything_is_drawn_as_without_layers() {
        use Event::*;
        let (frames, actions) =
            run(Frames::NEW, &[Interface, BlendMode(Mode::Multiply), PostInterface, LayOver, Presented]);
        assert_eq!(actions[..5], [Action::InterfaceAsDrawn, Action::Nothing, Action::Nothing, Action::Nothing,
                                  Action::Nothing]);
        assert_eq!(frames, Frames::NEW);
    }

    /// Blend modes outside Scaleform's drawing switch nothing, and a
    /// non-multiply mode switches back only after a multiply.
    #[test]
    fn only_a_multiply_inside_the_interface_switches() {
        use Event::*;
        let (_, actions) = run(Frames::NEW, &[ScreenImage(record(1)), BlendMode(Mode::Multiply), Interface,
                                              BlendMode(Mode::Other), BlendMode(Mode::Multiply),
                                              BlendMode(Mode::Multiply), PostInterface, BlendMode(Mode::Multiply)]);
        assert_eq!(actions[1], Action::Nothing, "before render_flash_ui");
        assert_eq!(actions[3], Action::Nothing, "a normal mode on the HUD layer");
        assert_eq!(actions[4], Action::ToMultiply(SetId::First));
        assert_eq!(actions[5], Action::ToMultiply(SetId::First), "asked again: a filter may have bound stack[0]");
        assert_eq!(actions[7], Action::Nothing, "after the interface");
    }
}
