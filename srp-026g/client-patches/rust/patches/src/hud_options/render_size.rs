//! Supersampling of the scene before the native-size HUD.
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, Lock, NoExit, Thread, ThreadBound};
use crate::vostok::frame_warp::SceneDepth;
use crate::vostok::log::{line, Piece::*};
use crate::vostok::render_size::{self, DepthTarget, Size, TargetsSize};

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

enum Frame {
    Native,
    Requested(Factor),
    Unavailable(Factor),
    Scaled(Factor, ThreadBound<DepthTarget>),
}

impl Frame {
    fn depth(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self { Self::Scaled(_, target) => target.get(thread), _ => None }
    }
}

static OWNER: Lock<Frame> = Lock::new(Frame::Native);

pub(super) fn start(thread: &Thread, scale: Scale) {
    if let Scale::Supersample(scale) = scale {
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
    OWNER.with(thread, |frame| {
        let scale = match frame {
            Frame::Native => return,
            Frame::Requested(scale) | Frame::Unavailable(scale) | Frame::Scaled(scale, _) => *scale,
        };
        let output = targets.asked();
        let depth = scale.size(output).and_then(|size| DepthTarget::make(thread, size));
        let next = match depth {
            Some(depth) => {
                let size = depth.size();
                targets.make_at(size);
                line(&[Text("render scale: scene "), Dec(size.width), Text("x"), Dec(size.height),
                       Text(", output "), Dec(output.width), Text("x"), Dec(output.height)]);
                Frame::Scaled(scale, ThreadBound::new(thread, depth))
            }
            None => {
                line(&[Text("render scale: cannot allocate scene depth, using native resolution")]);
                Frame::Unavailable(scale)
            }
        };
        if let Frame::Scaled(_, old) = core::mem::replace(frame, next) {
            drop(old.into_inner(thread));
        }
    });
    Flow::Continue
}

/// The window constructor can create native targets before set_size has to resize it.
/// Force the ordinary resize once in that case, before the first scene is bound.
pub fn on_output_setup(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let pending = OWNER.with(ctx.thread(), |frame| matches!(frame, Frame::Requested(_)));
    if pending {
        // set_size constructs the targets and transitions Requested. A frame
        // without a window leaves the request ready for the first real frame.
        render_size::remake_targets(ctx);
    }
    Flow::Continue
}

/// The depth the frame's scene drew into, for the frame warp's mask (patch
/// 420, the render thread): render scale's own while it scales, else the
/// render output's. None for a scaled frame whose target is another thread's
/// (the render thread makes it: not met).
pub fn scene_depth(thread: &Thread) -> Option<SceneDepth> {
    OWNER.with(thread, |frame| match frame {
        Frame::Scaled(_, target) => target.get(thread).and_then(DepthTarget::texture).map(SceneDepth::Scaled),
        Frame::Native | Frame::Requested(_) | Frame::Unavailable(_) => Some(SceneDepth::Output),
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


impl super::ListChoice for Scale {
    const ALL: &'static [Self] = &[
        Self::Native, Self::Supersample(Factor::Percent125), Self::Supersample(Factor::Percent150),
    ];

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

/// The scale the active frame uses, for the graphics menu's restart note.
pub(super) fn running(thread: &Thread) -> Scale {
    OWNER.with(thread, |frame| match frame {
        Frame::Native | Frame::Requested(_) | Frame::Unavailable(_) => Scale::Native,
        Frame::Scaled(scale, _) => Scale::Supersample(*scale),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supersampling_uses_even_targets_within_the_device_limit() {
        let hd = Size { width: 1920, height: 1080 };
        assert_eq!(Factor::Percent125.size(hd), Some(Size { width: 2400, height: 1350 }));
        assert_eq!(Factor::Percent150.size(hd), Some(Size { width: 2880, height: 1620 }));
        assert_eq!(Factor::Percent150.size(Size { width: 8192, height: 720 }), None);
        assert_eq!(Factor::Percent125.size(Size { width: u32::MAX, height: 720 }), None);
    }
}
