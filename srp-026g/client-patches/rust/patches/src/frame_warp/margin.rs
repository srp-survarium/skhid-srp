//! The margin (docs/notes/frame-warp.md, "The margin"): the frame drawn
//! wider and taller than the picture shown, the picture its middle, so that
//! a turn brings in picture that was drawn.
//!
//! A frame of W_f x H_f pixels drawn with a symmetric projection whose
//! tangents are W_f / W_s and H_f / H_s times the shown one's holds in its
//! middle W_s x H_s pixels exactly the picture of the shown projection, at
//! its pixel density (a pixel spans 2 tan / W of tangent either way). So the
//! margin is whole pixels on each side, and the projection is widened by the
//! frame's size over the picture's on each axis, not by the asked percent.
#![forbid(unsafe_code)]

use super::homography::Projection;
use crate::vostok::render_size::Size;

/// `SKHID_FRAME_WARP_MARGIN`: the percent of the picture's width and height
/// added to the frame around it, half on each side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Margin {
    /// 0: the frame is the picture, as without the margin.
    None,
    Percent(Percent),
}

/// 1 to 50.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Percent(u8);

impl Percent {
    pub fn get(self) -> u32 {
        u32::from(self.0)
    }
}

/// The variable's text is no percent of 0 to 50.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAPercent;

/// The most a margin may add.
const MOST: u8 = 50;

/// A side's margin is a multiple of this many pixels, so that the picture's
/// middle is sampled as without a margin by what keys on the frame's pixel:
/// the half, quarter and eighth sized targets (SSAO, SSDO, bloom: 8), SSDO's
/// rotations (a period of 8 pixels, `ssdo.ps`) and patch 240's contact
/// occlusion (a period of 3, `ssao_contact.ps`).
const GRID: u32 = 24;

/// The device's largest texture side (feature level 10), as render scale's.
const LARGEST: u32 = 8192;

impl Margin {
    /// With the frame warp on and the variable unset.
    pub const DEFAULT: Margin = Margin::Percent(Percent(25));

    /// The variable's value (None: unset).
    pub fn parse(value: Option<&[u8]>) -> Result<Margin, NotAPercent> {
        let Some(text) = value else { return Ok(Margin::DEFAULT) };
        let text = text.strip_suffix(b"%").unwrap_or(text);
        if text.is_empty() || text.len() > 2 || !text.iter().all(u8::is_ascii_digit) {
            return Err(NotAPercent);
        }
        let percent = text.iter().fold(0u8, |sum, digit| sum * 10 + (digit - b'0'));
        match percent {
            0 => Ok(Margin::None),
            1..=MOST => Ok(Margin::Percent(Percent(percent))),
            _ => Err(NotAPercent),
        }
    }

    /// The frame around a picture of `shown`; None when it would pass the
    /// device's largest side. No margin: the frame is the picture.
    pub fn around(self, shown: Size) -> Option<Crop> {
        let Margin::Percent(percent) = self else { return Some(Crop::Whole) };
        // half the percent each side, to the nearest multiple of the grid
        let side = |n: u32| -> Option<u32> {
            let side = n.checked_mul(percent.get())?.checked_add(100 * GRID)? / (200 * GRID) * GRID;
            (n.checked_add(2 * side)? <= LARGEST).then_some(side)
        };
        let origin = [side(shown.width)?, side(shown.height)?];
        Some(if origin == [0, 0] { Crop::Whole } else { Crop::Middle { shown, origin } })
    }
}

/// Where the picture shown is in the frame drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crop {
    /// The frame is the picture (no margin).
    Whole,
    /// The picture is the frame's middle: `shown` pixels from `origin`, as
    /// many again to the frame's far edges.
    Middle { shown: Size, origin: [u32; 2] },
}

impl Crop {
    /// The frame's pixels left of and above the picture (the shader's).
    pub fn origin(self) -> [u32; 2] {
        match self {
            Crop::Whole => [0, 0],
            Crop::Middle { origin, .. } => origin,
        }
    }

    /// The picture's size in the frame's pixels; None for the whole frame
    /// (it is the frame's size).
    pub fn shown(self) -> Option<Size> {
        match self {
            Crop::Whole => None,
            Crop::Middle { shown, .. } => Some(shown),
        }
    }

    /// The frame's size around a picture of `shown` (render scale's scene).
    pub fn frame(self, shown: Size) -> Size {
        let [x, y] = self.origin();
        Size { width: shown.width + 2 * x, height: shown.height + 2 * y }
    }

    /// How many times the shown projection's tangents the frame's are, per
    /// axis: the frame's size over the picture's (1 exactly with none).
    pub fn widening(self) -> [f64; 2] {
        match self {
            Crop::Whole => [1.0, 1.0],
            Crop::Middle { shown, origin } => [
                f64::from(shown.width + 2 * origin[0]) / f64::from(shown.width),
                f64::from(shown.height + 2 * origin[1]) / f64::from(shown.height),
            ],
        }
    }

    /// The frame's projection for the shown one (its scales divided by the
    /// widening; the same projection with none).
    pub fn frame_projection(self, shown: Projection) -> Projection {
        match self {
            Crop::Whole => shown,
            Crop::Middle { .. } => shown.widened(self.widening()),
        }
    }

    /// A frame's scale terms (m00, m11) for the shown projection's, in
    /// single precision as the render context holds them.
    pub fn narrow(self, m00: f32, m11: f32) -> [f32; 2] {
        let [x, y] = self.widening();
        match self {
            Crop::Whole => [m00, m11],
            Crop::Middle { .. } => [(f64::from(m00) / x) as f32, (f64::from(m11) / y) as f32],
        }
    }

    /// Extents measured on the frame's screen (NDC or texture units, x and
    /// y) as the shown picture's projection measures them.
    pub fn shown_extents(self, x: f32, y: f32) -> [f32; 2] {
        let [wx, wy] = self.widening();
        match self {
            Crop::Whole => [x, y],
            Crop::Middle { .. } => [(f64::from(x) * wx) as f32, (f64::from(y) * wy) as f32],
        }
    }

    /// A view-space direction through the frame's edge (x right, y up, z
    /// ahead) as the one through the shown picture's at the same depth: its
    /// x and y over the widening (the frustum's corner rays).
    pub fn shown_ray(self, x: f32, y: f32) -> [f32; 2] {
        let [wx, wy] = self.widening();
        match self {
            Crop::Whole => [x, y],
            Crop::Middle { .. } => [(f64::from(x) / wx) as f32, (f64::from(y) / wy) as f32],
        }
    }

    /// The shown picture's texture coordinates as the frame's.
    pub fn to_frame(self, uv: [f64; 2]) -> [f64; 2] {
        match self {
            Crop::Whole => uv,
            Crop::Middle { shown, origin } => {
                let frame = self.frame(shown);
                let along = |uv: f64, shown: u32, origin: u32, frame: u32| {
                    (uv * f64::from(shown) + f64::from(origin)) / f64::from(frame)
                };
                [along(uv[0], shown.width, origin[0], frame.width), along(uv[1], shown.height, origin[1], frame.height)]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Size = Size { width: 1920, height: 1080 };
    const QHD: Size = Size { width: 2560, height: 1440 };

    fn middle(crop: Crop) -> (Size, [u32; 2]) {
        match crop {
            Crop::Middle { shown, origin } => (crop.frame(shown), origin),
            Crop::Whole => panic!("no margin"),
        }
    }

    #[test]
    fn the_variable_is_a_percent_of_0_to_50() {
        assert_eq!(Margin::parse(None), Ok(Margin::DEFAULT));
        assert_eq!(Margin::parse(Some(b"0")), Ok(Margin::None));
        assert_eq!(Margin::parse(Some(b"15")), Ok(Margin::Percent(Percent(15))));
        assert_eq!(Margin::parse(Some(b"25%")), Ok(Margin::Percent(Percent(25))));
        assert_eq!(Margin::parse(Some(b"50")), Ok(Margin::Percent(Percent(50))));
        for bad in [&b"51"[..], b"", b"-5", b"1.5", b"abc", b"100", b"025"] {
            assert_eq!(Margin::parse(Some(bad)), Err(NotAPercent), "{bad:?}");
        }
    }

    /// Whole pixels a side, multiples of 24, the half percent's nearest.
    #[test]
    fn the_margins_are_whole_grid_steps() {
        assert_eq!(middle(Margin::DEFAULT.around(QHD).unwrap()), (Size { width: 3184, height: 1824 }, [312, 192]));
        assert_eq!(middle(Margin::DEFAULT.around(HD).unwrap()), (Size { width: 2400, height: 1368 }, [240, 144]));
        let fifteen = Margin::Percent(Percent(15));
        assert_eq!(middle(fifteen.around(HD).unwrap()), (Size { width: 2208, height: 1224 }, [144, 72]));
        assert_eq!(middle(fifteen.around(QHD).unwrap()), (Size { width: 2944, height: 1680 }, [192, 120]));
        // render scale's 125 % scene of 1080p
        let scaled = Size { width: 2400, height: 1350 };
        assert_eq!(middle(Margin::DEFAULT.around(scaled).unwrap()), (Size { width: 3024, height: 1686 }, [312, 168]));
        assert_eq!(Margin::None.around(HD), Some(Crop::Whole));
        assert_eq!(Margin::Percent(Percent(1)).around(Size { width: 320, height: 240 }), Some(Crop::Whole));
        // past the device's side
        assert_eq!(Margin::DEFAULT.around(Size { width: 7000, height: 2000 }), None);
    }

    /// The frame's pixel spans the shown one's tangent: its middle is the
    /// shown picture at the shown density, pixel for pixel.
    #[test]
    fn the_middle_is_the_shown_picture_at_its_density() {
        let crop = Margin::DEFAULT.around(QHD).unwrap();
        let shown = Projection::of_fov(65f32.to_radians(), 16.0 / 9.0).unwrap();
        let frame = crop.frame_projection(shown);
        let size = crop.frame(QHD);
        let (sx, sy) = shown.scales();
        let (fx, fy) = frame.scales();
        // a pixel's tangent: 2 / (scale x pixels)
        assert!((2.0 / (sx * 2560.0) - 2.0 / (fx * f64::from(size.width))).abs() < 1e-15);
        assert!((2.0 / (sy * 1440.0) - 2.0 / (fy * f64::from(size.height))).abs() < 1e-15);
        // a direction's pixel in the frame is its shown pixel plus the origin
        for (tx, ty) in [(0.0, 0.0), (0.3, -0.2), (-1.1, 0.6)] {
            let shown_pixel = [(1.0 + sx * tx) / 2.0 * 2560.0, (1.0 - sy * ty) / 2.0 * 1440.0];
            let frame_pixel = [(1.0 + fx * tx) / 2.0 * f64::from(size.width), (1.0 - fy * ty) / 2.0 * f64::from(size.height)];
            assert!((frame_pixel[0] - shown_pixel[0] - 312.0).abs() < 1e-9 && (frame_pixel[1] - shown_pixel[1] - 192.0).abs() < 1e-9);
        }
        assert_eq!(crop.to_frame([0.0, 0.0]), [312.0 / 3184.0, 192.0 / 1824.0]);
        assert_eq!(crop.to_frame([1.0, 1.0]), [2872.0 / 3184.0, 1632.0 / 1824.0]);
    }

    /// No margin changes no bit: the projection, the scales, the extents.
    #[test]
    fn the_whole_frame_is_the_identity_bit_for_bit() {
        let shown = Projection::of_scales(0.8812, 1.5667).unwrap();
        assert_eq!(Crop::Whole.frame_projection(shown), shown);
        assert_eq!(Crop::Whole.narrow(0.8812, 1.5667), [0.8812, 1.5667]);
        assert_eq!(Crop::Whole.shown_extents(0.123, 0.456), [0.123, 0.456]);
        assert_eq!(Crop::Whole.origin(), [0, 0]);
    }

    /// The scale terms narrowed and an extent measured through them come
    /// back as the shown projection's to single precision.
    #[test]
    fn the_extents_come_back_to_the_shown_projections() {
        let crop = Margin::DEFAULT.around(QHD).unwrap();
        let (m00, m11) = (0.881_174_6_f32, 1.566_532_6_f32);
        let [x, y] = crop.narrow(m00, m11);
        // a box's half extent on the frame's screen and on the shown one's
        let (dx, dy) = (0.137_f32, 0.052_f32);
        let [ex, ey] = crop.shown_extents(dx * x, dy * y);
        let ulp = |v: f32| v * f32::EPSILON;
        assert!((ex - dx * m00).abs() <= 2.0 * ulp(dx * m00), "{ex} {}", dx * m00);
        assert!((ey - dy * m11).abs() <= 2.0 * ulp(dy * m11), "{ey} {}", dy * m11);
    }
}
