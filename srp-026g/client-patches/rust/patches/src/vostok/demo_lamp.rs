//! The dark spot's lamp (patch 900's demo `dark`, #5077; docs/notes/anomaly-demos.md): a point light of the engine's
//! own in the scene that gives no light. It is there for its six shadow maps, which the engine draws and keeps for it
//! as for any lamp with `static_shadows` (renderer-026g.md 4.3, "Kept faces"): what the spot sees. The render thread's.

use super::Context;
use super::demo_zone::View;
use super::world::{floats, read};
use crate::raw;

/// Its id among the scene's lights: over the game's own, under the flamethrower's (patch 421, 7F42_0000h on).
const ID: u32 = 0x7F41 << 16;

/// A `light_props` (its constructor 0x34F820, read by fill_light 0x1BD7F0), as dwords.
type Props = [u32; 0xF8 / 4];

fn props(at: [f32; 3], range: f32) -> Props {
    const ONE: u32 = 1.0f32.to_bits();
    let mut props = [0; 0xF8 / 4];
    let mut set = |offset: usize, value: u32| props[offset / 4] = value;
    // Its transform, a row-vector 4x4 that only moves it.
    for diagonal in [0x0, 0x14, 0x28, 0x3C] {
        set(diagonal, ONE);
    }
    for (offset, x) in [0x30, 0x34, 0x38].into_iter().zip(at) {
        set(offset, x.to_bits());
    }
    // The attenuation's power, the range; the intensity (+44h) and the colour (+60h) stay 0: it gives no light.
    set(0x40, ONE);
    set(0x48, range.to_bits());
    // static_shadows: it keeps its maps, and casts at every shadow quality.
    set(0x74, 1);
    // All six faces cast; it is enabled (+8Eh), and +8Fh as every light has it that the game makes.
    const FLAGS: u32 = u32::from_le_bytes([1; 4]);
    set(0x88, FLAGS);
    set(0x8C, FLAGS);
    // It casts shadows.
    set(0x90, 1);
    // Kind 0 (+64h) a point; the least size on the screen of a caster (+ACh) 0: every caster.
    props
}

/// The dark spot's lamp in a scene, when it is there.
///
/// # Safety
/// `scene` is the scene of the frame being drawn, on the render thread.
unsafe fn find(scene: raw::Scene) -> Option<raw::Light> {
    // SAFETY: the scene's list of (light, id), which only the render thread changes, walked within its bounds.
    unsafe {
        let lights = scene.lights()?;
        let (first, end) = (lights.begin()?, lights.end()?);
        let slot = (0..end.index_from(first)?).map(|index| first.at(index)).find(|slot| read(slot.id()) == ID)?;
        slot.light()
    }
}

/// `render.flash_ui`, of a frame that drew a scene: the lamp is at `wanted` with that range from the next frame on, or
/// gone. The frame's stages are done with the scene's lights, as they are when the engine adds and takes away its own.
/// Whether it was put there now: its maps are drawn anew then.
pub fn keep(ctx: &Context<'_>, wanted: Option<([f32; 3], f32)>) -> bool {
    // SAFETY: the site's first argument is the renderer of the frame's draw; its context's scene is the frame's. The two
    // functions take a pointer to the scene's pointer and are done with it and with the properties when they return.
    unsafe {
        let Some(scene) = raw::site::render_flash_ui::frame(ctx)
            .and_then(|frame| frame.renderer())
            .and_then(|renderer| renderer.context())
            .and_then(|context| context.scene())
            .filter(|scene| scene.lights().is_some())
        else {
            return false;
        };
        let there = find(scene).map(|light| (floats::<3>(light.position()), read(light.range())));
        if there == wanted {
            return false;
        }
        let place = scene.address();
        if there.is_some() {
            raw::engine_world_remove_light((&raw const place).cast(), ID);
        }
        if let Some((at, range)) = wanted {
            raw::engine_world_add_light((&raw const place).cast(), ID, props(at, range).as_ptr().cast());
        }
        wanted.is_some()
    }
}

/// `glass_layer.stage_done`: what the lamp sees through its faces +X, -X, +Y, -Y, +Z, -Z. Nothing for a face whose map is
/// not drawn yet, which a program reads as 0: a surface right before the lamp, so that it sees nothing there.
pub fn maps<'t>(ctx: &'t Context<'_>) -> [View<'t>; 6] {
    // SAFETY: the site's EBX is a place of the stages' vector whose stage just ran, in the context of the frame's scene;
    // a light with static_shadows has six kept maps, or none; their views live until the light goes, between frames.
    unsafe {
        let light = raw::site::glass_layer_stage_done::slot(ctx)
            .and_then(|slot| slot.stage())
            .and_then(|stage| stage.context())
            .and_then(|context| context.scene())
            .and_then(|scene| find(scene));
        core::array::from_fn(|face| {
            let map = light.filter(|light| read(light.kept_waiting().add(face)) == 0);
            View::of_engine(ctx, map.and_then(|light| light.kept_maps().at(face).texture()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_is_a_point_that_keeps_its_shadows_and_gives_no_light() {
        let props = props([1.0, 2.0, 3.0], 8.0);
        let byte = |offset: usize| props[offset / 4].to_le_bytes()[offset % 4];
        let float = |offset: usize| f32::from_bits(props[offset / 4]);
        assert_eq!([float(0x30), float(0x34), float(0x38), float(0x3C)], [1.0, 2.0, 3.0, 1.0]);
        assert_eq!([float(0x44), float(0x48)], [0.0, 8.0]);
        assert_eq!([props[0x60 / 4], props[0x64 / 4]], [0, 0]);
        // static_shadows, the six faces, enabled, casts shadows.
        for offset in [0x74, 0x88, 0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8E, 0x90] {
            assert_eq!(byte(offset), 1, "{offset:#x}");
        }
        assert_eq!([byte(0xA8), byte(0xA9), byte(0xAA), byte(0xAB)], [0; 4]);
    }
}
