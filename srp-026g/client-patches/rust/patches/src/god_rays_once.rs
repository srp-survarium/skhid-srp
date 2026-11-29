//! Patch 223: the god rays are worked out once a frame (renderer-026g.md 8).
//!
//! stage_atmosphere::execute ends with the god-rays pass (0x1A5520) in both
//! of the renderer's atmosphere stages, the sky's (slot 10) and the
//! geometry's (slot 12): a mask from the linear depth into target 5, the
//! rays from the mask and the sun into target 6 (half resolution), and the
//! rays drawn over generic0. Between the two only the composition runs, and
//! it writes neither target nor the depth, nor the constants the two shaders
//! read: the geometry stage's mask and rays are the sky stage's, byte for
//! byte. The geometry stage now draws only the apply when the sky stage drew
//! the rays for the same scene view; the picture is the same (both applies
//! stay), and the mask and rays are drawn once a frame instead of twice.

#![forbid(unsafe_code)]

use crate::vostok::render_stage::{self, AtmosphereStage, SceneViewId};
use crate::vostok::{Context, Flow, GodRaysOnceOnMaskExit, Lock};

/// What the frame's targets 5 and 6 hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rays {
    /// Nothing of this frame's.
    Unknown,
    /// The rays the sky stage drew for this scene view.
    Drawn(SceneViewId),
}

/// The pass for `stage` and `view`: whether it keeps the targets (draws only
/// the apply), and what they hold after it.
fn step(rays: Rays, stage: AtmosphereStage, view: SceneViewId) -> (bool, Rays) {
    match stage {
        AtmosphereStage::Sky => (false, Rays::Drawn(view)),
        AtmosphereStage::Geometry => (rays == Rays::Drawn(view), Rays::Unknown),
    }
}

static RAYS: Lock<Rays> = Lock::new(Rays::Unknown);

/// `atmosphere.god_rays_mask`: the geometry stage applies the sky stage's rays.
pub fn on_mask(ctx: &mut Context<'_>) -> Flow<GodRaysOnceOnMaskExit> {
    let Some((stage, view)) = render_stage::god_rays_drawing(ctx) else {
        return Flow::Continue;
    };
    let keep = RAYS.with(ctx.thread(), |rays| {
        let (keep, after) = step(*rays, stage, view);
        *rays = after;
        keep
    });
    if keep { Flow::Exit(GodRaysOnceOnMaskExit::Kept) } else { Flow::Continue }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_geometry_stage_keeps_the_sky_stages_rays() {
        let view = SceneViewId::test(0x1000);
        let (keep, rays) = step(Rays::Unknown, AtmosphereStage::Sky, view);
        assert!(!keep);
        assert_eq!(step(rays, AtmosphereStage::Geometry, view), (true, Rays::Unknown));
    }

    #[test]
    fn without_the_sky_stage_the_geometry_stage_draws_them() {
        let view = SceneViewId::test(0x1000);
        // the sky stage's pass skipped (a 0.21 map, patch 130) or off: every frame draws
        let mut rays = Rays::Unknown;
        for _ in 0..3 {
            let (keep, after) = step(rays, AtmosphereStage::Geometry, view);
            assert!(!keep);
            rays = after;
        }
    }

    #[test]
    fn another_views_rays_are_not_kept() {
        let (_, rays) = step(Rays::Unknown, AtmosphereStage::Sky, SceneViewId::test(0x1000));
        assert_eq!(step(rays, AtmosphereStage::Geometry, SceneViewId::test(0x2000)), (false, Rays::Unknown));
    }

    #[test]
    fn rays_are_kept_once() {
        let view = SceneViewId::test(0x1000);
        let (_, rays) = step(Rays::Unknown, AtmosphereStage::Sky, view);
        let (_, rays) = step(rays, AtmosphereStage::Geometry, view);
        assert!(!step(rays, AtmosphereStage::Geometry, view).0);
    }
}
