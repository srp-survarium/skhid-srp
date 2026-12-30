//! A nested clip needs a screen-space mask, but an inventory cell
//! touches only a small rectangle. Intersect and reset only that area.
//! The buffer is reusable as soon as the corresponding clip ends.
#![forbid(unsafe_code)]

use super::bounds::Bounds;
use tiny_skia as sk;

pub(super) struct Stencil {
    pub mask: sk::Mask,
    area: Bounds<1>,
}

impl Stencil {
    pub fn new(width: u32, height: u32) -> Option<Self> {
        let size = sk::IntSize::from_wh(width, height)?;
        let len = (width as usize).checked_mul(height as usize)?;
        let mut pixels = Vec::new();
        pixels.try_reserve_exact(len).ok()?;
        pixels.resize(len, 0);
        Some(Self {
            mask: sk::Mask::from_vec(pixels, size)?,
            area: Bounds::default(),
        })
    }

    pub fn fill(&mut self, path: &sk::Path, rule: sk::FillRule, matrix: sk::Transform) {
        let screen = Bounds::screen((self.mask.width(), self.mask.height()));
        self.area = self.area.union(screen.rect(matrix, path.bounds()));
        self.mask.fill_path(path, rule, true, matrix);
    }

    pub fn intersect(&mut self, parent: &Self) {
        let width = self.mask.width() as usize;
        let area = self.area;
        if area.empty() {
            return;
        }
        let source = parent.mask.data();
        let dest = self.mask.data_mut();
        for y in area.top..area.bottom {
            let band = y * width + area.left..y * width + area.right;
            for (dst, src) in dest[band.clone()].iter_mut().zip(&source[band]) {
                *dst = ((u16::from(*dst) * u16::from(*src) + 127) / 255) as u8;
            }
        }
        self.area = self.area.within(parent.area);
    }

    pub fn clear(&mut self) {
        let width = self.mask.width() as usize;
        let area = std::mem::take(&mut self.area);
        if area.empty() {
            return;
        }
        for y in area.top..area.bottom {
            self.mask.data_mut()[y * width + area.left..y * width + area.right].fill(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersect_and_reuse_cover_every_antialiased_pixel() {
        let mut stencil = Stencil::new(197, 149).unwrap();
        let mut parent = Stencil::new(197, 149).unwrap();
        let rect = sk::Rect::from_xywh(-14.6, -6.1, 41.3, 54.8).unwrap();
        let path = sk::PathBuilder::from_rect(rect);
        for i in 0..22 {
            let x = i as f32 * 14.3 - 25.5;
            let matrix = sk::Transform::from_row(-1.3, 0.2, 0.7, 1., x, i as f32 * 8.5);
            stencil.fill(&path, sk::FillRule::EvenOdd, matrix);
            stencil.fill(
                &path,
                sk::FillRule::Winding,
                sk::Transform::from_translate(163., 134.),
            );
            parent.fill(
                &path,
                sk::FillRule::Winding,
                sk::Transform::from_translate(x, 65.),
            );
            let fresh: Vec<u8> = stencil
                .mask
                .data()
                .iter()
                .zip(parent.mask.data())
                .map(|(&a, &b)| ((u16::from(a) * u16::from(b) + 127) / 255) as u8)
                .collect();
            stencil.intersect(&parent);
            assert!(stencil.mask.data() == fresh);
            stencil.clear();
            parent.clear();
            assert!(stencil.mask.data().iter().all(|n| *n == 0));
            assert!(parent.mask.data().iter().all(|n| *n == 0));
        }
    }
}
