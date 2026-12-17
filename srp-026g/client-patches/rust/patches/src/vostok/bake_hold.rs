//! A camouflage/decal bake held before its draw, for patch 121's starts in
//! turn (bake_async; docs/notes/baked-textures.md, "Bakes started in turn";
//! client_patch.md 3.57).
//!
//! on_textures_loaded (0x12E510) is a queries_result callback: its layers'
//! textures are loaded, its copy of the cook parameters ([esp+80h]) holds a
//! reference to each, and the layers' buffer (resources helper memory) is
//! freed (0x12E8C0) before its draw (0x12E909). [`Draw::hold`] moves the bake
//! out there: the copy's references and the values the draw reads, a
//! reference to its texture and to its model; the frame then leaves by
//! `held` (0x12EA31), which lets go of the frame's own texture reference
//! alone, and the query stays unfinished, as patch 121 keeps one on the GPU
//! (patch 70's waiting queries go on waiting). Nothing is asked again.
//!
//! [`Held::start`] calls on_textures_loaded again with what it reads past
//! 0x12E909: the cook, a stand-in for the queries_result (+20h the query,
//! no results), the texture (the reference given to the call, which lets
//! it go), the size, no layers' buffer, the parameters (the asker's, alive
//! until all four of the surface's type queries are finished, this one
//! among them: camouflage_decal_baker_cook's callback 0x134450 frees them)
//! and the surface (its model held). [`redraw`] at its prologue's end puts
//! the held copy and values back into the new frame and goes on to the
//! draw, the stock code from there: render_bake, process_compression,
//! patch 121's issue, every failure's error finish.
//!
//! A held bake let go unstarted fails its query (patch 70 makes its waiting
//! queries again), then lets its references go.

use core::marker::PhantomData;

use super::bake_gpu::{HeldModel, HeldTexture, PendingQuery};
use super::context::Context;
use super::hook::Thread;
use super::{Lock, ThreadBound};
use crate::raw;

/// Neither `Send` nor `Sync`: a value of the engine's that its thread alone uses.
type Local = PhantomData<*const ()>;

/// The copy's first bytes its layers' loop fills: two decal layers (values,
/// four references each) and the camouflage's values and four references.
const SLOTS: usize = 0xF0;
/// Its +130h: one reference more and a float.
const OCCLUSION: usize = 8;

/// The texture references of an on_textures_loaded copy (the bytes of it
/// they are in): ours until put back into a frame's copy, else let go by
/// the copy's destructor (0x29C40) when dropped.
struct Slots {
    slots: [u8; SLOTS],
    occlusion: [u8; OCCLUSION],
    _local: Local,
}

impl Slots {
    /// The references of the frame's `copy` moved here (the frame's copy is
    /// never destroyed after: its function leaves by `held`).
    fn take(copy: raw::BakeCopy) -> Slots {
        let mut slots = Slots { slots: [0; SLOTS], occlusion: [0; OCCLUSION], _local: PhantomData };
        // SAFETY: the copy's first SLOTS bytes and its OCCLUSION bytes at
        // +130h, alive while the hook runs.
        unsafe {
            core::ptr::copy_nonoverlapping(copy.slots(), slots.slots.as_mut_ptr(), SLOTS);
            core::ptr::copy_nonoverlapping(copy.occlusion(), slots.occlusion.as_mut_ptr(), OCCLUSION);
        }
        slots
    }

    /// Written into `copy`, whose slots then own the references.
    fn write(&self, copy: raw::BakeCopy) {
        // SAFETY: as take, the other way: a copy alive while this runs,
        // its slots empty (built by 0x12EB50 or zeroed).
        unsafe {
            core::ptr::copy_nonoverlapping(self.slots.as_ptr(), copy.slots(), SLOTS);
            core::ptr::copy_nonoverlapping(self.occlusion.as_ptr(), copy.occlusion(), OCCLUSION);
        }
    }

    /// Put into a frame's new copy (its references none yet: built by
    /// 0x12EB50, its loop given no results); that copy owns them now.
    fn put(self, copy: raw::BakeCopy) {
        self.write(copy);
        core::mem::forget(self);
    }
}

impl Drop for Slots {
    fn drop(&mut self) {
        let mut copy = raw::BakeCopyStorage::zeroed();
        self.write(copy.handle());
        // SAFETY: the copy's destructor (0x29C40, stdcall) on a copy of ours
        // holding the references alone: it lets the 13 go (0 is none) and
        // touches nothing else.
        unsafe { raw::engine_destroy_bake_copy(Some(copy.handle())) }
    }
}

/// The values on_textures_loaded's draw reads from its frame
/// (fields_026g.tsv bake_draw_stack), as its prologue wrote them.
#[derive(Clone, Copy)]
struct Values {
    width: u32,
    height: u32,
    value: u32,
    kind: u32,
    extent_width: u32,
    extent_height: u32,
    pair_first: u32,
    pair_second: u32,
}

/// on_textures_loaded's frame at `bake.draw` or `bake.redraw`: alive, and
/// this thread's alone, while the hook that read it runs (`'c`).
#[derive(Clone, Copy)]
struct Stack<'c> {
    stack: raw::BakeDrawStack,
    args: raw::OnTexturesLoadedFrame,
    _hook: PhantomData<&'c Thread>,
}

macro_rules! words {
    ($($field:ident),* $(,)?) => {
        fn values(self) -> Values {
            // SAFETY: each a word of the frame, alive while the hook runs.
            Values { $($field: unsafe { *self.stack.$field() }),* }
        }

        fn put_values(self, values: Values) {
            // SAFETY: as values: the frame's words, this thread's.
            $(unsafe { *self.stack.$field() = values.$field };)*
        }
    };
}

impl Stack<'_> {
    words!(width, height, value, kind, extent_width, extent_height, pair_first, pair_second);

    fn copy(self) -> raw::BakeCopy {
        // SAFETY: [esp+80h], the frame's copy (an object in the frame).
        unsafe { self.stack.copy() }
    }
}

/// A bake at `bake.draw`, its checks passed.
pub struct Draw<'c> {
    stack: Stack<'c>,
}

impl<'c> Draw<'c> {
    pub fn at(ctx: &'c Context<'_>) -> Option<Draw<'c>> {
        // SAFETY: the context is this site's: ESP on_textures_loaded's
        // locals, EBP its frame.
        let stack = unsafe { raw::site::bake_draw::frame(ctx) }?;
        // SAFETY: as frame.
        let args = unsafe { raw::site::bake_draw::args(ctx) }?;
        Some(Draw { stack: Stack { stack, args, _hook: PhantomData } })
    }

    /// The bake moved out of its frame, to start later; none (nothing
    /// moved) when a part of it is missing. The hook leaves by `held` with
    /// it: past the copy's destructor, the query not finished.
    pub fn hold(self) -> Option<Held> {
        let s = self.stack;
        // SAFETY: on_textures_loaded's arguments, alive while it runs: [ebp+8] the queries_result,
        // [ebp+0Ch] the texture (a reference the frame holds), [ebp+18h] the parameters,
        // [ebp+1Ch] the surface.
        let (results, texture, parameters, surface, size) = unsafe {
            (s.args.results()?, s.args.texture()?, s.args.parameters()?, s.args.surface()?, *s.args.size())
        };
        // SAFETY: the queries_result's +20h, the bake's query (not finished: the draw is ahead).
        let query = unsafe { results.cook_query() }?;
        // SAFETY: the parameters' +790h, the model instance (translate_query held it).
        let model = unsafe { parameters.model() }?;
        // SAFETY: [esp+44h], the cook.
        let cook = unsafe { s.stack.cook() }?;
        Some(Held {
            query: PendingQuery::new(query),
            texture: HeldTexture::hold(texture),
            slots: Slots::take(s.copy()),
            model: HeldModel::hold(model),
            cook,
            parameters,
            surface,
            size,
            values: s.values(),
        })
    }
}

/// A bake held before its draw: its query (finished once: by the draw's
/// own code once started, or failed when let go), its texture, its copy's
/// references and its model, each held, and what the draw reads.
pub struct Held {
    /// First: let go unstarted, the query fails, then the references go.
    query: PendingQuery,
    texture: HeldTexture,
    slots: Slots,
    model: HeldModel,
    cook: raw::CamouflageDecalTextureTypeBakerCook,
    parameters: raw::BakeParameters,
    surface: raw::RenderSurfaceInstance,
    size: u32,
    values: Values,
}

/// What [`redraw`] puts back into the new frame.
struct Restore {
    slots: Slots,
    values: Values,
}

/// A start under way on its thread: the call made, its prologue not
/// reached yet; or past it, in the draw.
enum Redraw {
    Calling(Restore),
    Drawing,
}

/// The start under way (one at a time), its thread's.
static REDRAW: Lock<Option<ThreadBound<Redraw>>> = Lock::new(None);

/// Whether this thread's start is in its draw ([`redraw`] done): its
/// `bake.draw` is the started bake's.
pub fn redrawing(thread: &Thread) -> bool {
    REDRAW.with(thread, |r| matches!(r.as_ref().and_then(|bound| bound.get(thread)), Some(Redraw::Drawing)))
}

impl Held {
    /// Started now, on its thread: on_textures_loaded called again, its
    /// prologue given this bake back ([`redraw`]), then its draw and issue
    /// as stock. One start at a time: never from inside another's call.
    pub fn start(self, thread: &Thread) {
        let Held { query, texture, slots, model, cook, parameters, surface, size, values } = self;
        let mut results = raw::BakeResultsStorage::zeroed();
        let query = query.into_tail();
        // SAFETY: our stand-in's +20h, the query (count +38h stays 0).
        unsafe { results.handle().set_cook_query(Some(query)) };
        let texture = texture.into_raw();
        let left = REDRAW.with(thread, |r| r.replace(ThreadBound::new(thread, Redraw::Calling(Restore { slots, values }))));
        drop(left);
        // SAFETY: on_textures_loaded (ECX the cook, ret 18h) on the thread
        // that held it, with what it reads (see the module): the stand-in
        // alive past the call, the texture's reference given to it (it lets
        // it go), no layers' buffer (0: not freed), the asker's parameters
        // and the surface alive (the query unfinished, the model held).
        unsafe {
            raw::engine_on_textures_loaded(Some(cook), Some(results.handle()), Some(texture), size, 0, Some(parameters),
                                           Some(surface))
        }
        // the restore's references, when its prologue did not pass
        // bake.redraw (never), let go: its copy had none, so its draw failed
        // the query
        let left = REDRAW.with(thread, Option::take);
        drop(left);
        drop(model);
    }
}

/// `bake.redraw`, on_textures_loaded's prologue done: for this thread's
/// [`Held::start`], the held copy's references and the draw's values put
/// back into the new frame; true to leave by `draw`. Any other call (the
/// game's): false.
pub fn redraw(ctx: &Context<'_>) -> bool {
    let thread = ctx.thread();
    let restore = REDRAW.with(thread, |r| {
        let state = r.as_mut().and_then(|bound| bound.get_mut(thread))?;
        match core::mem::replace(state, Redraw::Drawing) {
            Redraw::Calling(restore) => Some(restore),
            Redraw::Drawing => None,
        }
    });
    let Some(Restore { slots, values }) = restore else { return false };
    // SAFETY: the context is this site's: ESP on_textures_loaded's locals, EBP its frame.
    let frame = unsafe { (raw::site::bake_redraw::frame(ctx), raw::site::bake_redraw::args(ctx)) };
    let (Some(stack), Some(args)) = frame else {
        // no frame to put it in (never): its references let go here, the
        // draw goes on with an empty copy and fails the query
        drop(slots);
        return false;
    };
    let stack = Stack { stack, args, _hook: PhantomData };
    slots.put(stack.copy());
    stack.put_values(values);
    true
}
