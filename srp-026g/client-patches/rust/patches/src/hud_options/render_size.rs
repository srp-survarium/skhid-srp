//! Scene scaling before the native-size HUD: at the window's size, above it,
//! or with the scene's colour computed at fewer points than the window has
//! pixels (renderer-026g.md 10.1, "Below native resolution"). The last only
//! with TAA, whose resolve makes the window's picture of them. The player's
//! choice, user.cfg's at the start or the Graphics tab's at Apply, takes
//! effect at the next frame: the window's targets are made again at the size
//! it asks.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, HudOptionsOnPixelSamplerExit, Lock, NoExit, Thread, ThreadBound};
use crate::vostok::console;
use crate::vostok::log::{line, Piece::*};
use crate::vostok::render_size::{self, DepthTarget, DepthTexture, Size, TargetsSize, WindowTable, WindowTargets};
use crate::vostok::surface_detail;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scale {
    Native,
    Scaled(Mode),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Supersample(Factor),
    Sample(Ratio),
}

/// Colour at fewer points than the window has pixels.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ratio {
    Percent85,
    Percent67,
}

impl Ratio {
    /// From the level of a texture the samples' distance picks to the
    /// window's pixels': the ratio's logarithm to base 2.
    fn detail(self) -> f32 {
        match self { Self::Percent85 => -0.234_465, Self::Percent67 => -0.577_767 }
    }

    /// Even sides: half-resolution render targets need them.
    fn size(self, window: Size) -> Option<Size> {
        let percent = match self { Self::Percent85 => 85, Self::Percent67 => 67 };
        let side = |n: u32| (n <= 8192).then(|| (n * percent + 100) / 200 * 2).filter(|&pixels| pixels >= 16);
        Some(Size { width: side(window.width)?, height: side(window.height)? })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Factor {
    Percent125,
    Percent150,
}

impl Factor {
    fn size(self, output: Size) -> Option<Size> {
        let quarters = match self { Self::Percent125 => 5, Self::Percent150 => 6 };
        // Half-resolution render targets need even dimensions. 8192 is the
        // feature-level 10 texture limit supported by the 0.26g renderer.
        let side = |n: u32| {
            let pixels = n.checked_mul(quarters)?.checked_add(4)? / 8 * 2;
            (16..=8192).contains(&pixels).then_some(pixels)
        };
        Some(Size { width: side(output.width)?, height: side(output.height)? })
    }
}

/// Which part of a frame is being drawn where the scene is sampled.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// The opaque scene and its light, at the samples.
    Samples,
    /// From the resolve on: at the window's size.
    Window,
}

/// What the frames are drawn with. Our targets are the render thread's:
/// made, used and freed there. `D` is a scaled frame's depth and `W` the
/// targets of the window's size; the host tests step the machine with ones
/// that are no engine objects.
enum Frame<D = ThreadBound<DepthTarget>, W = ThreadBound<WindowTable>> {
    /// The window's size.
    Native,
    /// A sampled scale while TAA is off: the window's size.
    WaitingForTaa(Ratio),
    /// The scale's targets could not be made: the window's size until the
    /// window's targets are made again.
    Unavailable(Mode),
    /// Above the window's size, which it keeps: the frame's picture is of that size.
    Supersampling(Factor, D, Size),
    Sampling(Ratio, D, W, Part),
}

impl<D, W> Frame<D, W> {
    /// The choice it was made for.
    fn made_for(&self) -> Scale {
        match self {
            Self::Native => Scale::Native,
            Self::Unavailable(mode) => Scale::Scaled(*mode),
            Self::WaitingForTaa(r) | Self::Sampling(r, ..) => Scale::Scaled(Mode::Sample(*r)),
            Self::Supersampling(f, ..) => Scale::Scaled(Mode::Supersample(*f)),
        }
    }

    fn has_targets(&self) -> bool {
        matches!(self, Self::Supersampling(..) | Self::Sampling(..))
    }
}

impl Frame {
    /// A scaled frame's own depth.
    fn scene(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self {
            Self::Supersampling(_, d, _) | Self::Sampling(_, d, ..) => d.get(thread),
            _ => None,
        }
    }

    /// The same while the frame is drawn with it.
    fn depth(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self {
            Self::Sampling(.., Part::Window) => None,
            _ => self.scene(thread),
        }
    }

    /// The window's size where the scene has another.
    fn window(&self, thread: &Thread) -> Option<Size> {
        match self {
            Self::Supersampling(.., window) => Some(*window),
            Self::Sampling(_, _, window, _) => Some(window.get(thread)?.size()),
            _ => None,
        }
    }

    fn sampling(&self, thread: &Thread) -> Option<Sampling> {
        match self {
            Self::Sampling(ratio, scene, window, _) => Some(Sampling {
                scene: scene.get(thread)?.size(),
                window: window.get(thread)?.size(),
                detail: ratio.detail(),
            }),
            _ => None,
        }
    }
}

impl Scale {
    /// Its frame while TAA is `taa` when that needs no targets of ours.
    fn without_targets<D, W>(self, taa: bool) -> Option<Frame<D, W>> {
        match self {
            Self::Native => Some(Frame::Native),
            Self::Scaled(Mode::Sample(r)) if !taa => Some(Frame::WaitingForTaa(r)),
            Self::Scaled(_) => None,
        }
    }

    /// Its frame, with what it needs made at the window's `targets`.
    fn make(self, thread: &Thread, targets: &TargetsSize<'_>, taa: bool) -> Event {
        if let Some(frame) = self.without_targets(taa) {
            return Event::Made(frame);
        }
        let Self::Scaled(mode) = self else { return Event::Made(Frame::Native) };
        let window = targets.asked();
        let depth = |size: Option<Size>| Some(ThreadBound::new(thread, DepthTarget::make(thread, size?)?));
        let made = match mode {
            Mode::Supersample(f) => depth(f.size(window)).map(|depth| Frame::Supersampling(f, depth, window)),
            Mode::Sample(r) => depth(r.size(window)).and_then(|depth| {
                let table = ThreadBound::new(thread, WindowTable::make(thread, window)?);
                Some(Frame::Sampling(r, depth, table, Part::Samples))
            }),
        };
        made.map_or(Event::Failed(mode), Event::Made)
    }
}

/// The player's choice and the frame made for it.
struct Scaler<D = ThreadBound<DepthTarget>, W = ThreadBound<WindowTable>> {
    chosen: Scale,
    frame: Frame<D, W>,
}

/// The sites are written at the start whatever the choice. Before that, or
/// when they could not be, the game keeps its own sizes.
enum Owner<D = ThreadBound<DepthTarget>, W = ThreadBound<WindowTable>> {
    Unhooked,
    Hooked(Scaler<D, W>),
}

enum Event<D = ThreadBound<DepthTarget>, W = ThreadBound<WindowTable>> {
    /// The sites written at the start, with user.cfg's choice.
    Installed(Scale),
    /// The Graphics tab's choice at Apply (its own thread: the choice alone
    /// changes).
    Chosen(Scale),
    /// A frame begins (`render.output_setup`), TAA on or off.
    Begin { taa: bool },
    /// The frame's samples are lit: the rest of it is the window's.
    Sampled,
    /// The window's targets are being made, and the choice's with them.
    Made(Frame<D, W>),
    /// The choice's targets could not be made.
    Failed(Mode),
}

/// What the hook does once the lock is let go.
enum Action<D = ThreadBound<DepthTarget>, W = ThreadBound<WindowTable>> {
    None,
    /// The window's targets made again: the engine's forced set_size, in
    /// which `Made` or `Failed` follows.
    Remake,
    /// The frame replaced. Its targets go here, on the render thread.
    Release(Frame<D, W>),
}

impl<D, W> Owner<D, W> {
    fn step(&mut self, event: Event<D, W>) -> Action<D, W> {
        match self {
            Self::Hooked(scaler) => scaler.step(event),
            Self::Unhooked => {
                if let Event::Installed(chosen) = event {
                    *self = Self::Hooked(Scaler { chosen, frame: Frame::Native });
                }
                Action::None
            }
        }
    }

    fn running(&self) -> Scale {
        match self {
            Self::Hooked(scaler) => scaler.running(),
            Self::Unhooked => Scale::Native,
        }
    }

    fn chosen(&self) -> Option<Scale> {
        match self {
            Self::Hooked(scaler) => Some(scaler.chosen),
            Self::Unhooked => None,
        }
    }
}

impl Owner {
    fn frame(&self) -> &Frame {
        match self {
            Self::Hooked(scaler) => &scaler.frame,
            Self::Unhooked => &Frame::Native,
        }
    }
}

impl<D, W> Scaler<D, W> {
    fn step(&mut self, event: Event<D, W>) -> Action<D, W> {
        let next = match event {
            Event::Installed(scale) | Event::Chosen(scale) => {
                self.chosen = scale;
                return Action::None;
            }
            // A sampled scale follows TAA on and off. A failed one waits for
            // the window's next targets: no retry every frame.
            Event::Begin { taa } if self.frame.made_for() == self.chosen => {
                return match (&mut self.frame, taa) {
                    (Frame::WaitingForTaa(_), true) | (Frame::Sampling(..), false) => Action::Remake,
                    (Frame::Sampling(.., part), true) => {
                        *part = Part::Samples;
                        Action::None
                    }
                    _ => Action::None,
                };
            }
            // A new choice. From one frame at the window's size to another
            // there is nothing to make or free.
            Event::Begin { taa } => match self.chosen.without_targets(taa) {
                Some(frame) if !self.frame.has_targets() => frame,
                _ => return Action::Remake,
            },
            Event::Sampled => {
                if let Frame::Sampling(.., part) = &mut self.frame {
                    *part = Part::Window;
                }
                return Action::None;
            }
            Event::Made(frame) => frame,
            Event::Failed(mode) => Frame::Unavailable(mode),
        };
        Action::Release(core::mem::replace(&mut self.frame, next))
    }

    /// What the menu shows as running: the choice as soon as it is made
    /// (the next frame takes it), the window's size after a failure.
    fn running(&self) -> Scale {
        match self.frame {
            Frame::Unavailable(mode) if self.chosen == Scale::Scaled(mode) => Scale::Native,
            _ => self.chosen,
        }
    }
}

static OWNER: Lock<Owner> = Lock::new(Owner::Unhooked);

/// The depth the frame is drawn with now where that is a scaled frame's own,
/// for another pass that copies the linear depth.
pub(crate) fn scaled_depth(thread: &Thread) -> Option<DepthTexture> {
    OWNER.with(thread, |o| o.frame().depth(thread).and_then(DepthTarget::texture))
}

/// The frames' colour is computed at `scene` points for `window` pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sampling {
    pub scene: Size,
    pub window: Size,
    /// The levels a surface's textures are moved by.
    detail: f32,
}

#[cfg(test)]
impl Sampling {
    pub fn for_test(scene: Size, window: Size) -> Self {
        Self { scene, window, detail: 0.0 }
    }
}

/// Which it is at a scale below the window's size, None at any other.
pub(crate) fn sampling(thread: &Thread) -> Option<Sampling> {
    OWNER.with(thread, |o| o.frame().sampling(thread))
}

/// The textures of the surfaces drawn from here to
/// [`surface_detail::end`] in the detail of the window's size.
pub(crate) fn surfaces_begin(thread: &Thread) {
    if let Some(sampling) = sampling(thread) {
        surface_detail::begin(thread, sampling.detail);
    }
}

/// The frame's samples are lit: the targets the rest of it is drawn with,
/// none where the frame has one size.
pub(crate) fn show_at_window(thread: &Thread) -> Option<WindowTargets> {
    OWNER.with(thread, |o| {
        o.step(Event::Sampled);
        match o.frame() {
            Frame::Sampling(_, _, window, _) => window.get(thread).map(WindowTable::targets),
            _ => None,
        }
    })
}

/// The process's start, before the render device: the sites written
/// whatever user.cfg's choice, so that Apply can change it.
pub(super) fn start(thread: &Thread, scale: Scale) {
    if render_size::install(thread).is_ok() {
        OWNER.with(thread, |o| o.step(Event::Installed(scale)));
    } else {
        line(&[Text("render scale: could not install, using native resolution")]);
    }
}

/// The Graphics tab's choice at Apply. The next frame makes its targets.
pub(super) fn choose(thread: &Thread, scale: Scale) {
    // Action::None: a choice replaces no frame, so none is freed off its thread.
    OWNER.with(thread, |o| o.step(Event::Chosen(scale)));
}

/// The scale the menu shows as running (its restart note).
pub(super) fn running(thread: &Thread) -> Scale {
    OWNER.with(thread, |o| o.running())
}

/// The window's targets are made: at the size of the choice's frame. No
/// history survives them, even at the same size and address.
pub fn on_targets_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(targets) = TargetsSize::at(ctx) else { return Flow::Continue };
    let Some(chosen) = OWNER.with(thread, |o| o.chosen()) else { return Flow::Continue };
    crate::frame_resolve::targets_replaced(thread);
    crate::ao_contact::targets_replaced(thread);
    surface_detail::let_go(thread);
    // The frame replaced goes first, on this owning render thread and outside
    // the lock: a scale's targets and the next one's are never both there.
    let replaced = OWNER.with(thread, |o| o.step(Event::Made(Frame::Native)));
    let was_scaled = matches!(&replaced, Action::Release(old) if old.has_targets());
    drop(replaced);
    let event = chosen.make(thread, &targets, render_size::temporal_enabled(thread));
    let output = targets.asked();
    let window_size = match &event {
        Event::Made(frame) => match frame.scene(thread).map(DepthTarget::size) {
            Some(size) => {
                targets.make_at(size);
                line(&[Text("render scale: scene "), Dec(size.width), Text("x"), Dec(size.height),
                       Text(", output "), Dec(output.width), Text("x"), Dec(output.height)]);
                false
            }
            None => true,
        },
        _ => {
            line(&[Text("render scale: cannot allocate scene targets, using native resolution")]);
            console::game_error(thread, c"3D render scale: the render device refused the scene's targets; the scale is not used, the scene is drawn at the window's size");
            false
        }
    };
    // Replaces the frame that holds nothing.
    drop(OWNER.with(thread, |o| o.step(event)));
    if window_size && was_scaled {
        line(&[Text("render scale: scene at the window's size, "), Dec(output.width), Text("x"), Dec(output.height)]);
    }
    Flow::Continue
}

/// Once a frame, before anything of it is bound: a new choice, or TAA turned
/// on or off under a sampled scale, makes the targets again.
pub fn on_output_setup(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let taa = render_size::temporal_enabled(thread);
    match OWNER.with(thread, |o| o.step(Event::Begin { taa })) {
        Action::Remake => {
            if let Some(output) = render_size::remake_targets(ctx) {
                let scene = OWNER.with(thread, |o| o.frame().scene(thread).map(DepthTarget::size));
                render_size::resized_scene(ctx, scene.unwrap_or(output));
            }
        }
        // From one frame at the window's size to another: nothing held.
        Action::Release(old) => drop(old),
        Action::None => {}
    }
    Flow::Continue
}

/// The temporal projection uses pixels of the rendered scene.
pub fn on_scene_dimensions(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let size = OWNER.with(thread, |o| o.frame().scene(thread).map(DepthTarget::size));
    if let Some(size) = size {
        ctx.set_reg(crate::vostok::Reg::Edx, size.width);
        ctx.set_reg(crate::vostok::Reg::Eax, size.height);
    }
    Flow::Continue
}

/// `render.streaming_size`: at every scale the streamer takes the window's
/// size. Above it a texture would ask a size up, four times its slot, for a
/// picture that is the window's all the same (texture_pool's budget).
pub fn on_streaming_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(window) = OWNER.with(thread, |o| o.frame().window(thread)) {
        render_size::stream_for(ctx, window);
    }
    Flow::Continue
}

/// `samplers.pixel`: a surface's texture, in the detail of the window's size.
pub fn on_pixel_sampler(ctx: &mut Context<'_>) -> Flow<HudOptionsOnPixelSamplerExit> {
    if surface_detail::set(ctx) { Flow::Exit(HudOptionsOnPixelSamplerExit::Bound) } else { Flow::Continue }
}

/// Render with the scaled viewport and depth buffer.
pub fn on_output_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |o| {
        if let Some(depth) = o.frame().depth(thread) {
            render_size::enter(thread, depth);
        }
    });
    Flow::Continue
}

/// `gbuffer.depth_texture`: a scaled frame's linear depth is copied from
/// its own depth-stencil.
pub fn on_depth_texture(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(texture) = scaled_depth(thread) {
        render_size::copy_depth_from(ctx, texture);
    }
    Flow::Continue
}

/// `render.present_stage`: a scaled frame is done; the screen image and
/// Scaleform draw on the back buffer at the window's size.
pub fn on_present_stage(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |o| {
        if o.frame().depth(thread).is_some() {
            render_size::leave(thread);
        }
    });
    Flow::Continue
}

/// The 2D programs map pixels of the window by the frame's targets' size:
/// a scaled frame's 2D drawing takes the window's (the console, the
/// renderer's statistics, the vostok ui).
///
/// `render.ui_scene`: after the stages, into the frame's targets, which from
/// the resolve of a sampled frame on are the window's size.
pub fn on_ui_scene(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if OWNER.with(thread, |o| o.frame().depth(thread).is_some()) {
        render_size::ui_at_window_size(ctx, render_size::UiSite::Scene);
    }
    Flow::Continue
}

/// `render.ui_window`: after the interface's movies, on the back buffer. The
/// setup before it put the window's own table back, of the scene's size.
pub fn on_ui_window(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if OWNER.with(thread, |o| o.frame().scene(thread).is_some()) {
        render_size::ui_at_window_size(ctx, render_size::UiSite::Window);
    }
    Flow::Continue
}

use Mode::{Sample, Supersample};

impl super::ListChoice for Scale {
    // The movie dims the last two but with TAA (SrpNeeds.as).
    const ALL: &'static [Self] = &[
        Self::Native, Self::Scaled(Supersample(Factor::Percent125)), Self::Scaled(Supersample(Factor::Percent150)),
        Self::Scaled(Sample(Ratio::Percent85)), Self::Scaled(Sample(Ratio::Percent67)),
    ];

    fn word(self) -> &'static core::ffi::CStr {
        match self {
            Self::Native => c"100",
            Self::Scaled(Supersample(Factor::Percent125)) => c"125",
            Self::Scaled(Supersample(Factor::Percent150)) => c"150",
            Self::Scaled(Sample(Ratio::Percent85)) => c"85",
            Self::Scaled(Sample(Ratio::Percent67)) => c"67",
        }
    }

    fn text(self) -> super::ChoiceText {
        super::ChoiceText::Plain(match self {
            Self::Native => c"100%",
            Self::Scaled(Supersample(Factor::Percent125)) => c"125%",
            Self::Scaled(Supersample(Factor::Percent150)) => c"150%",
            Self::Scaled(Sample(Ratio::Percent85)) => c"85% TAA",
            Self::Scaled(Sample(Ratio::Percent67)) => c"67% TAA",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S125: Mode = Supersample(Factor::Percent125);
    const S67: Scale = Scale::Scaled(Sample(Ratio::Percent67));

    fn hooked() -> Owner<(), ()> {
        let mut owner = Owner::Unhooked;
        owner.step(Event::Installed(Scale::Native));
        owner
    }

    #[test]
    fn a_choice_applies_at_the_next_frame_and_back() {
        let mut owner = Owner::<(), ()>::Unhooked;
        let taa = true;
        // Without the sites nothing runs but the window's size.
        assert!(matches!(owner.step(Event::Chosen(Scale::Scaled(S125))), Action::None) && owner.running() == Scale::Native);
        assert!(matches!(owner.step(Event::Begin { taa }), Action::None) && owner.chosen().is_none());
        let mut owner = hooked();
        assert!(matches!(owner.step(Event::Begin { taa }), Action::None));
        owner.step(Event::Chosen(Scale::Scaled(S125)));
        assert!(owner.running() == Scale::Scaled(S125) && matches!(owner.step(Event::Begin { taa }), Action::Remake));
        // A failed scale shows the window's size and is not tried every frame.
        let action = owner.step(Event::Failed(S125));
        assert!(matches!(action, Action::Release(Frame::Native)) && owner.running() == Scale::Native);
        assert!(matches!(owner.step(Event::Begin { taa }), Action::None));
        owner.step(Event::Chosen(Scale::Native));
        let action = owner.step(Event::Begin { taa });
        assert!(matches!(action, Action::Release(Frame::Unavailable(_))) && owner.running() == Scale::Native);
    }

    #[test]
    fn a_sampled_scale_follows_taa_and_each_frame_begins_at_the_samples() {
        let mut owner = hooked();
        let part = |owner: &Owner<(), ()>| match owner {
            Owner::Hooked(Scaler { frame: Frame::Sampling(.., part), .. }) => Some(*part),
            _ => None,
        };
        owner.step(Event::Chosen(S67));
        // TAA off: the window's size, nothing made.
        assert!(matches!(owner.step(Event::Begin { taa: false }), Action::Release(Frame::Native)) && owner.running() == S67);
        assert!(matches!(owner.step(Event::Begin { taa: false }), Action::None));
        assert!(matches!(owner.step(Event::Begin { taa: true }), Action::Remake));
        owner.step(Event::Made(Frame::Sampling(Ratio::Percent67, (), (), Part::Samples)));
        owner.step(Event::Sampled);
        assert!(part(&owner) == Some(Part::Window));
        assert!(matches!(owner.step(Event::Begin { taa: true }), Action::None) && part(&owner) == Some(Part::Samples));
        // Off again, and to a finer scale: its targets go.
        assert!(matches!(owner.step(Event::Begin { taa: false }), Action::Remake));
        owner.step(Event::Chosen(Scale::Scaled(S125)));
        assert!(matches!(owner.step(Event::Begin { taa: true }), Action::Remake));
        let action = owner.step(Event::Made(Frame::Supersampling(Factor::Percent125, (), Size { width: 1280, height: 720 })));
        assert!(matches!(action, Action::Release(Frame::Sampling(..))));
    }

    #[test]
    fn the_scales_have_even_sides_within_the_device_limit() {
        let hd = Size { width: 1920, height: 1080 };
        assert_eq!(Factor::Percent125.size(hd), Some(Size { width: 2400, height: 1350 }));
        assert_eq!(Factor::Percent150.size(hd), Some(Size { width: 2880, height: 1620 }));
        assert_eq!(Factor::Percent150.size(Size { width: 8192, height: 720 }), None);
        assert_eq!(Factor::Percent125.size(Size { width: u32::MAX, height: 720 }), None);
        assert_eq!(Ratio::Percent85.size(hd), Some(Size { width: 1632, height: 918 }));
        assert_eq!(Ratio::Percent67.size(hd), Some(Size { width: 1286, height: 724 }));
        assert_eq!(Ratio::Percent67.size(Size { width: u32::MAX, height: 768 }), None);
    }
}
