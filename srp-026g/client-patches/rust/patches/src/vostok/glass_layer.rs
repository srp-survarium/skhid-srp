//! The glass layer's engine side (patch 447, docs/notes/glass-layer.md): the
//! one-layer surfaces the frame's G-buffer pass drew and where they are on
//! the screen, the targets kept while the lighting stages run a second time
//! over their see-through texels, the engine calls of that run, and what the
//! draws after the water are told of the panes.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut, write};

use ao_grid::movers::PERSON_BONES;

use super::back_buffer::Desc;
use super::console::Fault;
use super::occlusion::{BoundKey, Drawn};
use super::render_size::{ColourTarget, DepthTarget, Scratch, Size};
use super::render_stage::RenderSceneId;
use super::world::{floats, read, write_floats};
use super::{Context, Lock, Reg, Thread, ThreadBound};
use crate::glass_layer::look::{self, Answer, Asked, Beside, COVERS, Camera, LASTS, Mark, Marked, SHEETS, STEPS, Seen, Sheet, Volume};
use crate::glass_layer::moving::{Box6, ModelId, Moving};
use crate::glass_layer::{Ball, Blend, Decal, Lamp, Part, Rect, Region, Rule};
use crate::raw;

/// The stages executed again over the layer after the decals, in the frame's
/// order: pre-rain, AO, ambient, lights, sun mask, composition, fog.
const AGAIN: [usize; 7] = [4, 5, 6, 7, 9, 11, 12];
const GBUFFER: usize = 1;
const DECALS: usize = 2;
/// The distortion's offsets and mask, drawn anew by each execute.
const OFFSETS: usize = 3;
const COMPOSITION: usize = 11;
const LATE_LIGHTS: usize = 16;
const DISTORTION: usize = 19;
const LATE_PARTICLES: usize = 20;
/// The stages executed for what is behind the panes, in the frame's order:
/// the forward surfaces, their lights and the lit particles, the rain, the
/// particles under the distortion; then the distortion's apply, the particles
/// over it with the lit ones' resolve, and the fog volumes.
///
/// None of them keeps anything from one execute to the next that a second
/// would draw otherwise (docs/notes/glass-layer.md, "The stages after the
/// water, twice") but the lit particles, which are added to a target cleared
/// once a frame: the second time they get one of their own.
const ROOM_DRAWS: [usize; 4] = [15, LATE_LIGHTS, 17, 18];
const ROOM_PICTURE: [usize; 3] = [DISTORTION, LATE_PARTICLES, 21];

/// Pixel slots the engine never binds, read by the pack glass-layer's
/// programs by number.
///
/// 125, the mode: unbound in the opaque frame. The G-buffer programs keep
/// their see-through texels under either value of its red: under `LAST` they write the
/// fragment's view depth, under `STEP` the G-buffer, of the fragments in the
/// plane of the nearest (the least view depth at 123) and not behind the
/// opaque depth (at 122). The reflection's mark keeps to glass, which it
/// tells by the frame's view depth at 123 being the nearest sheet's at 124. Its
/// green chooses the fill the composite is ([`Fill`]). What the later draws read
/// there is `Panes`.
const FIRST_SLOT: u32 = 122;
const STEP: u8 = 255;
const LAST: u8 = 128;

/// The fills of glass_composite.ps, each with what it reads at the three slots
/// before the mode's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fill {
    /// The glass's light by its opacity: the frame's view depth, the nearest sheet's.
    Lit = 1,
    /// The third as it is.
    Copy = 2,
    /// The nearest sheet's view depth: at the second.
    Place = 3,
    /// The look's: the opaque view depth, the nearest sheet's.
    Grid = 4,
    /// The grid, or one coarser.
    Coarser = 5,
    /// The three grids, and the mode's own texture with the frame's lens.
    Marks = 6,
    /// The marks.
    Cells = 7,
    /// The frame's hardware depth, and the mode's own texture with its projection.
    Opaque = 8,
    /// Nothing read: 1 in all four, and 1 in the red alone.
    Ones = 9,
    Red = 10,
}

// Render targets by their index in the context's table (renderer-026g.md 1.1).
const LOCAL_SPECULAR: usize = 7;
const POSITION: usize = 9;
const NORMAL: usize = 10;
const ALBEDO: usize = 13;
const PARAMETERS: usize = 15;
const DISTORTION_OFFSETS: usize = 16;
const DISTORTION_MASK: usize = 17;
const SUN_SHADOW: usize = 8;
const ACCUM_DIFFUSE: usize = 31;
const AMBIENT_LIGHTS: usize = 32;
const AMBIENT_MASK: usize = 33;
const ACCUM_SPECULAR: usize = 34;
const GENERIC0: usize = 55;
/// $user$particle_lighting: the light of the lit particles, and what they let
/// through (its clear is 0, 0, 0, 1).
const PARTICLE_LIGHTING: usize = 57;

const CLEAR_DEPTH_STENCIL: u32 = 3;
/// DXGI_FORMAT_R16G16B16A16_FLOAT, as the particles' own accumulator (target 57, 0x1637D6).
const R16G16B16A16_FLOAT: u32 = 10;
/// DXGI_FORMAT_R32G32B32A32_FLOAT.
const R32G32B32A32_FLOAT: u32 = 2;

/// Whether `render_models` is drawing the frame's G-buffer. The temporal
/// resolve draws the same surfaces a second time in the middle of the frame,
/// for their depth (patch 451), and the layer's run draws the sheets itself.
#[derive(Clone, Copy, PartialEq, Eq)]
enum List {
    /// The frame's G-buffer pass: every sheet drawn is noted.
    Open,
    Closed,
}

/// How the frame sees the world, as its G-buffer pass draws it.
#[derive(Clone, Copy)]
struct View {
    camera: Camera,
    view_projection: [f32; 16],
    size: Size,
}

impl View {
    /// SAFETY: the frame's context, between or in its stages.
    unsafe fn of(context: raw::RendererContext, size: Size) -> View {
        // SAFETY: the context's own view, projection, their product and eye, set
        // for the frame before its stages run.
        let (view, projection, view_projection, eye) = unsafe {
            (floats::<16>(context.view()), floats::<16>(context.projection()), floats::<16>(context.view_projection()), floats::<3>(context.eye()))
        };
        let axes = [0, 1, 2].map(|k| [view[k], view[4 + k], view[8 + k]]);
        View { camera: Camera { eye, axes, lens: [projection[0], projection[5]] }, view_projection, size }
    }
}

struct Sheets {
    list: List,
    /// Their addresses, as the engine's own lists hold surfaces, and what is known of each.
    surfaces: [u32; SHEETS],
    sheets: [Sheet; SHEETS],
    count: usize,
    /// How many of them can show, the first ones, from the end of the list on.
    lit: usize,
    /// The frame's, from its first sheet on.
    view: Option<View>,
    /// Where the scene can show any of them, from the end of the list on.
    seen: Option<Seen>,
    /// Another look could tell more than the answer in use, from the end of the list on.
    look: bool,
}

static DRAWN: Lock<Sheets> = Lock::new(Sheets {
    list: List::Closed,
    surfaces: [0; SHEETS],
    sheets: [Sheet { bounds: [0.0; 6], key: BoundKey::NONE }; SHEETS],
    count: 0,
    lit: 0,
    view: None,
    seen: None,
    look: false,
});

static FIRST_PERSON_GLASS: Fault = Fault::new(c"glass: a first-person model has a one-layer glass material; its see-through parts are not drawn");
static TOO_MANY: Fault = Fault::new(c"glass: more than 512 glass surfaces in a frame; the see-through parts of the rest are not drawn");
static NO_TARGETS: Fault = Fault::new(c"glass: the render device refused the glass layer's targets; no glass is drawn");

/// What moves of the scene's models.
static MOVING: Lock<Moving> = Lock::new(Moving::NONE);
/// The renderer's count of frames ended, at the last frame's first stage.
static ENDED: Lock<u32> = Lock::new(0);

/// A model of the scene the view drew of late, and its world box: another hides nothing.
fn drawn_model(thread: &Thread, model: raw::ModelInstance) -> Option<(ModelId, Box6)> {
    /// A skinned model's parts reach past its authored box: a person's arm, or a leg of one that
    /// lies; of anything else less.
    const LIMBS: f32 = 1.0;
    const SWING: f32 = 0.2;
    // SAFETY: a model of the scene, held by the engine's function whose site this is, on the render thread;
    // one with the skeleton instance's vtable is one, and has the model it is an instance of.
    let (seen, first_person, bounds, by) = unsafe {
        let bones = (read(model.vtable()) == raw::image::SKELETON_INSTANCE_VTABLE)
            .then(|| model.skeleton().original().and_then(|original| original.inverse_binds_end()?.index_from(original.inverse_binds()?)).unwrap_or(0));
        let by = bones.map_or(0.0, |bones| if bones >= PERSON_BONES { LIMBS } else { SWING });
        (read(model.seen()), read(model.foreground()) != 0, floats::<6>(model.tree_object().aabb()), by)
    };
    // A frame marks what it draws with the count of frames ended before it, and one.
    let ago = ENDED.with(thread, |ended| ended.wrapping_add(1).wrapping_sub(seen));
    (!first_person && ago <= 3).then(|| (ModelId(model.address()), core::array::from_fn(|k| if k < 3 { bounds[k] - by } else { bounds[k] + by })))
}

/// At `model.moved`: the box it is in still.
pub fn model_moved(ctx: &Context<'_>) {
    use raw::site::model_moved as site;
    // SAFETY: the site's ESI is update_model's model, and its frame's transform the 16 f32 that
    // set_transform copies over the model's next (0x158CBE).
    let (model, same) = unsafe {
        let model = site::model(ctx).expect("update_model's model");
        let new = site::frame(ctx).expect("update_model's frame").transform();
        (model, floats::<16>(model.world()).map(f32::to_bits) == floats::<16>(new).map(f32::to_bits))
    };
    if let Some((id, was)) = (!same).then(|| drawn_model(ctx.thread(), model)).flatten() {
        MOVING.with(ctx.thread(), |moving| moving.changed(id, &was, None));
    }
}

/// At `model.placed`: the box it is in now.
pub fn model_placed(ctx: &Context<'_>) {
    // SAFETY: the site's ESI is update_model's model, held by it.
    let model = unsafe { raw::site::model_placed::model(ctx) }.expect("update_model's model");
    if let Some((id, now)) = drawn_model(ctx.thread(), model) {
        MOVING.with(ctx.thread(), |moving| moving.placed(id, &now));
    }
}

/// At `model.removed`: the box it was in.
pub fn model_removed(ctx: &Context<'_>) {
    // SAFETY: the site's ESI is remove_model's model, held by it, still in the scene; or null.
    let model = unsafe { raw::site::model_removed::model(ctx) };
    if let Some((id, was)) = model.and_then(|model| drawn_model(ctx.thread(), model)) {
        MOVING.with(ctx.thread(), |moving| moving.changed(id, &was, None));
    }
}

/// At `render.skeleton_update`: a model whose bones get another pose.
pub fn skeleton_posed(ctx: &Context<'_>) {
    // SAFETY: the site's EDI is the instance being posed.
    let model = unsafe { raw::site::render_skeleton_update::instance(ctx).map(|skeleton| skeleton.model()) };
    if let Some((id, at)) = model.and_then(|model| drawn_model(ctx.thread(), model)) {
        MOVING.with(ctx.thread(), |moving| moving.changed(id, &at, Some(&at)));
    }
}

/// The frame's look is asked, or none was due: the changes that come next are another frame's.
pub fn frame_over(thread: &Thread) {
    MOVING.with(thread, |moving| moving.next_frame(LASTS));
}

/// The frame begins: nothing drawn yet.
pub fn open(ctx: &Context<'_>) {
    let thread = ctx.thread();
    // SAFETY: the site's EDI is the renderer whose stages are running, with its count of frames.
    let ended = unsafe { raw::site::glass_layer_stage_done::renderer(ctx).and_then(|renderer| renderer.frame_count()).map(|count| read(count.ended())) };
    ENDED.with(thread, |held| *held = ended.expect("the renderer's count of frames"));
    forget(thread);
    HAZE.with(thread, |haze| *haze = None);
    DRAWN.with(thread, |sheets| sheets.list = List::Open);
}

/// The frame's G-buffer is drawn: its sheets are all noted, and where they can
/// show is worked out, by the last look's answer where it holds.
pub fn close_list(thread: &Thread) {
    Looks::hear(thread);
    DRAWN.with(thread, |drawn| {
        drawn.list = List::Closed;
        let shows = drawn.view.as_ref().map(|view| {
            let Size { width, height } = view.size;
            ANSWER.with(thread, |answer| {
                MOVING.with(thread, |moving| {
                    look::shown(&view.camera, &view.view_projection, [width, height], &drawn.sheets[..drawn.count], answer.as_ref(), moving)
                })
            })
        });
        drawn.look = shows.is_some_and(|shows| shows.look);
        drawn.seen = shows.and_then(|shows| shows.seen);
        drawn.lit = 0;
        for place in (0..drawn.count).filter(|&place| shows.is_some_and(|shows| shows.lit.has(place))) {
            drawn.sheets.swap(place, drawn.lit);
            drawn.surfaces.swap(place, drawn.lit);
            drawn.lit += 1;
        }
    });
}

/// The frame's layer is laid: no later stage meets its sheets.
pub fn forget(thread: &Thread) {
    DRAWN.with(thread, |sheets| {
        sheets.count = 0;
        sheets.lit = 0;
        sheets.view = None;
        sheets.seen = None;
    });
}

/// The part of the scene the frame's layer covers, none when it can show no
/// see-through glass.
pub fn seen(thread: &Thread) -> Option<Seen> {
    DRAWN.with(thread, |sheets| sheets.seen)
}

/// At `glass_layer.surface`, which the entry reaches for a one-layer
/// material alone: the surface the G-buffer pass is drawing. The layer is
/// drawn at the window's size, also where the pass draws fewer samples.
pub fn collect(ctx: &Context<'_>) {
    use raw::site::glass_layer_surface as site;
    let (list, seen) = DRAWN.with(ctx.thread(), |sheets| (sheets.list, sheets.view.is_some()));
    if list == List::Closed {
        return;
    }
    // SAFETY: render_models' frames at this site: its arguments on EBP, the
    // surface of this turn of its loop at [esp+0Ch].
    let (stage, surface, pre_pass, first_person, bounds) = unsafe {
        let args = site::args(ctx).expect("render_models' arguments");
        let surface = site::frame(ctx).and_then(|frame| frame.surface()).expect("the surface being drawn");
        (args.stage(), surface.address(), read(args.pre_pass()) != 0, read(args.first_person()) != 0, floats::<6>(surface.bounds()))
    };
    if pre_pass {
        return; // the colour pass draws it again
    }
    // The layer run draws the world's surfaces under the world's projection.
    // No first-person model has one-layer glass.
    if first_person {
        FIRST_PERSON_GLASS.tell(ctx.thread());
        return;
    }
    let view = (!seen).then(|| {
        // SAFETY: the stage's context is the frame's, its generic0 made.
        let (context, frame) = unsafe {
            let context = stage.and_then(|stage| stage.context()).expect("the G-buffer stage's context");
            (context, context.targets().and_then(|table| table.places().at(GENERIC0).target()?.texture()?.hw_resource()))
        };
        let desc = desc_of(frame.expect("generic0"));
        let size = crate::hud_options::sampling(ctx.thread())
            .map_or(Size { width: desc.width, height: desc.height }, |sampling| sampling.window);
        // SAFETY: the same context, in the frame's G-buffer stage.
        unsafe { View::of(context, size) }
    });
    let key = BoundKey::of(core::iter::once(surface).chain(bounds.map(f32::to_bits)));
    let listed = DRAWN.with(ctx.thread(), |sheets| {
        if sheets.count == SHEETS {
            return false;
        }
        sheets.view = sheets.view.or(view);
        sheets.surfaces[sheets.count] = surface;
        sheets.sheets[sheets.count] = Sheet { bounds, key };
        sheets.count += 1;
        true
    });
    if !listed {
        TOO_MANY.tell(ctx.thread());
    }
}

/// At `glass_layer.stage_done`: the slot that just ran.
pub fn slot_done(ctx: &Context<'_>) -> usize {
    use raw::site::glass_layer_stage_done as site;
    // SAFETY: EBX is the place just done in the vector that begins at the
    // renderer's +150h (EDI), four bytes a place.
    let (first, done) = unsafe {
        (site::renderer(ctx).and_then(|renderer| renderer.places()).expect("the stage vector"), site::slot(ctx).expect("the slot done"))
    };
    (done.address() - first.address()) as usize / 4
}

/// At `glass_layer.light`: what the lights' stage would draw of the light.
pub fn light(ctx: &Context<'_>) -> Lamp {
    // SAFETY: EAX is the light the walk took.
    unsafe { lamp_of(raw::site::glass_layer_light::light(ctx).expect("the light taken")) }
}

/// SAFETY: a live light of the frame's.
unsafe fn lamp_of(light: raw::Light) -> Lamp {
    // SAFETY: the caller's: the fields light::xform_calc (0x1CAFB0) builds its volume from.
    unsafe {
        Lamp {
            kind: read(light.kind()) & 0xF,
            position: floats(light.position()),
            range: read(light.range()),
            attenuation: read(light.attenuation_power()),
            penumbra: read(light.penumbra()),
            direction: floats(light.direction()),
            extents: floats(light.extents()),
        }
    }
}

/// Whether any of what is drawn on `volume` can be on the frame's glass.
fn meets(thread: &Thread, volume: &Volume) -> bool {
    DRAWN.with(thread, |drawn| drawn.seen.as_ref().is_some_and(|seen| seen.meets(volume)))
}

/// Whether anything the lamp draws can be on the glass being lit.
pub fn lights(thread: &Thread, lamp: &Lamp) -> bool {
    DRAWN.with(thread, |drawn| drawn.seen.as_ref().is_some_and(|seen| seen.is_lit_by(lamp)))
}

/// At `glass_layer.lamp_face`: whether the face of a point lamp that is next can light the glass.
pub fn face_lights(ctx: &Context<'_>) -> bool {
    use raw::site::glass_layer_lamp_face as site;
    // SAFETY: render_shadowed_light's arguments on EBP, its second the light, and its count of faces on ESP.
    let (lamp, face) = unsafe {
        let light = site::args(ctx).and_then(|args| args.light()).expect("render_shadowed_light's light");
        (floats(light.position()), read(site::frame(ctx).expect("its frame").face()) as usize)
    };
    DRAWN.with(ctx.thread(), |drawn| drawn.seen.as_ref().is_some_and(|seen| seen.faces(&lamp, face)))
}

/// The most shadow maps of a frame's lamps kept for the run. One more is drawn again.
const LAMP_MAPS: usize = 48;

/// A shadow map of a frame: a lamp's, and the face of a point's.
#[derive(Clone, Copy, PartialEq, Eq)]
struct MapId {
    lamp: u32,
    face: u32,
    /// The renderer's count of frames ended ([`ENDED`]), one all through a frame.
    frame: u32,
}

/// One kept: the lights' stage draws every lamp's into one target a size, and lights with it under one matrix.
struct LampMap {
    of: MapId,
    /// The place of that target among the stage's.
    size: u32,
    texture: Twin,
    /// From the world into the map (stage+19Ch), which the function that draws it leaves for the lighting.
    matrix: [f32; 16],
}

/// Where the lights' stage draws a map, and what it leaves with it.
#[derive(Clone, Copy)]
struct MapPlace {
    stage: raw::StageLights,
    /// The place of its target among the stage's.
    size: u32,
    target: raw::HwResource,
}

struct LampMaps {
    device: *mut c_void,
    maps: [Option<LampMap>; LAMP_MAPS],
    /// The map being drawn that is to be kept.
    drawing: Option<(MapId, MapPlace)>,
}

static LAMP_MAPS_KEPT: Lock<Option<ThreadBound<LampMaps>>> = Lock::new(None);

/// The map at `glass_layer.lamp_map`, and its lamp.
fn map_at(ctx: &Context<'_>) -> Option<(MapId, Lamp, MapPlace)> {
    // SAFETY: render_to_hw_shadowmap's arguments by ESP at its entry: the lights' stage, a live light and a place of
    // the stage's shared maps, made with it.
    unsafe {
        let args = raw::site::glass_layer_lamp_map::args(ctx).expect("render_to_hw_shadowmap's arguments");
        let light = args.light().expect("its light");
        let of = MapId { lamp: light.address(), face: read(args.face()), frame: ENDED.with(ctx.thread(), |ended| *ended) };
        let (stage, size) = (args.stage().expect("its stage"), read(args.size()));
        let target = stage.shadow_maps().at(size as usize).texture()?.hw_resource()?;
        Some((of, lamp_of(light), MapPlace { stage, size, target }))
    }
}

/// At `glass_layer.lamp_map` in the frame's own lighting: a map that will light the glass is kept once drawn.
pub fn note_map(ctx: &Context<'_>) {
    let thread = ctx.thread();
    let Some(seen) = seen(thread) else { return };
    let Some((of, lamp, place)) = map_at(ctx) else { return };
    let lights = seen.is_lit_by(&lamp) && (lamp.kind != 0 || seen.faces(&lamp.position, of.face as usize));
    if lights {
        LAMP_MAPS_KEPT.with(thread, |kept| {
            let new = || ThreadBound::new(thread, LampMaps { device: null_mut(), maps: [const { None }; LAMP_MAPS], drawing: None });
            if let Some(kept) = kept.get_or_insert_with(new).get_mut(thread) {
                kept.drawing = Some((of, place));
            }
        });
    }
}

/// At its ends: the map is in its target, its matrix in the stage.
pub fn keep_map(thread: &Thread) {
    LAMP_MAPS_KEPT.with(thread, |kept| {
        let Some(kept) = kept.as_mut().and_then(|kept| kept.get_mut(thread)) else { return };
        let Some((of, MapPlace { stage, size, target })) = kept.drawing.take() else { return };
        // SAFETY: the stage whose function is ending, on its thread: 16 f32.
        let matrix = unsafe { floats(stage.shadow_matrix()) };
        // SAFETY: the render thread: the device is the frame's.
        let device = unsafe { raw::image::device_global().device().map(|device| device.d3d()) }.expect("glass_layer: the device").cast();
        if kept.device != device {
            kept.maps = [const { None }; LAMP_MAPS];
            kept.device = device;
        }
        // In place of one of another frame at this size, or in a new one.
        let old = kept.maps.iter().position(|map| map.as_ref().is_some_and(|map| map.size == size && map.of.frame != of.frame));
        let Some(place) = old.or_else(|| kept.maps.iter().position(Option::is_none)) else { return };
        let map = &mut kept.maps[place];
        if map.is_none() {
            *map = Twin::of(device, target).map(|texture| LampMap { of, size, texture, matrix });
        }
        if let Some(map) = map {
            map.of = of;
            map.matrix = matrix;
            copy_whole(map.texture.0.0, target);
        }
    });
}

/// At `glass_layer.lamp_map` in the run: the map as the frame drew it, back in its target, and its matrix. False: it
/// was not kept.
pub fn give_map(ctx: &Context<'_>) -> bool {
    let thread = ctx.thread();
    let Some((of, _, MapPlace { stage, size, target })) = map_at(ctx) else { return false };
    LAMP_MAPS_KEPT.with(thread, |kept| {
        let maps = kept.as_ref().and_then(|kept| kept.get(thread)).map(|kept| &kept.maps);
        let Some(map) = maps.and_then(|maps| maps.iter().flatten().find(|map| map.of == of && map.size == size)) else { return false };
        copy_whole(target, map.texture.0.0);
        // SAFETY: the stage that is lighting, on its thread: 16 f32, which the function passed over leaves here.
        unsafe { write_floats(stage.shadow_matrix(), map.matrix) };
        true
    })
}

/// A single reference a D3D11 creation method or getter returned.
struct Com(NonNull<c_void>);

impl Com {
    /// SAFETY: the creation method returns exactly one reference on success.
    unsafe fn take(hr: u32, ptr: *mut c_void) -> Option<Self> {
        NonNull::new(ptr).filter(|_| (hr as i32) >= 0).map(Self)
    }

    fn ptr(&self) -> *mut c_void {
        self.0.as_ptr()
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: IUnknown::Release for our reference.
        unsafe { raw::engine_dxgi_release(self.ptr()) };
    }
}

/// One reference to a texture: ours, or one a view's GetResource gave.
struct Resource(raw::HwResource);

impl Drop for Resource {
    fn drop(&mut self) {
        // SAFETY: the reference CreateTexture2D or GetResource returned.
        unsafe { raw::engine_d3d_resource_release(Some(self.0)) };
    }
}

fn desc_of(texture: raw::HwResource) -> Desc {
    let mut desc = Desc::default();
    // SAFETY: a live 2D texture and room for its D3D11_TEXTURE2D_DESC.
    unsafe { raw::engine_texture2d_get_desc(Some(texture), (&raw mut desc).cast()) };
    desc
}

/// A texture of ours with the size and format of one of the frame's.
struct Twin(Resource);

impl Twin {
    fn of(device: *mut c_void, source: raw::HwResource) -> Option<Self> {
        let desc = desc_of(source);
        let mut texture = None;
        // SAFETY: the source's own descriptor, no initial data, one output.
        let hr = unsafe { raw::engine_device_create_texture2d(device, (&raw const desc).cast(), null(), &mut texture) };
        ((hr as i32) >= 0).then_some(())?;
        Some(Self(Resource(texture?)))
    }
}

/// A texture of ours with its shader view, for what a program reads from a
/// numbered slot.
struct Viewed {
    view: Com,
    _texture: Resource,
}

impl Viewed {
    fn view_of(device: *mut c_void, texture: Resource) -> Option<Self> {
        let mut view = null_mut();
        // SAFETY: a shader-readable texture of this device; its default view.
        let hr = unsafe { raw::engine_pane_srv(device, Some(texture.0), null(), &mut view) };
        // SAFETY: the preceding CreateShaderResourceView returned this pair.
        let view = unsafe { Com::take(hr, view) }?;
        Some(Self { view, _texture: texture })
    }
}

/// A texture whose red at slot 125 is a program's mode.
fn mode_texture(device: *mut c_void, value: u8) -> Option<Viewed> {
    texel_texture(device, [[value, 0, 0, 0]; 2])
}

/// One whose green there is the composite's fill.
fn fill_texture(device: *mut c_void, fill: Fill) -> Option<Viewed> {
    texel_texture(device, [[0, fill as u8, 0, 0]; 2])
}

/// What a part keeps, for slot 122: a program's rule in the first texel, the
/// lit particles' in the second (keep before the pane, behind it, without
/// one; whether there is a rule).
fn rule_texture(device: *mut c_void, rule: Rule, lit: Option<Rule>) -> Option<Viewed> {
    let texel = |rule: Rule| [rule.in_front, rule.behind, rule.uncovered, true].map(|kept| if kept { 255 } else { 0 });
    texel_texture(device, [texel(rule), lit.map_or([0; 4], texel)])
}

/// A 2x1 R8G8B8A8_UNORM texture: a few numbers a program reads by slot.
fn texel_texture(device: *mut c_void, texels: [[u8; 4]; 2]) -> Option<Viewed> {
    #[repr(C)]
    struct Initial {
        data: *const u8,
        pitch: u32,
        slice: u32,
    }
    // R8G8B8A8_UNORM (28), two texels, immutable, shader resource.
    let desc = Desc { width: 2, height: 1, mip_levels: 1, array_size: 1, format: 28, samples: 1, usage: 1, bind: 8, ..Desc::default() };
    let initial = Initial { data: texels.as_ptr().cast(), pitch: 8, slice: 8 };
    let mut texture = None;
    // SAFETY: a full descriptor and one subresource's data, read in the call.
    let hr = unsafe {
        raw::engine_device_create_texture2d(device, (&raw const desc).cast(), (&raw const initial).cast(), &mut texture)
    };
    ((hr as i32) >= 0).then_some(())?;
    Viewed::view_of(device, Resource(texture?))
}

/// What the run reads and writes of the engine's frame, found once a run.
struct Frame {
    backend: raw::Backend,
    context: raw::RendererContext,
    table: raw::RenderTargetTable,
    d3d: raw::ImmediateContext,
    device: *mut c_void,
    stages: raw::StageSlot,
}

impl Frame {
    /// SAFETY: at `glass_layer.stage_done`, on the render thread, inside
    /// execute_stages: the renderer, its stages and its context's targets are
    /// the frame's.
    unsafe fn at(ctx: &Context<'_>) -> Option<Self> {
        // SAFETY: the site's EDI is the renderer whose stages are running.
        let stages = unsafe { raw::site::glass_layer_stage_done::renderer(ctx)?.places()? };
        // SAFETY: the G-buffer stage's context is the frame's; the globals are
        // made before any stage runs.
        unsafe {
            let context = stages.at(GBUFFER).stage()?.context()?;
            let device = raw::image::device_global().device()?;
            Some(Self {
                backend: raw::image::backend_global().backend()?,
                context,
                table: context.targets()?,
                d3d: device.context()?,
                device: device.d3d().cast(),
                stages,
            })
        }
    }

    fn stage(&self, slot: usize) -> Option<raw::Stage> {
        // SAFETY: a place of the renderer's 27-place stage vector.
        unsafe { self.stages.at(slot).stage() }
    }

    fn target(&self, index: usize) -> Option<raw::RenderTarget> {
        // SAFETY: a place of the context's target table.
        unsafe { self.table.places().at(index).target() }
    }

    fn texture(&self, index: usize) -> Option<raw::HwResource> {
        // SAFETY: a made target's texture and its D3D resource.
        unsafe { self.target(index)?.texture()?.hw_resource() }
    }

    /// The shader view of a target.
    fn shader_view(&self, index: usize) -> *mut c_void {
        // SAFETY: a made target's texture and its view.
        let view = unsafe { self.target(index).and_then(|target| target.texture()).map(|texture| read(texture.shader_view())) };
        view.expect("glass_layer: a frame target's view") as usize as *mut c_void
    }

    fn copy(&self, to: raw::HwResource, from: raw::HwResource) {
        // SAFETY: two live textures of one descriptor on this device.
        unsafe { raw::engine_context_copy_resource(Some(self.d3d), Some(to), Some(from)) };
    }

    fn bind(&self, targets: [Option<raw::RenderTarget>; 4]) {
        let [a, b, c, d] = targets;
        // SAFETY: backend::set_render_targets with nullable targets, as the
        // stages call it; then the base depth-stencil, as they set it inline.
        unsafe {
            raw::engine_set_render_targets(a, b, c, d, Some(self.backend));
            write(self.backend.depth_stencil(), read(self.backend.base_depth_stencil()));
            write(self.backend.depth_stencil_dirty(), 1);
        }
    }

    /// Views (or none) into the four slots from 122 on.
    fn slots(&self, views: [*mut c_void; 4]) {
        // SAFETY: slots the engine never binds; the views are alive for the run.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT, 4, views.as_ptr()) };
    }

    /// The nearest sheets' view depth, or none, at the slot MARKS alone reads.
    fn sheets_at_marks(&self, view: *mut c_void) {
        // SAFETY: a slot the engine never binds; the view is alive for the look.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(self.d3d), FIRST_SLOT - 1, 1, &view) };
    }

    /// No target bound, on the device too (the backend binds at its next
    /// draw): what was a target can then be read.
    fn release(&self) {
        // SAFETY: the backend's reset, then the device's own with no views;
        // the backend is told its first slot is to be set again.
        unsafe {
            raw::engine_reset_render_targets(Some(self.backend));
            raw::engine_context_om_set_render_targets(Some(self.d3d), 0, null(), null_mut());
            write(self.backend.render_target0_changed(), 1);
            write(self.backend.depth_stencil_dirty(), 1);
        }
    }

    fn scissor(&self, rect: Rect) {
        // SAFETY: one D3D11_RECT, read in the call.
        unsafe { raw::engine_context_rs_set_scissor_rects(Some(self.d3d), 1, (&raw const rect).cast()) };
    }

    /// The rectangle the next draws are kept to, until a viewport is set.
    fn keep_to(&self, region: Option<&Region>) {
        let viewport = self.viewport();
        self.scissor(region.map_or_else(|| Rect::of_viewport(&viewport), |region| region.in_viewport(&viewport)));
    }

    /// A stage again, as execute_stages calls it; a place without one is
    /// passed over, as it passes it.
    fn execute(&self, slot: usize) {
        if let Some(stage) = self.stage(slot) {
            // SAFETY: the stage's own execute, on the render thread between
            // two stages of the frame.
            unsafe { raw::engine_stage_execute(Some(stage)) };
        }
    }

    /// The distortion's offsets and mask again, of what the part told keeps.
    /// The stage clears them itself, but only when the view has something for
    /// it (0x17B59E); nothing is no distortion here, not the last one drawn.
    /// It asks every emitter of the view for its material: here only those it drew are left to ask.
    fn offsets(&self, thread: &Thread) {
        let hazes = Emitters::of(self).zip(HAZE.with(thread, |hazes| *hazes));
        let _drawn = hazes.and_then(|(emitters, hazes)| Narrowed::by_place(emitters, |place, _| emitters.at(place).is_some_and(|emitter| hazes.drew(emitter))));
        self.no_offsets();
        self.execute(OFFSETS);
    }

    fn no_offsets(&self) {
        self.bind([self.target(DISTORTION_OFFSETS), self.target(DISTORTION_MASK), None, None]);
        // SAFETY: the backend's packed-colour clear of the bound targets.
        unsafe { raw::engine_clear_render_targets(Some(self.backend), 0) };
        self.release();
    }

    /// The scene's size in pixels.
    fn size(&self) -> Size {
        let desc = desc_of(self.texture(GENERIC0).expect("glass_layer: generic0"));
        Size { width: desc.width, height: desc.height }
    }

    /// The viewport the backend last set, as it is cached.
    fn viewport(&self) -> [f32; 6] {
        // SAFETY: the backend's viewport cache, six floats.
        unsafe { floats(self.backend.viewport()) }
    }

    /// The one-layer resolve's pass applied: its program is the pack's composite.
    fn composite(&self) {
        // SAFETY: the distortion stage's effect_olta, compiled with the
        // stage; its one technique, applied as its stage applies it.
        unsafe {
            let effect = self.stage(DISTORTION).and_then(|stage| stage.resolve()).expect("glass_layer: the resolve's effect");
            write(effect.technique(), 0);
            raw::engine_apply_effect_pass(Some(effect));
        }
    }

    /// A fill of `target` alone, without depth, by the pass applied.
    fn fill(&self, target: raw::RenderTarget) {
        self.fill_with(target, None);
    }

    /// The same with a depth-stencil, for the pass's test of it.
    fn fill_with(&self, target: raw::RenderTarget, depth: Option<raw::RenderTarget>) {
        // SAFETY: the system renderer's fill of one target with a depth-stencil
        // of its size or none, which lets go of the references added here.
        unsafe {
            for held in [Some(target), depth].into_iter().flatten() {
                write(held.references(), read(held.references()) + 1);
            }
            let system = raw::image::system_renderer_global().renderer();
            raw::engine_system_fill_surface(system, Some(target), None, None, None, depth, 0);
        }
        self.release();
    }
}

/// A D3D11_BLEND_DESC's record of a target: enabled, source, destination and
/// operation for colour and for alpha, the write mask.
type BlendRecord = [u32; 8];

/// A D3D11_BLEND_DESC: alpha to coverage, whether each target has its own
/// record (or all the first's), eight records.
type BlendDesc = [u32; 66];

/// A blend of the run's own.
fn blend_state(device: *mut c_void, desc: &BlendDesc) -> Option<Com> {
    let mut state = null_mut();
    // SAFETY: a full descriptor, read in the call, and one output.
    let hr = unsafe { raw::engine_device_create_blend_state(device, desc.as_ptr().cast(), &mut state) };
    // SAFETY: the preceding CreateBlendState returned this pair.
    unsafe { Com::take(hr, state) }
}

fn on_every_target(record: BlendRecord) -> BlendDesc {
    let mut desc = [0; 66];
    desc[2..].chunks_exact_mut(8).for_each(|place| place.copy_from_slice(&record));
    desc
}

/// The lit glass, already times its opacity, over the frame: ONE,
/// INV_SRC_ALPHA (6), ADD, the colour alone.
const OVER: BlendRecord = [1, 2, 6, 1, 1, 2, 1, 0x07];
/// The least value written stays: ONE, ONE, MIN (4).
const LEAST: BlendRecord = [1, 2, 2, 4, 2, 2, 4, 0x0F];
/// The game's blend of a decal with one thing changed, the albedo's alpha
/// (the glass's opacity): covered or kept. The colour, the other targets
/// (the normal, the parameters) and every write mask are the game's.
fn decal_blend(mut desc: BlendDesc, decal: Decal) -> BlendDesc {
    if desc[1] == 0 {
        // One record for all: the same, said for each.
        let first: BlendRecord = core::array::from_fn(|at| desc[2 + at]);
        desc = on_every_target(first);
        desc[1] = 1;
    }
    // Source, destination, operation of target 0's alpha: ZERO 1, ONE 2, INV_SRC_ALPHA 6, ADD 1.
    match decal {
        Decal::Covers => desc[6..9].copy_from_slice(&[2, 6, 1]),
        Decal::Tints => desc[6..9].copy_from_slice(&[1, 2, 1]),
        // Nothing of it is written.
        Decal::Unknown => desc[2..].chunks_exact_mut(8).for_each(|target| target[7] = 0),
    }
    desc
}

/// The decals' blends made, each with the game's it was made from (its cache
/// holds 32).
type DecalBlends = [Option<(u32, Com)>; 32];

static DECAL_BLENDS: Lock<Option<ThreadBound<DecalBlends>>> = Lock::new(None);

/// The run's blend for a decal drawn with the game's `source`.
fn on_glass(thread: &Thread, source: u32, decal: Decal) -> u32 {
    let mut made = DECAL_BLENDS
        .with(thread, |slot| slot.take())
        .and_then(|bound| bound.into_inner(thread).ok())
        .unwrap_or([const { None }; 32]);
    let place = made.iter_mut().find(|place| place.as_ref().is_none_or(|(from, _)| *from == source));
    let (_, own) = place.expect("glass_layer: more blends than the game keeps").get_or_insert_with(|| {
        // SAFETY: the render thread: the device is the frame's.
        let device = unsafe { raw::image::device_global().device().map(|device| device.d3d()) }.expect("glass_layer: the device").cast();
        (source, blend_state(device, &decal_blend(blend_desc(source), decal)).expect("glass_layer: a decal's blend"))
    });
    let own = own.ptr() as usize as u32;
    DECAL_BLENDS.with(thread, |slot| *slot = Some(ThreadBound::new(thread, made)));
    own
}

fn blend_desc(state: u32) -> BlendDesc {
    let mut desc = [0u32; 66];
    // SAFETY: a live ID3D11BlendState and room for its descriptor.
    unsafe { raw::engine_blend_state_get_desc(state as usize as *mut c_void, desc.as_mut_ptr().cast()) };
    desc
}

/// A D3D11_DEPTH_STENCIL_DESC: whether depth is tested, its write mask and function;
/// whether the stencil is, its read and write masks (a byte each); and for each face what
/// a fail of the stencil, of the depth and a pass do, and the function.
type DepthDesc = [u32; 13];

fn depth_state(device: *mut c_void, desc: &DepthDesc) -> Option<Com> {
    let mut state = null_mut();
    // SAFETY: a full descriptor, read in the call, and one output.
    let hr = unsafe { raw::engine_device_create_depth_stencil_state(device, desc.as_ptr().cast(), &mut state) };
    // SAFETY: the preceding CreateDepthStencilState returned this pair.
    unsafe { Com::take(hr, state) }
}

/// What the run keeps of the first layer and makes of the glass.
struct Kept {
    device: *mut c_void,
    size: Size,
    /// `generic0` at the glass's pixels: the lit opaque frame while the glass is lit in
    /// its place, then the room with all that is behind the panes, before its distortion.
    room: ColourTarget,
    /// The mask of the distortion behind the panes.
    haze: ColourTarget,
    /// The lit particles of one side of the panes, at the scene's size.
    particles: ColourTarget,
    /// The run's own depth-stencil: the sheets' depth and stencil, the far
    /// plane and 0 beside them. The frame's stays as it is.
    depth: DepthTarget,
    /// The light on the first layer, where the frame's rain reads it: the
    /// 0.11 weathers'. No other draw after the water does.
    light: Option<Twin>,
    /// Both of the scene's size, the temporal resolve's before the water.
    /// `depth`: the least view depth of the see-through fragments at a pixel.
    /// `colour`: the glass's light times its opacity, and its opacity.
    shared: Scratch,
    step: Viewed,
    last: Viewed,
    lit: Viewed,
    copy: Viewed,
    place: Viewed,
    ones: Viewed,
    red: Viewed,
    /// The mode of OPAQUE with the projection's two numbers in its second texel, and what they are.
    opaque: ColourTarget,
    planes: [f32; 2],
    /// What each part keeps, by `Part`: the world's draws, the first person's.
    rules: [[Viewed; 2]; 4],
}

impl Kept {
    fn make(thread: &Thread, frame: &Frame, rain_reads_light: bool) -> Option<Self> {
        let twin = |index| Twin::of(frame.device, frame.texture(index)?);
        let light = if rain_reads_light { Some(twin(ACCUM_DIFFUSE)?) } else { None };
        let size = frame.size();
        let own = |index| ColourTarget::make(thread, size, desc_of(frame.texture(index)?).format);
        let rules = |part: Part| Some([part.rule(), part.first_person()].map(|rule| rule_texture(frame.device, rule, part.lit())))
            .and_then(|[world, first_person]| Some([world?, first_person?]));
        Some(Self {
            device: frame.device,
            size,
            room: own(GENERIC0)?,
            haze: own(DISTORTION_MASK)?,
            particles: ColourTarget::make(thread, size, R16G16B16A16_FLOAT)?,
            depth: DepthTarget::make(thread, size)?,
            light,
            shared: Scratch::of(thread, size)?,
            step: mode_texture(frame.device, STEP)?,
            last: mode_texture(frame.device, LAST)?,
            lit: fill_texture(frame.device, Fill::Lit)?,
            copy: fill_texture(frame.device, Fill::Copy)?,
            place: fill_texture(frame.device, Fill::Place)?,
            ones: fill_texture(frame.device, Fill::Ones)?,
            red: fill_texture(frame.device, Fill::Red)?,
            opaque: ColourTarget::make(thread, Size { width: 2, height: 1 }, R32G32B32A32_FLOAT)?,
            planes: [0.0; 2],
            rules: [rules(Part::ALL[0])?, rules(Part::ALL[1])?, rules(Part::ALL[2])?, rules(Part::ALL[3])?],
        })
    }

    /// The projection of the frame, for OPAQUE.
    fn say_planes(&mut self, frame: &Frame) {
        // SAFETY: the context's own projection, set for the frame before its stages run.
        let projection = unsafe { floats::<16>(frame.context.projection()) };
        let planes = [projection[14], projection[10]];
        if planes != self.planes {
            self.planes = planes;
            let texels = [0.0, Fill::Opaque as u8 as f32 / 255.0, 0.0, 0.0, planes[0], planes[1], 0.0, 0.0];
            // SAFETY: a target we hold, its two texels of four f32, copied in the call.
            unsafe {
                let texture = self.opaque.target().texture().and_then(|texture| texture.hw_resource());
                raw::engine_context_update_subresource(Some(frame.d3d), texture, 0, null(), texels.as_ptr().cast(), 32, 32);
            }
        }
    }

    fn fits(&self, frame: &Frame, rain_reads_light: bool) -> bool {
        self.device == frame.device
            && self.size == frame.size()
            && self.light.is_some() == rain_reads_light
    }
}

static KEPT: Lock<Option<ThreadBound<Kept>>> = Lock::new(None);

/// The render output closes: the device's textures go with it.
pub fn close(thread: &Thread) {
    lift(thread);
    KEPT.with(thread, |slot| *slot = None);
    Looks::let_go(thread);
    STATES.with(thread, |slot| *slot = None);
    Scratch::let_go(thread);
    DECAL_BLENDS.with(thread, |slot| *slot = None);
    LAMP_MAPS_KEPT.with(thread, |slot| *slot = None);
}

/// A pass's states as the backend is shown them for one of the run's draws.
struct Shown(UnsafeCell<[u32; 5]>);

// SAFETY: written on the render thread alone, inside the hook at the entry
// of the function that reads it; that function returns before the next write.
unsafe impl Sync for Shown {}

static SHOWN: Shown = Shown(UnsafeCell::new([0; 5]));

/// What one of the run's own draws replaces of a pass's states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Replaced {
    /// The blend: the least value written stays (the nearest sheet's depth); the
    /// depth-stencil: tested, not written.
    Least,
    /// The blend: a decal's on glass.
    Decal(Decal),
    /// The depth-stencil: the pixels the sheets marked in the run's own alone.
    Glass,
    /// That, and the blend: the lit glass over the room.
    Lay,
    /// The depth-stencil: the last fragment kept stays.
    Depth,
}

/// At `glass_layer.states` during one of the run's own draws: the
/// backend takes the pass's states with one of them replaced by the run's.
pub fn show(ctx: &mut Context<'_>, replaced: Replaced) {
    let thread = ctx.thread();
    // SAFETY: ECX is the res_state the function is about to read: +4, +8,
    // +0Ch and +10h of it (0x3D77A6..0x3D77E5) and nothing else.
    let (rasterizer, depth_stencil, blend, stencil_ref) = unsafe {
        let state = raw::site::glass_layer_states::state(ctx).expect("the pass's states");
        (read(state.rasterizer()), read(state.depth_stencil()), read(state.blend()), read(state.stencil_ref()))
    };
    let shown = match replaced {
        Replaced::Least => [0, rasterizer, States::address(thread, |own| &own.tested), States::address(thread, |own| &own.least), 0],
        Replaced::Decal(decal) => [0, rasterizer, depth_stencil, on_glass(thread, blend, decal), stencil_ref],
        Replaced::Glass => [0, rasterizer, States::address(thread, |own| &own.glass), blend, 0],
        Replaced::Lay => [0, rasterizer, States::address(thread, |own| &own.glass), States::address(thread, |own| &own.over), 0],
        Replaced::Depth => [0, rasterizer, States::address(thread, |own| &own.painter), blend, stencil_ref],
    };
    // SAFETY: `Shown`'s rule: this hook, on the render thread.
    unsafe { SHOWN.0.get().write(shown) };
    ctx.set_reg(Reg::Ecx, SHOWN.0.get() as usize as u32);
}

/// The frame's sheets (`draw`) drawn for their view depth into `into`, the
/// least of each pixel staying (`Replaced::Least`). A 32-bit float tells sheets
/// apart that the 24-bit depth cannot. `last`: the mode that asks for it. `depth`:
/// the frame's depth-stencil view, which hides what is behind the opaque picture
/// and is not written; 0, all of them.
fn nearest(ctx: &Context<'_>, frame: &Frame, gbuffer: raw::Stage, into: &Scratch, last: *mut c_void, region: &Region, of: Of, depth: u32) {
    let nearest = into.depth.target();
    const NONE: [f32; 4] = [f32::MAX; 4];
    // SAFETY: the target's own view cleared; it alone bound, with the frame's
    // depth-stencil or none, as the backend's fields are set by the stages.
    unsafe {
        raw::engine_context_clear_render_target_view(Some(frame.d3d), read(nearest.view()) as usize as *mut c_void, NONE.as_ptr());
        raw::engine_set_render_targets(Some(nearest), None, None, None, Some(frame.backend));
        write(frame.backend.depth_stencil(), depth);
        write(frame.backend.depth_stencil_dirty(), 1);
    }
    frame.keep_to(Some(region));
    frame.slots([null_mut(), null_mut(), null_mut(), last]);
    draw(ctx, gbuffer, of);
    frame.release();
}

/// Which of the frame's sheets a draw is of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Of {
    All,
    /// Those that can show.
    Lit,
}

/// The frame's one-layer surfaces through the G-buffer pass's own draw, by their
/// addresses: one order for every frame, in which a later sheet wins a tie with
/// an earlier.
fn draw(ctx: &Context<'_>, gbuffer: raw::Stage, of: Of) {
    // render_models re-enters `collect`'s site: the list is copied out of its lock.
    let (mut surfaces, count) = DRAWN.with(ctx.thread(), |drawn| (drawn.surfaces, if of == Of::All { drawn.count } else { drawn.lit }));
    surfaces[..count].sort_unstable();
    let range = [surfaces.as_ptr(), surfaces[count..].as_ptr()];
    let mut draws = 0u32;
    // SAFETY: render_models over a list of this frame's surfaces (their
    // addresses, begin and end), as execute calls it for the world's
    // colour pass (0x177CD2): no pre-pass, not the first person.
    unsafe { raw::engine_gbuffer_render_models(range.as_ptr().cast(), Some(gbuffer), &mut draws, 0, 0) };
}

/// What the frame's distortion stage drew.
#[derive(Clone, Copy)]
struct Hazes {
    /// Where all of it is to the glass.
    side: Beside,
    /// Its emitters by their addresses, and how many there were, those with no room here too.
    emitters: [u32; HAZES],
    count: usize,
}

const HAZES: usize = 64;
/// None when the stage had nothing in the view.
static HAZE: Lock<Option<Hazes>> = Lock::new(None);

impl Hazes {
    const NONE: Hazes = Hazes { side: Beside::All, emitters: [0; HAZES], count: 0 };

    /// Whether the stage drew an emitter. With more than were noted it may have drawn any.
    fn drew(&self, emitter: raw::RenderParticleEmitterInstance) -> bool {
        self.emitters.get(..self.count).is_none_or(|drawn| drawn.contains(&emitter.address()))
    }
}

/// The frame's distortion of what is behind the panes, and of what is before them or beside, by where it all is.
/// Its offsets and their mask are drawn once in the frame, by its own stage, against the opaque depth.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Haze {
    /// None drawn: what the targets hold is an older frame's.
    None,
    /// At no glass, or before it: the frame's offsets are right for the picture with its panes.
    Before,
    /// Behind it where it is at glass: the frame's offsets are the room's, and at the panes there are none after.
    Behind,
    /// Both: each part has its own drawn.
    Among,
}

impl Haze {
    fn of(thread: &Thread) -> Haze {
        match HAZE.with(thread, |hazes| hazes.map(|hazes| hazes.side)) {
            None => Haze::None,
            Some(Beside::All | Beside::Before) => Haze::Before,
            Some(Beside::Behind) => Haze::Behind,
            Some(Beside::Among) => Haze::Among,
        }
    }

    /// Whether the room behind the panes is distorted before they are laid.
    fn in_the_room(self) -> bool {
        matches!(self, Haze::Behind | Haze::Among)
    }

    /// The frame's distortion stage draws something on `volume`: an emitter, or a surface.
    fn drawn(thread: &Thread, volume: &Volume, emitter: Option<raw::RenderParticleEmitterInstance>) {
        let side = seen(thread).map_or(Beside::All, |seen| seen.sight.beside(volume));
        HAZE.with(thread, |hazes| {
            let hazes = hazes.get_or_insert(Hazes::NONE);
            hazes.side = hazes.side.and(side);
            if let Some(emitter) = emitter {
                if let Some(place) = hazes.emitters.get_mut(hazes.count) {
                    *place = emitter.address();
                }
                hazes.count += 1;
            }
        });
    }
}

/// At `distortion.particles`: an emitter's.
pub fn haze_of_emitter(ctx: &Context<'_>) {
    // SAFETY: the site's EBP is the emitter being drawn, of the frame's list.
    let emitter = unsafe { raw::site::distortion_particles::emitter(ctx) }.expect("the emitter being drawn");
    Haze::drawn(ctx.thread(), &<Emitters as Walked>::volume(emitter), Some(emitter));
}

/// At `distortion.model`: a surface's.
pub fn haze_of_surface(ctx: &Context<'_>) {
    // SAFETY: the site's EBP is the surface being drawn, of the frame's list.
    let surface = unsafe { raw::site::distortion_model::surface(ctx) }.expect("the surface being drawn");
    Haze::drawn(ctx.thread(), &<Forward as Walked>::volume(surface), None);
}

/// One of the scene view's lists of what the stages walk: pointers from a
/// begin to an end, which the frame's culling made and nothing else changes
/// while the stages run.
trait Walked: Copy {
    type Item: Copy;
    /// How many it holds.
    fn count(self) -> usize;
    /// The one at a place below the count.
    fn at(self, place: usize) -> Option<Self::Item>;
    fn put(self, place: usize, item: Option<Self::Item>);
    /// The walk ends after `count`.
    fn end(self, count: usize);
    /// Where all it draws is.
    fn volume(item: Self::Item) -> Volume;
}

macro_rules! walked {
    ($(#[$doc:meta])* $name:ident, $slot:ident, $item:ident, $first:ident, $end:ident, $set_end:ident, $get:ident, $set:ident, $volume:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy)]
        struct $name {
            view: raw::SceneView,
            first: raw::$slot,
        }

        impl $name {
            /// None for an empty list.
            fn of(frame: &Frame) -> Option<Self> {
                // SAFETY: the frame's context and its scene view, alive while its stages run.
                let view = unsafe { frame.context.scene_view()? };
                // SAFETY: the list's own begin.
                let first = unsafe { view.$first()? };
                Some(Self { view, first })
            }
        }

        impl Walked for $name {
            type Item = raw::$item;

            fn count(self) -> usize {
                // SAFETY: the list's own end, a whole number of places after its begin.
                unsafe { self.view.$end() }.and_then(|end| end.index_from(self.first)).unwrap_or(0)
            }

            fn at(self, place: usize) -> Option<Self::Item> {
                // SAFETY: a place of the list, below its count.
                unsafe { self.first.at(place).$get() }
            }

            fn put(self, place: usize, item: Option<Self::Item>) {
                // SAFETY: as `at`; the render thread's list, between two of its walks.
                unsafe { self.first.at(place).$set(item) }
            }

            fn end(self, count: usize) {
                // SAFETY: at most the list's own count places after its begin.
                unsafe { self.view.$set_end(Some(self.first.at(count))) }
            }

            fn volume(item: Self::Item) -> Volume {
                $volume(item)
            }
        }
    };
}

/// A ball, or the unit box of a world matrix (row vectors).
fn ball_or_box(is_ball: bool, centre: [f32; 3], radius: f32, matrix: [f32; 16]) -> Volume {
    if is_ball {
        return Volume::Ball(Ball { centre, radius: radius.abs() });
    }
    Volume::Box {
        centre: [matrix[12], matrix[13], matrix[14]],
        sides: [0, 4, 8].map(|row| [matrix[row], matrix[row + 1], matrix[row + 2]]),
    }
}

walked!(
    /// The environment probes, largest first.
    Probes, ProbeSlot, EnvironmentProbe, sorted_probes, sorted_probes_end, set_sorted_probes_end, probe, set_probe,
    // SAFETY: a live probe of the frame's list: what it is drawn as.
    |probe: raw::EnvironmentProbe| unsafe {
        ball_or_box(read(probe.geometry()) == 0, floats(probe.position()), read(probe.radius()), floats(probe.outer_transform()))
    }
);
impl Probes {
    /// Which probe is the last to cover each box of the glass. A probe is blended over those before it by its weight,
    /// which is 1 all through a box probe's inner box and a ball's inner ball (renderer-026g.md 5.3): there nothing of
    /// the ones before it is left.
    fn covered(self, seen: &Seen) -> look::Covered {
        seen.covered(self.count(), |place| {
            let probe = self.at(place)?;
            // SAFETY: a live probe of the frame's list: what it is drawn as.
            let (geometry, smart, diffuse, radius) =
                unsafe { (read(probe.geometry()), read(probe.smart_attenuation()), read(probe.affect_diffuse()), read(probe.radius())) };
            // A radius below 0 is a 0.69 probe's: its weight is another (patch 203).
            if smart != 0 || diffuse == 0 || !(radius > 0.0) {
                return None;
            }
            // SAFETY: the same probe's. The shader's inner radius is 5 cm less than the probe's (0x18137B..0x181609).
            let (radius, volume) = unsafe {
                let radius = read(probe.inner_radius()) - 0.05;
                (radius, ball_or_box(geometry == 0, floats(probe.position()), radius, floats(probe.inner_transform())))
            };
            (geometry != 0 || radius > 0.0).then_some(volume)
        })
    }
}

walked!(
    /// The ambient lights, widest first.
    AmbientLights, AmbientLightSlot, AmbientLight, ambient_lights, ambient_lights_end, set_ambient_lights_end, light, set_light,
    // SAFETY: a live ambient light of the frame's list: what it is drawn as.
    |light: raw::AmbientLight| unsafe {
        ball_or_box(read(light.geometry()) == 0, floats(light.position()), read(light.radius()), floats(light.transform()))
    }
);
walked!(
    /// The decals.
    Decals, DecalSlot, DecalInstance, decals, decals_end, set_decals_end, decal, set_decal,
    // SAFETY: a live decal of the frame's list: its world box.
    |decal: raw::DecalInstance| unsafe { Volume::of_bounds(&floats(decal.aabb())) }
);

walked!(
    /// The surfaces whose materials are drawn into the albedo.
    Painted, CameraSurface, RenderSurfaceInstance, painted_surfaces, painted_surfaces_end, set_painted_surfaces_end, surface, set_surface,
    // SAFETY: a live surface of the frame's list: its world box.
    |surface: raw::RenderSurfaceInstance| unsafe { Volume::of_bounds(&floats(surface.bounds())) }
);

walked!(
    /// The surfaces with a forward material, the first person's among them.
    Forward, CameraSurface, RenderSurfaceInstance, forward_surfaces, forward_surfaces_end, set_forward_surfaces_end, surface, set_surface,
    // SAFETY: a live surface of the frame's list: whose it is, and its world box.
    |surface: raw::RenderSurfaceInstance| unsafe {
        match Drawn::of_surface(surface) {
            // It is drawn under a projection of its own.
            Drawn::FirstPerson => Volume::Ball(Ball { centre: [0.0; 3], radius: f32::INFINITY }),
            Drawn::World => Volume::of_bounds(&floats(surface.bounds())),
        }
    }
);
walked!(
    /// The particles' emitters.
    Emitters, EmitterSlot, RenderParticleEmitterInstance, emitters, emitters_end, set_emitters_end, emitter, set_emitter,
    // SAFETY: a live emitter of the frame's list: its world box.
    |emitter: raw::RenderParticleEmitterInstance| unsafe { Volume::of_bounds(&floats(emitter.bounds())) }
);

/// The most of a list the run narrows; one that is longer it walks whole.
const WALKED: usize = 1024;

/// A list of the scene view's, for as long as this is alive only those of it
/// that the run needs, in their order. The others wait behind its end.
struct Narrowed<L: Walked> {
    list: L,
    count: usize,
    /// Which places of the whole list are in the narrowed one.
    kept: [u32; WALKED / 32],
}

impl<L: Walked> Narrowed<L> {
    fn of(list: Option<L>, needed: impl Fn(&Volume) -> bool) -> Option<Self> {
        Self::by_place(list?, |_, volume| needed(volume))
    }

    /// By their places in the whole list too.
    fn by_place(list: L, needed: impl Fn(usize, &Volume) -> bool) -> Option<Self> {
        let count = list.count();
        if count > WALKED {
            return None;
        }
        let mut kept = [0; WALKED / 32];
        let mut others = [None; WALKED];
        let (mut front, mut behind) = (0, 0);
        for place in 0..count {
            let item = list.at(place);
            if item.is_none_or(|item| needed(place, &L::volume(item))) {
                kept[place / 32] |= 1 << (place % 32);
                list.put(front, item);
                front += 1;
            } else {
                others[behind] = item;
                behind += 1;
            }
        }
        for (place, item) in others[..behind].iter().enumerate() {
            list.put(front + place, *item);
        }
        list.end(front);
        Some(Self { list, count, kept })
    }
}

impl<L: Walked> Drop for Narrowed<L> {
    fn drop(&mut self) {
        let front = self.kept.iter().map(|places| places.count_ones() as usize).sum::<usize>();
        let mut narrowed = [None; WALKED];
        narrowed[..self.count].iter_mut().enumerate().for_each(|(place, item)| *item = self.list.at(place));
        let (mut kept, mut others) = narrowed[..self.count].split_at(front);
        for place in 0..self.count {
            let from = if self.kept[place / 32] & 1 << (place % 32) != 0 { &mut kept } else { &mut others };
            if let Some((item, rest)) = from.split_first() {
                self.list.put(place, *item);
                *from = rest;
            }
        }
        self.list.end(self.count);
    }
}

/// The lists of what is drawn after the water, narrowed while it is drawn in the region alone.
static LATER: Lock<Option<ThreadBound<(Option<Narrowed<Forward>>, Option<Narrowed<Emitters>>)>>> = Lock::new(None);

/// The least frames from one look to the next.
const EVERY: u32 = 2;
/// Looks on their way at once: an answer is read two or three frames after it was asked.
const FLIGHTS: usize = 3;

/// The last look's answer, and how many frames ago it was asked.
static ANSWER: Lock<Option<(Answer, u32)>> = Lock::new(None);

/// A look on its way: the copy of its answer, and what it asked while the GPU has it.
struct Flight {
    copy: Resource,
    asked: Option<(Asked, u32)>,
}

/// The look at the glass (glass_composite.ps, "The look"): every few frames the
/// sheets' view depth over the whole scene, the grids of the opaque depth, what
/// of the glass is seen or could be after a step, and a copy the CPU reads when
/// the GPU is done.
struct Looks {
    device: *mut c_void,
    size: Size,
    shared: Scratch,
    grids: [ColourTarget; 3],
    marks: ColourTarget,
    cells: ColourTarget,
    last: Viewed,
    grid: Viewed,
    coarser: Viewed,
    cell: Viewed,
    /// The mode of MARKS with the frame's lens in its second texel, and what moves in the next ones.
    lens: ColourTarget,
    flights: [Flight; FLIGHTS],
}

static LOOKS: Lock<Option<ThreadBound<Looks>>> = Lock::new(None);
/// Frames since the last look was asked.
static SINCE: Lock<u32> = Lock::new(0);

impl Looks {
    fn make(thread: &Thread, frame: &Frame, size: Size) -> Option<Self> {
        let device = frame.device;
        let parts = |by: u32| Size { width: size.width.div_ceil(by), height: size.height.div_ceil(by) };
        let target = |size| ColourTarget::make(thread, size, R32G32B32A32_FLOAT);
        let part = parts(8 * 16);
        let cells = target(Size { height: part.height * STEPS.len() as u32, ..part })?;
        // SAFETY: a target we hold, and its texture.
        let source = unsafe { cells.target().texture()?.hw_resource()? };
        let flight = || {
            // D3D11_USAGE_STAGING, no bind, D3D11_CPU_ACCESS_READ.
            let desc = Desc { usage: 3, bind: 0, cpu_access: 1 << 17, misc: 0, ..desc_of(source) };
            let mut copy = None;
            // SAFETY: a full descriptor, no initial data, one output.
            let hr = unsafe { raw::engine_device_create_texture2d(device, (&raw const desc).cast(), null(), &mut copy) };
            Some(Flight { copy: Resource(copy.filter(|_| (hr as i32) >= 0)?), asked: None })
        };
        Some(Self {
            device,
            size,
            shared: Scratch::of(thread, size)?,
            grids: [target(parts(8))?, target(parts(8 * 4))?, target(parts(8 * 16))?],
            marks: target(parts(8))?,
            cells,
            last: mode_texture(device, LAST)?,
            grid: fill_texture(device, Fill::Grid)?,
            coarser: fill_texture(device, Fill::Coarser)?,
            cell: fill_texture(device, Fill::Cells)?,
            lens: target(Size { width: 2 * (1 + COVERS as u32), height: 1 })?,
            flights: [flight()?, flight()?, flight()?],
        })
    }

    /// A frame's G-buffer is drawn: the answers that came are taken, the newest stays.
    fn hear(thread: &Thread) {
        SINCE.with(thread, |since| *since = since.saturating_add(1));
        ANSWER.with(thread, |answer| *answer = answer.take().map(|(answer, age)| (answer, age + 1)).filter(|(_, age)| *age <= LASTS));
        LOOKS.with(thread, |slot| {
            let Some(looks) = slot.as_mut().and_then(|bound| bound.get_mut(thread)) else { return };
            let size = looks.size;
            for flight in &mut looks.flights {
                let Some((asked, age)) = flight.asked.take() else { continue };
                let age = age + 1;
                match flight.read(size, &asked) {
                    None => flight.asked = Some((asked, age)),
                    Some(marks) => ANSWER.with(thread, |answer| {
                        if answer.as_ref().is_none_or(|(_, held)| age < *held) && age <= LASTS {
                            *answer = Some((Answer { asked, marks }, age));
                        }
                    }),
                }
            }
        });
    }

    fn let_go(thread: &Thread) {
        LOOKS.with(thread, |slot| *slot = None);
        ANSWER.with(thread, |answer| *answer = None);
    }
}

impl Flight {
    /// The marks of each step in a scene of `size`, none while the GPU has them.
    fn read(&self, size: Size, asked: &Asked) -> Option<[Marked; STEPS.len()]> {
        #[repr(C)]
        struct Mapped {
            data: *const u8,
            pitch: u32,
            slice: u32,
        }
        /// D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.
        const READ: u32 = 1;
        const DO_NOT_WAIT: u32 = 1 << 20;
        let [width, rows] = [size.width, size.height].map(|side| side.div_ceil(8 * 16) as usize);
        let mut mapped = Mapped { data: null(), pitch: 0, slice: 0 };
        let d3d = immediate();
        // SAFETY: a staging texture we hold, mapped to be read, without waiting, into `mapped`.
        let hr = unsafe { raw::engine_context_map(Some(d3d), Some(self.copy.0), 0, READ, DO_NOT_WAIT, (&raw mut mapped).cast()) };
        if (hr as i32) < 0 || mapped.data.is_null() {
            return None;
        }
        let mut marks = [Marked::NONE; STEPS.len()];
        for (step, marks) in marks.iter_mut().enumerate() {
            for cell in 0..rows * width {
                let at = (step * rows + cell / width) * mapped.pitch as usize + cell % width * size_of::<[f32; 4]>();
                // SAFETY: a texel of four f32 of the texture, which was made `width` by `rows` a step
                // for this size, until the unmap below.
                let texel = unsafe { mapped.data.add(at).cast::<[f32; 4]>().read_unaligned() };
                if let Some(mark) = Mark::parse(texel) {
                    marks.add(mark, asked);
                }
            }
        }
        // SAFETY: mapped above, through the same context.
        unsafe { raw::engine_context_unmap(Some(d3d), Some(self.copy.0), 0) };
        Some(marks)
    }
}

/// One frame's look, from the frame's opaque depth after its last opaque draw.
/// Its two steps are called in order, the caller saying which is running.
pub struct Look {
    frame: Frame,
    gbuffer: raw::Stage,
    looks: Looks,
    view: View,
    asked: Asked,
    flight: usize,
}

impl Look {
    /// At `glass_layer.stage_done` after the water: none when no look is due, or
    /// the frame's glass cannot be looked at (more sheets than a look holds, a
    /// device that refuses the targets): its layer then covers all that its
    /// sheets' boxes show.
    pub fn begin(ctx: &Context<'_>) -> Option<Look> {
        let thread = ctx.thread();
        if SINCE.with(thread, |since| *since) < EVERY || !DRAWN.with(thread, |drawn| drawn.look) {
            return None;
        }
        // SAFETY: the site, on the render thread.
        let frame = unsafe { Frame::at(ctx) }.expect("glass_layer: the frame's renderer, context and device");
        let size = frame.size();
        // SAFETY: the site's frame, between two of its stages.
        let view = unsafe { View::of(frame.context, size) };
        let asked = DRAWN.with(thread, |drawn| match drawn.count {
            0 => None,
            count => Asked::of(view.camera, [size.width, size.height], MOVING.with(thread, |moving| moving.frame()), &drawn.sheets[..count]),
        })?;
        let held = LOOKS.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok());
        let looks = match held.filter(|looks| looks.device == frame.device && looks.size == size) {
            Some(looks) => looks,
            None => Looks::make(thread, &frame, size)?,
        };
        let Some(flight) = looks.flights.iter().position(|flight| flight.asked.is_none()) else {
            LOOKS.with(thread, |slot| *slot = Some(ThreadBound::new(thread, looks)));
            return None;
        };
        States::ready(thread, frame.device)?;
        let gbuffer = frame.stage(GBUFFER).expect("glass_layer: the G-buffer stage");
        Some(Look { frame, gbuffer, looks, view, asked, flight })
    }

    /// The whole scene, for [`Self::sheets`].
    pub fn whole(&self) -> Region {
        Region::whole([self.view.size.width, self.view.size.height])
    }

    pub fn sheets(&self, ctx: &Context<'_>) {
        nearest(ctx, &self.frame, self.gbuffer, &self.looks.shared, self.looks.last.view.ptr(), &self.whole(), Of::All, 0);
    }

    /// The fills, each from what the one before it made.
    pub fn ask(mut self, thread: &Thread) {
        let Look { frame, looks, view, .. } = &self;
        let fill = |into: &ColourTarget, reads: [*mut c_void; 3], fill: *mut c_void| {
            frame.slots([reads[0], reads[1], reads[2], fill]);
            frame.composite();
            frame.fill(into.target());
            frame.slots([null_mut(); 4]);
        };
        let [grid, coarse, coarsest] = &looks.grids;
        let coarser = looks.coarser.view.ptr();
        fill(grid, [frame.shader_view(POSITION), shader_view(&looks.shared.depth), null_mut()], looks.grid.view.ptr());
        fill(coarse, [shader_view(grid), null_mut(), null_mut()], coarser);
        fill(coarsest, [shader_view(coarse), null_mut(), null_mut()], coarser);
        looks.say_lens(frame, view, MOVING.with(thread, |moving| {
            look::covers(&view.camera, &view.view_projection, [view.size.width, view.size.height], moving.covers())
        }));
        frame.sheets_at_marks(shader_view(&looks.shared.depth));
        fill(&looks.marks, [grid, coarse, coarsest].map(shader_view), shader_view(&looks.lens));
        frame.sheets_at_marks(null_mut());
        fill(&looks.cells, [shader_view(&looks.marks), null_mut(), null_mut()], looks.cell.view.ptr());
        // SAFETY: a target we hold, and its texture.
        let cells = unsafe { looks.cells.target().texture().and_then(|texture| texture.hw_resource()) };
        frame.copy(looks.flights[self.flight].copy.0, cells.expect("glass_layer: the look's answer"));
        self.looks.flights[self.flight].asked = Some((self.asked, 0));
        SINCE.with(thread, |since| *since = 0);
        LOOKS.with(thread, |slot| *slot = Some(ThreadBound::new(thread, self.looks)));
    }
}

impl Looks {
    /// The mode of MARKS: its fill and how many things move, the scene's size and the pixels a
    /// tangent of 1 is, then two texels for each of those.
    fn say_lens(&self, frame: &Frame, view: &View, (covers, count): ([[f32; 8]; COVERS], usize)) {
        let [width, height] = [self.size.width, self.size.height].map(|side| side as f32);
        let [across, down] = view.camera.lens;
        let mut texels = [[0.0; 8]; 1 + COVERS];
        texels[0] = [0.0, Fill::Marks as u8 as f32 / 255.0, count as f32, 0.0, width, height, across * width * 0.5, down * height * 0.5];
        texels[1..].copy_from_slice(&covers);
        let bytes = size_of_val(&texels) as u32;
        // SAFETY: a target we hold, one row of its texels of four f32, copied in the call.
        unsafe {
            let texture = self.lens.target().texture().and_then(|texture| texture.hw_resource());
            raw::engine_context_update_subresource(Some(frame.d3d), texture, 0, null(), texels.as_ptr().cast(), bytes, bytes);
        }
    }
}

/// The run's own state objects: not of the engine's, whose cache of each kind
/// holds 32 and stops the game at the next.
struct States {
    device: *mut c_void,
    least: Com,
    over: Com,
    painter: Com,
    glass: Com,
    tested: Com,
}

static STATES: Lock<Option<ThreadBound<States>>> = Lock::new(None);

impl States {
    /// Made, for `show`: none when the device refuses them.
    fn ready(thread: &Thread, device: *mut c_void) -> Option<()> {
        STATES.with(thread, |slot| {
            if slot.as_ref().and_then(|bound| bound.get(thread)).is_some_and(|states| states.device == device) {
                return Some(());
            }
            let made = States {
                device,
                least: blend_state(device, &on_every_target(LEAST))?,
                over: blend_state(device, &on_every_target(OVER))?,
                // Depth and stencil written by every fragment the program keeps: no test
                // between them, so the last drawn stays. Depth on, written, ALWAYS (8); stencil
                // on, masks FFh; both faces KEEP (1), KEEP, REPLACE (3), ALWAYS.
                painter: depth_state(device, &[1, 1, 8, 1, 0xFFFF, 1, 1, 3, 8, 1, 1, 3, 8])?,
                // Depth tested, LESS_EQUAL (4), nothing written, no stencil.
                tested: depth_state(device, &[1, 0, 4, 0, 0x00FF, 1, 1, 1, 8, 1, 1, 1, 8])?,
                // No depth, nothing written: the stencil NOT_EQUAL (6) the reference, 0.
                glass: depth_state(device, &[0, 0, 8, 1, 0x00FF, 1, 1, 1, 6, 1, 1, 1, 6])?,
            };
            *slot = Some(ThreadBound::new(thread, made));
            Some(())
        })
    }

    fn address(thread: &Thread, of: impl FnOnce(&States) -> &Com) -> u32 {
        STATES
            .with(thread, |slot| slot.as_ref().and_then(|bound| bound.get(thread)).map(|states| of(states).ptr() as usize as u32))
            .expect("glass_layer: the run's states")
    }
}

/// The layer run of one frame, from its start after the water to `finish`.
/// Between the two its steps are called in order, the caller saying which
/// is running (the hooks the stages and draws re-enter ask).
pub struct Pass {
    frame: Frame,
    kept: Kept,
    region: Region,
    /// The frame's own depth-stencil view.
    depth: u32,
    gbuffer: raw::Stage,
}

/// The run's depth-stencil in place of the frame's, for every stage and draw
/// that binds the base one; the frame's is back when this is dropped.
struct OwnDepth {
    backend: raw::Backend,
    base: u32,
}

impl OwnDepth {
    /// `depth`: alive in the run's `Kept` while this is.
    fn enter(frame: &Frame, depth: &DepthTarget) -> OwnDepth {
        let backend = frame.backend;
        // SAFETY: m_base_zb, a plain word of the backend's that the render thread alone reads
        // and writes, and that every stage binds its depth-stencil from.
        let base = unsafe { read(backend.base_depth_stencil()) };
        let own = OwnDepth { backend, base };
        own.set(depth.view());
        own
    }

    fn set(&self, view: u32) {
        // SAFETY: as `enter`; the current one with it, as reset_depth_stencil_target writes it.
        unsafe {
            write(self.backend.base_depth_stencil(), view);
            write(self.backend.depth_stencil(), view);
            write(self.backend.depth_stencil_dirty(), 1);
        }
    }
}

impl Drop for OwnDepth {
    fn drop(&mut self) {
        self.set(self.base);
    }
}

static OWN_DEPTH: Lock<Option<ThreadBound<OwnDepth>>> = Lock::new(None);

impl Pass {
    /// At `glass_layer.stage_done` after the water: a depth-stencil for the
    /// glass alone, and nothing of the first layer in what the stages accumulate
    /// in. None when the device refuses the run's targets: the console says so.
    pub fn begin(ctx: &Context<'_>, region: Region) -> Option<Pass> {
        let thread = ctx.thread();
        // SAFETY: the site, on the render thread.
        let frame = unsafe { Frame::at(ctx) }.expect("glass_layer: the frame's renderer, context and device");
        // SAFETY: the frame's scene, alive while its stages run.
        let scene = unsafe { frame.context.scene() }.map(RenderSceneId::of);
        let rain_reads_light = crate::v011w_render::uses_alpha_lighting(ctx, scene);
        let old = KEPT.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok());
        let mut kept = match old {
            Some(kept) if kept.fits(&frame, rain_reads_light) => kept,
            other => {
                drop(other);
                DECAL_BLENDS.with(thread, |slot| *slot = None);
                let made = States::ready(thread, frame.device).and_then(|()| Kept::make(thread, &frame, rain_reads_light));
                let Some(kept) = made else {
                    NO_TARGETS.tell(thread);
                    return None;
                };
                kept
            }
        };
        kept.say_planes(&frame);
        let texture = |index| frame.texture(index).expect("glass_layer: a frame target");
        let gbuffer = frame.stage(GBUFFER).expect("glass_layer: the G-buffer stage");

        // What a later stage of the first layer still reads of what the run clears.
        if let Some(light) = &kept.light {
            frame.copy(light.0.0, texture(ACCUM_DIFFUSE));
        }
        let own = OwnDepth::enter(&frame, &kept.depth);
        let depth = own.base;
        OWN_DEPTH.with(thread, |slot| *slot = Some(ThreadBound::new(thread, own)));

        // Nothing in what the stages accumulate in, and a depth-stencil as it
        // is where the sky is: the glass alone will have a stencil.
        frame.bind([frame.target(ACCUM_DIFFUSE), frame.target(ACCUM_SPECULAR), frame.target(LOCAL_SPECULAR), None]);
        // SAFETY: the frame-start clear of these targets, by the engine's own function (perform_surfaces_clearing
        // 0x13C660); the run's own depth-stencil, whole.
        unsafe {
            raw::engine_clear_render_targets(Some(frame.backend), 0);
            raw::engine_context_clear_depth_stencil(Some(frame.d3d), kept.depth.view() as usize as *mut c_void, CLEAR_DEPTH_STENCIL, 1.0, 0);
        }
        Some(Pass { frame, kept, region, depth, gbuffer })
    }

    fn confine(&self) {
        self.frame.keep_to(Some(&self.region));
    }

    /// The view depth of the nearest see-through fragment at each pixel of the region.
    pub fn nearest(&self, ctx: &Context<'_>) {
        nearest(ctx, &self.frame, self.gbuffer, &self.kept.shared, self.kept.last.view.ptr(), &self.region, Of::Lit, self.depth);
    }

    /// The see-through texels into the G-buffer, over the first layer's:
    /// of each pixel's fragments in front of the opaque depth and in the
    /// nearest's plane, the last drawn (`Replaced::Depth`). `bound`: the
    /// targets are set, the draw is next.
    pub fn sheets(&self, ctx: &Context<'_>, bound: impl FnOnce()) {
        let frame = &self.frame;
        // Patch 427's order: albedo first.
        frame.bind([frame.target(ALBEDO), frame.target(NORMAL), frame.target(PARAMETERS), None]);
        self.confine();
        let nearest = shader_view(&self.kept.shared.depth);
        let step = self.kept.step.view.ptr();
        frame.slots([depth_view(opaque_depth(ctx, frame)), nearest, null_mut(), step]);
        bound();
        draw(ctx, self.gbuffer, Of::Lit);
        frame.release();
        frame.slots([null_mut(), null_mut(), null_mut(), step]);
    }

    /// A fill of the layer's (`Replaced::Glass`, `Lay`) at the glass's pixels of `into`.
    fn fill(&self, into: raw::RenderTarget, reads: [*mut c_void; 3], fill: &Viewed) {
        self.fill_by(into, reads, fill.view.ptr());
    }

    fn fill_by(&self, into: raw::RenderTarget, reads: [*mut c_void; 3], fill: *mut c_void) {
        let frame = &self.frame;
        self.confine();
        frame.slots([reads[0], reads[1], reads[2], fill]);
        frame.composite();
        frame.fill_with(into, Some(self.kept.depth.target()));
    }

    /// The first layer's frame kept where the glass is, and the glass's view
    /// depth put into the frame's there.
    pub fn keep(&self) {
        let Pass { frame, kept, .. } = self;
        self.fill(kept.room.target(), [null_mut(), null_mut(), frame.shader_view(GENERIC0)], &kept.copy);
        let position = frame.target(POSITION).expect("glass_layer: target 9");
        self.fill(position, [null_mut(), shader_view(&kept.shared.depth), null_mut()], &kept.place);
        // What the ambient lights are gathered in and the sun's mask, as their stages clear them at the frame's start:
        // whole, these clears cost more than all of the run's own draws. The AO's stage writes every pixel of the
        // glass again, or, off, has written none since the frame's start.
        for (index, reads) in [(AMBIENT_LIGHTS, &kept.ones), (AMBIENT_MASK, &kept.copy), (SUN_SHADOW, &kept.red)] {
            if let Some(target) = frame.target(index) {
                self.fill(target, [null_mut(); 3], reads);
            }
        }
        frame.slots([null_mut(), null_mut(), null_mut(), kept.step.view.ptr()]);
    }

    /// The decals on the glass (`Replaced::Decal`): the materials drawn into the
    /// albedo, as the G-buffer stage draws them after its depth (0x177D30), and
    /// the decals' stage. The first have no stencil test and darken the albedo
    /// beside the glass once more, which nothing reads after the frame's composition.
    pub fn decals(&self, ctx: &Context<'_>) {
        let thread = ctx.thread();
        let on_glass = |volume: &Volume| meets(thread, volume);
        let _met = (Narrowed::of(Painted::of(&self.frame), on_glass), Narrowed::of(Decals::of(&self.frame), on_glass));
        self.confine();
        // SAFETY: the G-buffer stage's own draw of the view's list, as its
        // execute calls it: it binds the albedo and the base depth itself.
        unsafe { raw::engine_gbuffer_render_forward_models(Some(self.gbuffer)) };
        self.confine();
        if let Some(stage) = self.frame.stage(DECALS) {
            // SAFETY: the stage's own execute, as execute_stages calls it.
            unsafe { raw::engine_stage_execute(Some(stage)) };
        }
    }

    /// The lighting stages again, over the glass, by the probes and the ambient
    /// lights that can be on it.
    pub fn light(&self, thread: &Thread) {
        let frame = &self.frame;
        let step = self.kept.step.view.ptr();
        let on_glass = |volume: &Volume| meets(thread, volume);
        let seen = seen(thread);
        let probes = seen.as_ref().zip(Probes::of(frame)).map(|(seen, probes)| (probes, probes.covered(seen), seen));
        let probes = probes.and_then(|(probes, covered, seen)| Narrowed::by_place(probes, |place, volume| seen.meets_open(&covered, place, volume)));
        let _met = (probes, Narrowed::of(AmbientLights::of(frame), on_glass));
        // A place without a stage is passed over, as execute_stages passes it.
        for (slot, stage) in AGAIN.into_iter().filter_map(|slot| Some((slot, frame.stage(slot)?))) {
            // A stage leaves the rectangle of its last viewport; each begins
            // under the region's.
            self.confine();
            if slot == COMPOSITION {
                frame.slots([null_mut(), frame.shader_view(POSITION), shader_view(&self.kept.shared.depth), step]);
            }
            // SAFETY: the stage's own execute, as execute_stages calls it.
            unsafe { raw::engine_stage_execute(Some(stage)) };
            if slot == COMPOSITION {
                frame.slots([null_mut(), null_mut(), null_mut(), step]);
            }
        }
    }

    /// The glass's light by its opacity (the albedo's alpha); then the first
    /// layer is back, its light and its view depth, where the glass was.
    pub fn give_back(&self, ctx: &Context<'_>) {
        let Pass { frame, kept, .. } = self;
        let thread = ctx.thread();
        let glass = kept.shared.colour.target();
        frame.bind([Some(glass), None, None, None]);
        // SAFETY: the backend's clear of the bound target.
        unsafe { raw::engine_clear_render_targets(Some(frame.backend), 0) };
        frame.release();
        self.fill(glass, [null_mut(); 3], &kept.lit);
        let generic0 = frame.target(GENERIC0).expect("glass_layer: generic0");
        self.fill(generic0, [null_mut(), null_mut(), shader_view(&kept.room)], &kept.copy);
        // Not by the G-buffer stage's own pass (0x177CD7): that samples where the vertices of the stage's own fill
        // say (0x176940), which takes no depth-stencil, and would draw all of the region.
        let position = frame.target(POSITION).expect("glass_layer: target 9");
        self.fill_by(position, [depth_view(opaque_depth(ctx, frame)), null_mut(), null_mut()], shader_view(&kept.opaque));
        frame.slots([null_mut(); 4]);
        OWN_DEPTH.with(thread, |slot| *slot = None);
        if let Some(light) = &kept.light {
            frame.copy(frame.texture(ACCUM_DIFFUSE).expect("glass_layer: the light"), light.0.0);
        }
    }

    /// What the frame draws after the water, of what is behind the panes and
    /// all of it where there is none; its distortion not yet applied.
    pub fn room_draws(&self, ctx: &Context<'_>) {
        let Pass { frame, kept, .. } = self;
        let thread = ctx.thread();
        PANES.with(thread, |panes| *panes = Some(Panes::of(kept)));
        tell(thread, Part::RoomDraws, Reads::Nearest);
        for slot in ROOM_DRAWS {
            frame.keep_to(None);
            frame.execute(slot);
        }
        frame.keep_to(None);
        if Haze::of(thread) == Haze::Among {
            frame.offsets(thread);
        }
    }

    /// That picture and the mask of its distortion, for the distortion before
    /// the panes, which reads both at their pixels alone.
    pub fn keep_room(&self, thread: &Thread) {
        let Pass { frame, kept, .. } = self;
        if Haze::of(thread).in_the_room() {
            self.fill(kept.room.target(), [null_mut(), null_mut(), frame.shader_view(GENERIC0)], &kept.copy);
            self.fill(kept.haze.target(), [null_mut(), null_mut(), frame.shader_view(DISTORTION_MASK)], &kept.copy);
        }
    }

    /// At the panes' pixels, the rest of what is behind them: its distortion,
    /// its particles (the lit ones at the scene's size) and its fog.
    pub fn room_picture(&self, ctx: &Context<'_>, before_particles: impl Fn()) {
        let Pass { frame, kept, .. } = self;
        let thread = ctx.thread();
        // From here to the last of the draws before the panes nothing is drawn beside the region.
        let sight = seen(thread).map(|seen| seen.sight.from_the_eye());
        let in_sight = |volume: &Volume| sight.is_none_or(|sight| sight.holds(volume));
        let later = (Narrowed::of(Forward::of(frame), in_sight), Narrowed::of(Emitters::of(frame), in_sight));
        LATER.with(thread, |slot| *slot = Some(ThreadBound::new(thread, later)));
        let particles = Emitters::of(frame).is_some_and(|emitters| emitters.count() > 0);
        tell(thread, Part::RoomPicture, Reads::Nearest);
        self.confine();
        if particles {
            let _lent = Lent::new(frame, kept.particles.target());
            light_particles(frame);
        }
        tell(thread, Part::RoomPicture, Reads::Particles);
        let haze = Haze::of(thread);
        for slot in ROOM_PICTURE {
            if match slot { DISTORTION => haze.in_the_room(), LATE_PARTICLES => particles, _ => true } {
                self.confine();
                frame.execute(slot);
            }
            if slot == DISTORTION {
                self.confine();
                before_particles();
            }
        }
    }

    /// The room is distorted: nothing before the panes is, where all of the haze is behind them.
    pub fn clear_haze(&self, thread: &Thread) {
        if Haze::of(thread) == Haze::Behind {
            for target in [DISTORTION_OFFSETS, DISTORTION_MASK].into_iter().filter_map(|index| self.frame.target(index)) {
                self.fill(target, [null_mut(); 3], &self.kept.copy);
            }
        }
    }

    /// The lit glass over the room as it now is (`Replaced::Lay`).
    pub fn lay(&self) {
        let Pass { frame, kept, .. } = self;
        self.fill(frame.target(GENERIC0).expect("glass_layer: generic0"), [null_mut(), null_mut(), shader_view(&kept.shared.colour)], &kept.copy);
    }

    /// The frame goes on: its own stages draw what is before the panes.
    pub fn finish(self, ctx: &Context<'_>) {
        let thread = ctx.thread();
        tell(thread, Part::OverDraws, Reads::Nearest);
        self.confine();
        KEPT.with(thread, |slot| *slot = Some(ThreadBound::new(thread, self.kept)));
    }
}

/// The lit particles alone, as stage_lights::execute draws them after its
/// forward lights (0x19353B..0x1935EE), into the target at place 57.
fn light_particles(frame: &Frame) {
    let Some(stage) = frame.stage(LATE_LIGHTS) else { return };
    // SAFETY: the stage's own tests (0x19337B, 0x19338D, 0x193541), then its
    // own call, on the render thread between two stages of the frame.
    unsafe {
        let options = raw::image::render_options_global().options().expect("glass_layer: the render options");
        if raw::engine_stage_is_effects_ready(Some(stage)) == 0 || raw::engine_stage_is_enabled(Some(stage)) == 0
            || read(options.forward_lighting()) == 0
        {
            return;
        }
        let selector = u32::from(read(options.particle_lighting_quality()) != 2);
        raw::engine_accumulate_particle_lighting(Some(stage), selector);
    }
    frame.release();
}

/// A target of ours in place 57 of the frame's table, where the lights' stage
/// looks for the lit particles'; the frame's is back when this is dropped.
/// The programs that read the frame's name its texture, not the place.
struct Lent {
    place: raw::RenderTargetPlace,
    own: raw::RenderTarget,
}

impl Lent {
    /// `target`: cleared here, and alive in `Kept` while lent.
    fn new(frame: &Frame, target: raw::RenderTarget) -> Self {
        const CLEAR: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
        // SAFETY: a place of the context's table with its target; the stage
        // takes and lets go of its own references to what it finds there.
        unsafe {
            raw::engine_context_clear_render_target_view(Some(frame.d3d), read(target.view()) as usize as *mut c_void, CLEAR.as_ptr());
            let place = frame.table.places().at(PARTICLE_LIGHTING);
            let own = place.target().expect("glass_layer: the lit particles' target");
            place.set_target(Some(target));
            Self { place, own }
        }
    }
}

impl Drop for Lent {
    fn drop(&mut self) {
        // SAFETY: the place and the target it held, both the context's, which
        // outlive a frame's stages.
        unsafe { self.place.set_target(Some(self.own)) };
    }
}

static LENT: Lock<Option<ThreadBound<Lent>>> = Lock::new(None);

/// Before the frame's own lights' stage: its lit particles, those before the
/// panes, go to the full-size target. The half-size one has them all already.
pub fn lend(ctx: &Context<'_>) {
    let thread = ctx.thread();
    // SAFETY: the site, on the render thread.
    let frame = unsafe { Frame::at(ctx) }.expect("glass_layer: the frame's renderer, context and device");
    let kept = KEPT.with(thread, |slot| slot.take()).and_then(|bound| bound.into_inner(thread).ok());
    let kept = kept.expect("glass_layer: a frame with panes");
    let lent = Lent::new(&frame, kept.particles.target());
    KEPT.with(thread, |slot| *slot = Some(ThreadBound::new(thread, kept)));
    LENT.with(thread, |slot| *slot = Some(ThreadBound::new(thread, lent)));
}

/// After it.
pub fn take_back(thread: &Thread) {
    LENT.with(thread, |lent| *lent = None);
}

/// Between two of the frame's own stages: the next begins under the region's
/// rectangle, or its viewport's own.
pub fn keep_to(ctx: &Context<'_>, region: Option<&Region>) {
    // SAFETY: the site, on the render thread.
    unsafe { Frame::at(ctx) }.expect("glass_layer: the frame's renderer, context and device").keep_to(region);
}

/// The frame's draws over the glass are done: the distortion's offsets again,
/// of what is before the panes or beside them, for its apply that follows.
pub fn distort(ctx: &Context<'_>) {
    let thread = ctx.thread();
    LATER.with(thread, |slot| *slot = None);
    // SAFETY: the site, on the render thread.
    let frame = unsafe { Frame::at(ctx) }.expect("glass_layer: the frame's renderer, context and device");
    match Haze::of(thread) {
        Haze::Among => {
            tell(thread, Part::OverPicture, Reads::Nearest);
            frame.offsets(thread);
            tell(thread, Part::OverPicture, Reads::Room);
        }
        Haze::Behind => tell(thread, Part::OverPicture, Reads::Room),
        // As the frame's stage left them.
        Haze::Before => tell(thread, Part::OverPicture, Reads::Nearest),
        Haze::None => {
            frame.no_offsets();
            tell(thread, Part::OverPicture, Reads::Nearest);
        }
    }
}

/// The distortion is applied: the particles and the fog read the panes again.
pub fn rest(thread: &Thread) {
    tell(thread, Part::OverPicture, Reads::Particles);
}

/// The panes as the draws after the water read them (pack glass-layer's
/// programs): shader views by their addresses, alive in `KEPT` or the run's
/// `Pass` while this is set.
struct Panes {
    /// The view depth of the nearest sheet.
    nearest: u32,
    /// Its light times its opacity, and its opacity: at slot 124.
    glass: u32,
    room: u32,
    haze: u32,
    particles: u32,
    /// What each part keeps: at slot 122.
    rules: [[u32; 2]; 4],
    told: Option<Told>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Told {
    part: Part,
    first_person: bool,
}

/// What is at slots 123 and 125.
#[derive(Clone, Copy)]
enum Reads {
    /// The nearest sheet's depth: the draws.
    Nearest,
    /// That, and the full-size lit particles for their resolve.
    Particles,
    /// The room before its distortion and the mask of that: the distortion's apply.
    Room,
}

impl Panes {
    fn of(kept: &Kept) -> Self {
        let address = |viewed: &Viewed| viewed.view.ptr() as usize as u32;
        Self {
            nearest: kept.shared.depth.shader_view(),
            glass: kept.shared.colour.shader_view(),
            room: kept.room.shader_view(),
            haze: kept.haze.shader_view(),
            particles: kept.particles.shader_view(),
            rules: kept.rules.each_ref().map(|part| part.each_ref().map(address)),
            told: None,
        }
    }

    fn rule(&self, told: Told) -> u32 {
        self.rules[told.part as usize][usize::from(told.first_person)]
    }
}

static PANES: Lock<Option<Panes>> = Lock::new(None);

/// The device's immediate context, inside a stage's execute or between two.
fn immediate() -> raw::ImmediateContext {
    // SAFETY: the render thread, while a frame's stages run: the device and
    // its context are the frame's.
    unsafe { raw::image::device_global().device().and_then(|device| device.context()) }.expect("glass_layer: the device's context")
}

/// The first person's draws have a viewport of their own, whose depth range
/// ends before the world's begins (foreground_begin 0x13E083).
fn is_first_person(viewport: &[f32; 6]) -> bool {
    viewport[5] < 1.0
}

/// The programs of the draws that follow are told what of them is kept.
fn tell(thread: &Thread, part: Part, reads: Reads) {
    // SAFETY: the backend is made before any stage runs; its viewport cache.
    let viewport = unsafe { floats(raw::image::backend_global().backend().expect("glass_layer: the backend").viewport()) };
    let told = Told { part, first_person: is_first_person(&viewport) };
    let views = PANES.with(thread, |panes| {
        let panes = panes.as_mut().expect("glass_layer: a frame with panes");
        panes.told = Some(told);
        let (third, last) = match reads {
            Reads::Nearest => (panes.nearest, 0),
            Reads::Particles => (panes.nearest, panes.particles),
            Reads::Room => (panes.room, panes.haze),
        };
        [panes.rule(told), third, panes.glass, last].map(|view| view as usize as *mut c_void)
    });
    // SAFETY: slots the engine never binds; the views are alive, see `Panes`.
    unsafe { raw::engine_context_ps_set_shader_resources(Some(immediate()), FIRST_SLOT, 4, views.as_ptr()) };
}

/// At `glass_layer.scissor` in the later draws: a viewport is being set, the
/// world's or the first person's.
pub fn foreground(ctx: &Context<'_>) {
    // SAFETY: set_viewports' ESI at the site, the viewport's six floats.
    let viewport: [f32; 6] = unsafe { floats(raw::site::glass_layer_scissor::viewport(ctx).expect("the viewport").floats()) };
    let view = PANES.with(ctx.thread(), |panes| {
        let panes = panes.as_mut()?;
        let was = panes.told?;
        let told = Told { first_person: is_first_person(&viewport), ..was };
        (told != was).then(|| {
            panes.told = Some(told);
            panes.rule(told) as usize as *mut c_void
        })
    });
    if let Some(view) = view {
        // SAFETY: a slot the engine never binds; the view is alive, see `Panes`.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(immediate()), FIRST_SLOT, 1, &view) };
    }
}

/// The frame's draws are done: nothing of the layer stays bound or lent.
pub fn lift(thread: &Thread) {
    take_back(thread);
    // Still narrowed: of a frame that did not come to its end, whose lists are made again.
    core::mem::forget(LATER.with(thread, |slot| slot.take()));
    if PANES.with(thread, |panes| panes.take()).is_some() {
        let none = [null_mut::<c_void>(); 4];
        // SAFETY: slots the engine never binds.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(immediate()), FIRST_SLOT, 4, none.as_ptr()) };
    }
}

/// The blends met, by their state objects' addresses (a state lives as long
/// as the device; the engine's own cache holds 32).
static BLENDS: Lock<([(u32, Blend); 48], usize)> = Lock::new(([(0, Blend::NONE); 48], 0));

/// At `glass_layer.states` in the run's decals: the blend of the pass whose
/// states the backend is taking.
pub fn blend(ctx: &Context<'_>) -> Blend {
    // SAFETY: ECX is the res_state the function is about to read.
    let state = unsafe { read(raw::site::glass_layer_states::state(ctx).expect("the pass's states").blend()) };
    BLENDS.with(ctx.thread(), |(known, count)| {
        if let Some((_, blend)) = known[..*count].iter().find(|(address, _)| *address == state) {
            return *blend;
        }
        let desc = blend_desc(state);
        let blend = Blend { enabled: desc[2] != 0, source: desc[3], destination: desc[4], operation: desc[5] };
        if *count < known.len() {
            known[*count] = (state, blend);
            *count += 1;
        }
        blend
    })
}

/// The frame's depth-stencil as a texture (its depth): a scaled frame's own, or the render output's.
fn opaque_depth(ctx: &Context<'_>, frame: &Frame) -> Option<raw::ResTexture> {
    crate::hud_options::scaled_depth(ctx.thread())
        .map(super::render_size::DepthTexture::texture)
        // SAFETY: the backend's output, the one the frame presents to, and its texture.
        .or_else(|| unsafe { frame.backend.render_output().and_then(|output| output.depth_texture()) })
}

/// Its shader view.
fn depth_view(texture: Option<raw::ResTexture>) -> *mut c_void {
    // SAFETY: a depth-stencil's texture, alive for the frame, and its view.
    let view = unsafe { texture.map(|texture| read(texture.shader_view())) };
    view.expect("glass_layer: a depth-stencil's view") as usize as *mut c_void
}

fn shader_view(target: &ColourTarget) -> *mut c_void {
    target.shader_view() as usize as *mut c_void
}

/// The depth-stencil states met, by their objects' addresses, and whether each
/// lets every fragment pass and changes nothing.
static TESTS: Lock<([(u32, bool); 48], usize)> = Lock::new(([(0, false); 48], 0));

/// At `glass_layer.states` in the run's lighting: whether the pass draws at every pixel
/// of its shape, glass or not. One that has no test of its own is given the glass's.
pub fn tests_nothing(ctx: &Context<'_>) -> bool {
    // SAFETY: ECX is the res_state the function is about to read.
    let state = unsafe { read(raw::site::glass_layer_states::state(ctx).expect("the pass's states").depth_stencil()) };
    TESTS.with(ctx.thread(), |(known, count)| {
        if let Some((_, nothing)) = known[..*count].iter().find(|(address, _)| *address == state) {
            return *nothing;
        }
        let mut desc: DepthDesc = [0; 13];
        // SAFETY: a live ID3D11DepthStencilState and room for its descriptor.
        unsafe { raw::engine_depth_stencil_state_get_desc(state as usize as *mut c_void, desc.as_mut_ptr().cast()) };
        let nothing = desc[0] == 0 && desc[3] == 0;
        if *count < known.len() {
            known[*count] = (state, nothing);
            *count += 1;
        }
        nothing
    })
}

/// At `glass_layer.scissor` in the layer's run: the rectangle the engine is
/// about to set for a viewport, kept to the layer's where the viewport is
/// the scene's or a halving of it. A shadow map's is left alone.
pub fn confine(ctx: &Context<'_>, region: &Region) {
    use raw::site::glass_layer_scissor as site;
    // SAFETY: set_viewports' frame at the site: its caller's return address
    // on EBP, the viewport's six floats at ESI, the rectangle's four int32,
    // all written, at EAX.
    unsafe {
        let from = read(site::frame(ctx).expect("set_viewports' frame").return_address());
        if from == raw::image::SHADOW_MAP_VIEWPORT_RETURN {
            return;
        }
        let viewport: [f32; 6] = floats(site::viewport(ctx).expect("the viewport").floats());
        let Some(inside) = region.in_halving(&viewport) else { return };
        let out = site::rect(ctx).expect("the rectangle");
        write(out.left(), inside.left);
        write(out.top(), inside.top);
        write(out.right(), inside.right);
        write(out.bottom(), inside.bottom);
    }
}

/// At `glass_layer.ao_fill` and `.ao_filled` in the layer's run: the AO's
/// own fill sets no viewport, so it draws its half-size target under the
/// rectangle last set. This sets one.
pub fn scissor_now(rect: Rect) {
    let d3d = Some(immediate());
    // SAFETY: one D3D11_RECT, read in the call.
    unsafe { raw::engine_context_rs_set_scissor_rects(d3d, 1, (&raw const rect).cast()) };
}

/// At `glass_layer.rain_map` in the layer run: the rain map's matrix as the
/// first execute left it on the renderer, in place of a second map.
pub fn rain_matrix(ctx: &Context<'_>) {
    use raw::site::glass_layer_rain_map as site;
    // SAFETY: the site's ESI is the stage, its [esp+8] the 16 floats the
    // skipped call would fill; the renderer's +60h holds this frame's (0x17CC39).
    unsafe {
        let stage = site::stage(ctx).expect("the pre-rain stage");
        let frame = site::frame(ctx).expect("the pre-rain frame");
        let matrix: [f32; 16] = floats(stage.renderer().expect("the renderer").rain_matrix());
        write_floats(frame.matrix(), matrix);
    }
}

/// One texture into another of its descriptor.
fn copy_whole(to: raw::HwResource, from: raw::HwResource) {
    // SAFETY: two live textures of one descriptor on the device.
    unsafe { raw::engine_context_copy_resource(Some(immediate()), Some(to), Some(from)) };
}

/// The pixels of `rect` of one texture into another of its descriptor, no depth-stencil's.
fn copy_part(to: Option<raw::HwResource>, from: Option<raw::HwResource>, rect: Rect) {
    // A D3D11_BOX: left, top, front, right, bottom, back.
    let part = [rect.left, rect.top, 0, rect.right, rect.bottom, 1];
    // SAFETY: two live textures of one descriptor on the device, a box inside them (a `Region`'s), read in the call.
    unsafe {
        raw::engine_context_copy_subresource_region(Some(immediate()), to, 0, rect.left as u32, rect.top as u32, 0, from, 0, part.as_ptr().cast());
    }
}

/// At `glass_layer.normal_copy`: the region's normals for the decals, in place of all.
pub fn copy_normals(ctx: &Context<'_>, region: &Region) {
    use raw::site::glass_layer_normal_copy as site;
    // SAFETY: the site's EAX and EDI: the copy's texture and the normals' resource.
    let (to, from) = unsafe { (site::destination(ctx).and_then(|texture| texture.hw_resource()), site::source(ctx)) };
    copy_part(to, from, region.rect);
}

/// At `glass_layer.resolve`: generic1 as the distortion reads it, in place
/// of the one-layer resolve's draw (no G-buffer row holds a stipple). `region`:
/// the panes' alone, with what an offset at them can reach.
pub fn frame_to_generic1(ctx: &Context<'_>, region: Option<&Region>) {
    const GENERIC1: usize = 56;
    // SAFETY: the site's ESI is the stage; its context's targets 55 and 56
    // are made; the engine's own copy between them is the same call (0x1ABA64).
    unsafe {
        let stage = raw::site::glass_layer_resolve::stage(ctx).expect("the distortion stage");
        let table = stage.context().and_then(|context| context.targets()).expect("the render targets");
        let texture = |index| table.places().at(index).target()?.texture()?.hw_resource();
        match region {
            Some(region) => copy_part(texture(GENERIC1), texture(GENERIC0), region.reached()),
            None => raw::engine_context_copy_resource(Some(immediate()), texture(GENERIC1), texture(GENERIC0)),
        }
    }
}
