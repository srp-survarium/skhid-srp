//! The scene drawn at a size other than the output's: supersampled before
//! the native-size HUD (render scale), and drawn with the frame warp's margin
//! around the picture shown (docs/notes/frame-warp.md, "The margin").
#![forbid(unsafe_code)]

use crate::frame_warp::margin::{Crop, Margin};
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

impl Scale {
    /// The picture shown's size in the scene's pixels: the output's, or
    /// render scale's supersampled size.
    fn shown(self, output: Size) -> Option<Size> {
        match self {
            Scale::Native => Some(output),
            Scale::Supersample(factor) => factor.size(output),
        }
    }
}

/// How the scene is drawn when not at the output's own size: render scale's
/// factor and the frame warp's margin (`Margin::None` without the switch or
/// at 0). Never both Native and None: that frame is the output's
/// ([`Frame::Native`]).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    scale: Scale,
    margin: Margin,
}

impl Shape {
    fn of(scale: Scale, margin: Margin) -> Option<Shape> {
        (scale != Scale::Native || margin != Margin::None).then_some(Shape { scale, margin })
    }
}

enum Frame {
    Native,
    Requested(Shape),
    Unavailable(Shape),
    /// The frame's targets made at the shape's size: the picture shown is
    /// `crop`'s part of them, `depth` their depth-stencil.
    Drawn(Shape, Crop, ThreadBound<DepthTarget>),
}

impl Frame {
    fn depth(&self, thread: &Thread) -> Option<&DepthTarget> {
        match self { Self::Drawn(_, _, target) => target.get(thread), _ => None }
    }
}

static OWNER: Lock<Frame> = Lock::new(Frame::Native);

/// The process's start (patch 83's, before the frame warp's): render scale
/// from user.cfg.
pub(super) fn start(thread: &Thread, scale: Scale) {
    if let Some(shape) = Shape::of(scale, Margin::None) {
        if render_size::install(thread).is_ok() {
            OWNER.with(thread, |frame| *frame = Frame::Requested(shape));
        } else {
            line(&[Text("render scale: could not install, using native resolution")]);
        }
    }
}

/// Why [`start_margin`] drew no margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarginRefused {
    /// The sites refused (or the device exists already).
    Install,
    /// Not at the process's start: the targets may be made.
    NotTheStart,
}

/// The frame warp's start (patch 420, `memory.arenas_ready`, after patch
/// 83's): the scene drawn with `margin` around the picture shown, at
/// render scale's size or the output's. The scene's size is decided before
/// the device and kept for the run.
pub fn start_margin(thread: &Thread, margin: Margin) -> Result<(), MarginRefused> {
    let Some(shape) = Shape::of(Scale::Native, margin) else { return Ok(()) };
    render_size::install(thread).map_err(|_| MarginRefused::Install)?;
    OWNER.with(thread, |frame| match frame {
        Frame::Native => {
            *frame = Frame::Requested(shape);
            Ok(())
        }
        Frame::Requested(asked) => {
            asked.margin = margin;
            Ok(())
        }
        Frame::Unavailable(_) | Frame::Drawn(..) => Err(MarginRefused::NotTheStart),
    })
}

pub fn on_targets_size(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(targets) = TargetsSize::at(ctx) else { return Flow::Continue };
    OWNER.with(thread, |frame| {
        let shape = match frame {
            Frame::Native => return,
            Frame::Requested(shape) | Frame::Unavailable(shape) | Frame::Drawn(shape, ..) => *shape,
        };
        let output = targets.asked();
        let next = match make(thread, shape, output) {
            Some((crop, depth)) => {
                let size = depth.size();
                targets.make_at(size);
                tell(shape, crop, size, output);
                Frame::Drawn(shape, crop, ThreadBound::new(thread, depth))
            }
            None => {
                line(&[Text("render scale: cannot allocate scene depth, using native resolution")]);
                Frame::Unavailable(shape)
            }
        };
        if let Frame::Drawn(_, _, old) = core::mem::replace(frame, next) {
            drop(old.into_inner(thread));
        }
    });
    Flow::Continue
}

/// The frame's crop and depth for `shape` at `output`; a margin that would
/// pass the device's largest side is left out (said).
fn make(thread: &Thread, shape: Shape, output: Size) -> Option<(Crop, DepthTarget)> {
    let shown = shape.scale.shown(output)?;
    let crop = shape.margin.around(shown).unwrap_or_else(|| {
        line(&[Text("frame warp margin: the frame would pass 8192 pixels a side: drawn without the margin, scene "),
               Dec(shown.width), Text("x"), Dec(shown.height)]);
        Crop::Whole
    });
    let depth = DepthTarget::make(thread, crop.frame(shown))?;
    Some((crop, depth))
}

fn tell(shape: Shape, crop: Crop, frame: Size, output: Size) {
    match (shape.margin, crop) {
        (Margin::Percent(percent), Crop::Middle { shown, origin }) => line(&[
            Text("frame warp margin: "), Dec(percent.get()), Text(" % (SKHID_FRAME_WARP_MARGIN): the frame drawn "),
            Dec(frame.width), Text("x"), Dec(frame.height), Text(", the picture shown its middle "), Dec(shown.width),
            Text("x"), Dec(shown.height), Text(" from "), Dec(origin[0]), Text(", "), Dec(origin[1]),
            Text(" (the projection widened by the frame over the picture on each axis), output "), Dec(output.width),
            Text("x"), Dec(output.height),
        ]),
        _ => line(&[Text("render scale: scene "), Dec(frame.width), Text("x"), Dec(frame.height),
                    Text(", output "), Dec(output.width), Text("x"), Dec(output.height)]),
    }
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
/// 420, the render thread): our own while the scene is not the output's
/// size, else the render output's. None for such a frame whose target is
/// another thread's (the render thread makes it: not met).
pub fn scene_depth(thread: &Thread) -> Option<SceneDepth> {
    OWNER.with(thread, |frame| match frame {
        Frame::Drawn(_, _, target) => target.get(thread).and_then(DepthTarget::texture).map(SceneDepth::Own),
        Frame::Native | Frame::Requested(_) | Frame::Unavailable(_) => Some(SceneDepth::Output),
    })
}

/// Where the picture shown is in the frame's targets (the margin's crop;
/// the whole frame without one).
pub fn scene_crop(thread: &Thread) -> Crop {
    OWNER.with(thread, |frame| match frame {
        Frame::Drawn(_, crop, _) => *crop,
        Frame::Native | Frame::Requested(_) | Frame::Unavailable(_) => Crop::Whole,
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
        Frame::Drawn(shape, ..) => shape.scale,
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

    /// The margin goes around render scale's scene: the picture shown is
    /// the scaled scene, the frame it and the margin.
    #[test]
    fn the_margin_is_around_render_scales_scene() {
        let hd = Size { width: 1920, height: 1080 };
        let shown = Scale::Supersample(Factor::Percent125).shown(hd).unwrap();
        let crop = Margin::DEFAULT.around(shown).unwrap();
        assert_eq!((shown, crop.frame(shown), crop.origin()), (Size { width: 2400, height: 1350 }, Size { width: 3024, height: 1686 }, [312, 168]));
        assert!(Shape::of(Scale::Native, Margin::None).is_none());
        assert!(Shape::of(Scale::Native, Margin::DEFAULT).is_some());
    }
}
