//! Patch 447. See-through glass as a second deferred layer
//! (docs/notes/glass-layer.md). No simulation state.
//!
//! The frame's G-buffer pass drops the see-through texels of one-layer
//! materials (pack glass-layer) and this patch notes the surfaces that have
//! them. After the water, when any is in view, it draws those texels into the
//! G-buffer and executes the lighting stages a second time. What the frame
//! draws after the water is then drawn in two parts, split at the panes: what
//! is behind them onto the room, the lit glass over that by its opacity, and
//! what is before them over the glass. With none, nothing runs.
//!
//! The second run is kept to the glass: the stages' own stencil tests keep
//! their draws to glass pixels, the engine's scissor keeps what has no such
//! test to the rectangle of the screen that can show glass, and a lamp whose
//! volume touches no sheet is left out of the run. None of the three changes
//! a pixel the run is for.
#![forbid(unsafe_code)]

use crate::vostok::console::Fault;
use crate::vostok::glass_layer::{self as stage, Replaced};
use crate::vostok::glass_layer_gate_Run as RUN;
use crate::vostok::{
    Context, Flow, GateState, GlassLayerOnGodRaysExit, GlassLayerOnLightExit, GlassLayerOnRainAdvanceExit,
    GlassLayerOnRainMapExit, GlassLayerOnResolveExit, NoExit, Thread,
};

/// The slot whose end starts a frame's surfaces: the sun's shadow maps, before the G-buffer.
const FIRST: usize = 0;
/// The slot the layer run follows: the water, the last thing drawn that the glass covers.
const WATER: usize = 14;
/// The slots that draw after it: the forward surfaces (with the emission, the
/// lenses and the first person's), their lights and the lit particles, the
/// rain, the particles under the distortion; the distortion's apply; the
/// particles over it and the lit ones' resolve; the fog volumes. Slot 22
/// draws the first person alone, before every pane.
const FORWARD: usize = 15;
const LIGHTS: usize = 16;
const RAIN: usize = 17;
const PARTICLES: usize = 18;
const DISTORTION: usize = 19;
const FOG: usize = 21;

/// Scene pixels drawn around the glass's own. A glass pixel reads its
/// neighbours' half- and quarter-size results (the AO's upsample, the god
/// rays'): a few pixels each way. Past this margin nothing the run draws is
/// read by a glass pixel.
const PAD: f32 = 32.0;
/// The rectangle's sides fall on multiples of this, so that a quarter-size
/// target has it in whole texels.
const GRID: i32 = 4;

/// Pixels of a target: left and top inside, right and bottom outside (a
/// D3D11_RECT).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    const EMPTY: Rect = Rect { left: 0, top: 0, right: 0, bottom: 0 };

    fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// The texels of a target `halvings` times smaller that hold any of it.
    fn halved(self, halvings: u32) -> Rect {
        let up = (1 << halvings) - 1;
        Rect {
            left: self.left >> halvings,
            top: self.top >> halvings,
            right: (self.right + up) >> halvings,
            bottom: (self.bottom + up) >> halvings,
        }
    }

    /// A viewport's own rectangle, as backend::set_viewports makes it (0x11C13B).
    pub fn of_viewport(viewport: &[f32; 6]) -> Rect {
        let [x, y, width, height, _, _] = *viewport;
        Rect { left: x as i32, top: y as i32, right: (x + width) as i32, bottom: (y + height) as i32 }
    }
}

/// The part of a scene of `width` by `height` pixels that can show glass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub rect: Rect,
    width: u32,
    height: u32,
}

impl Region {
    pub const EMPTY: Region = Region { rect: Rect::EMPTY, width: 0, height: 0 };

    pub fn is_empty(&self) -> bool {
        self.rect.is_empty()
    }

    /// What a view shows of a world box (min x, y, z, max x, y, z), with the
    /// margin. `view_projection` takes a row vector to clip space; a box with
    /// a corner not in front of the eye can be anywhere on the screen.
    pub fn of_box(view_projection: &[f32; 16], bounds: &[f32; 6], width: u32, height: u32) -> Region {
        let (w, h) = (width as f32, height as f32);
        let m = view_projection;
        let (mut left, mut top, mut right, mut bottom) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for corner in 0..8 {
            let x = bounds[if corner & 1 == 0 { 0 } else { 3 }];
            let y = bounds[if corner & 2 == 0 { 1 } else { 4 }];
            let z = bounds[if corner & 4 == 0 { 2 } else { 5 }];
            let clip_w = x * m[3] + y * m[7] + z * m[11] + m[15];
            let px = ((x * m[0] + y * m[4] + z * m[8] + m[12]) / clip_w * 0.5 + 0.5) * w;
            let py = (0.5 - (x * m[1] + y * m[5] + z * m[9] + m[13]) / clip_w * 0.5) * h;
            // Not `clip_w <= 0`: a NaN is the whole view too.
            if !(clip_w > 0.0 && px.is_finite() && py.is_finite()) {
                return Region { rect: Rect { left: 0, top: 0, right: width as i32, bottom: height as i32 }, width, height };
            }
            (left, top, right, bottom) = (left.min(px), top.min(py), right.max(px), bottom.max(py));
        }
        if right < 0.0 || left > w || bottom < 0.0 || top > h {
            return Region { width, height, ..Region::EMPTY };
        }
        // Clamped into the scene first: the casts then round down.
        let low = |v: f32, most: f32| ((v - PAD).clamp(0.0, most) as i32) / GRID * GRID;
        let high = |v: f32, most: u32| ((((v + PAD).clamp(0.0, most as f32) as i32) / GRID + 1) * GRID).min(most as i32);
        Region { rect: Rect { left: low(left, w), top: low(top, h), right: high(right, width), bottom: high(bottom, height) }, width, height }
    }

    /// Both, of one scene.
    pub fn with(self, other: Region) -> Region {
        match (self.is_empty(), other.is_empty()) {
            (true, _) => other,
            (_, true) => self,
            _ => Region {
                rect: Rect {
                    left: self.rect.left.min(other.rect.left),
                    top: self.rect.top.min(other.rect.top),
                    right: self.rect.right.max(other.rect.right),
                    bottom: self.rect.bottom.max(other.rect.bottom),
                },
                ..other
            },
        }
    }

    /// In a target `halvings` times smaller than the scene.
    pub fn halved(&self, halvings: u32) -> Rect {
        self.rect.halved(halvings)
    }

    /// For a viewport that is the whole scene or a whole half or quarter of
    /// it: the region in that target's texels. Any other viewport is not the
    /// scene's (a shadow map, a cube face).
    pub fn in_halving(&self, viewport: &[f32; 6]) -> Option<Rect> {
        let [x, y, width, height, _, _] = *viewport;
        (0..=2)
            .find(|&halvings| {
                let size = |pixels: u32| (pixels >> halvings).max(1) as f32;
                x == 0.0 && y == 0.0 && width == size(self.width) && height == size(self.height)
            })
            .map(|halvings| self.rect.halved(halvings))
    }

    /// The rectangle a viewport draws under in the run.
    pub fn in_viewport(&self, viewport: &[f32; 6]) -> Rect {
        self.in_halving(viewport).unwrap_or_else(|| Rect::of_viewport(viewport))
    }
}

/// A ball in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ball {
    pub centre: [f32; 3],
    pub radius: f32,
}

impl Ball {
    pub fn touches(&self, other: &Ball) -> bool {
        let [x, y, z] = [0, 1, 2].map(|axis| self.centre[axis] - other.centre[axis]);
        let reach = self.radius + other.radius;
        x * x + y * y + z * z <= reach * reach
    }
}

/// A light as the lights' stage reads it for its volume (light::xform_calc
/// 0x1CAFB0): its kind (the low bits of light+35Ch) and what the kind uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    pub kind: u32,
    pub position: [f32; 3],
    pub range: f32,
    /// A spot's full outer angle, radians.
    pub penumbra: f32,
    pub extents: [f32; 3],
}

impl Volume {
    /// A ball that holds everything the lights' stage draws of the light, so
    /// that a sheet it does not touch gets nothing from it. None where the
    /// volume is not known that well (the capsule's and the plane spot's
    /// formulas were not read; an angle or a number out of range): such a
    /// light is never left out.
    ///
    /// The volumes (renderer-026g.md 4): a point's sphere of range x 1.05; a
    /// sphere light's of (range + extent) x 1.05; a box of range + extent a
    /// side; a spot's pyramid, range long and range x tan(angle / 2) to each
    /// side at its end; and for one that casts shadows six pyramids that make
    /// the cube of the range (at least 0.1) around it.
    pub fn reach(&self) -> Option<Ball> {
        const SQRT3: f32 = 1.732_051;
        const PI: f32 = core::f32::consts::PI;
        let cube = SQRT3 * self.range.max(0.1);
        let radius = match self.kind {
            0 => (self.range * 1.05).max(cube),
            5 => ((self.range + self.extents[0]) * 1.05).max(cube),
            // A box's corner is no farther than sqrt 3 times its longest half side.
            2 => (SQRT3 * self.extents.iter().fold(self.range, |most, extent| most.max(self.range + extent))).max(cube),
            1 => {
                let half = self.penumbra * 0.5;
                // tan x < pi^2 x / (pi^2 - 4 x^2) on (0, pi/2) (Becker and
                // Stark), and sqrt(1 + 2 t^2) <= 1 + sqrt 2 t. The side is
                // taken as at least the range: the function the exe scales
                // it by (0x8357C1) was taken for the tangent, not read.
                let side = (PI * PI * half / (PI * PI - 4.0 * half * half)).max(1.0);
                if !(half > 0.0 && half < 1.5) {
                    return None;
                }
                self.range * (1.0 + core::f32::consts::SQRT_2 * side)
            }
            _ => return None,
        };
        // 2 % and a centimetre over the float arithmetic above.
        let radius = radius * 1.02 + 0.01;
        (radius.is_finite() && self.position.iter().all(|at| at.is_finite())).then_some(Ball { centre: self.position, radius })
    }
}

/// A pass's blend of the scene target, as a D3D11_BLEND_DESC has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blend {
    pub enabled: bool,
    pub source: u32,
    pub destination: u32,
    pub operation: u32,
}

impl Blend {
    pub const NONE: Blend = Blend { enabled: false, source: 0, destination: 0, operation: 0 };
}

/// What a decal does to the opacity of the glass it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decal {
    /// Covers the glass by its alpha: a + (1 - a) x opacity (the game adds the two).
    Covers,
    /// Darkens or brightens it: the glass stays as see-through as it was.
    Tints,
    /// A blend this build does not know: it is not drawn on the glass, and the console says so.
    Unknown,
}

static UNKNOWN_DECAL: Fault = Fault::new(c"glass: a decal has a blend this build does not know; it is not drawn on glass");

impl Decal {
    /// None for a pass that does not blend.
    ///
    /// The blends of the decals' stage and of the materials drawn into the
    /// albedo (`draw_to_gbuffer`, their blend_mode 2 and 3) are all there
    /// are; the opacity another leaves is not known.
    pub fn of(blend: &Blend) -> Option<Decal> {
        match (blend.enabled, blend.source, blend.destination, blend.operation) {
            (false, ..) => None,
            (true, 5, 6, 1) => Some(Decal::Covers),
            (true, 1, 3, 1) | (true, 5, 2, 1) => Some(Decal::Tints),
            _ => Some(Decal::Unknown),
        }
    }
}

/// What of a later draw is kept, by where a fragment is: its pixel's pane
/// behind it, before it, or no pane at its pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub in_front: bool,
    pub behind: bool,
    pub uncovered: bool,
}

/// The four parts of what the frame draws after the water, in their order.
///
/// A fragment is drawn in one of the first and third, and a picture's pass
/// (the lit particles' resolve, the distortion, the fog) once at each pixel
/// for each side of its pane, so a part never depends on how a draw blends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Onto the room: the surfaces and particles behind the panes, and all
    /// of them where there is no pane; the same of the distortion's offsets.
    RoomDraws,
    /// The rest of what is behind the panes, at their pixels alone.
    RoomPicture,
    /// Over the laid glass, at its pixels alone: what is before it.
    OverDraws,
    /// The distortion before the panes, then the rest of the frame, whole
    /// where there is no pane.
    OverPicture,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::RoomDraws, Part::RoomPicture, Part::OverDraws, Part::OverPicture];

    pub const fn rule(self) -> Rule {
        let (in_front, behind, uncovered) = match self {
            Part::RoomDraws => (false, true, true),
            Part::RoomPicture => (false, true, false),
            Part::OverDraws => (true, false, false),
            Part::OverPicture => (true, false, true),
        };
        Rule { in_front, behind, uncovered }
    }

    /// The first person's draws have a depth of their own and are before
    /// every pane, whatever that depth.
    pub const fn first_person(self) -> Rule {
        let rule = self.rule();
        Rule { behind: rule.in_front, ..rule }
    }

    /// The rule of the particles lit at the scene's size. None: they are lit
    /// at half size, all of them, for the pixels without a pane.
    pub const fn lit(self) -> Option<Rule> {
        match self {
            Part::RoomDraws => None,
            Part::RoomPicture | Part::OverDraws | Part::OverPicture => Some(self.rule()),
        }
    }
}

/// What of a frame is being drawn: the frame, or a step of the layer's run
/// over a part of the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Run {
    /// The frame without see-through glass.
    Opaque,
    /// The albedo's alpha made 1, what is not glass has.
    Slate(Region),
    /// The glass's sheets drawn for the view depth of the nearest.
    Nearest(Region),
    /// The nearest sheet's see-through texels drawn into the G-buffer.
    Sheets(Region),
    /// The decals again, over the glass.
    Decals(Region),
    /// The lighting stages again, over the glass.
    Light(Region),
    /// The lit glass blended over the room with all that is behind the glass.
    Lay(Region),
    /// A part of what the frame draws after the water.
    Later(Part, Region),
}

impl Run {
    /// The part of the scene a step draws in, where that is not all of it.
    fn region(self) -> Option<Region> {
        match self {
            Run::Opaque | Run::Later(Part::RoomDraws | Part::OverPicture, _) => None,
            Run::Slate(region)
            | Run::Nearest(region)
            | Run::Sheets(region)
            | Run::Decals(region)
            | Run::Light(region)
            | Run::Lay(region)
            | Run::Later(Part::RoomPicture | Part::OverDraws, region) => Some(region),
        }
    }
}

/// Whether the lighting stages are being run over the glass (patch 446 asks: the frame's movers are listed
/// already).
pub(crate) fn lighting(thread: &Thread) -> bool {
    matches!(RUN.read(thread), Run::Light(_))
}

/// Whether what is behind the panes is being drawn, at their pixels alone
/// (patch 590 asks: each of those walks its own ray).
pub(crate) fn behind_panes(thread: &Thread) -> bool {
    matches!(RUN.read(thread), Run::Later(Part::RoomPicture, _))
}

/// The hooks that act in the layer's run alone are passed over in the
/// frame's own draws by their entries (the scissor, the lamps' walk, the
/// passes' states).
impl GateState for Run {
    const INACTIVE: Self = Run::Opaque;
}

/// What the end of a slot asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Nothing,
    /// A frame's stages begin: no surface is noted yet.
    Forget,
    /// The layer run and what is behind it, then the frame goes on over the
    /// laid glass.
    Layer(Region),
    /// The next stage is one of the draws before the glass.
    Before(Region, Next),
    /// The draws are done: the distortion before the glass.
    Distort(Region),
    /// It is applied: the particles and the fog are next.
    Rest,
    /// The glass is no longer read.
    Lift,
}

/// Which stage of the draws before the glass is next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    /// The lights', which lights the particles at the scene's size.
    Lights,
    /// The one after it: the half-size target is the frame's again.
    AfterLights,
    Particles,
}

/// `seen` is where the one-layer surfaces the frame's G-buffer pass drew can show.
fn step(run: Run, slot: usize, seen: Option<Region>) -> Step {
    match (slot, run, seen) {
        (FIRST, ..) => Step::Forget,
        (WATER, Run::Opaque, Some(region)) => Step::Layer(region),
        (FORWARD, Run::Later(Part::OverDraws, region), _) => Step::Before(region, Next::Lights),
        (LIGHTS, Run::Later(Part::OverDraws, region), _) => Step::Before(region, Next::AfterLights),
        (RAIN, Run::Later(Part::OverDraws, region), _) => Step::Before(region, Next::Particles),
        (PARTICLES, Run::Later(Part::OverDraws, region), _) => Step::Distort(region),
        (DISTORTION, Run::Later(Part::OverPicture, _), _) => Step::Rest,
        (FOG, Run::Later(Part::OverPicture, _), _) => Step::Lift,
        _ => Step::Nothing,
    }
}

pub fn on_stage_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    match step(RUN.read(thread), stage::slot_done(ctx), stage::seen(thread)) {
        Step::Nothing => {}
        Step::Forget => {
            RUN.transition(thread, |_| (Run::Opaque, ()));
            stage::lift(thread);
            stage::open(thread);
        }
        Step::Lift => {
            RUN.transition(thread, |_| (Run::Opaque, ()));
            stage::lift(thread);
        }
        Step::Layer(region) => {
            // The draws and stages re-enter this patch's hooks, which ask
            // what is running: the state is set before each step, never held.
            let Some(pass) = stage::Pass::begin(ctx, region) else {
                // The frame goes on as one without panes.
                stage::forget(thread);
                return Flow::Continue;
            };
            RUN.transition(thread, |_| (Run::Slate(region), ()));
            pass.slate();
            RUN.transition(thread, |_| (Run::Nearest(region), ()));
            pass.nearest(ctx);
            RUN.transition(thread, |_| (Run::Sheets(region), ()));
            pass.sheets(ctx, || crate::baked_ao::record_panes(ctx));
            RUN.transition(thread, |_| (Run::Decals(region), ()));
            pass.decals(ctx);
            RUN.transition(thread, |_| (Run::Light(region), ()));
            pass.light();
            pass.glass();
            RUN.transition(thread, |_| (Run::Later(Part::RoomDraws, region), ()));
            pass.room_draws(ctx);
            RUN.transition(thread, |_| (Run::Later(Part::RoomPicture, region), ()));
            pass.room_picture(ctx, || crate::fog_volumes::before_particles(ctx));
            RUN.transition(thread, |_| (Run::Lay(region), ()));
            pass.lay();
            RUN.transition(thread, |_| (Run::Later(Part::OverDraws, region), ()));
            pass.finish(ctx);
            stage::forget(thread);
        }
        Step::Before(region, next) => {
            match next {
                Next::Lights => stage::lend(ctx),
                Next::AfterLights => stage::take_back(thread),
                Next::Particles => {}
            }
            stage::keep_to(ctx, Some(&region));
        }
        Step::Distort(region) => {
            RUN.transition(thread, |_| (Run::Later(Part::OverPicture, region), ()));
            stage::keep_to(ctx, None);
            stage::distort(ctx);
        }
        Step::Rest => stage::rest(thread),
    }
    Flow::Continue
}

/// `gbuffer.executed`: what draws the G-buffer's surfaces after it draws no
/// new sheet.
pub fn on_gbuffer_executed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::close_list(ctx.thread());
    Flow::Continue
}

pub fn on_surface(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if RUN.read(ctx.thread()) == Run::Opaque {
        stage::collect(ctx);
    }
    Flow::Continue
}

/// The AO's own fill sets no viewport: it gets the region in its half-size
/// target's texels here.
pub fn on_ao_fill(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(region) = RUN.read(ctx.thread()).region() {
        stage::scissor_now(region.halved(1));
    }
    Flow::Continue
}

/// And the scene's own again after it.
pub fn on_ao_filled(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(region) = RUN.read(ctx.thread()).region() {
        stage::scissor_now(region.rect);
    }
    Flow::Continue
}

/// Every other pass without a stencil test draws under the rectangle its
/// viewport sets. In the later draws a viewport tells the first person's
/// from the world's.
pub fn on_scissor(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let run = RUN.read(ctx.thread());
    if let Run::Later(..) = run {
        stage::foreground(ctx);
    }
    if let Some(region) = run.region() {
        stage::confine(ctx, &region);
    }
    Flow::Continue
}

/// The run's own draws go through the engine's passes with one state of each
/// replaced: the albedo's alpha written alone, the least view depth kept,
/// the last fragment kept, a decal's opacity over the glass's, the lit glass
/// over the room.
pub fn on_states(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match RUN.read(ctx.thread()) {
        Run::Slate(_) => stage::show(ctx, Replaced::Alpha),
        Run::Nearest(_) => stage::show(ctx, Replaced::Least),
        Run::Sheets(_) => stage::show(ctx, Replaced::Depth),
        Run::Decals(_) => {
            if let Some(decal) = Decal::of(&stage::blend(ctx)) {
                if decal == Decal::Unknown {
                    UNKNOWN_DECAL.tell(ctx.thread());
                }
                stage::show(ctx, Replaced::Decal(decal));
            }
        }
        Run::Lay(_) => stage::show(ctx, Replaced::Lay),
        Run::Opaque | Run::Light(_) | Run::Later(..) => {}
    }
    Flow::Continue
}

/// A lamp that reaches no sheet lights no glass texel: the run leaves its
/// mask, its shadow maps and its draws out.
pub fn on_light(ctx: &mut Context<'_>) -> Flow<GlassLayerOnLightExit> {
    let thread = ctx.thread();
    match RUN.read(thread) {
        Run::Light(_) if !stage::lights(thread, &stage::light(ctx)) => Flow::Exit(GlassLayerOnLightExit::Skipped),
        _ => Flow::Continue,
    }
}

/// A light waiting for its first draw stays so until the frame's last walk
/// of the lights: both layers then meet it the same way.
pub fn on_first_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    match (RUN.read(thread), stage::seen(thread)) {
        (Run::Opaque, Some(_)) => Flow::Skip,
        _ => Flow::Continue,
    }
}

/// The rain's phase advances once a frame.
pub fn on_rain_advance(ctx: &mut Context<'_>) -> Flow<GlassLayerOnRainAdvanceExit> {
    match RUN.read(ctx.thread()).region() {
        None => Flow::Continue,
        Some(_) => Flow::Exit(GlassLayerOnRainAdvanceExit::Kept),
    }
}

/// And its shadow map is drawn once.
pub fn on_rain_map(ctx: &mut Context<'_>) -> Flow<GlassLayerOnRainMapExit> {
    match RUN.read(ctx.thread()).region() {
        None => Flow::Continue,
        Some(_) => {
            stage::rain_matrix(ctx);
            Flow::Exit(GlassLayerOnRainMapExit::Kept)
        }
    }
}

/// The god rays are the frame's, worked out without the glass (a pane does
/// not stop the sun): the run's fog stage puts those on the glass, as it
/// puts them on any surface, and makes none of its own.
pub fn on_god_rays(ctx: &mut Context<'_>) -> Flow<GlassLayerOnGodRaysExit> {
    match RUN.read(ctx.thread()).region() {
        None => Flow::Continue,
        Some(_) => Flow::Exit(GlassLayerOnGodRaysExit::Kept),
    }
}

/// No G-buffer row holds a stipple: the resolve has nothing to do.
pub fn on_resolve(ctx: &mut Context<'_>) -> Flow<GlassLayerOnResolveExit> {
    stage::frame_to_generic1(ctx);
    Flow::Exit(GlassLayerOnResolveExit::Copied)
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::close(ctx.thread());
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A view down -z from the origin, 90 degrees, onto 1920 x 1080.
    const VIEW: [f32; 16] = [0.5625, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0, 0.0, -0.1, 0.0];

    #[test]
    fn the_layer_runs_after_the_water_when_glass_is_in_view() {
        let region = Region::of_box(&VIEW, &[-1.0, -1.0, -11.0, 1.0, 1.0, -10.0], 1920, 1080);
        assert_eq!(step(Run::Opaque, WATER, Some(region)), Step::Layer(region));
        assert_eq!(step(Run::Opaque, WATER, None), Step::Nothing);
        assert_eq!(step(Run::Opaque, 13, Some(region)), Step::Nothing);
        assert_eq!(step(Run::Opaque, FOG, None), Step::Nothing);
        // A frame that did not come to its end leaves nothing to the next.
        assert_eq!(step(Run::Later(Part::OverDraws, region), FIRST, Some(region)), Step::Forget);
        let over = [FORWARD, LIGHTS, RAIN, PARTICLES].map(|slot| step(Run::Later(Part::OverDraws, region), slot, None));
        assert_eq!(over, [Step::Before(region, Next::Lights), Step::Before(region, Next::AfterLights),
                          Step::Before(region, Next::Particles), Step::Distort(region)]);
        let rest = [DISTORTION, 20, FOG].map(|slot| step(Run::Later(Part::OverPicture, region), slot, None));
        assert_eq!(rest, [Step::Rest, Step::Nothing, Step::Lift]);
    }

    /// A surface's or particle's fragment is drawn in one of the two parts
    /// that draw them, a picture's pass once for each side it has.
    #[test]
    fn the_parts_draw_everything_once() {
        let places = [|rule: Rule| rule.in_front, |rule: Rule| rule.behind, |rule: Rule| rule.uncovered];
        for (first, second) in [(Part::RoomDraws, Part::OverDraws), (Part::RoomPicture, Part::OverPicture)] {
            for kept in places {
                assert!(kept(first.rule()) != kept(second.rule()));
                assert!(kept(first.first_person()) != kept(second.first_person()));
            }
        }
    }

    #[test]
    fn a_decal_is_told_by_its_blend() {
        let blend = |enabled, source, destination, operation| Blend { enabled, source, destination, operation };
        assert_eq!(Decal::of(&blend(false, 2, 1, 1)), None);
        assert_eq!(Decal::of(&blend(true, 5, 6, 1)), Some(Decal::Covers));
        assert_eq!(Decal::of(&blend(true, 1, 3, 1)), Some(Decal::Tints));
        assert_eq!(Decal::of(&blend(true, 2, 2, 1)), Some(Decal::Unknown));
        assert_eq!(Decal::of(&blend(true, 5, 2, 1)), Some(Decal::Tints));
    }

    #[test]
    fn a_box_ahead_is_its_corners_with_the_margin() {
        // 10 m ahead, 2 m across: 0.1 of the half width each way, 54 pixels
        // of 540 each way of the centre, the nearer face.
        let region = Region::of_box(&VIEW, &[-1.0, -1.0, -11.0, 1.0, 1.0, -10.0], 1920, 1080);
        assert_eq!(region.rect, Rect { left: 872, top: 452, right: 1048, bottom: 628 });
        assert_eq!(region.halved(1), Rect { left: 436, top: 226, right: 524, bottom: 314 });
        assert_eq!(region.in_halving(&[0.0, 0.0, 960.0, 540.0, 0.0, 1.0]), Some(region.halved(1)));
        assert_eq!(region.in_halving(&[0.0, 0.0, 1024.0, 1024.0, 0.0, 1.0]), None);
    }

    #[test]
    fn a_box_around_the_eye_is_the_whole_view() {
        let region = Region::of_box(&VIEW, &[-1.0, -1.0, -1.0, 1.0, 1.0, 1.0], 1920, 1080);
        assert_eq!(region.rect, Rect { left: 0, top: 0, right: 1920, bottom: 1080 });
    }

    #[test]
    fn a_box_off_the_screen_shows_nothing() {
        let region = Region::of_box(&VIEW, &[100.0, -1.0, -11.0, 102.0, 1.0, -10.0], 1920, 1080);
        assert!(region.is_empty(), "{region:?}");
    }

    #[test]
    fn a_lamp_is_left_out_only_past_all_it_draws() {
        let sheet = Ball { centre: [0.0, 0.0, 0.0], radius: 1.0 };
        let lamp = |x: f32, kind| Volume { kind, position: [x, 0.0, 0.0], range: 5.0, penumbra: 1.0, extents: [0.0; 3] };
        // A point light's faces reach the corners of its range's cube.
        assert!(lamp(9.5, 0).reach().is_some_and(|reach| reach.touches(&sheet)));
        assert!(lamp(11.0, 0).reach().is_some_and(|reach| !reach.touches(&sheet)));
        // A capsule's volume was not read: never left out.
        assert_eq!(lamp(1000.0, 3).reach(), None);
        assert_eq!(Volume { penumbra: 3.2, ..lamp(1000.0, 1) }.reach(), None);
    }
}
