//! The HUD keeps damage effects behind every interface element, even
//! while the interface is hidden. A grenade first darkens the scene
//! through mud, then adds a flash. Blending over transparent UI would
//! instead cover the scene with parts of the source textures.
#![forbid(unsafe_code)]

use super::{
    Plane,
    retained::Retained,
    shape::{self, Fill, Geometry, Part, Shape},
};
use ruffle_core::swf::{BlendMode, Color, ColorTransform};
use ruffle_render::{
    commands::{Command, CommandList, RenderBlendMode},
    error::Error,
};
use std::any::Any;
use tiny_skia as sk;

/// Scene operations for a premultiplied texture S scaled by opacity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SceneBlend {
    /// D * (1 - S.a + S.rgb)
    Multiply,
    /// min(1, D + S.rgb)
    Add,
}

/// A texture over a rectangle of the game scene. Sample the source
/// bilinearly and clamp at its outer edges.
#[derive(Clone, Debug)]
pub struct Effect {
    pub(crate) source: Plane,
    blend: SceneBlend,
    rect: sk::Rect,
    opacity: f32,
}

impl Effect {
    pub fn blend(&self) -> SceneBlend {
        self.blend
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.source.dimensions()
    }

    pub fn rgba(&self) -> &[u8] {
        self.source.rgba()
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    /// Left, top, width, height in physical pixels.
    pub fn rect(&self) -> (f32, f32, f32, f32) {
        (
            self.rect.left(),
            self.rect.top(),
            self.rect.width(),
            self.rect.height(),
        )
    }

    fn bitmap(command: &Command, blend: SceneBlend) -> Option<Self> {
        let Command::RenderShape { shape, transform } = command else {
            return None;
        };
        let shape = (shape.0.as_ref() as &dyn Any).downcast_ref::<Shape>()?;
        let [
            Part {
                path,
                geometry: Geometry::Area(_),
                fill:
                    Fill::Bitmap {
                        image,
                        repeat: sk::SpreadMode::Pad,
                        quality: sk::FilterQuality::Bilinear,
                        transform: uv,
                    },
            },
        ] = shape.parts.as_slice()
        else {
            return None;
        };
        let cx = &transform.color_transform;
        let opacity = cx.a_multiply.to_f32();
        let m = shape::matrix(transform.matrix);
        if *cx
            != (ColorTransform {
                a_multiply: cx.a_multiply,
                ..ColorTransform::IDENTITY
            })
            || !(0.0..=1.0).contains(&opacity)
            || transform.perspective_projection.is_some()
            || !uv.is_identity()
            || m.has_skew()
            || m.sx <= 0.
            || m.sy <= 0.
        {
            return None;
        }
        let source = Plane::new(image.snapshot());
        let (w, h) = source.dimensions();
        if shape::rectangle(path)? != sk::Rect::from_xywh(0., 0., w as f32, h as f32)? {
            return None;
        }
        let rect = sk::Rect::from_xywh(m.tx, m.ty, m.sx * w as f32, m.sy * h as f32)?;
        // A D3D11 viewport may extend off screen within these bounds.
        if rect.left() < -16384.
            || rect.top() < -16384.
            || rect.right() > 32767.
            || rect.bottom() > 32767.
            || rect.width() > 16384.
            || rect.height() > 16384.
        {
            return None;
        }
        Some(Self {
            source,
            blend,
            rect,
            opacity,
        })
    }
}

fn scene_blend(mode: &RenderBlendMode) -> Option<SceneBlend> {
    match mode {
        RenderBlendMode::Builtin(BlendMode::Multiply) => Some(SceneBlend::Multiply),
        RenderBlendMode::Builtin(BlendMode::Add) => Some(SceneBlend::Add),
        _ => None,
    }
}

// A product of multiply groups has the same factors with or without
// grouping. The four damage textures stay resident while their opacities
// animate. Never pull a different blend mode out of an isolated group.
fn flatten(
    group: &CommandList,
    blend: SceneBlend,
    depth: usize,
    out: &mut Vec<Effect>,
) -> Option<()> {
    if depth > 8 {
        return None;
    }
    if let [child] = group.commands.as_slice()
        && let Some(bitmap) = Effect::bitmap(child, blend)
    {
        out.push(bitmap);
        return Some(());
    }
    for command in &group.commands {
        let Command::Blend(children, mode) = command else {
            return None;
        };
        if scene_blend(mode)? != blend {
            return None;
        }
        flatten(children, blend, depth + 1, out)?;
    }
    Some(())
}

pub(super) fn take(
    commands: &mut CommandList,
    (w, h): (u32, u32),
    cache: &mut Option<Retained>,
) -> Result<Vec<Effect>, Error> {
    let mut count = 0;
    let mut effects = Vec::new();
    let mut previous = cache.take();
    for command in &mut commands.commands {
        let Command::Blend(group, mode) = command else {
            break;
        };
        let Some(blend) = scene_blend(mode) else {
            break;
        };
        count += 1;
        let checkpoint = effects.len();
        if flatten(group, blend, 0, &mut effects).is_some() {
            continue;
        }
        effects.truncate(checkpoint);
        // Masks and other complex groups still need normal rasterization.
        // Only retain one full-size surface across frames.
        let mut retained = previous.take();
        let source = Retained::draw(
            &mut retained,
            (w, h),
            Color::from_rgba(0),
            std::mem::take(group),
            super::grid::Units::PIXELS,
            super::retained::Storage::Game,
        )?;
        if cache.is_none() {
            *cache = retained;
        }
        effects.push(Effect {
            source,
            blend,
            opacity: 1.,
            rect: sk::Rect::from_xywh(0., 0., w as f32, h as f32).ok_or(Error::TooLarge)?,
        });
    }
    commands.commands.drain(..count);
    Ok(effects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruffle_render::{commands::CommandHandler, matrix::Matrix};

    #[test]
    fn only_leading_scene_groups_can_reach_the_game() {
        let mut commands = CommandList::new();
        let mut group = CommandList::new();
        group.draw_rect(Color::RED, Matrix::scale(2., 2.));
        let mode = RenderBlendMode::Builtin(BlendMode::Multiply);
        commands.blend(group.clone(), mode.clone());
        let add = RenderBlendMode::Builtin(BlendMode::Add);
        let mut spark = CommandList::new();
        spark.draw_rect(Color::BLUE, Matrix::scale(2., 2.));
        commands.blend(spark.clone(), add.clone());
        // A nested addition inside an isolated multiply is part of
        // its source. It must not be added directly to the scene.
        let mut isolated = CommandList::new();
        isolated.blend(spark, add.clone());
        commands.blend(isolated, mode.clone());
        commands.draw_rect(Color::BLUE, Matrix::scale(2., 2.));
        commands.blend(group.clone(), mode);
        commands.blend(group, add);
        let mut cache = None;
        let effects = take(&mut commands, (2, 2), &mut cache).unwrap();
        assert_eq!(effects.len(), 3);
        assert_eq!(effects[0].blend(), SceneBlend::Multiply);
        assert_eq!(&effects[0].rgba()[..4], &[255, 0, 0, 255]);
        assert_eq!(effects[1].blend(), SceneBlend::Add);
        assert_eq!(effects[2].blend(), SceneBlend::Multiply);
        assert_eq!(&effects[2].rgba()[..4], &[0, 0, 255, 255]);
        assert_eq!(commands.commands.len(), 3);
        assert!(cache.is_some());
        assert!(take(&mut commands, (2, 2), &mut cache).unwrap().is_empty());
        assert!(cache.is_none());
        assert_eq!(commands.commands.len(), 3);
    }
}
