//! Flash blend groups have already been rasterized in screen space.
//! For the common unmasked modes, combine their premultiplied samples
//! directly. This avoids a transformed texture lookup per pixel for the
//! full-screen HUD effects. More complex modes keep the general blitter.
#![forbid(unsafe_code)]

use tiny_skia::{BlendMode, Pixmap};

pub(super) fn over(image: &mut Pixmap, group: &Pixmap, mode: BlendMode) -> bool {
    if image.width() != group.width() || image.height() != group.height() {
        return false;
    }
    match mode {
        BlendMode::Multiply => apply(image, group, |s, d, a, b| {
            div(s * (255 - b) + d * (255 - a) + s * d)
        }),
        BlendMode::SourceOver => apply(image, group, |s, d, a, _| s + div(d * (255 - a))),
        BlendMode::Screen => apply(image, group, |s, d, _, _| s + d - div(s * d)),
        BlendMode::Plus => apply(image, group, |s, d, _, _| s + d),
        _ => return false,
    }
    true
}

// Every result before division is integral. With odd denominator
// 255 there is no half-way case, including on the alpha channel.
fn div(n: u32) -> u32 {
    (n + 127) / 255
}

fn apply(image: &mut Pixmap, group: &Pixmap, combine: impl Fn(u32, u32, u32, u32) -> u32) {
    // All four supported blends are the identity when the source is
    // transparent, and equal the source on an empty destination.
    for (dst, src) in image.data_mut().chunks_mut(64).zip(group.data().chunks(64)) {
        if src == [0; 64] {
            continue;
        }
        if dst == [0; 64] {
            dst.copy_from_slice(src);
            continue;
        }
        for (d, s) in dst
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(src.as_chunks::<4>().0)
        {
            let a = u32::from(s[3]);
            let b = u32::from(d[3]);
            for i in 0..4 {
                d[i] = combine(u32::from(s[i]), u32::from(d[i]), a, b).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{ColorU8, PixmapPaint, Transform};

    #[test]
    fn exact_against_the_texture_pipeline_for_every_pair_of_alphas() {
        let w = 257;
        let mut source = Pixmap::new(w, 257).unwrap();
        let mut dest = source.clone();
        let mut seed = 3250u32;
        let mut pixel = |alpha: u8| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ColorU8::from_rgba(seed as u8, (seed >> 8) as u8, (seed >> 16) as u8, alpha)
                .premultiply()
        };
        for s in 0..256 {
            for d in 0..256 {
                let i = s * w as usize + d;
                source.pixels_mut()[i] = pixel(s as u8);
                dest.pixels_mut()[i] = pixel(d as u8);
            }
        }
        *source.pixels_mut().last_mut().unwrap() = pixel(214);
        *dest.pixels_mut().last_mut().unwrap() = pixel(179);
        for blend_mode in [
            BlendMode::Multiply,
            BlendMode::SourceOver,
            BlendMode::Screen,
            BlendMode::Plus,
        ] {
            let mut reference = dest.clone();
            reference.draw_pixmap(
                0,
                0,
                source.as_ref(),
                &PixmapPaint {
                    blend_mode,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            );
            let mut actual = dest.clone();
            assert!(over(&mut actual, &source, blend_mode));
            for (i, (a, b)) in actual.pixels().iter().zip(reference.pixels()).enumerate() {
                assert_eq!(a, b, "{blend_mode:?} at {i}");
            }
        }
        let mut untouched = dest.clone();
        assert!(!over(&mut untouched, &source, BlendMode::DestinationIn));
        assert!(untouched.data() == dest.data());
        assert!(!over(
            &mut untouched,
            &Pixmap::new(1, 1).unwrap(),
            BlendMode::Screen
        ));
    }
}
