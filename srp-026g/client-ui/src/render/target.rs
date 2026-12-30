//! A large panel can intersect a dirty tile by a single pixel. Restrict
//! rectangular fills to that repaint without moving the texture, changing
//! pixel centres, or cropping any stencil. The ordinary draw restores
//! clean tiles afterwards, including the guard around the dirty region.
#![forbid(unsafe_code)]

use super::{Region, bitmap::Brush, shape, surface};
use ruffle_render::error::Error;
use tiny_skia as sk;

pub(super) struct Target<'a> {
    pub image: &'a mut sk::Pixmap,
    pub mask: Option<&'a sk::Mask>,
    pub damage: Option<Region>,
}

impl Target<'_> {
    fn clip(&self, rect: sk::Rect, m: sk::Transform) -> Option<sk::Rect> {
        let Some(area) = self.damage else {
            return Some(rect);
        };
        // Keep the original transform for both path and shader. Only
        // shorten axis-aligned edges well outside the retained pixels.
        if m.kx != 0. || m.ky != 0. || m.sx <= 0. || m.sy <= 0. {
            return Some(rect);
        }
        let Some(limit) = sk::Rect::from_ltrb(
            (area.left as f32 - 2. - m.tx) / m.sx,
            (area.top as f32 - 2. - m.ty) / m.sy,
            (area.right as f32 + 2. - m.tx) / m.sx,
            (area.bottom as f32 + 2. - m.ty) / m.sy,
        ) else {
            return Some(rect);
        };
        rect.intersect(&limit)
    }

    pub fn rect(&mut self, rect: sk::Rect, paint: &sk::Paint<'_>, matrix: sk::Transform) {
        if let Some(clipped) = self.clip(rect, matrix) {
            self.image.fill_rect(clipped, paint, matrix, self.mask);
        }
    }

    pub fn area(
        &mut self,
        path: &sk::Path,
        paint: &sk::Paint<'_>,
        rule: sk::FillRule,
        matrix: sk::Transform,
    ) {
        let trimmed;
        let mut path = path;
        if self.damage.is_some()
            && let Some(bounds) = shape::rectangle(path)
        {
            let Some(rect) = self.clip(bounds, matrix) else {
                return;
            };
            if rect != bounds {
                trimmed = sk::PathBuilder::from_rect(rect);
                path = &trimmed;
            }
        }
        self.image.fill_path(path, paint, rule, matrix, self.mask);
    }

    /// A bitmap fill that may be faded. The rasterizer keeps a pattern's
    /// opacity where it keeps the coverage of a pixel that an edge cuts
    /// (`RasterPipelineBlitter::blit_anti_h`), and so forgets it there: a
    /// picture that had faded away left its outline. Such a shape is drawn
    /// whole on a layer of its own, and the layer in its strength. `false`
    /// when no edge cuts a pixel or nothing fades.
    pub fn fade(
        &mut self,
        path: &sk::Path,
        brush: &Brush<'_>,
        rule: sk::FillRule,
        matrix: sk::Transform,
    ) -> Result<bool, Error> {
        let Some((full, opacity)) = brush.faded() else {
            return Ok(false);
        };
        if shape::rectangle(path).is_some_and(|rect| on_whole_pixels(rect, matrix)) {
            return Ok(false);
        }
        // The layer holds the whole shape, whatever part of it is repainted.
        let screen = sk::Rect::from_xywh(
            0.,
            0.,
            self.image.width() as f32,
            self.image.height() as f32,
        );
        let Some(area) = path
            .clone()
            .transform(matrix)
            .and_then(|path| path.bounds().intersect(&screen?))
            .and_then(|r| {
                sk::Rect::from_ltrb(
                    r.left().floor(),
                    r.top().floor(),
                    r.right().ceil(),
                    r.bottom().ceil(),
                )
            })
            .filter(|r| opacity > 0. && r.width() > 0. && r.height() > 0.)
        else {
            return Ok(true);
        };
        let mut layer = surface(area.width() as u32, area.height() as u32)?;
        layer.fill_path(
            path,
            &full.paint(),
            rule,
            matrix.post_translate(-area.left(), -area.top()),
            None,
        );
        self.image.draw_pixmap(
            area.left() as i32,
            area.top() as i32,
            layer.as_ref(),
            &sk::PixmapPaint {
                opacity,
                ..Default::default()
            },
            sk::Transform::identity(),
            self.mask,
        );
        Ok(true)
    }
}

/// No edge of the rectangle cuts a pixel, but for what rounding leaves.
fn on_whole_pixels(rect: sk::Rect, m: sk::Transform) -> bool {
    !m.has_skew()
        && [
            rect.left() * m.sx + m.tx,
            rect.top() * m.sy + m.ty,
            rect.right() * m.sx + m.tx,
            rect.bottom() * m.sy + m.ty,
        ]
        .iter()
        .all(|side| (side - side.round()).abs() < 1. / 512.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faded_picture_fades_at_its_edges_too() {
        let mut picture = sk::Pixmap::new(12, 7).unwrap();
        picture.fill(sk::Color::WHITE);
        let path = sk::PathBuilder::from_rect(sk::Rect::from_xywh(0., 0., 12., 7.).unwrap());
        let brush = |opacity| Brush::Bitmap {
            image: &picture,
            opacity,
            quality: sk::FilterQuality::Bilinear,
            spread: sk::SpreadMode::Pad,
            transform: sk::Transform::identity(),
        };
        // A stroke of the HUD's hit marker, turned by an eighth, and an
        // upright one between two pixels.
        for matrix in [
            sk::Transform::from_row(0.7, 0.7, -0.7, 0.7, 12.3, 2.1),
            sk::Transform::from_translate(3.5, 4.25),
        ] {
            let draw = |opacity| {
                let mut image = sk::Pixmap::new(24, 24).unwrap();
                let mut target = Target {
                    image: &mut image,
                    mask: None,
                    damage: None,
                };
                let rule = sk::FillRule::Winding;
                let brush = brush(opacity);
                if !target.fade(&path, &brush, rule, matrix).unwrap() {
                    target.area(&path, &brush.paint(), rule, matrix);
                }
                image
            };
            let full = draw(1.);
            let cut = |p: &&sk::PremultipliedColorU8| (1..255).contains(&p.alpha());
            assert!(full.pixels().iter().filter(cut).count() > 8);
            for opacity in [0.5, 0.05] {
                let faded = draw(opacity);
                for (whole, part) in full.pixels().iter().zip(faded.pixels()) {
                    let wanted = f32::from(whole.alpha()) * opacity;
                    assert!((f32::from(part.alpha()) - wanted).abs() <= 1.);
                }
            }
            assert!(draw(0.).data().iter().all(|&byte| byte == 0));
        }
    }

    #[test]
    fn a_fractional_pattern_keeps_its_sampling_origin_inside_the_repaint() {
        let mut pattern = sk::Pixmap::new(19, 13).unwrap();
        for (i, p) in pattern.pixels_mut().iter_mut().enumerate() {
            *p = sk::Color::from_rgba8(i as u8, 63, 180, 193)
                .premultiply()
                .to_color_u8();
        }
        let paint = sk::Paint {
            shader: sk::Pattern::new(
                pattern.as_ref(),
                sk::SpreadMode::Repeat,
                sk::FilterQuality::Bilinear,
                0.73,
                sk::Transform::from_scale(0.65, 1.21),
            ),
            ..Default::default()
        };
        let rect = sk::Rect::from_ltrb(0., 0., 190.75, 181.5).unwrap();
        let path = sk::PathBuilder::from_rect(rect);
        let area = Region {
            left: 32,
            top: 64,
            right: 128,
            bottom: 96,
        };
        for matrix in [
            sk::Transform::identity(),
            sk::Transform::from_row(1.75, 0., 0., 0.73, -6.75, 1.15),
            sk::Transform::from_row(0.44, 0., 0., 0.46, 45.25, 23.8),
            sk::Transform::from_row(0.94, 0.18, 0.04, 0.92, 0.7, -4.9),
        ] {
            for vector in [false, true] {
                let draw = |damage| {
                    let mut image = sk::Pixmap::new(173, 131).unwrap();
                    let mut target = Target {
                        image: &mut image,
                        mask: None,
                        damage,
                    };
                    if vector {
                        target.area(&path, &paint, sk::FillRule::EvenOdd, matrix);
                    } else {
                        target.rect(rect, &paint, matrix);
                    }
                    image
                };
                let full = draw(None);
                let trimmed = draw(Some(area));
                for y in area.top..area.bottom {
                    let row = (y * 173 + area.left)..(y * 173 + area.right);
                    assert_eq!(&full.pixels()[row.clone()], &trimmed.pixels()[row]);
                }
                if matrix.is_identity() {
                    assert_ne!(full.pixels()[0], trimmed.pixels()[0]);
                }
            }
        }
    }
}
