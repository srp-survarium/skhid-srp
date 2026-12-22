//! Scene scaling before the native-size HUD. Only TAA can render below native.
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

enum Frame {
    Native,
    Requested(Mode),
    Unavailable(Mode),
    WaitingForTaa(Ratio),
    Supersampling(Factor, ThreadBound<DepthTarget>),
    Reconstructing(Ratio, ThreadBound<Reconstruction>),
}

impl Frame {
    fn mode(&self) -> Option<Mode> {
        match self {
            Self::Native => None,
            Self::Requested(mode) | Self::Unavailable(mode) => Some(*mode),
            Self::WaitingForTaa(r) | Self::Reconstructing(r, _) => Some(Mode::Temporal(*r)),
            Self::Supersampling(f, _) => Some(Mode::Supersample(*f)),
        }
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

    fn rebuild(&self, taa: bool) -> bool {
        match self {
            Self::Requested(_) => true,
            Self::WaitingForTaa(_) => taa,
            Self::Reconstructing(..) => !taa,
            Self::Native | Self::Unavailable(_) | Self::Supersampling(..) => false,
        }
    }
}

impl Mode {
    fn allocate(self, thread: &Thread, targets: &TargetsSize<'_>) -> Option<Frame> {
        let output = targets.asked();
        Some(match self {
            Self::Supersample(f) => {
                let depth = DepthTarget::make(thread, f.size(output)?)?;
                Frame::Supersampling(f, ThreadBound::new(thread, depth))
            }
            Self::Temporal(r) if !render_size::temporal_enabled(thread) => Frame::WaitingForTaa(r),
            Self::Temporal(r) => {
                // Commit to different sizes only after both allocations.
                let scene = DepthTarget::make(thread, r.size(output)?)?;
                let output = FinalTarget::make(thread, targets)?;
                Frame::Reconstructing(r, ThreadBound::new(thread, Reconstruction { scene, output }))
            }
        })
    }
}

static OWNER: Lock<Frame> = Lock::new(Frame::Native);

/// The launch choice cannot change between the two compiler rounds.
/// A dormant or unavailable request also compiles the new techniques.
pub(crate) fn temporal_requested(thread: &Thread) -> bool {
    OWNER.with(thread, |f| matches!(f.mode(), Some(Mode::Temporal(_))))
}

/// The actual frame can use those techniques only after both allocations.
pub(crate) fn upscaling(thread: &Thread) -> bool {
    OWNER.with(thread, |f| f.output(thread).is_some())
}

pub(super) fn start(thread: &Thread, scale: Scale) {
    if let Scale::Scaled(scale) = scale {
        if render_size::install(thread).is_ok() {
            OWNER.with(thread, |frame| *frame = Frame::Requested(scale));
        } else {
            line(&[Text("render scale: could not install, using native resolution")]);
        }
    }
}

pub fn on_targets_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(targets) = TargetsSize::at(ctx) else { return Flow::Continue };
    let Some(mode) = OWNER.with(thread, |frame| frame.mode()) else { return Flow::Continue };
    let next = mode.allocate(thread, &targets).unwrap_or(Frame::Unavailable(mode));
    if matches!(mode, Mode::Temporal(_)) {
        targets.force();
        crate::taa_accumulate::targets_replaced(thread);
    }
    if let Some(depth) = next.depth(thread) {
        let size = depth.size();
        let output = targets.asked();
        targets.make_at(size);
        line(&[Text("render scale: scene "), Dec(size.width), Text("x"), Dec(size.height),
               Text(", output "), Dec(output.width), Text("x"), Dec(output.height)]);
    } else if matches!(next, Frame::Unavailable(_)) {
        line(&[Text("render scale: cannot allocate scene targets, using native resolution")]);
    }
    // ThreadBound drops on this owning render thread, outside the lock.
    drop(OWNER.with(thread, |frame| core::mem::replace(frame, next)));
    Flow::Continue
}

/// Recreate the scene on first use and once per change into or out of
/// temporal AA. Native, FXAA and other AA choices keep window resolution.
pub fn on_output_setup(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let pending = OWNER.with(thread, |frame| frame.rebuild(render_size::temporal_enabled(thread)));
    if pending && let Some(output) = render_size::remake_targets(ctx) {
        let scene = OWNER.with(thread, |frame| frame.depth(thread).map(DepthTarget::size));
        render_size::resized_scene(ctx, scene.unwrap_or(output));
    }
    Flow::Continue
}

fn output_size(ctx: &Context<'_>, slot: OutputSlot) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |owner| {
        if let Some(output) = owner.output(thread) {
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
    OWNER.with(thread, |owner| {
        if let Some(output) = owner.output(thread) {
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
    let size = OWNER.with(thread, |frame| frame.depth(thread).map(DepthTarget::size));
    if let Some(size) = size {
        ctx.set_reg(crate::vostok::Reg::Edx, size.width);
        ctx.set_reg(crate::vostok::Reg::Eax, size.height);
    }
    Flow::Continue
}

/// Render with the scaled viewport and depth buffer.
pub fn on_output_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |owner| {
        if let Some(depth) = owner.depth(thread) {
            render_size::enter(thread, depth);
        }
    });
    Flow::Continue
}

/// `gbuffer.depth_texture`: a scaled frame's linear depth is copied from
/// its own depth-stencil.
pub fn on_depth_texture(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let texture = OWNER.with(thread, |owner| owner.depth(thread).and_then(DepthTarget::texture));
    if let Some(texture) = texture {
        render_size::copy_depth_from(ctx, texture);
    }
    Flow::Continue
}

/// `render.present_stage`: a scaled frame is done; the screen image and
/// Scaleform draw on the back buffer at the window's size.
pub fn on_present_stage(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    OWNER.with(thread, |owner| {
        if owner.depth(thread).is_some() {
            render_size::leave(thread);
        }
    });
    Flow::Continue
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

/// The scale the active frame uses, for the graphics menu's restart note.
pub(super) fn running(thread: &Thread) -> Scale {
    OWNER.with(thread, |frame| match frame {
        Frame::Native | Frame::Requested(_) | Frame::Unavailable(_) => Scale::Native,
        Frame::Supersampling(scale, _) => Scale::Scaled(Supersample(*scale)),
        Frame::WaitingForTaa(r) | Frame::Reconstructing(r, _) => Scale::Scaled(Temporal(*r)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporal_scales_round_once_and_resume_only_with_taa() {
        let hd = Size { width: 1920, height: 1080 };
        assert_eq!(Ratio::Percent85.size(hd), Some(Size { width: 1632, height: 918 }));
        assert_eq!(Ratio::Percent67.size(hd), Some(Size { width: 1286, height: 724 }));
        assert_eq!(Ratio::Percent67.size(Size { width: 1919, height: 1079 }), Some(Size { width: 1286, height: 722 }));
        assert_eq!(Ratio::Percent67.size(Size { width: u32::MAX, height: 768 }), None);
        let mode = Temporal(Ratio::Percent85);
        // These empty states own no resources. Keep the game-only
        // destructor for allocated frames out of the host test binary.
        use core::mem::ManuallyDrop;
        for taa in [true, false] {
            assert!(ManuallyDrop::new(Frame::Requested(mode)).rebuild(taa));
            assert_eq!(ManuallyDrop::new(Frame::WaitingForTaa(Ratio::Percent85)).rebuild(taa), taa);
            assert!(!ManuallyDrop::new(Frame::Unavailable(mode)).rebuild(taa));
        }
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
