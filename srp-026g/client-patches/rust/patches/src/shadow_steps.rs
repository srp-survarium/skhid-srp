//! Patch 435. Bind the four local shadow texel offsets.

#![forbid(unsafe_code)]

use crate::vostok::shadow_steps as stage;
use crate::vostok::{Context, Flow, NoExit};

pub(crate) fn offsets(width: f32) -> [f32; 4] {
    // All four factors scale a power-of-two width. The earlier spot
    // profiles use half the native normal offset.
    let step = width.recip();
    [step, -step, 12.0 * step, 24.0 * step]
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

draw!(on_spot, spot);
draw!(on_plane, plane);
draw!(on_face_box, face_box);
draw!(on_face_volume, face_volume);
draw!(on_face_point, face_point);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_bias_values_and_both_directions() {
        for level in 0..=10 {
            let width = (1024 >> level) as f32;
            assert_eq!(offsets(width), [1. / width, -1. / width, 12. / width, 24. / width]);
        }
    }
}
