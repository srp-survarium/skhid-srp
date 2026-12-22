//! Scene scaling before the native-size HUD: at the window's size or above.
//! The player's choice, user.cfg's at the start or the Graphics tab's at
//! Apply, takes effect at the next frame: the window's targets are made
//! again at the size it asks.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, Lock, NoExit, Thread, ThreadBound};
use crate::vostok::log::{line, Piece::*};
use crate::vostok::render_size::{self, DepthTarget, DepthTexture, Size, TargetsSize};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scale {
    Native,
    Supersample(Factor),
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

/// What the frames are drawn with. Our targets are the render thread's:
/// made, used and freed there. `D` is a scaled frame's depth; the host tests
/// step the machine with one that is no engine object.
enum Frame<D = ThreadBound<DepthTarget>> {
    /// The window's size.
    Native,
    /// The scale's targets could not be made: the window's size until the
    /// window's targets are made again.
    Unavailable(Factor),
    Supersampling(Factor, D),
}

impl<D> Frame<D> {
    /// The choice it was made for.
    fn made_for(&self) -> Scale {
        match self {
            Self::Native => Scale::Native,
            Self::Unavailable(f) | Self::Supersampling(f, _) => Scale::Supersample(*f),
        }
    }

    fn has_targets(&self) -> bool {
        matches!(self, Self::Supersampling(..))
    }
}

impl Frame {
    fn depth(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self {
            Self::Supersampling(_, d) => d.get(thread),
            _ => None,
        }
    }
}

impl Scale {
    /// Its frame, with the depth it needs made at the window's `targets`.
    fn make(self, thread: &Thread, targets: &TargetsSize<'_>) -> Event {
        let Self::Supersample(factor) = self else { return Event::Made(Frame::Native) };
        factor.size(targets.asked()).and_then(|size| DepthTarget::make(thread, size)).map_or(
            Event::Failed(factor),
            |depth| Event::Made(Frame::Supersampling(factor, ThreadBound::new(thread, depth))),
        )
    }
}

/// The player's choice and the frame made for it.
struct Scaler<D = ThreadBound<DepthTarget>> {
    chosen: Scale,
    frame: Frame<D>,
}

/// The sites are written at the start whatever the choice. Before that, or
/// when they could not be, the game keeps its own sizes.
enum Owner<D = ThreadBound<DepthTarget>> {
    Unhooked,
    Hooked(Scaler<D>),
}

enum Event<D = ThreadBound<DepthTarget>> {
    /// The sites written at the start, with user.cfg's choice.
    Installed(Scale),
    /// The Graphics tab's choice at Apply (its own thread: the choice alone
    /// changes).
    Chosen(Scale),
    /// A frame begins (`render.output_setup`).
    Begin,
    /// The window's targets are being made, and the choice's with them.
    Made(Frame<D>),
    /// The choice's depth could not be made.
    Failed(Factor),
}

/// What the hook does once the lock is let go.
enum Action<D = ThreadBound<DepthTarget>> {
    None,
    /// The window's targets made again: the engine's forced set_size, in
    /// which `Made` or `Failed` follows.
    Remake,
    /// The frame replaced. Its targets go here, on the render thread.
    Release(Frame<D>),
}

impl<D> Owner<D> {
    fn step(&mut self, event: Event<D>) -> Action<D> {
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
    fn depth(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self {
            Self::Hooked(scaler) => scaler.frame.depth(thread),
            Self::Unhooked => None,
        }
    }
}

impl<D> Scaler<D> {
    fn step(&mut self, event: Event<D>) -> Action<D> {
        let next = match event {
            Event::Installed(scale) | Event::Chosen(scale) => {
                self.chosen = scale;
                return Action::None;
            }
            // A failed scale waits for the window's next targets: no retry every frame.
            Event::Begin if self.frame.made_for() == self.chosen => return Action::None,
            // A new choice. From a failed scale to the window's size there
            // is nothing to make or free.
            Event::Begin if self.chosen == Scale::Native && !self.frame.has_targets() => Frame::Native,
            Event::Begin => return Action::Remake,
            Event::Made(frame) => frame,
            Event::Failed(factor) => Frame::Unavailable(factor),
        };
        Action::Release(core::mem::replace(&mut self.frame, next))
    }

    /// What the menu shows as running: the choice as soon as it is made
    /// (the next frame takes it), the window's size after a failure.
    fn running(&self) -> Scale {
        match self.frame {
            Frame::Unavailable(factor) if self.chosen == Scale::Supersample(factor) => Scale::Native,
            _ => self.chosen,
        }
    }
}

static OWNER: Lock<Owner> = Lock::new(Owner::Unhooked);

/// A scaled frame's own depth, for another pass that copies the linear depth.
pub(crate) fn scaled_depth(thread: &Thread) -> Option<DepthTexture> {
    OWNER.with(thread, |o| o.depth(thread).and_then(DepthTarget::texture))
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
    let event = chosen.make(thread, &targets);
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

/// Once a frame, before anything of it is bound: a new choice makes the
/// targets again.
pub fn on_output_setup(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    match OWNER.with(thread, |o| o.step(Event::Begin)) {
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

impl super::ListChoice for Scale {
    // Nothing below the window's size (renderer-026g.md 10.1, "Below native
    // resolution"): a saved 85 or 67 reads as 100.
    const ALL: &'static [Self] =
        &[Self::Native, Self::Supersample(Factor::Percent125), Self::Supersample(Factor::Percent150)];

    fn word(self) -> &'static core::ffi::CStr {
        match self {
            Self::Native => c"100",
            Self::Supersample(Factor::Percent125) => c"125",
            Self::Supersample(Factor::Percent150) => c"150",
        }
    }

    fn text(self) -> super::ChoiceText {
        super::ChoiceText::Plain(match self {
            Self::Native => c"100%",
            Self::Supersample(Factor::Percent125) => c"125%",
            Self::Supersample(Factor::Percent150) => c"150%",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S125: Scale = Scale::Supersample(Factor::Percent125);

    #[test]
    fn a_choice_applies_at_the_next_frame_and_back() {
        let mut owner = Owner::<()>::Unhooked;
        // Without the sites nothing runs but the window's size.
        assert!(matches!(owner.step(Event::Chosen(S125)), Action::None) && owner.running() == Scale::Native);
        assert!(matches!(owner.step(Event::Begin), Action::None) && owner.chosen().is_none());
        assert!(matches!(owner.step(Event::Installed(Scale::Native)), Action::None));
        assert!(matches!(owner.step(Event::Begin), Action::None));
        assert!(matches!(owner.step(Event::Chosen(S125)), Action::None) && owner.running() == S125);
        assert!(matches!(owner.step(Event::Begin), Action::Remake));
        // A failed scale shows the window's size and is not tried every frame.
        let action = owner.step(Event::Failed(Factor::Percent125));
        assert!(matches!(action, Action::Release(Frame::Native)) && owner.running() == Scale::Native);
        assert!(matches!(owner.step(Event::Begin), Action::None));
        assert!(matches!(owner.step(Event::Chosen(Scale::Native)), Action::None));
        let action = owner.step(Event::Begin);
        assert!(matches!(action, Action::Release(Frame::Unavailable(_))) && owner.running() == Scale::Native);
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
