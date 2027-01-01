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
//! test to the rectangle of the screen that can show glass, and a lamp, a probe,
//! an ambient light or a decal that can be on none of it is left out of the run.
//! None of these changes a pixel the run is for. Where the screen can show glass
//! is asked of the GPU (`look`) when a new answer can tell more than the one in
//! use, and a frame that can show none has no run.
#![forbid(unsafe_code)]

pub(crate) mod look;
pub(crate) mod moving;

use look::Seen;

use crate::vostok::console::Fault;
use crate::vostok::glass_layer::{self as stage, Replaced};
use crate::vostok::glass_layer_gate_Run as RUN;
use crate::vostok::{
    Context, Flow, GateState, GlassLayerOnGodRaysExit, GlassLayerOnLampFaceExit, GlassLayerOnLampMapExit, GlassLayerOnLightExit, GlassLayerOnNormalCopyExit, GlassLayerOnRainAdvanceExit,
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
    /// All of a scene.
    pub fn whole([width, height]: [u32; 2]) -> Region {
        Region { rect: Rect { left: 0, top: 0, right: width as i32, bottom: height as i32 }, width, height }
    }

    /// The pixels around these sides (left, top, right, bottom), with the
    /// margin, inside a scene of `width` by `height`.
    fn around(sides: [f32; 4], [width, height]: [u32; 2]) -> Region {
        let [left, top, right, bottom] = sides;
        // Clamped into the scene first: the casts then round down.
        let low = |v: f32, most: u32| ((v - PAD).clamp(0.0, most as f32) as i32) / GRID * GRID;
        let high = |v: f32, most: u32| ((((v + PAD).clamp(0.0, most as f32) as i32) / GRID + 1) * GRID).min(most as i32);
        Region { rect: Rect { left: low(left, width), top: low(top, height), right: high(right, width), bottom: high(bottom, height) }, width, height }
    }

    /// What a distortion at it can read: its offsets are taken for shorter than this.
    pub fn reached(&self) -> Rect {
        const OFFSET: i32 = 256;
        let Rect { left, top, right, bottom } = self.rect;
        Rect {
            left: (left - OFFSET).max(0),
            top: (top - OFFSET).max(0),
            right: (right + OFFSET).min(self.width as i32),
            bottom: (bottom + OFFSET).min(self.height as i32),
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

/// A light as the lights' stage reads it for its volume (light::xform_calc
/// 0x1CAFB0): its kind (the low bits of light+35Ch) and what the kind uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub kind: u32,
    pub position: [f32; 3],
    pub range: f32,
    /// The power its light falls off by.
    pub attenuation: f32,
    /// A spot's full outer angle, radians, and its axis.
    pub penumbra: f32,
    pub direction: [f32; 3],
    pub extents: [f32; 3],
}

impl Lamp {
    /// What a spot lights lies in, none for another kind or a spot as wide as a plane.
    pub fn cone(&self) -> Option<look::Cone> {
        let [x, y, z] = self.direction;
        let length = core::f32::math::sqrt(x * x + y * y + z * z);
        let half = self.penumbra * 0.5;
        if self.kind != 1 || !(length > 0.5 && half > 0.0 && half < 1.5) {
            return None;
        }
        // Their series: 3e-6 off at 1.5.
        let square = half * half;
        let sin = half * (1.0 - square / 6.0 * (1.0 - square / 20.0 * (1.0 - square / 42.0 * (1.0 - square / 72.0))));
        Some(look::Cone { axis: self.direction.map(|along| along / length), sin, cos: core::f32::math::sqrt((1.0 - sin * sin).max(0.0)) })
    }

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
            // A point's light is 0.001 to the power of its fall from the range on (point_light_accumulator.ps):
            // of these a millionth at most, nothing a pixel shows. A spot's reaches past its range.
            0 if self.attenuation >= 2.0 => self.range.max(0.1) * 1.05,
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
    /// The look's fills.
    Look,
    /// The glass's sheets drawn for the view depth of the nearest.
    Nearest(Region),
    /// The nearest sheet's see-through texels drawn into the G-buffer.
    Sheets(Region),
    /// The decals again, over the glass.
    Decals(Region),
    /// The run's own fills at the glass's pixels: the frame there kept and given back.
    Fill(Region),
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
            Run::Opaque | Run::Look | Run::Later(Part::RoomDraws | Part::OverPicture, _) => None,
            Run::Nearest(region)
            | Run::Sheets(region)
            | Run::Decals(region)
            | Run::Fill(region)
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
    /// The look when one is due; and where the frame can show glass, the layer
    /// run and what is behind it, then the frame goes on over the laid glass.
    Layer(Option<Seen>),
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

/// `seen` is where the frame can show see-through glass.
fn step(run: Run, slot: usize, seen: Option<Seen>) -> Step {
    match (slot, run, seen) {
        (FIRST, ..) => Step::Forget,
        (WATER, Run::Opaque, seen) => Step::Layer(seen),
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
            stage::open(ctx);
        }
        Step::Lift => {
            RUN.transition(thread, |_| (Run::Opaque, ()));
            stage::lift(thread);
        }
        Step::Layer(seen) => {
            // The draws and stages re-enter this patch's hooks, which ask
            // what is running: the state is set before each step, never held.
            let look = stage::Look::begin(ctx);
            let looked = look.is_some();
            if let Some(look) = look {
                RUN.transition(thread, |_| (Run::Nearest(look.whole()), ()));
                look.sheets(ctx);
                RUN.transition(thread, |_| (Run::Look, ()));
                look.ask(thread);
                RUN.transition(thread, |_| (Run::Opaque, ()));
            }
            stage::frame_over(thread);
            // Without a run the frame goes on as one without panes.
            let Some((region, pass)) = seen.and_then(|shown| Some((shown.region, stage::Pass::begin(ctx, shown.region)?))) else {
                stage::forget(thread);
                return Flow::Continue;
            };
            if !looked {
                RUN.transition(thread, |_| (Run::Nearest(region), ()));
                pass.nearest(ctx);
            }
            RUN.transition(thread, |_| (Run::Sheets(region), ()));
            pass.sheets(ctx, || crate::baked_ao::record_panes(ctx));
            RUN.transition(thread, |_| (Run::Fill(region), ()));
            pass.keep();
            RUN.transition(thread, |_| (Run::Decals(region), ()));
            pass.decals(ctx);
            RUN.transition(thread, |_| (Run::Light(region), ()));
            pass.light(thread);
            RUN.transition(thread, |_| (Run::Fill(region), ()));
            pass.give_back(ctx);
            RUN.transition(thread, |_| (Run::Later(Part::RoomDraws, region), ()));
            pass.room_draws(ctx);
            RUN.transition(thread, |_| (Run::Fill(region), ()));
            pass.keep_room(thread);
            RUN.transition(thread, |_| (Run::Later(Part::RoomPicture, region), ()));
            pass.room_picture(ctx, || crate::fog_volumes::before_particles(ctx));
            RUN.transition(thread, |_| (Run::Fill(region), ()));
            pass.clear_haze(thread);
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

/// `distortion.particles`: the frame draws a distortion, of an emitter's.
pub fn on_haze_particles(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if RUN.read(ctx.thread()) == Run::Opaque {
        stage::haze_of_emitter(ctx);
    }
    Flow::Continue
}

/// `distortion.model`: of a surface's.
pub fn on_haze_model(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if RUN.read(ctx.thread()) == Run::Opaque {
        stage::haze_of_surface(ctx);
    }
    Flow::Continue
}

/// `glass_layer.normal_copy`: the decals of the run read the normals at the glass alone.
pub fn on_normal_copy(ctx: &mut Context<'_>) -> Flow<GlassLayerOnNormalCopyExit> {
    match RUN.read(ctx.thread()).region() {
        None => Flow::Continue,
        Some(region) => {
            stage::copy_normals(ctx, &region);
            Flow::Exit(GlassLayerOnNormalCopyExit::Copied)
        }
    }
}

/// `gbuffer.executed`: what draws the G-buffer's surfaces after it draws no
/// new sheet, and where the frame can show their glass is known.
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
/// replaced: the least view depth kept, the glass's pixels alone, the last fragment kept, a decal's opacity over the glass's, the lit glass
/// over the room.
pub fn on_states(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match RUN.read(ctx.thread()) {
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
        Run::Fill(_) => stage::show(ctx, Replaced::Glass),
        Run::Light(_) if stage::tests_nothing(ctx) => stage::show(ctx, Replaced::Glass),
        Run::Lay(_) => stage::show(ctx, Replaced::Lay),
        Run::Opaque | Run::Look | Run::Light(_) | Run::Later(..) => {}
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

/// A point lamp's shadow face that looks past all of the glass lights none of it: the run
/// draws neither its map nor its light.
pub fn on_lamp_face(ctx: &mut Context<'_>) -> Flow<GlassLayerOnLampFaceExit> {
    match RUN.read(ctx.thread()) {
        Run::Light(_) if !stage::face_lights(ctx) => Flow::Exit(GlassLayerOnLampFaceExit::Skipped),
        _ => Flow::Continue,
    }
}

/// A lamp's shadow map is about to be drawn, a point's by its face: the frame's is kept for the
/// run, where the same map lights the glass.
pub fn on_lamp_map(ctx: &mut Context<'_>) -> Flow<GlassLayerOnLampMapExit> {
    match RUN.read(ctx.thread()) {
        Run::Opaque => stage::note_map(ctx),
        Run::Light(_) if stage::give_map(ctx) => return Flow::Exit(GlassLayerOnLampMapExit::Kept),
        _ => {}
    }
    Flow::Continue
}

/// It is drawn.
pub fn on_lamp_map_drawn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::keep_map(ctx.thread());
    Flow::Continue
}

/// It had nothing to draw.
pub fn on_lamp_map_empty(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::keep_map(ctx.thread());
    Flow::Continue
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
    stage::frame_to_generic1(ctx, RUN.read(ctx.thread()).region().as_ref());
    Flow::Exit(GlassLayerOnResolveExit::Copied)
}

/// `model.moved`: the game gives a model of the scene another place.
pub fn on_model_moved(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::model_moved(ctx);
    Flow::Continue
}

/// `model.placed`: it is there.
pub fn on_model_placed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::model_placed(ctx);
    Flow::Continue
}

/// `model.removed`: a model leaves the scene.
pub fn on_model_removed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::model_removed(ctx);
    Flow::Continue
}

/// `render.skeleton_update`: a model's bones are posed.
pub fn on_skeleton_update(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::skeleton_posed(ctx);
    Flow::Continue
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::close(ctx.thread());
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGION: Region = Region { rect: Rect { left: 872, top: 452, right: 1048, bottom: 628 }, width: 1920, height: 1080 };

    #[test]
    fn the_layer_runs_after_the_water_when_glass_can_show() {
        let view = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        let eye = look::Camera { eye: [0.0; 3], axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], lens: [1.0; 2] };
        let pane = look::Sheet { bounds: [-1.0, -1.0, 9.0, 1.0, 1.0, 10.0], key: crate::vostok::occlusion::BoundKey::test(1) };
        let seen = look::shown(&eye, &view, [1920, 1080], &[pane], None, &moving::Moving::NONE).seen;
        assert!(seen.is_some());
        assert_eq!(step(Run::Opaque, WATER, seen), Step::Layer(seen));
        // The look can be due when none can.
        assert_eq!(step(Run::Opaque, WATER, None), Step::Layer(None));
        assert_eq!(step(Run::Opaque, 13, seen), Step::Nothing);
        assert_eq!(step(Run::Opaque, FOG, None), Step::Nothing);
        // A frame that did not come to its end leaves nothing to the next.
        assert_eq!(step(Run::Later(Part::OverDraws, REGION), FIRST, seen), Step::Forget);
        let over = [FORWARD, LIGHTS, RAIN, PARTICLES].map(|slot| step(Run::Later(Part::OverDraws, REGION), slot, None));
        assert_eq!(over, [Step::Before(REGION, Next::Lights), Step::Before(REGION, Next::AfterLights),
                          Step::Before(REGION, Next::Particles), Step::Distort(REGION)]);
        let rest = [DISTORTION, 20, FOG].map(|slot| step(Run::Later(Part::OverPicture, REGION), slot, None));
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
    fn a_region_is_in_whole_texels_of_a_smaller_target() {
        // 54 pixels each way of the centre, the margin around them.
        assert_eq!(Region::around([906.0, 486.0, 1014.0, 594.0], [1920, 1080]), REGION);
        assert_eq!(REGION.halved(1), Rect { left: 436, top: 226, right: 524, bottom: 314 });
        assert_eq!(REGION.in_halving(&[0.0, 0.0, 960.0, 540.0, 0.0, 1.0]), Some(REGION.halved(1)));
        assert_eq!(REGION.in_halving(&[0.0, 0.0, 1024.0, 1024.0, 0.0, 1.0]), None);
    }

    #[test]
    fn a_lamps_ball_holds_all_it_draws() {
        let lamp = |x: f32, kind| Lamp { kind, position: [x, 0.0, 0.0], range: 5.0, attenuation: 1.0, penumbra: 1.0, direction: [0.0, -2.0, 0.0], extents: [0.0; 3] };
        // A point light's faces reach the corners of its range's cube.
        assert!(lamp(9.5, 0).reach().is_some_and(|ball| ball.radius > 8.7 && ball.radius < 9.0));
        // One that has fallen to nothing by its range ends there.
        assert!(Lamp { attenuation: 2.1, ..lamp(0.0, 0) }.reach().is_some_and(|ball| ball.radius > 5.2 && ball.radius < 5.5));
        let cone = lamp(1.0, 1).cone().expect("a spot's");
        assert!(cone.axis == [0.0, -1.0, 0.0] && (cone.sin - 0.5f32.sin()).abs() < 1e-5 && (cone.cos - 0.5f32.cos()).abs() < 1e-5 && lamp(1.0, 0).cone().is_none());
        // A capsule's volume was not read: never left out.
        assert_eq!(lamp(1000.0, 3).reach(), None);
        assert_eq!(Lamp { penumbra: 3.2, ..lamp(1000.0, 1) }.reach(), None);
    }
}
