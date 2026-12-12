//! renderer::sort_models (0x13C160) for patch 360 (model_sort): the list it is given, each
//! surface's keys as its entry's constructor (0x13BFA0) finds them, the model sort's console
//! switches, and the list put in a new order. Render thread (stage_gbuffer::execute,
//! stage_shadow_direct::prepare_visibile_objects).

use super::hook::{Handle, Thread};
use super::world::read;
use crate::raw;

/// The surfaces' list sort_models is given (a buffer_vector<render_surface_instance*>).
pub struct ModelList<'t> {
    native: raw::SurfaceList,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for ModelList<'t> {
    type Raw = raw::SurfaceList;
    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::SurfaceList>) -> Option<Self> {
        Some(ModelList { native: native?, thread })
    }
}

/// What a surface is sorted by, for one stage. The predicate (0x13C090) orders by `shader`,
/// then by the texture list's textures, then by `factor`, the larger first.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceKeys {
    /// The pass's hardware pixel shader, by its address.
    pub shader: u32,
    /// The pass's texture list, by its address (one list, one set of textures).
    pub list: u32,
    pub factor: f32,
}

/// sort_models' stage and shader-LOD arguments.
#[derive(Clone, Copy, Debug)]
pub struct Pass {
    stage: u32,
    lod: bool,
}

impl Pass {
    /// The arguments as the game passes them: the LOD flag is its low byte (0x13BFE4).
    pub fn of(stage: u32, lod: u32) -> Pass {
        Pass { stage, lod: lod as u8 != 0 }
    }
}

/// A new order of a list refused: not each index below its length once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAPermutation;

const PLACED: u32 = 1 << 31;

impl<'t> ModelList<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::SurfaceList {
        self.native
    }

    pub fn thread(&self) -> &'t Thread {
        self.thread
    }

    fn slots(&self) -> Option<(raw::SurfaceSlot, usize)> {
        // SAFETY: the list sort_models was given, alive for the call, on the render thread.
        let (begin, end) = unsafe { (self.native.begin(), self.native.end()) };
        let bytes = end.map_or(0, |e| e.address()).wrapping_sub(begin.map_or(0, |b| b.address())) as i32;
        let count = usize::try_from(bytes >> 2).ok()?;
        begin.map(|begin| (begin, count))
    }

    /// Its surfaces' count; None for a list that is not a list (end before begin, none).
    pub fn count(&self) -> Option<usize> {
        self.slots().map(|(_, count)| count)
    }

    /// The `index`th surface's keys for `pass` and its texture list's textures (their
    /// addresses, in order: what res_texture_list::compare 0x3D8960 compares), each found
    /// as the entry's constructor finds it: the surface's material effects
    /// (render_surface::get_material_effects 0x158870, the code the constructor inlines),
    /// the stage's effect, the technique of the shader LOD (get_shader_lod_index 0x158D20
    /// when the pass asks for it, else 0), its first pass, the pass's pixel shader. None
    /// past the end, or for a null on the way, where the game's own sort faults or meets
    /// what this one does not read the same.
    pub fn keys(&self, index: usize, pass: Pass) -> Option<(SurfaceKeys, &[u32])> {
        let (begin, count) = self.slots()?;
        if index >= count {
            return None;
        }
        // SAFETY: a slot of the list, a surface of the frame's and the objects it leads
        // to, read on the render thread while sort_models runs; the two game functions read
        // the surface alone. The texture array is the list's own, (end - begin) >> 2 words
        // from its begin, which nothing writes while the frame's sort runs.
        unsafe {
            let surface = begin.at(index).instance()?;
            let effects = raw::engine_surface_material_effects(Some(surface.surface()?))?;
            let technique = if pass.lod { raw::engine_shader_lod_index(Some(surface)) as usize } else { 0 };
            let effect = effects.effects().at(pass.stage as usize).effect()?;
            let technique = effect.techniques()?.at(technique).technique()?;
            let shader = technique.passes()?.pass()?.pixel_shader()?;
            let hardware = read(shader.hardware()?.shader());
            let list = shader.textures()?;
            let (first, last) = (list.begin(), list.end());
            let bytes = last.map_or(0, |e| e.address()).wrapping_sub(first.map_or(0, |b| b.address())) as i32;
            let textures = match (first, usize::try_from(bytes >> 2).ok()?) {
                (_, 0) => &[][..],
                (Some(first), n) => core::slice::from_raw_parts(first.texture().cast_const(), n),
                (None, _) => return None,
            };
            let factor = read(surface.sort_factor());
            Some((SurfaceKeys { shader: hardware, list: list.address(), factor }, textures))
        }
    }

    /// Puts surface `order[k]` at place `k`, for every place. A slice that is not each index
    /// below the list's length once is refused and the list left as it was. `order` is
    /// left as it was given.
    pub fn reorder(&mut self, order: &mut [u32]) -> Result<(), NotAPermutation> {
        let Some((begin, count)) = self.slots() else { return Err(NotAPermutation) };
        if order.len() != count || count >= PLACED as usize {
            return Err(NotAPermutation);
        }
        for i in 0..count {
            let from = (order[i] & !PLACED) as usize;
            if from >= count || order[from] & PLACED != 0 {
                order.iter_mut().for_each(|o| *o &= !PLACED);
                return Err(NotAPermutation);
            }
            order[from] |= PLACED;
        }
        // Every place is marked; each cycle of the permutation is walked once, its marks cleared.
        // SAFETY: slots below the list's count, on the render thread in sort_models' place; each
        // surface read is written back once, at its new place.
        unsafe {
            for start in 0..count {
                if order[start] & PLACED == 0 {
                    continue;
                }
                let first = begin.at(start).instance();
                let mut at = start;
                loop {
                    let from = (order[at] & !PLACED) as usize;
                    order[at] = from as u32;
                    if from == start {
                        begin.at(at).set_instance(first);
                        break;
                    }
                    begin.at(at).set_instance(begin.at(from).instance());
                    at = from;
                }
            }
        }
        Ok(())
    }
}

/// True while one of the model sort's console switches is on (r_sort_by_distance, r_sort0,
/// r_sort2): the predicate then orders by other keys.
pub fn switched(_: &Thread) -> bool {
    // SAFETY: three bytes of the image, written only by the console on the game's thread.
    unsafe {
        let switches = raw::image::sort_switches();
        read(switches.by_distance()) != 0 || read(switches.sort0()) != 0 || read(switches.sort2()) != 0
    }
}
