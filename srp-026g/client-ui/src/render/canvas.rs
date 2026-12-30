//! Execute one display list in order. Stencil geometry is replayed after its
//! children to clear a GPU mask. Here the last pop just releases the layer.

use super::{
    Region, Texture,
    bitmap::Brush,
    grid::{self, Units},
    shape::{self, Geometry, Shape, Skin},
    stencil::Stencil,
    surface,
    target::Target,
};
use ruffle_render::{
    backend::ShapeHandle,
    bitmap::{BitmapHandle, PixelSnapping},
    commands::{CommandHandler, CommandList, RenderBlendMode},
    error::Error,
    lines,
    matrix::Matrix,
    transform::Transform,
};
use std::any::Any;
use swf::{BlendMode, Color};
use tiny_skia as sk;

enum Clip {
    Recording(Stencil),
    Active(Stencil),
    Clearing,
}

pub(super) struct Canvas<'a> {
    image: &'a mut sk::Pixmap,
    units: Units,
    damage: Option<Region>,
    clips: Vec<Clip>,
    unused: Vec<Stencil>,
    result: Result<(), Error>,
}

impl Canvas<'_> {
    pub fn draw(image: &mut sk::Pixmap, commands: CommandList) -> Result<(), Error> {
        Self::paint(image, commands, &mut Vec::new(), Units::PIXELS, None)
    }

    pub fn paint(
        image: &mut sk::Pixmap,
        commands: CommandList,
        stencils: &mut Vec<Stencil>,
        units: Units,
        damage: Option<Region>,
    ) -> Result<(), Error> {
        #[cfg(windows)]
        let _time = crate::trace::Work::Drawing.begin();
        let mut canvas = Canvas {
            image,
            units,
            damage,
            clips: Vec::new(),
            unused: std::mem::take(stencils),
            result: Ok(()),
        };
        commands.execute(&mut canvas);
        canvas.result?;
        if canvas.clips.is_empty() {
            *stencils = canvas.unused;
            Ok(())
        } else {
            Err(Error::UnknownType)
        }
    }

    fn layer(&self, commands: CommandList) -> Result<sk::Pixmap, Error> {
        let mut image = surface(self.image.width(), self.image.height())?;
        Self::paint(
            &mut image,
            commands,
            &mut Vec::new(),
            self.units,
            self.damage,
        )?;
        Ok(image)
    }

    fn composite(&mut self, layer: &sk::Pixmap, blend_mode: sk::BlendMode) {
        let clip = match self.clips.last() {
            Some(Clip::Clearing) => return,
            Some(Clip::Active(mask)) => Some(&mask.mask),
            _ => None,
        };
        if clip.is_none() && super::composite::over(self.image, layer, blend_mode) {
            return;
        }
        self.image.draw_pixmap(
            0,
            0,
            layer.as_ref(),
            &sk::PixmapPaint {
                blend_mode,
                ..Default::default()
            },
            sk::Transform::identity(),
            clip,
        );
    }

    fn rect(&mut self, rect: sk::Rect, transform: sk::Transform, brush: Brush<'_>) {
        let mask = match self.clips.last_mut() {
            Some(Clip::Clearing) => return,
            Some(Clip::Recording(mask)) => {
                mask.fill(
                    &sk::PathBuilder::from_rect(rect),
                    sk::FillRule::Winding,
                    transform,
                );
                return;
            }
            Some(Clip::Active(mask)) => Some(&mask.mask),
            None => None,
        };
        let mut target = Target {
            image: self.image,
            mask,
            damage: self.damage,
        };
        if brush.try_rect(&mut target, rect, transform) {
            return;
        }
        let path = sk::PathBuilder::from_rect(rect);
        match target.fade(&path, &brush, sk::FillRule::Winding, transform) {
            Ok(true) => {}
            Ok(false) => target.rect(rect, &brush.paint(), transform),
            Err(error) => self.result = Err(error),
        }
    }

    fn group(&mut self, commands: CommandList, mode: RenderBlendMode) -> Result<(), Error> {
        #[cfg(windows)]
        let _time = crate::trace::Work::Blend.begin();
        use sk::BlendMode as B;
        if matches!(mode, RenderBlendMode::Builtin(BlendMode::Normal))
            || matches!(self.clips.last(), Some(Clip::Recording(_)))
        {
            commands.execute(self);
            return Ok(());
        }
        let mut layer = self.layer(commands)?;
        let mode = match mode {
            RenderBlendMode::Shader(_) => return Err(Error::Unimplemented("blend shader".into())),
            RenderBlendMode::Builtin(mode) => match mode {
                BlendMode::Normal | BlendMode::Layer => B::SourceOver,
                BlendMode::Multiply => B::Multiply,
                BlendMode::Screen => B::Screen,
                BlendMode::Lighten => B::Lighten,
                BlendMode::Darken => B::Darken,
                BlendMode::Difference => B::Difference,
                BlendMode::Add => B::Plus,
                BlendMode::Alpha => B::DestinationIn,
                BlendMode::Erase => B::DestinationOut,
                BlendMode::Overlay => B::Overlay,
                BlendMode::HardLight => B::HardLight,
                BlendMode::Invert => {
                    // Difference with white, modulated by source alpha.
                    for pixel in layer.pixels_mut() {
                        let a = pixel.alpha();
                        *pixel = sk::ColorU8::from_rgba(255, 255, 255, a).premultiply();
                    }
                    B::Difference
                }
                BlendMode::Subtract => {
                    let mask = match self.clips.last() {
                        Some(Clip::Active(mask)) => Some(mask.mask.data()),
                        Some(Clip::Clearing) => return Ok(()),
                        _ => None,
                    };
                    for (i, (dst, src)) in self
                        .image
                        .data_mut()
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(layer.data().as_chunks::<4>().0.iter())
                        .enumerate()
                    {
                        let coverage = u16::from(mask.map_or(255, |m| m[i]));
                        for k in 0..3 {
                            dst[k] =
                                dst[k].saturating_sub((u16::from(src[k]) * coverage / 255) as u8);
                        }
                    }
                    return Ok(());
                }
            },
        };
        self.composite(&layer, mode);
        Ok(())
    }
}

impl CommandHandler for Canvas<'_> {
    fn render_bitmap(
        &mut self,
        bitmap: BitmapHandle,
        mut transform: Transform,
        smoothing: bool,
        pixel_snapping: PixelSnapping,
    ) {
        if matches!(self.clips.last(), Some(Clip::Clearing)) {
            return;
        }
        let Some(texture) = Texture::from(&bitmap) else {
            self.result = Err(Error::UnknownType);
            return;
        };
        let image = texture.snapshot();
        #[cfg(windows)]
        let _time = crate::trace::Work::Bitmap.begin();
        #[cfg(windows)]
        let _label = _time.as_ref().and_then(|_| {
            use super::text::Content;
            match texture.content() {
                Content::Text => crate::trace::Work::Label.begin(),
                Content::Mixed => crate::trace::Work::Mixed.begin(),
                Content::Art => None,
            }
        });
        pixel_snapping.apply(&mut transform.matrix);
        let (pixels, opacity) = shape::tinted(&image, &transform.color_transform);
        let brush = Brush::Bitmap {
            image: &pixels,
            opacity,
            quality: shape::quality(smoothing),
            spread: sk::SpreadMode::Pad,
            transform: sk::Transform::identity(),
        };
        if let Some(rect) = sk::Rect::from_xywh(0., 0., image.width() as f32, image.height() as f32)
        {
            self.rect(rect, shape::matrix(transform.matrix), brush);
        }
    }

    fn render_stage3d(&mut self, _: BitmapHandle, _: Transform) {
        self.result = Err(Error::Unimplemented("Stage3D".into()));
    }

    fn render_shape(&mut self, shape: ShapeHandle, transform: Transform) {
        if matches!(self.clips.last(), Some(Clip::Clearing)) {
            return;
        }
        let Some(shape) = (shape.0.as_ref() as &dyn Any).downcast_ref::<Shape>() else {
            self.result = Err(Error::UnknownType);
            return;
        };
        let matrix = shape::matrix(transform.matrix);
        #[cfg(windows)]
        let _time = crate::trace::Work::Shape.begin();
        for part in &shape.parts {
            #[cfg(windows)]
            let _part = _time.as_ref().and_then(|_| {
                use super::shape::Fill;
                use crate::trace::Work;
                match (shape.grid, &part.fill) {
                    (Some(Skin::Frame(_)), _) => Work::Border,
                    (Some(Skin::Bitmap(_)), _) => Work::Grid,
                    _ if shape.glyph => Work::Glyph,
                    (_, Fill::Solid(_)) => Work::Solid,
                    (_, Fill::Bitmap { .. }) => Work::BitmapFill,
                    (_, Fill::Linear(_) | Fill::Radial(..)) => Work::Gradient,
                }
                .begin()
            });
            let projected = match shape.grid {
                Some(Skin::Frame(g)) => grid::project(&part.path, g, matrix, self.units),
                _ => None,
            };
            let (path, matrix) = match &projected {
                Some(path) => (path, sk::Transform::identity()),
                None => (&part.path, matrix),
            };
            let clip = match self.clips.last_mut() {
                Some(Clip::Recording(mask)) => {
                    if let Geometry::Area(rule) = part.geometry {
                        mask.fill(path, rule, matrix);
                    }
                    continue;
                }
                Some(Clip::Active(mask)) => Some(&mask.mask),
                _ => None,
            };
            part.fill.paint(&transform.color_transform, |brush| {
                let mut target = Target {
                    image: self.image,
                    mask: clip,
                    damage: self.damage,
                };
                if shape.grid.is_none()
                    && matches!(part.geometry, Geometry::Area(_))
                    && matches!(brush, Brush::Bitmap { .. })
                    && let Some(rect) = shape::rectangle(path)
                    && brush.try_rect(&mut target, rect, matrix)
                {
                    return;
                }
                let center = match shape.grid {
                    Some(Skin::Bitmap(grid)) => brush.center(grid),
                    _ => None,
                };
                if let (None, Geometry::Area(rule)) = (shape.grid, &part.geometry) {
                    match target.fade(path, &brush, *rule, matrix) {
                        Ok(true) => return,
                        Ok(false) => {}
                        Err(error) => {
                            self.result = Err(error);
                            return;
                        }
                    }
                }
                let paint = brush.paint();
                if let Some(Skin::Bitmap(grid)) = shape.grid
                    && grid::paint(
                        &mut target,
                        path.bounds(),
                        grid,
                        matrix,
                        self.units,
                        &paint,
                        center,
                    )
                {
                    return;
                }
                match &part.geometry {
                    Geometry::Area(rule) => target.area(path, &paint, *rule, matrix),
                    Geometry::Stroke(stroke) => {
                        self.image.stroke_path(path, &paint, stroke, matrix, clip)
                    }
                }
            });
        }
    }

    fn render_alpha_mask(&mut self, maskee: CommandList, mask: CommandList) {
        #[cfg(windows)]
        let _time = crate::trace::Work::Alpha.begin();
        match self.layer(maskee).and_then(|mut source| {
            let alpha = self.layer(mask)?;
            source.apply_mask(&sk::Mask::from_pixmap(alpha.as_ref(), sk::MaskType::Alpha));
            Ok(source)
        }) {
            Ok(source) => self.composite(&source, sk::BlendMode::SourceOver),
            Err(error) => self.result = Err(error),
        }
    }

    fn draw_rect(&mut self, color: Color, matrix: Matrix) {
        self.rect(
            sk::Rect::from_xywh(0., 0., 1., 1.).unwrap(),
            shape::matrix(matrix),
            Brush::Shader(sk::Shader::SolidColor(shape::color(color))),
        );
    }
    fn draw_line(&mut self, color: Color, matrix: Matrix) {
        lines::emulate_line(self, color, matrix);
    }
    fn draw_line_rect(&mut self, color: Color, matrix: Matrix) {
        lines::emulate_line_rect(self, color, matrix);
    }

    fn push_mask(&mut self) {
        #[cfg(windows)]
        let _time = crate::trace::Work::Mask.begin();
        let next = match self.unused.pop() {
            Some(mut mask) => {
                mask.clear();
                Some(mask)
            }
            None => Stencil::new(self.image.width(), self.image.height()),
        };
        match next {
            Some(mask) => self.clips.push(Clip::Recording(mask)),
            None => self.result = Err(Error::TooLarge),
        }
    }
    fn activate_mask(&mut self) {
        #[cfg(windows)]
        let _time = crate::trace::Work::Mask.begin();
        let Some(Clip::Recording(mut mask)) = self.clips.pop() else {
            self.result = Err(Error::UnknownType);
            return;
        };
        if let Some(Clip::Active(parent)) = self.clips.last() {
            mask.intersect(parent);
        }
        self.clips.push(Clip::Active(mask));
    }
    fn deactivate_mask(&mut self) {
        if let Some(Clip::Active(mask)) = self.clips.pop() {
            self.unused.push(mask);
            self.clips.push(Clip::Clearing);
        } else {
            self.result = Err(Error::UnknownType);
        }
    }
    fn pop_mask(&mut self) {
        if !matches!(self.clips.pop(), Some(Clip::Clearing)) {
            self.result = Err(Error::UnknownType);
        }
    }
    fn blend(&mut self, commands: CommandList, mode: RenderBlendMode) {
        if let Err(e) = self.group(commands, mode) {
            self.result = Err(e);
        }
    }
}
