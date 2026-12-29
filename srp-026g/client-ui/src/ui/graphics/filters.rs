//! Compile the filter descriptors at the point a panel installs them.
//! Both the display list and offscreen icon copies use the same effects.
use super::*;
use swf::{
    BlurFilterFlags as Blur, DropShadowFilterFlags as Shadow, Filter, Fixed8, Fixed16,
    GlowFilterFlags as Glow,
};

impl View {
    pub(in crate::ui) fn filters(&self, value: V) -> Reply<Vec<Filter>> {
        if value.missing() {
            return Ok(Vec::new());
        }
        self.items(value)
            .ok_or(Fault::Argument)?
            .into_iter()
            .map(|f| self.filter(f).ok_or(Fault::Argument))
            .collect()
    }

    /// Each read returns independent descriptions. The player name
    /// control inspects the shadow authored on its text field. Mutating a
    /// returned filter only affects the pixels after installing the list.
    pub(in crate::ui) fn describe_filters(&self, filters: &[Filter]) -> Reply {
        let values = filters
            .iter()
            .map(|filter| self.describe_filter(filter))
            .collect::<Reply<_>>()?;
        Ok(self.array(values))
    }

    fn describe_filter(&self, filter: &Filter) -> Reply {
        let rgb = |c: Color| Number(c.to_rgb().into());
        let alpha = |c: Color| Number(f64::from(c.a) / 255.);
        Ok(match filter {
            Filter::ColorMatrixFilter(f) => self.row(
                "ColorMatrixFilter",
                &[(
                    "matrix",
                    self.array(f.matrix.iter().map(|&v| Number(v.into())).collect()),
                )],
            ),
            Filter::BlurFilter(f) => self.row(
                "BlurFilter",
                &[
                    ("blurX", Number(f.blur_x.to_f64())),
                    ("blurY", Number(f.blur_y.to_f64())),
                    ("quality", Number(f.num_passes().into())),
                ],
            ),
            Filter::GlowFilter(f) => self.row(
                "GlowFilter",
                &[
                    ("color", rgb(f.color)),
                    ("alpha", alpha(f.color)),
                    ("blurX", Number(f.blur_x.to_f64())),
                    ("blurY", Number(f.blur_y.to_f64())),
                    ("strength", Number(f.strength.to_f64())),
                    ("quality", Number(f.num_passes().into())),
                    ("inner", Flag(f.is_inner())),
                    ("knockout", Flag(f.is_knockout())),
                ],
            ),
            Filter::DropShadowFilter(f) => self.row(
                "DropShadowFilter",
                &[
                    ("color", rgb(f.color)),
                    ("alpha", alpha(f.color)),
                    ("angle", Number(f.angle.to_f64().to_degrees())),
                    ("distance", Number(f.distance.to_f64())),
                    ("blurX", Number(f.blur_x.to_f64())),
                    ("blurY", Number(f.blur_y.to_f64())),
                    ("strength", Number(f.strength.to_f64())),
                    ("quality", Number(f.num_passes().into())),
                    ("inner", Flag(f.is_inner())),
                    ("knockout", Flag(f.is_knockout())),
                    ("hideObject", Flag(f.hide_object())),
                ],
            ),
            _ => return Err(Fault::Artwork),
        })
    }

    pub(super) fn filter(&self, value: V) -> Option<Filter> {
        let n = |key| self.num(value, key);
        let b = |key| self.field(value, key).is_some_and(|v| self.truth(v));
        let class = self.library.native(self.class_of(value));
        if class == "ColorMatrixFilter" {
            let entries = self.items(self.field(value, "matrix")?)?;
            let mut effect = swf::ColorMatrixFilter::default();
            for (dest, src) in effect.matrix.iter_mut().zip(entries) {
                *dest = self.number(src) as f32;
            }
            return Some(Filter::ColorMatrixFilter(Box::new(effect)));
        }
        let blur_x = Fixed16::from_f64(n("blurX").clamp(0., 255.));
        let blur_y = Fixed16::from_f64(n("blurY").clamp(0., 255.));
        let passes = n("quality").clamp(1., 15.) as u8;
        let color = color(n("color") as i32, n("alpha"));
        let strength = Fixed8::from_f64(n("strength").clamp(0., 127.));
        match class {
            "BlurFilter" => Some(Filter::BlurFilter(Box::new(swf::BlurFilter {
                blur_x,
                blur_y,
                flags: Blur::from_passes(passes),
            }))),
            "GlowFilter" => {
                let mut flags = Glow::from_passes(passes) | Glow::COMPOSITE_SOURCE;
                flags.set(Glow::INNER_GLOW, b("inner"));
                flags.set(Glow::KNOCKOUT, b("knockout"));
                Some(Filter::GlowFilter(Box::new(swf::GlowFilter {
                    blur_x,
                    blur_y,
                    color,
                    strength,
                    flags,
                })))
            }
            "DropShadowFilter" => {
                let mut flags = Shadow::from_passes(passes);
                flags.set(Shadow::COMPOSITE_SOURCE, !b("hideObject"));
                flags.set(Shadow::INNER_SHADOW, b("inner"));
                flags.set(Shadow::KNOCKOUT, b("knockout"));
                Some(Filter::DropShadowFilter(Box::new(swf::DropShadowFilter {
                    blur_x,
                    blur_y,
                    color,
                    strength,
                    flags,
                    distance: Fixed16::from_f64(n("distance")),
                    angle: Fixed16::from_f64(n("angle").to_radians()),
                })))
            }
            _ => None,
        }
    }
}
