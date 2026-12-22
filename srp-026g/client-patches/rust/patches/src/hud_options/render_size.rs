//! Scene scaling before the native-size HUD. Only TAA can render below
//! native. The player's choice, user.cfg's at the start or the Graphics
//! tab's at Apply, takes effect at the next frame: the window's targets are
//! made again at the size it asks.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, Lock, NoExit, Thread, ThreadBound};
use crate::vostok::log::{line, Piece::*};
use crate::vostok::render_size::{self, DepthTarget, FinalTarget, OutputSlot, Size, TargetsSize};
use crate::vostok::HudOptionsOnFinalOutputExit;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scale {
    Native,
    Scaled(Mode),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Supersample(Factor),
    Temporal(Ratio),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ratio {
    Percent85,
    Percent67,
}

impl Ratio {
    fn size(self, output: Size) -> Option<Size> {
        let percent = match self { Self::Percent85 => 85, Self::Percent67 => 67 };
        let side = |n: u32| {
            if n > 8192 { return None }
            let pixels = (n * percent + 100) / 200 * 2;
            (pixels >= 16).then_some(pixels)
        };
        Some(Size { width: side(output.width)?, height: side(output.height)? })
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

struct Reconstruction {
    scene: DepthTarget,
    output: FinalTarget,
}

/// What the frames are drawn with. Our targets are the render thread's:
/// made, used and freed there.
enum Frame {
    /// The window's size.
    Native,
    /// A temporal scale while TAA is off: the window's size.
    WaitingForTaa(Ratio),
    /// The scale's targets could not be made: the window's size until the
    /// window's targets are made again.
    Unavailable(Mode),
    Supersampling(Factor, ThreadBound<DepthTarget>),
    Reconstructing(Ratio, ThreadBound<Reconstruction>),
}

impl Frame {
    /// The choice it was made for.
    fn made_for(&self) -> Scale {
        match self {
            Self::Native => Scale::Native,
            Self::Unavailable(mode) => Scale::Scaled(*mode),
            Self::WaitingForTaa(r) | Self::Reconstructing(r, _) => Scale::Scaled(Mode::Temporal(*r)),
            Self::Supersampling(f, _) => Scale::Scaled(Mode::Supersample(*f)),
        }
    }

    fn has_targets(&self) -> bool {
        matches!(self, Self::Supersampling(..) | Self::Reconstructing(..))
    }

    fn depth(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self {
            Self::Supersampling(_, d) => d.get(thread),
            Self::Reconstructing(_, pair) => Some(&pair.get(thread)?.scene),
            _ => None,
        }
    }

    fn output(&self, thread: &Thread) -> Option<&FinalTarget> {
        match self {
            Self::Reconstructing(_, pair) => Some(&pair.get(thread)?.output),
            _ => None,
        }
    }
}

impl Scale {
    /// Its frame while TAA is `taa` when that needs no targets of ours.
    fn without_targets(self, taa: bool) -> Option<Frame> {
        match self {
            Self::Native => Some(Frame::Native),
            Self::Scaled(Mode::Temporal(r)) if !taa => Some(Frame::WaitingForTaa(r)),
            Self::Scaled(_) => None,
        }
    }

    /// Its frame, with the targets it needs made at the window's `targets`.
    /// Both of a temporal scale's are made before either size changes.
    fn make(self, thread: &Thread, targets: &TargetsSize<'_>, taa: bool) -> Event {
        let Self::Scaled(mode) = self else { return Event::Made(Frame::Native) };
        let output = targets.asked();
        let made = match mode {
            Mode::Temporal(r) if !taa => Some(Frame::WaitingForTaa(r)),
            Mode::Temporal(r) => r.size(output).and_then(|size| DepthTarget::make(thread, size)).and_then(|scene| {
                let output = FinalTarget::make(thread, targets)?;
                Some(Frame::Reconstructing(r, ThreadBound::new(thread, Reconstruction { scene, output })))
            }),
            Mode::Supersample(f) => f.size(output).and_then(|size| DepthTarget::make(thread, size))
                .map(|depth| Frame::Supersampling(f, ThreadBound::new(thread, depth))),
        };
        made.map_or(Event::Failed(mode), Event::Made)
    }
}

/// The player's choice and the frame made for it.
struct Scaler {
    chosen: Scale,
    frame: Frame,
}

/// The sites are written at the start whatever the choice. Before that, or
/// when they could not be, the game keeps its own sizes.
enum Owner {
    Unhooked,
    Hooked(Scaler),
}

enum Event {
    /// The sites written at the start, with user.cfg's choice.
    Installed(Scale),
    /// The Graphics tab's choice at Apply (its own thread: the choice alone
    /// changes).
    Chosen(Scale),
    /// A frame begins (`render.output_setup`), TAA on or off.
    Begin { taa: bool },
    /// The window's targets are being made, and the choice's with them.
    Made(Frame),
    /// One of the choice's targets could not be made.
    Failed(Mode),
}

/// What the hook does once the lock is let go.
enum Action {
    None,
    /// The window's targets made again: the engine's forced set_size, in
    /// which `Made` or `Failed` follows.
    Remake,
    /// The frame replaced. Its targets go here, on the render thread.
    Release(Frame),
}

impl Owner {
    fn step(&mut self, event: Event) -> Action {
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

    fn depth(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self {
            Self::Hooked(scaler) => scaler.frame.depth(thread),
            Self::Unhooked => None,
        }
    }

    fn output(&self, thread: &Thread) -> Option<&FinalTarget> {
        match self {
            Self::Hooked(scaler) => scaler.frame.output(thread),
            Self::Unhooked => None,
        }
    }
}

impl Scaler {
    fn step(&mut self, event: Event) -> Action {
        let next = match event {
            Event::Installed(scale) | Event::Chosen(scale) => {
                self.chosen = scale;
                return Action::None;
            }
            // A temporal scale follows TAA on and off. A failed one waits
            // for the window's next targets: no retry every frame.
            Event::Begin { taa } if self.frame.made_for() == self.chosen => {
                return match (&self.frame, taa) {
                    (Frame::WaitingForTaa(_), true) | (Frame::Reconstructing(..), false) => Action::Remake,
                    _ => Action::None,
                };
            }
            // A new choice. From a frame at the window's size to another
            // the size stays: no targets to make or free.
            Event::Begin { taa } => match self.chosen.without_targets(taa) {
                Some(frame) if !self.frame.has_targets() => frame,
                _ => return Action::Remake,
            },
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

/// The actual frame can use the upscale techniques only after both allocations.
pub(crate) fn upscaling(thread: &Thread) -> bool {
    OWNER.with(thread, |o| o.output(thread).is_some())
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
    crate::taa_accumulate::targets_replaced(thread);
    crate::ao_contact::targets_replaced(thread);
    if matches!(chosen, Scale::Scaled(Mode::Temporal(_))) {
        targets.force();
    }
    let event = chosen.make(thread, &targets, render_size::temporal_enabled(thread));
    let output = targets.asked();
    let window_size = match &event {
        Event::Made(frame) => match frame.depth(thread).map(DepthTarget::size) {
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
            false
        }
    };
    // The frame replaced drops on this owning render thread, outside the lock.
    let action = OWNER.with(thread, |o| o.step(event));
    if window_size && let Action::Release(old) = &action && old.has_targets() {
        line(&[Text("render scale: scene at the window's size, "), Dec(output.width), Text("x"), Dec(output.height)]);
    }
    drop(action);
    Flow::Continue
}

/// Once a frame, before anything of it is bound: a new choice, or TAA
/// turned on or off under a temporal scale, makes the targets again.
/// Native, FXAA and other AA choices keep window resolution.
pub fn on_output_setup(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let taa = render_size::temporal_enabled(thread);
    match OWNER.with(thread, |o| o.step(Event::Begin { taa })) {
        Action::Remake => {
            if let Some(output) = render_size::remake_targets(ctx) {
                let scene = OWNER.with(thread, |o| o.depth(thread).map(DepthTarget::size));
                render_size::resized_scene(ctx, scene.unwrap_or(output));
            }
        }
        // From one frame at the window's size to another: nothing held.
        Action::Release(old) => drop(old),
        Action::None => {}
    }
    Flow::Continue
}

fn output_size(ctx: &Context<'_>, slot: OutputSlot) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |o| {
        if let Some(output) = o.output(thread) {
            output.set_size(ctx, slot);
        }
    });
    Flow::Continue
}

pub fn on_present_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    output_size(ctx, OutputSlot::Present)
}

pub fn on_history_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    output_size(ctx, OutputSlot::History)
}

pub fn on_final_output(ctx: &mut Context<'_>) -> Flow<HudOptionsOnFinalOutputExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |o| {
        if let Some(output) = o.output(thread) {
            output.draw_and_copy(ctx);
            Flow::Exit(HudOptionsOnFinalOutputExit::Copied)
        } else {
            Flow::Continue
        }
    })
}

/// The temporal projection and texture streamer use pixels of the rendered scene.
pub fn on_scene_dimensions(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let size = OWNER.with(thread, |o| o.depth(thread).map(DepthTarget::size));
    if let Some(size) = size {
        ctx.set_reg(crate::vostok::Reg::Edx, size.width);
        ctx.set_reg(crate::vostok::Reg::Eax, size.height);
    }
    Flow::Continue
}

/// Render with the scaled viewport and depth buffer.
pub fn on_output_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |o| {
        if let Some(depth) = o.depth(thread) {
            render_size::enter(thread, depth);
        }
    });
    Flow::Continue
}

/// A scaled frame's own depth-stencil as a texture, for a pass that copies
/// the linear depth as `gbuffer.depth_texture` does.
pub(crate) fn scaled_depth(thread: &Thread) -> Option<render_size::DepthTexture> {
    OWNER.with(thread, |o| o.depth(thread).and_then(DepthTarget::texture))
}

/// `gbuffer.depth_texture`: a scaled frame's linear depth is copied from
/// its own depth-stencil.
pub fn on_depth_texture(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let texture = OWNER.with(thread, |o| o.depth(thread).and_then(DepthTarget::texture));
    if let Some(texture) = texture {
        render_size::copy_depth_from(ctx, texture);
    }
    Flow::Continue
}

/// `render.present_stage`: a scaled frame is done; the screen image and
/// Scaleform draw on the back buffer at the window's size.
pub fn on_present_stage(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |o| {
        if o.depth(thread).is_some() {
            render_size::leave(thread);
        }
    });
    Flow::Continue
}

/// The 2D programs map pixels of the window by the frame's targets' size:
/// a scaled frame's 2D drawing takes the window's (the console, the
/// renderer's statistics, the vostok ui).
fn ui_at_window_size(ctx: &Context<'_>, site: render_size::UiSite) -> Flow<NoExit> {
    let thread = ctx.thread();
    if OWNER.with(thread, |o| o.depth(thread).is_some()) {
        render_size::ui_at_window_size(ctx, site);
    }
    Flow::Continue
}

/// `render.ui_scene`: after the stages, into the frame's targets.
pub fn on_ui_scene(ctx: &mut Context<'_>) -> Flow<NoExit> {
    ui_at_window_size(ctx, render_size::UiSite::Scene)
}

/// `render.ui_window`: after the interface's movies, on the back buffer.
pub fn on_ui_window(ctx: &mut Context<'_>) -> Flow<NoExit> {
    ui_at_window_size(ctx, render_size::UiSite::Window)
}

use Mode::{Supersample, Temporal};

impl super::ListChoice for Scale {
    const ALL: &'static [Self] = &[
        Self::Native, Self::Scaled(Supersample(Factor::Percent125)), Self::Scaled(Supersample(Factor::Percent150)),
        Self::Scaled(Temporal(Ratio::Percent85)), Self::Scaled(Temporal(Ratio::Percent67)),
    ];

    fn word(self) -> &'static core::ffi::CStr {
        match self {
            Self::Native => c"100",
            Self::Scaled(Supersample(Factor::Percent125)) => c"125",
            Self::Scaled(Supersample(Factor::Percent150)) => c"150",
            Self::Scaled(Temporal(Ratio::Percent85)) => c"85",
            Self::Scaled(Temporal(Ratio::Percent67)) => c"67",
        }
    }

    fn text(self) -> super::ChoiceText {
        super::ChoiceText::Plain(match self {
            Self::Native => c"100%",
            Self::Scaled(Supersample(Factor::Percent125)) => c"125%",
            Self::Scaled(Supersample(Factor::Percent150)) => c"150%",
            Self::Scaled(Temporal(Ratio::Percent85)) => c"85% TAA",
            Self::Scaled(Temporal(Ratio::Percent67)) => c"67% TAA",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::ManuallyDrop;

    #[test]
    fn temporal_scales_round_once() {
        let hd = Size { width: 1920, height: 1080 };
        assert_eq!(Ratio::Percent85.size(hd), Some(Size { width: 1632, height: 918 }));
        assert_eq!(Ratio::Percent67.size(hd), Some(Size { width: 1286, height: 724 }));
        assert_eq!(Ratio::Percent67.size(Size { width: 1919, height: 1079 }), Some(Size { width: 1286, height: 722 }));
        assert_eq!(Ratio::Percent67.size(Size { width: u32::MAX, height: 768 }), None);
    }

    /// The steps of frames with no targets of ours. These own no resources:
    /// the game-only destructor of allocated frames stays out of the host
    /// test binary.
    fn begin(chosen: Scale, frame: Frame, taa: bool) -> (Option<Scale>, ManuallyDrop<Scaler>) {
        let mut owner = ManuallyDrop::new(Scaler { chosen, frame });
        let action = ManuallyDrop::new(owner.step(Event::Begin { taa }));
        let made = match &*action {
            Action::None => Some(owner.frame.made_for()),
            Action::Remake => None,
            Action::Release(old) => {
                assert!(!old.has_targets());
                Some(owner.frame.made_for())
            }
        };
        (made, owner)
    }

    #[test]
    fn a_choice_applies_at_the_next_frame_and_back() {
        let s67 = Scale::Scaled(Temporal(Ratio::Percent67));
        let s125 = Scale::Scaled(Supersample(Factor::Percent125));
        for taa in [true, false] {
            // Nothing to do while the frame is the choice's.
            assert!(begin(Scale::Native, Frame::Native, taa).0 == Some(Scale::Native));
            // Supersampling always makes its targets; a temporal scale only with TAA.
            assert!(begin(s125, Frame::Native, taa).0.is_none());
            assert!(begin(s67, Frame::Native, taa).0 == (!taa).then_some(s67));
            // A temporal scale back to native while TAA was off: no targets.
            assert!(begin(Scale::Native, Frame::WaitingForTaa(Ratio::Percent67), taa).0 == Some(Scale::Native));
            // Leaving a failed scale needs nothing either; retrying it waits for new targets.
            let failed = Frame::Unavailable(Supersample(Factor::Percent150));
            assert!(begin(Scale::Native, failed, taa).0 == Some(Scale::Native));
            let failed = Frame::Unavailable(Supersample(Factor::Percent150));
            let (made, owner) = begin(Scale::Scaled(Supersample(Factor::Percent150)), failed, taa);
            assert!(made == Some(Scale::Scaled(Supersample(Factor::Percent150))));
            assert!(owner.running() == Scale::Native);
            // TAA turned on under a temporal scale makes its targets.
            assert!(begin(s67, Frame::WaitingForTaa(Ratio::Percent67), taa).0 == (!taa).then_some(s67));
            // Another temporal ratio with TAA off: still the window's size.
            let s85 = Scale::Scaled(Temporal(Ratio::Percent85));
            assert!(begin(s85, Frame::WaitingForTaa(Ratio::Percent67), taa).0 == (!taa).then_some(s85));
        }
    }

    #[test]
    fn the_menu_shows_the_choice_once_made() {
        let s85 = Scale::Scaled(Temporal(Ratio::Percent85));
        let mut owner = ManuallyDrop::new(Owner::Unhooked);
        // Without the sites nothing runs but the window's size.
        assert!(matches!(owner.step(Event::Chosen(s85)), Action::None) && owner.running() == Scale::Native);
        assert!(matches!(owner.step(Event::Begin { taa: true }), Action::None) && owner.chosen().is_none());
        assert!(matches!(owner.step(Event::Installed(Scale::Native)), Action::None) && owner.running() == Scale::Native);
        assert!(matches!(owner.step(Event::Chosen(s85)), Action::None));
        assert!(owner.running() == s85 && owner.chosen() == Some(s85));
        let action = ManuallyDrop::new(owner.step(Event::Failed(Temporal(Ratio::Percent85))));
        assert!(matches!(&*action, Action::Release(Frame::Native)));
        assert!(owner.running() == Scale::Native);
        let action = ManuallyDrop::new(owner.step(Event::Made(Frame::WaitingForTaa(Ratio::Percent85))));
        assert!(matches!(&*action, Action::Release(Frame::Unavailable(_))));
        assert!(owner.running() == s85);
    }

    #[test]
    fn supersampling_uses_even_targets_within_the_device_limit() {
        let hd = Size { width: 1920, height: 1080 };
        assert_eq!(Factor::Percent125.size(hd), Some(Size { width: 2400, height: 1350 }));
        assert_eq!(Factor::Percent150.size(hd), Some(Size { width: 2880, height: 1620 }));
        assert_eq!(Factor::Percent150.size(Size { width: 8192, height: 720 }), None);
        assert_eq!(Factor::Percent125.size(Size { width: u32::MAX, height: 720 }), None);
    }
}
