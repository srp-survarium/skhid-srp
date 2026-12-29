//! A shadow under a node.
use super::*;
use std::f64::consts::FRAC_PI_2;
use swf::DropShadowFilterFlags;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Shadow {
    pub rgb: u32,
    pub alpha: f64,
    /// How far down it falls, in the node's units.
    pub down: f64,
    pub blur: f64,
    pub strength: f64,
}

impl Scene<'_> {
    /// In place of every effect the node had.
    pub fn cast_shadow(&self, node: impl Into<Item>, shadow: Shadow) -> Reply<()> {
        let blur = Fixed16::from_f64(shadow.blur);
        let shadow = swf::DropShadowFilter {
            color: swf::Color::from_rgb(shadow.rgb, (shadow.alpha * 255.) as u8),
            blur_x: blur,
            blur_y: blur,
            angle: Fixed16::from_f64(FRAC_PI_2),
            distance: Fixed16::from_f64(shadow.down),
            strength: Fixed8::from_f64(shadow.strength),
            flags: DropShadowFilterFlags::from_passes(1) | DropShadowFilterFlags::COMPOSITE_SOURCE,
        };
        self.0.update(node.into().0, |d| {
            d.filters = vec![Filter::DropShadowFilter(Box::new(shadow))];
        })
    }
}
