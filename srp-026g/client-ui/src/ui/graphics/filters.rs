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
