//! A material for the surface actually drawn, independent of the camera's colour.
//!
//! The baker assigns each chart to one material surface. On a baked frame the ordinary
//! triangle record indexes a small companion table. Otherwise, while a demo needs it,
//! render_models writes the kind directly through its existing fourth output. No change
//! to the game shaders, material files, saved maps, depth test or occlusion records.

use super::{Array, BAKED, Context, Draws, MOST_TRIANGLES, R32_UINT, ROW, Region, SRP_BAKED_DRAW, Target, Targets, Viewed, device, table, update};
use super::super::{baked_ao::Bytes, demo_zone::{Layer, View}, movers, ui};
use core::ptr::null_mut;
use crate::raw;

/// Values shared with demo/matter.h. An ordinary unknown surface keeps its own shading.
/// A zero *record* is different. The engine draws grass and deferred particles outside
/// render_models. Neither has a triangle window, and both can carry wind-borne light.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
enum Kind {
    Ground,
    Leaf,
    Blade,
    Wood,
    Metal,
    Body,
    Glass,
    Stone,
}

const KINDS: usize = Kind::Stone as usize + 1;

// Use words in authored paths, never the RGB, gloss or a texture's average colour.
// A slash, a backslash, an underscore and a numeric suffix all end a word.
fn kind(path: &[u8]) -> Kind {
    let mut found = Kind::Ground;
    for word in path.split(|c| !c.is_ascii_alphabetic()) {
        let any = |names: &[&[u8]]| names.iter().any(|name| word.eq_ignore_ascii_case(name));
        if word.is_empty() {
            continue;
        }
        if any(&[b"leaves", b"leaf", b"listva", b"lievs", b"frond", b"bush", b"needles", b"ivy", b"foliage", b"ferns"]) {
            return Kind::Leaf;
        }
        if any(&[b"grass", b"cane", b"reeds", b"reed", b"sedge"]) {
            return Kind::Blade;
        }
        if any(&[b"glass", b"steklo", b"pane"]) {
            return Kind::Glass;
        }
        if any(&[b"wood", b"wooden", b"woodbox", b"plywood", b"plank", b"planks", b"bark", b"korni", b"roots", b"root", b"oak", b"drova", b"stump", b"tree", b"timber", b"bigtree"]) {
            found = Kind::Wood;
        } else if any(&[b"metal", b"metallic", b"steel", b"iron", b"copper", b"aluminium", b"rusted", b"rusty", b"wire"]) {
            found = Kind::Metal;
        } else if any(&[b"bricks", b"brick", b"concrete", b"stucco", b"plaster", b"asphalt", b"stone", b"rocks", b"rock", b"boulder"]) {
            found = Kind::Stone;
        }
    }
    found
}

/// # Safety
/// A resident surface instance of the model being drawn. Neither its name nor
/// its material leaves this call.
unsafe fn material(record: raw::RenderSurfaceInstance) -> Kind {
    // SAFETY: the material holds its 260-byte inline name, as in render_stage.
    let path = unsafe {
        record.surface().and_then(|surface| surface.material())
            .and_then(|material| ui::c_string(material.material_name(), 260))
    };
    path.map_or(Kind::Ground, |name| kind(name.to_bytes()))
}

/// Half-open chart run for one surface. ao-bake::blocks writes consecutive charts per
/// surface. Triangles with no area have no chart, and BOTH describes its sides only.
pub(super) fn span(first: u32, records: impl Iterator<Item = u32>) -> [u32; 2] {
    let mut lo = u32::MAX;
    let mut hi = 0;
    for r in records.filter(|&r| r != BAKED) {
        let chart = r & !ao_grid::surface::BOTH;
        lo = lo.min(chart);
        hi = hi.max(chart);
    }
    if lo > hi || lo == 0 { [0, 0] } else { [first + lo - 1, first + hi] }
}

/// A byte per chart on the CPU. Upload only while selected and after a material
/// first appears. No readback and no map textures are copied.
pub(super) struct Labels {
    bytes: Array<u8>,
    uploaded: Option<Layer>,
    dirty: bool,
}

impl Labels {
    pub(super) fn new(count: u32) -> Option<Self> {
        let len = count.div_ceil(ROW).max(1).checked_mul(ROW)?;
        Some(Self { bytes: Array::zeroed(len as usize)?, uploaded: None, dirty: true })
    }

    /// # Safety
    /// The caller holds the records for this model on the render thread.
    pub(super) unsafe fn assign(&mut self, [first, end]: [u32; 2], record: raw::RenderSurfaceInstance) {
        let Some(range) = self.bytes.get_mut().get_mut(first as usize..end as usize) else { return };
        if !range.is_empty() {
            // SAFETY: this is a record whose surface and triangle count have just been checked.
            let value = unsafe { material(record) } as u8;
            self.dirty |= range[0] != value;
            range.fill(value);
        }
    }

    pub(super) fn release(&mut self) {
        self.uploaded = None;
    }

    pub(super) fn atlas(&mut self, ctx: &Context<'_>) -> Option<View<'_>> {
        let bytes = self.bytes.get();
        if self.uploaded.is_none() {
            self.uploaded = Some(Layer::make(ctx.thread(), [ROW, bytes.len() as u32 / ROW], 62)?); // R8_UINT
            self.dirty = true;
        }
        let atlas = self.uploaded.as_ref()?;
        if self.dirty {
            atlas.fill(ctx, bytes);
            self.dirty = false;
        }
        Some(atlas.view())
    }
}

/// A frame without the bake needs the records alone. It never uses an AO table.
/// Use the same geometry draw and front/back encoding as the baked path.
pub struct Direct {
    record: Target,
    windows: [Viewed; KINDS],
    owner: usize,
}

// SAFETY: the record and constant windows belong to the render thread. The lock
// holding them is accessed for this purpose only on that thread, like Targets.
unsafe impl Send for Direct {}

impl Direct {
    fn make(ctx: &Context<'_>, size: [u32; 2]) -> Option<Self> {
        let (device, context) = device()?;
        let mut bytes = Bytes::allocate(MOST_TRIANGLES as usize * 4)?;
        let mut windows = [const { None }; KINDS];
        for (i, dst) in windows.iter_mut().enumerate() {
            let buffer = table(device, MOST_TRIANGLES, R32_UINT, 4).ok()?;
            let data = bytes.get_mut();
            data.as_chunks_mut::<4>().0.fill((i as u32 + 1).to_le_bytes());
            let region = Region { left: 0, top: 0, front: 0, right: data.len() as u32, bottom: 1, back: 1 };
            update(context, buffer.resource, 0, region, data, data.len() as u32);
            *dst = Some(buffer);
        }
        Some(Self { record: Target::make(ctx, size, R32_UINT)?, windows: windows.map(|v| v.expect("all kinds made")), owner: device.as_ptr() as usize })
    }

    pub fn begin(slot: &mut Option<Self>, ctx: &Context<'_>) -> bool {
        let Some((device, context)) = device() else { return false };
        let Some(size) = super::frame_size(ctx) else { return false };
        if !slot.as_ref().is_some_and(|pass| pass.record.size == size && pass.owner == device.as_ptr() as usize) {
            super::not_drawing(ctx);
            *slot = Self::make(ctx, size);
        }
        let Some(pass) = slot else { return false };
        if !Draws::begin(ctx, context, null_mut()) {
            return false;
        }
        pass.record.bind(ctx);
        true
    }

    /// The same cache and invalidation as ordinary surface windows, including
    /// address reuse when a model enters the scene.
    pub fn draw(&self, ctx: &Context<'_>) {
        // SAFETY: gbuffer.draw holds this instance and its model throughout the call.
        let Some(record) = (unsafe { raw::site::gbuffer_draw::surface(ctx) }) else { return };
        // SAFETY: as above. Person uses the same skeleton test as Movers.
        let k = unsafe {
            if record.model().is_some_and(|model| movers::is_person(model)) { Kind::Body } else { material(record) }
        };
        let view = self.windows[k as usize].view.0.as_ptr();
        SRP_BAKED_DRAW.draws.with(ctx.thread(), |slot| {
            if let Some(draws) = slot.as_mut() {
                draws.enter(record.address(), view);
                draws.bind(view);
            }
        });
    }

    pub fn view(&self) -> View<'_> {
        self.record.read()
    }
}

impl Targets {
    pub fn material_record(&self) -> View<'_> {
        self.record.read()
    }
}

impl Target {
    fn read(&self) -> View<'_> {
        // SAFETY: this target holds the view until the end of the draw.
        unsafe { View::of(self, self.view.0.as_ptr()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_use_words_and_distinguish_wood_from_the_leaves_on_it() {
        for (path, expected) in [
            ("flora/anomaly_tree_leaves", Kind::Leaf), ("flora/flora_lievs_vc", Kind::Leaf),
            ("flora/bark_grey", Kind::Wood), ("tiled/wood/plywood_01", Kind::Wood),
            ("flora_2/grass_base_vc", Kind::Blade), ("tiled/glass/window", Kind::Glass),
            ("tiled\\METAL\\wire_03", Kind::Metal), ("TILED/bricks/brick01", Kind::Stone),
            ("flora/boulder_complex", Kind::Stone), ("level/glasshouse/timberland", Kind::Ground),
            ("characters/cloth", Kind::Ground), ("", Kind::Ground),
        ] {
            assert_eq!(kind(path.as_bytes()), expected, "{path}");
        }
    }

    #[test]
    fn labels_never_include_degenerate_triangles_or_mix_the_two_sides() {
        use ao_grid::surface::BOTH;
        assert_eq!(span(31, [BAKED, BOTH | 3, 5, 4, BOTH | 5].into_iter()), [33, 36]);
        assert_eq!(span(31, [BAKED].into_iter()), [0, 0]);
        assert_eq!(span(31, [].into_iter()), [0, 0]);
    }
}
