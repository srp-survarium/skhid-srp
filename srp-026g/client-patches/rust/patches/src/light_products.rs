//! Patch 434. Supply a constant to the deferred local-light pass.

#![forbid(unsafe_code)]

use crate::vostok::light_products as stage;
use crate::vostok::{Context, Flow, NoExit};

/// The order of the scalar operations matches the bound programs. In
/// particular the range is the one the pass supplied after cone scaling.
pub(crate) fn energy([r, g, b]: [f32; 3], intensity: f32, range: f32) -> [f32; 4] {
    [r * intensity, g * intensity, b * intensity, 1.0 / (range * range)]
}

pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::register(ctx);
    Flow::Continue
}

macro_rules! draw {
    ($handler:ident, $site:ident) => {
        pub fn $handler(ctx: &mut Context<'_>) -> Flow<NoExit> {
            stage::$site(ctx);
            Flow::Continue
        }
    };
}

draw!(on_point, point);
draw!(on_spot, spot);
draw!(on_volume, volume);
draw!(on_capsule, capsule);
draw!(on_box, box_light);
draw!(on_plane, plane);
draw!(on_shadow_box, shadow_box);
draw!(on_shadow_volume, shadow_volume);
draw!(on_shadow_point, shadow_point);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_vector_for_both_receivers() {
        assert_eq!(energy([1.0, 0.25, 0.0], 4.0, 2.0), [4.0, 1.0, 0.0, 0.25]);
        let r = 3.262_f32;
        assert_eq!(energy([0.75; 3], 0.0, r), [0.0, 0.0, 0.0, (r * r).recip()]);
    }
}
