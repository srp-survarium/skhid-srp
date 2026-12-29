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

impl Scene<'_> {
    /// In place of every effect the node had.
    pub fn surround(&self, node: impl Into<Item>, glow: Glow) -> Reply<()> {
        let blur = Fixed16::from_f64(glow.blur);
        let glow = swf::GlowFilter {
            color: swf::Color::from_rgb(glow.rgb, (glow.alpha * 255.) as u8),
            blur_x: blur,
            blur_y: blur,
            strength: Fixed8::from_f64(glow.strength),
            flags: GlowFilterFlags::from_passes(1) | GlowFilterFlags::COMPOSITE_SOURCE,
        };
        self.0.update(node.into().0, |d| {
            d.filters = vec![Filter::GlowFilter(Box::new(glow))];
        })
    }
}
