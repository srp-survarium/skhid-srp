//! Light or a dark edge around a node.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Glow {
    pub rgb: u32,
    pub alpha: f64,
    /// How far it reaches, in the node's units.
    pub blur: f64,
    /// Above 1 its middle is flat and its rim steep.
    pub strength: f64,
}

impl Glow {
    /// Each pass over it makes it softer.
    pub(super) fn filter(self, passes: u8) -> Filter {
        let blur = Fixed16::from_f64(self.blur);
        Filter::GlowFilter(Box::new(swf::GlowFilter {
            color: swf::Color::from_rgb(self.rgb, (self.alpha * 255.) as u8),
            blur_x: blur,
            blur_y: blur,
            strength: Fixed8::from_f64(self.strength),
            flags: GlowFilterFlags::from_passes(passes) | GlowFilterFlags::COMPOSITE_SOURCE,
        }))
    }
}

impl Scene<'_> {
    /// In place of every effect the node had.
    pub fn surround(&self, node: impl Into<Item>, glow: Glow) -> Reply<()> {
        self.0
            .update(node.into().0, |d| d.filters = vec![glow.filter(1)])
    }
}
