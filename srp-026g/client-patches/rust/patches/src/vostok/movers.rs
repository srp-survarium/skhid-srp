//! What the things that are not in a map's bake cast (patch 446, docs/notes/baked-ao.md 7): their shapes' file, which
//! of the drawn scene's models they are, and the frame's list of them for `baked_ao_resolve.ps`.
//!
//! A scene's models are the vector at scene+9B358Ch: `add_model` (0x14FE60) puts an instance in, `remove_model`
//! (0x14FF60) takes it out, both on the render thread, whether or not a view sees it. Of those a mover is each one
//! that is not an occluder of the bake: the project's own visuals that are not (a breakable lamp while it is shown),
//! weapons, items, traps, players and corpses. The first person's models are left out: they are drawn through a
//! projection of their own, so where they are on the screen is not where they are.
//!
//! Its pose is the one this frame's G-buffer was drawn with: the instance's world matrix (+14Ch) and, for one with
//! bones, its palette (+229Ch, `update_render_matrices` 0x15A590: inverse bind x bone, a corpse's from its ragdoll).
//! A person is told by the original's 69 bones and more, whose order is one for every outfit, and gets the
//! capsules of `ao_grid::movers::PERSON`; any other model is looked up in the shapes' file by its bounds and its
//! surfaces' triangle counts.
//!
//! The logic makes no bones for a player whose model no view saw the frame before (`player::mt_draw` 0x247513, the
//! model's instance +110h), and leaves the body where it was. Its shade can be seen all the same, and which players it can
//! be of is not known when it decides: this frame's camera is set by the camera player's own mt_draw (update_camera
//! 0x1F3480), a task beside the others'. So [`Movers::cast`] marks every person of the scene as seen, each frame (as
//! `stage_visibility` does at 0x1B6ABB for those it draws): all of them have each frame's pose, whatever the view turns to.

use core::ffi::c_void;
use core::ptr::null;
use core::sync::atomic::{AtomicU32, Ordering};

use ao_grid::casting::{Affine, Bodies, List, Listed, Numbered, ROW, Still, TILE, View};
use ao_grid::movers::{Box3, Capsule, PERSON, PERSON_BONES, Shapes, key};
use ao_grid::surface::{MOST_TRIANGLES, PEOPLE, person};

use super::baked_ao::{Bytes, device};
use super::baked_surface::{Array, ProjectVisuals, R32_UINT, Refused, Region, SHADER_RESOURCE, Surface, Targets, TextureDesc, VIEW_TEXTURE2D, ViewDesc, Viewed, Visual, constant, mesh_triangles, table, update, viewed, views_changed};
use super::context::Context;
use super::log::{self, Piece};
use super::render_stage::register_host;
use super::world::{floats, read};
use super::Lock;
use crate::raw;

/// The shapes' file (`ao_grid::movers`) in memory of ours, parsed.
pub struct ShapesFile {
    /// Over `bytes`, which never move and are freed after it (the fields drop in order).
    shapes: Shapes<'static>,
    bytes: Bytes,
}

impl ShapesFile {
    /// A copy of the file `bytes` (the resources' own, pinned for the caller's call only), when it is one.
    pub fn copy_of(bytes: &[u8]) -> Result<ShapesFile, Refused> {
        let own = Bytes::copy_of(bytes).ok_or(Refused::Memory)?;
        // SAFETY: the slice is the allocation `own` holds, which does not move when `own` does and lives until
        // this ShapesFile is dropped; `shapes` is never handed out with a lifetime longer than a borrow of this.
        let kept: &'static [u8] = unsafe { own.forever() };
        let shapes = Shapes::parse(kept).map_err(Refused::File)?;
        Ok(ShapesFile { shapes, bytes: own })
    }

    pub fn size(&self) -> usize {
        self.bytes.get().len()
    }
}

/// What a model of the scene is to the occlusion. The first variant is all zeros: an empty entry's.
#[derive(Clone, Copy)]
#[repr(u32)]
enum Kind {
    /// Not looked at since it entered the scene.
    Unread,
    /// An occluder of the bake.
    Baked,
    Person,
    /// Its key in the shapes' file.
    Boxes(u64),
    /// It casts nothing: a hanging wire (3 to 7 cm across on every map: under one it takes 1.5 to 3.5 % of the light
    /// from 1 m on), or an instance that has no model.
    Nothing,
    /// The shapes' file does not have it, by its key: it casts nothing.
    Unknown(u64),
}

/// An entry of the models' table; `instance` 0 an empty one.
#[derive(Clone, Copy)]
#[repr(C)]
struct Known {
    instance: u32,
    /// The bake has texels of it, or it is among its occluders.
    baked: bool,
    kind: Kind,
}

/// How many models that are not the project's visuals the table holds before those that left the scene are dropped.
const OTHERS: usize = 2048;
/// The list's first size, in rows: a crowded view's fits. It doubles when one does not.
const ROWS: usize = 32;
/// D3D11_REQ_TEXTURE2D_U_OR_V_DIMENSION: past it there is no list.
const MOST_ROWS: usize = 16384;
/// How many of a frame's things without bones have their ball kept for the next: Vector has some 750.
const STILLS: usize = 2048;
const R32G32B32A32_FLOAT: u32 = 2;
/// The least length of a person's records.
const SHORTEST: u32 = 1 << 14;
/// The list's place in `baked_ao_resolve.ps`, and its constant.
const SLOT: u32 = 50;
const CONSTANT: &core::ffi::CStr = c"baked_ao_movers";

static HOST: Lock<Option<Host>> = Lock::new(None);

struct Host(raw::ConstantHost);

// SAFETY: as vostok::baked_ao's hosts: alive for the process, written through by the render thread alone.
unsafe impl Send for Host {}

/// Registers the constant at `stage_lights.constructed`.
pub fn register_hosts(ctx: &Context<'_>) {
    let host = register_host(CONSTANT).map(Host);
    HOST.with(ctx.thread(), |slot| *slot = host);
}

/// What of a frame's movers was not cast: the first of each.
#[derive(Default)]
pub struct Missing {
    /// The key of a model that the shapes' file does not have.
    pub shape: Option<u64>,
    /// A person had no number left: it casts, and does not take its own body's shade.
    pub crowded: bool,
}

/// The list's texture and how many rows it has.
struct Table {
    texture: Viewed,
    rows: usize,
}

impl Table {
    fn make(rows: usize) -> Result<Table, Refused> {
        let (device, _) = device().ok_or(Refused::Device)?;
        let desc = TextureDesc { width: ROW as u32, height: rows as u32, mip_levels: 1, array_size: 1, format: R32G32B32A32_FLOAT, sample_count: 1, sample_quality: 0, usage: 0, bind: SHADER_RESOURCE, cpu_access: 0, misc: 0 };
        let mut resource = None;
        // SAFETY: the render device's ID3D11Device on the render thread, a whole D3D11_TEXTURE2D_DESC of ours, no
        // initial data, one output slot.
        let made = unsafe { raw::engine_device_create_texture2d(device.as_ptr().cast(), (&raw const desc).cast(), null(), &mut resource) };
        let texture = viewed(device, resource, made, &ViewDesc { format: R32G32B32A32_FLOAT, dimension: VIEW_TEXTURE2D, words: [0, 1, 0, 0] })?;
        Ok(Table { texture, rows })
    }
}

/// What each model of the scene is, by its address: a hash table, a model in its place or after it.
struct Models {
    known: Array<Known>,
    entries: usize,
}

/// What each person's draws write as their record, by its number: a buffer of one record as long as its longest mesh.
struct People {
    bodies: Bodies,
    windows: [Option<(Viewed, u32)>; PEOPLE as usize],
}

/// The movers of the map drawn. Made with its surface, gone with it.
pub struct Movers {
    models: Models,
    /// The list, [`Table::rows`] rows, and room for as many movers as it has.
    texels: Array<[f32; 4]>,
    listed: Array<Listed>,
    /// By the order the frame's list takes them in: the same from frame to frame while no model enters or leaves.
    stills: Array<Still>,
    table: Table,
    /// The list's constant, as the frame's own run got it.
    sent: [f32; 4],
    people: People,
}

// SAFETY: as vostok::baked_surface::Surface: free-threaded device objects, used on the render thread alone.
unsafe impl Send for Movers {}

impl Models {
    /// Where `instance` is in the table, or the empty entry it would take.
    fn place(&self, instance: u32) -> usize {
        let known = self.known.get();
        let mask = known.len() - 1;
        let mut at = (instance.wrapping_mul(0x9E37 << 16 | 0x79B1) >> 16) as usize & mask;
        while known[at].instance != 0 && known[at].instance != instance {
            at = (at + 1) & mask;
        }
        at
    }

    /// Keeps what a model is, by what the bake has of it, and else by `mover`.
    fn keep(&mut self, instance: u32, baked: Visual, mover: impl FnOnce() -> Kind) -> Kind {
        let kind = if baked.occludes() { Kind::Baked } else { mover() };
        // Half full it takes no more until `ready` empties it: the model is looked at again each frame.
        let at = self.place(instance);
        if self.known.get()[at].instance == 0 && self.entries * 2 >= self.known.get().len() {
            return kind;
        }
        let entry = &mut self.known.get_mut()[at];
        self.entries += usize::from(entry.instance == 0);
        *entry = Known { instance, baked: baked != Visual::Unbaked, kind };
        kind
    }

    fn forget(&mut self, instance: u32) {
        let at = self.place(instance);
        let entry = &mut self.known.get_mut()[at];
        if entry.instance != 0 {
            entry.kind = Kind::Unread;
        }
    }

    /// What `model` is; one that entered the scene since is looked at now.
    ///
    /// # Safety
    /// `model` is a model of the scene drawn, on the render thread; the project is alive.
    unsafe fn kind(&mut self, model: raw::ModelInstance, surface: &Surface, project: ProjectVisuals, shapes: &ShapesFile) -> Kind {
        match self.known.get()[self.place(model.address())] {
            Known { instance: 0, .. } | Known { kind: Kind::Unread, .. } => {
                // SAFETY: the caller's.
                let baked = unsafe { surface.baked_model(project, model) };
                // SAFETY: the caller's.
                self.keep(model.address(), baked, || unsafe { mover(model, shapes) })
            }
            Known { kind, .. } => kind,
        }
    }

    /// At a frame's start: a new table, or one that models gone from the scene have filled, gets the project's visuals
    /// at once (looked for one by one each costs the whole list).
    fn ready(&mut self, surface: &Surface, project: ProjectVisuals, shapes: &ShapesFile) {
        if self.entries != 0 && self.entries < surface.visuals() as usize + OTHERS {
            return;
        }
        self.known.get_mut().fill(Known { instance: 0, baked: false, kind: Kind::Unread });
        self.entries = 0;
        for visual in 0..surface.visuals() {
            // SAFETY: the project is alive (the caller's rule, `ProjectVisuals`), its visuals' instances with it.
            let Some(model) = (unsafe { project.instance(visual) }) else { continue };
            // SAFETY: as above.
            self.keep(model.address(), surface.baked(visual), || unsafe { mover(model, shapes) });
        }
    }
}

impl People {
    /// The number of `model`, a person of the scene.
    fn number(&mut self, ctx: &Context<'_>, model: raw::ModelInstance) -> Option<u32> {
        let Numbered { number, taken_over } = self.bodies.of(model.address())?;
        if taken_over {
            views_changed(ctx);
        }
        Some(number)
    }

    /// The view of person `number`'s records, for a mesh of `triangles`.
    fn window(&mut self, ctx: &Context<'_>, number: u32, triangles: u32) -> Result<*mut c_void, Refused> {
        let slot = &mut self.windows[number as usize - 1];
        if let Some((window, _)) = slot.as_ref().filter(|(_, longest)| triangles.min(MOST_TRIANGLES) <= *longest) {
            return Ok(window.view.0.as_ptr());
        }
        // A longer mesh's triangles past the end read 0, a draw without a model.
        let longest = triangles.min(MOST_TRIANGLES).next_power_of_two().max(SHORTEST);
        let (device, context) = device().ok_or(Refused::Device)?;
        let mut marks = Bytes::allocate(longest as usize * 4).ok_or(Refused::Memory)?;
        marks.get_mut().as_chunks_mut::<4>().0.fill(person(number).to_le_bytes());
        let window = table(device, longest, R32_UINT, 4)?;
        let bytes = longest * 4;
        update(context, window.resource, 0, Region { left: 0, top: 0, front: 0, right: bytes, bottom: 1, back: 1 }, marks.get(), bytes);
        views_changed(ctx);
        Ok(slot.insert((window, longest)).0.view.0.as_ptr())
    }
}

impl Movers {
    pub fn make(_: &Context<'_>, surface: &Surface) -> Result<Movers, Refused> {
        let known = (2 * (surface.visuals() as usize + OTHERS)).next_power_of_two();
        Ok(Movers {
            models: Models { known: Array::zeroed(known).ok_or(Refused::Memory)?, entries: 0 },
            texels: Array::zeroed(ROWS * ROW).ok_or(Refused::Memory)?,
            listed: Array::zeroed(ROW).ok_or(Refused::Memory)?,
            stills: Array::zeroed(STILLS).ok_or(Refused::Memory)?,
            table: Table::make(ROWS)?,
            sent: [0.0; 4],
            people: People { bodies: Bodies::NONE, windows: [const { None }; PEOPLE as usize] },
        })
    }

    /// The bytes of video memory of its list.
    pub fn bytes(&self) -> u64 {
        (self.table.rows * ROW * 16) as u64
    }

    /// `model.added`: an instance enters a scene, maybe at the address of one that left.
    pub fn added(&mut self, ctx: &Context<'_>) {
        // SAFETY: the site's ESI is add_model's model; only its address is taken.
        if let Some(model) = unsafe { raw::site::model_added::model(ctx) } {
            self.models.forget(model.address());
        }
    }

    /// The view for a drawn surface record of `model`, when it is a person with a number.
    ///
    /// # Safety
    /// `model` is the model of a surface record being drawn, on the render thread.
    pub(super) unsafe fn window(&mut self, ctx: &Context<'_>, model: raw::ModelInstance) -> Result<Option<*mut c_void>, Refused> {
        // SAFETY: the caller's.
        if !unsafe { is_person(model) } {
            return Ok(None);
        }
        let Some(number) = self.people.number(ctx, model) else { return Ok(None) };
        // SAFETY: the caller's: its records, of every part and level.
        let longest = unsafe {
            let Some((records, count)) = records(model) else { return Ok(None) };
            (0..count).map(|at| mesh_triangles(records.at(at))).max().unwrap_or(0)
        };
        self.people.window(ctx, number, longest).map(Some)
    }

    /// Whether the model at `instance` is known not to be one of the bake's.
    pub(super) fn knows(&self, instance: u32) -> bool {
        let known = self.models.known.get()[self.models.place(instance)];
        known.instance != 0 && !known.baked && !matches!(known.kind, Kind::Unread)
    }

    /// The frame's movers are listed and sent. `stage`: the occlusion stage being drawn; `size`: its frame's pixels.
    ///
    /// # Safety
    /// On the render thread, in the draw of the scene `surface` is of, whose project is alive.
    unsafe fn list(&mut self, ctx: &Context<'_>, stage: raw::StageAmbientOcclusion, surface: &Surface, project: ProjectVisuals, shapes: &ShapesFile, size: [u32; 2]) -> Option<([f32; 4], Missing)> {
        // SAFETY: the caller's: the stage, its context, its owner and the scene drawn are alive, the scene's models
        // are changed on this thread alone, and each one in the scene is held by it.
        let (view, scene, frames) = unsafe {
            let context = stage.context()?;
            let projection: [f32; 16] = floats(context.projection());
            let view = View { to_view: Affine::of_rows(&floats(context.view())), scale: [projection[0], projection[5]], size };
            (view, context.scene()?, read(stage.owner()?.frame_count()?.ended()))
        };
        self.models.ready(surface, project, shapes);
        let [_, reach] = surface.distances();
        // SAFETY: as above: the vector's begin and end.
        let (models, count) = unsafe {
            let begin = scene.models()?;
            (begin, (read(scene.models_end()) - begin.address()) as usize / raw::SceneModelRef::SIZE)
        };
        self.people.bodies.next_list();
        let mut missing = Missing::default();
        let used = loop {
            let mut list = List::new(self.texels.get_mut(), self.listed.get_mut(), view, reach);
            let mut stills = self.stills.get_mut().iter_mut();
            let mut fits = true;
            for at in 0..count {
                // SAFETY: as above: element `at` of the vector.
                let Some(model) = (unsafe { models.at(at).instance() }) else { continue };
                // SAFETY: as above: a model of the scene.
                let kind = unsafe { self.models.kind(model, surface, project, shapes) };
                // SAFETY: as above.
                if matches!(kind, Kind::Baked | Kind::Unread | Kind::Nothing) || unsafe { read(model.foreground()) } != 0 {
                    continue;
                }
                // SAFETY: as above.
                let world = Affine::of_rows(&unsafe { floats(model.world()) });
                if matches!(kind, Kind::Person) {
                    // SAFETY: as above; the logic's threads read the word too, which the game writes with an xchg.
                    unsafe { AtomicU32::from_ptr(model.seen()) }.store(frames.wrapping_add(1), Ordering::Release);
                }
                // SAFETY: as above.
                let palette = unsafe { Palette::of(model) };
                let posed = |bone: u32| palette.bone(bone).then(&world);
                let done = match kind {
                    Kind::Person => list.mover(person_number(self.people.number(ctx, model), &mut missing), PERSON.iter().map(|&part: &Capsule| (part, posed(u32::from(part.bone)))), core::iter::empty()).map(drop),
                    Kind::Boxes(key) => {
                        let boxes = || shapes.shapes.of(key).into_iter().flatten().map(|part: Box3| (part, posed(part.bone)));
                        match palette {
                            Palette::Still => list.still(stills.next().unwrap_or(&mut Still::Unlisted), key, world, boxes),
                            Palette::Bones(..) => list.mover(0, core::iter::empty(), boxes()).map(drop),
                        }
                    }
                    Kind::Unknown(key) => {
                        missing.shape.get_or_insert(key);
                        Ok(())
                    }
                    Kind::Baked | Kind::Unread | Kind::Nothing => Ok(()),
                };
                if done.is_err() {
                    fits = false;
                    break;
                }
            }
            match list.finish() {
                Ok(used) if fits => break used,
                _ => self.grow()?,
            }
        };
        let value = match used {
            None => [0.0, 0.0, 0.0, 0.0],
            Some(texels) => {
                let (_, context) = device()?;
                let rows = texels.div_ceil(ROW);
                let region = Region { left: 0, top: 0, front: 0, right: ROW as u32, bottom: rows as u32, back: 1 };
                let sent = &self.texels.raw()[..rows * ROW * 16];
                update(context, self.table.texture.resource, 0, region, sent, (ROW * 16) as u32);
                let [full, reach] = surface.distances();
                [view.size[0] as f32 / TILE as f32, view.size[1] as f32 / TILE as f32, full, reach]
            }
        };
        Some((value, missing))
    }

    /// Twice the rows and the movers; none past the device's limit or without the memory.
    fn grow(&mut self) -> Option<()> {
        let rows = self.table.rows * 2;
        if rows > MOST_ROWS || !self.texels.grow() || !self.listed.grow() {
            return None;
        }
        self.table = Table::make(rows).ok()?;
        Some(())
    }

    /// The resolve's program is bound (`ssao.filter_applied`) in the frame's own run: it gets the frame's movers. Refused when the list has no room: the device or
    /// the memory gave none.
    pub fn cast(&mut self, ctx: &Context<'_>, surface: &Surface, project: ProjectVisuals, shapes: &ShapesFile, targets: &Targets) -> Result<Missing, Refused> {
        // SAFETY: the site's EBP is the stage being drawn, on the render thread; the caller holds the state's lock and
        // saw the project's scene is the one drawn.
        let (value, missing) = unsafe { raw::site::ssao_filter_applied::stage(ctx).and_then(|stage| self.list(ctx, stage, surface, project, shapes, targets.size())) }.ok_or(Refused::Memory)?;
        self.sent = value;
        self.cast_again(ctx)?;
        Ok(missing)
    }

    /// The glass layer's run, of the same frame and view: the same movers.
    pub fn cast_again(&self, ctx: &Context<'_>) -> Result<(), Refused> {
        let (_, context) = device().ok_or(Refused::Device)?;
        // SAFETY: the render thread's immediate context; a retained view of this device.
        unsafe { raw::engine_context_ps_set_shader_resources(Some(context), SLOT, 1, &self.table.texture.view.0.as_ptr()) };
        if let Some(host) = HOST.with(ctx.thread(), |slot| slot.as_ref().map(|host| host.0)) {
            constant(host, self.sent);
        }
        Ok(())
    }
}

/// The bound program casts no movers.
pub fn none(ctx: &Context<'_>) {
    if let Some(host) = HOST.with(ctx.thread(), |slot| slot.as_ref().map(|host| host.0)) {
        constant(host, [0.0; 4]);
    }
}

/// A person's number in the list, 0 when none is left.
fn person_number(number: Option<u32>, missing: &mut Missing) -> u32 {
    missing.crowded |= number.is_none();
    number.unwrap_or(0)
}

/// After the resolve's draw: the list is off the context.
pub fn unbound(_: &Context<'_>) {
    let Some((_, context)) = device() else { return };
    let none: *mut c_void = core::ptr::null_mut();
    // SAFETY: the render thread's immediate context; an empty slot.
    unsafe { raw::engine_context_ps_set_shader_resources(Some(context), SLOT, 1, &none) };
}

/// The bones of a model as it is drawn.
#[derive(Clone, Copy)]
enum Palette {
    /// A model without bones.
    Still,
    Bones(raw::BoneMatrix, u32),
}

impl Palette {
    /// # Safety
    /// `model` is a model of a scene, on the render thread.
    unsafe fn of(model: raw::ModelInstance) -> Palette {
        // SAFETY: the caller's; a skeleton instance by its vtable, its palette as long as its original's bones
        // (assign_original 0x15A2F8).
        unsafe {
            if read(model.vtable()) != raw::image::SKELETON_INSTANCE_VTABLE {
                return Palette::Still;
            }
            let skeleton = model.skeleton();
            match skeleton.matrices().zip(skeleton.original()) {
                Some((matrices, original)) => Palette::Bones(matrices, bones(original)),
                None => Palette::Still,
            }
        }
    }

    /// From the mesh's space to the model's, by its bone (a bone the model does not have: as it stands).
    fn bone(self, bone: u32) -> Affine {
        match self {
            Palette::Bones(matrices, count) if bone < count => {
                // SAFETY: a matrix of the palette `of` read, alive for the frame. It is stored turned: its first
                // three rows are the transform's.
                let m: [f32; 16] = unsafe { floats(matrices.at(bone as usize).value()) };
                Affine(core::array::from_fn(|row| core::array::from_fn(|column| m[4 * row + column])))
            }
            Palette::Bones(..) | Palette::Still => Affine([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]),
        }
    }
}

/// # Safety
/// `original` is a live skeleton model.
unsafe fn bones(original: raw::SkeletonRenderModel) -> u32 {
    // SAFETY: the caller's: its inverse binds' vector.
    unsafe {
        let (Some(begin), Some(end)) = (original.inverse_binds(), original.inverse_binds_end()) else { return 0 };
        (end.address() - begin.address()) / raw::BoneMatrix::SIZE as u32
    }
}

/// A model instance's surface records, of every level of detail, and how many.
///
/// # Safety
/// `model` is a live model instance.
pub(super) unsafe fn records(model: raw::ModelInstance) -> Option<(raw::RenderSurfaceInstance, usize)> {
    // SAFETY: the caller's; which instance it is by its vtable.
    unsafe {
        let vtable = read(model.vtable());
        if vtable == raw::image::SKELETON_INSTANCE_VTABLE {
            let skeleton = model.skeleton();
            Some((skeleton.surfaces()?, usize::from(read(skeleton.surface_count()))))
        } else if vtable == raw::image::STATIC_INSTANCE_VTABLE {
            let instance = model.static_render();
            Some((instance.surfaces()?, usize::from(read(instance.surface_count()))))
        } else {
            None
        }
    }
}

/// # Safety
/// `model` is a live model instance.
pub(super) unsafe fn is_person(model: raw::ModelInstance) -> bool {
    // SAFETY: the caller's; a skeleton instance by its vtable.
    unsafe { read(model.vtable()) == raw::image::SKELETON_INSTANCE_VTABLE && model.skeleton().original().is_some_and(|original| bones(original) as usize >= PERSON_BONES) }
}

/// What a model that is not in the bake casts by.
///
/// # Safety
/// `model` is a live model instance, on the render thread.
unsafe fn mover(model: raw::ModelInstance, shapes: &ShapesFile) -> Kind {
    // SAFETY: the caller's.
    if unsafe { is_person(model) } {
        return Kind::Person;
    }
    // SAFETY: the caller's: its original is its own for its life.
    let bounds = unsafe {
        let vtable = read(model.vtable());
        if vtable == raw::image::SKELETON_INSTANCE_VTABLE {
            let Some(original) = model.skeleton().original() else { return Kind::Nothing };
            floats::<6>(original.bounds())
        } else if vtable == raw::image::STATIC_INSTANCE_VTABLE {
            let Some(original) = model.static_render().original() else { return Kind::Nothing };
            floats::<6>(original.bounds())
        } else {
            // The third and last class of model instances, user_render_model_instance: an object_wire's wire.
            return Kind::Nothing;
        }
    };
    // SAFETY: the caller's.
    let Some((records, count)) = (unsafe { records(model) }) else { return Kind::Nothing };
    let triangles = (0..count).filter_map(|at| {
        // SAFETY: as above: one of its `count` records and its mesh.
        unsafe { records.at(at).surface().map(|mesh| read(mesh.triangles())) }
    });
    let key = key(bounds, triangles);
    match shapes.shapes.of(key) {
        Some(_) => Kind::Boxes(key),
        None => {
            log::line(&[
                Piece::Text("baked_ao: a model of the scene has no shape in movers.shapes and casts no occlusion; its key "),
                Piece::Hex((key >> 32) as u32), Piece::Text(" "), Piece::Hex(key as u32), Piece::Text(", surfaces "), Piece::Dec(count as u32),
            ]);
            Kind::Unknown(key)
        }
    }
}
