//! The rain shadow map's engine side (patch 531, renderer-026g.md "The rain
//! shadow map"): what stage_pre_rain would draw it for in a frame, the place
//! render_rain_shadow_map is given for it, and its clear.

use core::num::NonZeroU32;

use super::render_stage::RenderSceneId;
use super::world::{floats, read, write_floats};
use super::Context;
use crate::raw;

/// The map's render target, by its address: the stage's own, made with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapId(u32);

impl MapId {
    #[cfg(test)]
    pub const fn test(id: u32) -> MapId {
        MapId(id)
    }
}

/// A scene's still models (static_render_model_instance): how many, and a
/// sum over which they are and where each stands. Two frames with the same
/// value have the same casters in the same places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stills {
    count: u32,
    sum: u64,
}

impl Stills {
    pub fn count(self) -> u32 {
        self.count
    }

    #[cfg(test)]
    pub const fn test(count: u32, sum: u64) -> Stills {
        Stills { count, sum }
    }
}

/// What the map would be drawn for, at `glass_layer.rain_map`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Asked {
    pub eye: [f32; 3],
    pub scene: RenderSceneId,
    pub map: MapId,
    pub stills: Stills,
}

/// The frame's, None while the stage has no scene to draw.
pub fn asked(ctx: &Context<'_>) -> Option<Asked> {
    // SAFETY: the site's ESI is the stage, alive with its context; the
    // context's scene is the one this frame draws, whose model vector only
    // this thread changes and holds a reference of each instance in.
    unsafe {
        let stage = raw::site::glass_layer_rain_map::stage(ctx)?;
        let context = stage.context()?;
        let scene = context.scene()?;
        let mut stills = Stills { count: 0, sum: 0 };
        if let Some(models) = scene.models() {
            let count = (read(scene.models_end()) - models.address()) as usize / raw::SceneModelRef::SIZE;
            for at in 0..count {
                let Some(model) = models.at(at).instance() else { continue };
                if read(model.vtable()) != raw::image::STATIC_INSTANCE_VTABLE {
                    continue;
                }
                let world: [f32; 16] = floats(model.world());
                let mixed = world.iter().fold(u64::from(model.address()), |sum, value| {
                    (sum ^ u64::from(value.to_bits())).wrapping_mul(0x0000_0100_0000_01B3)
                });
                stills.count += 1;
                stills.sum = stills.sum.wrapping_add(mixed);
            }
        }
        Some(Asked {
            eye: floats(context.eye()),
            scene: RenderSceneId::of(scene),
            map: MapId(NonZeroU32::new(read(stage.map()))?.get()),
            stills,
        })
    }
}

/// At `glass_layer.rain_map`: this frame's camera, its view space to world
/// (what render_rain_shadow_map would make its matrix with at its end).
pub fn camera(ctx: &Context<'_>) -> [f32; 16] {
    // SAFETY: the site's ESI is the stage, alive with its context, whose
    // view the frame set before its stages run.
    unsafe {
        let stage = raw::site::glass_layer_rain_map::stage(ctx).expect("the pre-rain stage");
        floats(stage.context().expect("the stage's context").view_to_world())
    }
}

/// At `glass_layer.rain_map`: the map kept as it is, `matrix` in place of
/// the one the skipped draw would return.
pub fn keep(ctx: &Context<'_>, matrix: [f32; 16]) {
    // SAFETY: the site's [esp+8] is the 16 floats the skipped call would
    // fill; its exit goes on past the call.
    unsafe {
        let frame = raw::site::glass_layer_rain_map::frame(ctx).expect("the pre-rain frame");
        write_floats(frame.matrix(), matrix);
    }
}

/// A draw of the map at its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finished {
    /// The camera's view space to world the draw made its matrix with.
    pub camera: [f32; 16],
    /// The matrix it returned: that camera's view space to the map.
    pub matrix: [f32; 16],
}

/// At `rain_map.drawn`.
pub fn finished(ctx: &Context<'_>) -> Finished {
    // SAFETY: the site's EBP is the stage and its EDI the caller's matrix,
    // written just before; the context's view is the camera's again
    // (0x17C86E), the one the matrix was made with (0x17C8AE).
    unsafe {
        let stage = raw::site::rain_map_drawn::stage(ctx).expect("the pre-rain stage");
        let result = raw::site::rain_map_drawn::result(ctx).expect("the draw's matrix");
        Finished {
            camera: floats(stage.context().expect("the stage's context").view_to_world()),
            matrix: floats(result.matrix()),
        }
    }
}

/// At `glass_layer.rain_map`, before a draw of a map that was kept: its
/// depth cleared, as the frame's start clears one that is not kept.
pub fn clear(ctx: &Context<'_>) {
    // SAFETY: the site's ESI is the stage; its own clear_surfaces (vtable
    // +10h, 0x17C290) on its thread, as perform_surfaces_clearing calls it.
    unsafe {
        let stage = raw::site::glass_layer_rain_map::stage(ctx).expect("the pre-rain stage");
        raw::engine_stage_clear_surfaces(Some(stage.stage()));
    }
}

/// At `rain_map.inputs`: the map is put around `middle`, not around the
/// camera's eye, and not shifted ahead along the camera's forward.
pub fn put_at(ctx: &Context<'_>, middle: [f32; 3]) {
    // SAFETY: the site's ESP is render_rain_shadow_map's frame; its copies
    // of the eye and the forward are read after this and by nothing else.
    unsafe {
        let frame = raw::site::rain_map_inputs::frame(ctx).expect("render_rain_shadow_map's frame");
        write_floats(frame.eye(), middle);
        write_floats(frame.forward(), [0.0f32; 3]);
    }
}
