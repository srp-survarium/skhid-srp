//! Patch 446: a map's ambient occlusion comes from its geometry, baked into grids, the same from every view
//! (docs/notes/baked-ao.md; #4567).
//!
//! `ao-bake` writes the grids of a map's project from its static render models
//! (`baked_ao/<level>/<weather>_<mode>.aogrid` in the game data, the `ao-grid` crate). When a match's project is
//! inserted its file is asked of the resources; when its bytes come, the render thread makes 3D textures of them
//! over a few frames. From then on the occlusion stage draws its two targets from the grids and nothing of the
//! map from the screen (patch 240's baked frame, ao_contact.rs: it asks [`frame`] at the stage's start, calls [`shade`] when
//! the draw's program is bound and [`drawn`] after the stage's draws): what a surface gets is the same from every
//! view (the owner, 2026-12-22: "I would expect on to be only"), and every reader of the two targets reads it.
//! With the Ambient occlusion setting Off the stage draws nothing, as on any map.
//!
//! The grids are what a thing without texels of its own reads at its place (a player, a prop that moves, a
//! masked card). A static surface has texels: `ao-bake` also writes the project's index
//! (`baked_ao/<project>.aosurf`) and the bundles of its placed models' blocks (`baked_ao/store/`,
//! `ao_grid::surface`). The index is asked with the grids; the render thread makes the pages and tables, and the
//! bundles come one at a time (asked at the game's tick, fed at `gbuffer.targets_set`). While the map is drawn
//! the G-buffer pass writes each pixel's triangle record into a fourth target (`gbuffer.targets_set`,
//! `gbuffer.draw` with `baked_draw_026g.asm`, `gbuffer.models_drawn`), and the stage's draw reads the texel by it.
//!
//! What is not in the bake (players, corpses, items, props, breakable lamps) casts by its own shape and pose
//! (`vostok::movers`): capsules on a person's bones, boxes fitted to any other model's mesh
//! (`baked_ao/movers.shapes`, `ao-bake`'s `mover-shapes`). The draw takes the share each closes off what the bake
//! leaves open. Nothing of it depends on the view: a mover behind the camera, or behind a wall, casts as one in
//! sight does.
//!
//! A map has its baked occlusion whole or not at all: with no grid file, no index or no shapes' file, a file this build does not
//! read, a model that is not the baked one, or the switch off, the stage runs as on any map.
//!
//! The Graphics page's Baked occlusion (patch 83's `srp_baked_ao`, on until switched off; the console sets it
//! too) chooses between the map's baked occlusion and the screen-space one, from the next frame. The console's
//! `srp_baked_ao_status` says what the loaded map has.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::baked_ao::{self as stage, Fill, Filled, GridFile, Refused, Textures};
use crate::vostok::baked_surface::{self as surface, BundleFile, Drawn, Fed, IdTarget, IndexFile, Loading, ProjectVisuals, Surface};
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Line};
use crate::vostok::log::{self, Piece};
use crate::vostok::movers::{self, Movers, ShapesFile};
use crate::vostok::project::{ProjectId, ProjectView};
use crate::vostok::render_stage::{self, RenderSceneId, StageSite};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::ssao;
use crate::vostok::world::loaded_map;
use crate::vostok::{Context, Flow, Lock, NoExit, OrigCcDelegateExecute, baked_ao_methods_vtable_handle};

const NAME: &CStr = c"srp_baked_ao_status";

static COMMAND: Command = Command::new();

/// The bytes of layers the render thread sends a frame while a texture fills.
const FRAME_BYTES: usize = 2 << 20;

/// The occlusion target's neutral value on a 0.11 weather's scene, whose programs read 2.5 times the target
/// (`ao_contact`'s clear).
const V011_ENCODE: f32 = 102.0 / 255.0;

/// Which map a grid is for.
#[derive(Clone, Copy)]
struct Map {
    project: ProjectId,
    scene: RenderSceneId,
    /// The project's render visuals, read only while the grid's state names this map (the project is alive
    /// until `gone` takes the map out of the state, under the state's lock).
    visuals: ProjectVisuals,
}

/// The loaded map's texels (its map is the grid's).
enum Texels {
    /// No map, or a map whose grids were not asked for.
    None,
    /// Its index was asked of the resources.
    Asked(Serial),
    Without(NoTexels),
    /// The index's bytes are in; the render thread has yet to make the pages and tables.
    Indexed(IndexFile),
    Loading(Loading, Bundle),
    Ready(Surface, Movers),
}

/// The movers' shapes: one file for every map, asked for with the first map and kept.
enum Shapes {
    NotAsked,
    Asked(Serial),
    Without,
    In(ShapesFile),
}

/// The bundle a loading surface wants.
enum Bundle {
    /// To be asked of the resources at the game's next tick.
    Wanted,
    Asked(Serial),
    /// Its bytes are in; the render thread feeds its blocks.
    Arrived(BundleFile),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoTexels {
    NoFile,
    /// A bundle the index names is not in the game data.
    NoBundle,
    Refused(surface::Refused),
    DeviceLost,
}

/// The loaded map's grid.
enum Grid {
    /// No match's project is in.
    NoMap,
    /// Its file was asked of the resources.
    Asked(Map, Serial),
    /// The game data has no grid for it, or one this build cannot use.
    Without(Map, Why),
    /// Its file's bytes are in; the render thread has yet to make the texture.
    Arrived(Map, GridFile),
    Filling(Map, Fill),
    Ready(Map, Textures),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    NoFile,
    Refused(Refused),
    /// The render device changed under the texture.
    DeviceLost,
}

impl Grid {
    fn map(&self) -> Option<Map> {
        match self {
            Grid::NoMap => None,
            Grid::Asked(map, _) | Grid::Without(map, _) | Grid::Arrived(map, _) | Grid::Filling(map, _) | Grid::Ready(map, _) => Some(*map),
        }
    }
}

struct State {
    grid: Grid,
    /// The next query's serial.
    serial: Serial,
    /// What the occlusion target holds for "open" in the frame being drawn from the grids; none in any other frame.
    drawing: Option<f32>,
    texels: Texels,
    shapes: Shapes,
    /// A surface whose map is gone: the render thread lets it go (its views may be bound until then).
    leaving: Option<Surface>,
    /// The G-buffer's fourth target, made when a map's surface is first drawn, made again at another size.
    id: Option<IdTarget>,
    /// Whether this frame's G-buffer wrote the triangles' records: the map's surface is drawn.
    recorded: bool,
    /// How many `render_models` are still to draw with the fourth target bound in this frame's G-buffer stage.
    recording: Recording,
}

static STATE: Lock<State> = Lock::new(State {
    grid: Grid::NoMap,
    serial: Serial::FIRST,
    drawing: None,
    texels: Texels::None,
    shapes: Shapes::NotAsked,
    leaving: None,
    id: None,
    recorded: false,
    recording: Recording::Done,
});

/// `stage_gbuffer::execute` draws the first person's models, the grass and the particles, then the world's models
/// (0x177CAE..0x177CD2): the fourth target is bound from before the first to after the second `render_models`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Recording {
    /// The first person's models are next.
    FirstPerson,
    /// The world's models are next.
    World,
    /// Nothing more records this frame.
    Done,
}

/// on_configs_loaded's start: the command registered (once).
pub fn on_configs(ctx: &mut Context<'_>) -> Flow<NoExit> {
    COMMAND.register(ctx.thread(), NAME, baked_ao_methods_vtable_handle());
    Flow::Continue
}

/// `stage_lights.constructed`: the draw's constants registered.
pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::register_hosts(ctx);
    surface::register_hosts(ctx);
    movers::register_hosts(ctx);
    Flow::Continue
}

/// The longest grid path: `resources/baked_ao/` + a map's name + `.aogrid`.
const PATH: usize = 128;

/// `resources/baked_ao/<name><ending>` as a C string (`ending` with its 0); none for a name that does not fit.
fn path<'a>(name: &[u8], ending: &[u8], room: &'a mut [u8; PATH]) -> Option<&'a CStr> {
    let parts = [&b"resources/baked_ao/"[..], name, ending];
    let mut at = 0;
    for part in parts {
        room.get_mut(at..at + part.len())?.copy_from_slice(part);
        at += part.len();
    }
    CStr::from_bytes_until_nul(&room[..at]).ok()
}

/// The movers' shapes in the game data.
const SHAPES: &CStr = c"resources/baked_ao/movers.shapes";

/// project.insert: a match's project asks for its grid. (The lobby's scenes are no map: nothing is asked.)
pub fn on_project_insert(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(loaded) = loaded_map(thread) else { return Flow::Continue };
    let project = ProjectView::at_insert(ctx).expect("project.insert's project");
    let Some(scene) = project.render_scene() else { return Flow::Continue };
    let (mut room, mut index_room) = ([0; PATH], [0; PATH]);
    let name = loaded.name().as_bytes();
    let (Some(path), Some(index_path)) = (path(name, b".aogrid\0", &mut room), path(name, b".aosurf\0", &mut index_room)) else { return Flow::Continue };
    let (serial, index_serial, shapes_serial) = STATE.with(thread, |state| {
        let serial = state.serial;
        let index_serial = serial.next();
        let shapes_serial = index_serial.next();
        state.serial = shapes_serial.next();
        state.grid = Grid::Asked(Map { project: project.id(), scene, visuals: project.baked_visuals() }, serial);
        retire(state);
        state.texels = Texels::Asked(index_serial);
        let ask = matches!(state.shapes, Shapes::NotAsked);
        if ask {
            state.shapes = Shapes::Asked(shapes_serial);
        }
        (serial, index_serial, ask.then_some(shapes_serial))
    });
    resources::query_data(thread, path, serial, crate::vostok::baked_ao_on_loaded_entry());
    resources::query_data(thread, index_path, index_serial, crate::vostok::baked_ao_on_loaded_entry());
    if let Some(serial) = shapes_serial {
        resources::query_data(thread, SHAPES, serial, crate::vostok::baked_ao_on_loaded_entry());
    }
    Flow::Continue
}

/// The map's texels are let go: a surface that may be drawn goes to the render thread for that.
fn retire(state: &mut State) {
    if let Texels::Ready(surface, _) = core::mem::replace(&mut state.texels, Texels::None) {
        if let Some(older) = state.leaving.replace(surface) {
            // Two maps gone with no frame drawn between them: the older one's views may still be bound, so it
            // is never released rather than released under the render thread.
            log::line(&[Piece::Text("baked_ao: a map's surface was not let go before the next map's; kept")]);
            core::mem::forget(older);
        }
    }
}

/// `game.tick`: the bundle a loading surface wants is asked of the resources.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let mut room = [0; PATH];
    let asked = STATE.with(thread, |state| {
        let Texels::Loading(loading, bundle @ Bundle::Wanted) = &mut state.texels else { return None };
        let (_, id) = loading.wanted()?;
        let mut name = [0u8; 6 + 32];
        name[..6].copy_from_slice(b"store/");
        for (at, byte) in id.iter().enumerate() {
            name[6 + 2 * at] = b"0123456789abcdef"[usize::from(byte >> 4)];
            name[7 + 2 * at] = b"0123456789abcdef"[usize::from(byte & 15)];
        }
        path(&name, b".aobundle\0", &mut room)?;
        let serial = state.serial;
        state.serial = serial.next();
        *bundle = Bundle::Asked(serial);
        Some((serial, name))
    });
    if let Some((serial, name)) = asked {
        if let Some(path) = path(&name, b".aobundle\0", &mut room) {
            resources::query_data(thread, path, serial, crate::vostok::baked_ao_on_loaded_entry());
        }
    }
    Flow::Continue
}

/// The grid's query came back (on the thread that asked: the game's).
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Data(serial) = results.arrived(tag) else { return };
    let thread = results.thread();
    // Which of the map's files this is: the index, a bundle, the grids or the shapes (a query of a map since gone is none).
    enum Asked {
        Index,
        Bundle,
        Grids,
        Shapes,
    }
    let asked = STATE.with(thread, |state| match (&state.texels, &state.grid) {
        _ if matches!(state.shapes, Shapes::Asked(asked) if asked == serial) => Some(Asked::Shapes),
        (Texels::Asked(asked), _) if *asked == serial => Some(Asked::Index),
        (Texels::Loading(_, Bundle::Asked(asked)), _) if *asked == serial => Some(Asked::Bundle),
        (_, Grid::Asked(_, asked)) if *asked == serial => Some(Asked::Grids),
        _ => None,
    });
    match asked {
        Some(Asked::Index) => {
            let file = results.data(tag, |bytes| match bytes {
                Some(bytes) => IndexFile::copy_of(bytes).map_err(NoTexels::Refused),
                None => Err(NoTexels::NoFile),
            });
            STATE.with(thread, |state| {
                if matches!(state.texels, Texels::Asked(asked) if asked == serial) {
                    state.texels = match file {
                        Ok(file) => Texels::Indexed(file),
                        Err(why) => no_texels(why),
                    };
                }
            });
            return;
        }
        Some(Asked::Bundle) => {
            let file = results.data(tag, |bytes| match bytes {
                Some(bytes) => BundleFile::copy_of(bytes).map_err(NoTexels::Refused),
                None => Err(NoTexels::NoBundle),
            });
            STATE.with(thread, |state| {
                let texels = core::mem::replace(&mut state.texels, Texels::None);
                state.texels = match (texels, file) {
                    (Texels::Loading(loading, Bundle::Asked(asked)), Ok(file)) if asked == serial => Texels::Loading(loading, Bundle::Arrived(file)),
                    (Texels::Loading(_, Bundle::Asked(asked)), Err(why)) if asked == serial => no_texels(why),
                    (other, _) => other,
                };
            });
            return;
        }
        Some(Asked::Shapes) => {
            let file = results.data(tag, |bytes| bytes.map(ShapesFile::copy_of));
            let shapes = match file {
                Some(Ok(file)) => Shapes::In(file),
                None => {
                    log::line(&[Piece::Text("baked_ao: no movers.shapes in the game data; every map's occlusion is the screen's")]);
                    Shapes::Without
                }
                Some(Err(_)) => {
                    log::line(&[Piece::Text("baked_ao: movers.shapes is not one this build reads; every map's occlusion is the screen's")]);
                    Shapes::Without
                }
            };
            STATE.with(thread, |state| state.shapes = shapes);
            return;
        }
        Some(Asked::Grids) => {}
        None => return,
    }
    let file = results.data(tag, |bytes| match bytes {
        Some(bytes) => GridFile::copy_of(bytes).map_err(Why::Refused),
        None => Err(Why::NoFile),
    });
    STATE.with(thread, |state| {
        // A query of a map since gone, or asked again: its bytes are let go.
        let Grid::Asked(map, asked) = state.grid else { return };
        if asked != serial {
            return;
        }
        state.grid = match file {
            Ok(file) => {
                let [[x, y, z], [fx, fy, fz]] = file.layouts().map(|layout| layout.cells());
                log::line(&[
                    Piece::Text("baked_ao: the map's grid file, bytes "), Piece::Dec(file.size() as u32), Piece::Text(", near cells "),
                    Piece::Dec(x), Piece::Text(" x "), Piece::Dec(y), Piece::Text(" x "), Piece::Dec(z), Piece::Text(", far cells "),
                    Piece::Dec(fx), Piece::Text(" x "), Piece::Dec(fy), Piece::Text(" x "), Piece::Dec(fz),
                ]);
                Grid::Arrived(map, file)
            }
            Err(why) => {
                said_without(why);
                Grid::Without(map, why)
            }
        };
    });
}

fn said_without(why: Why) {
    let text = match why {
        Why::NoFile => "baked_ao: no grid for this map in the game data; its occlusion is the screen's alone",
        Why::Refused(Refused::File(_)) => "baked_ao: the map's grid file is not one this build reads; not used",
        Why::Refused(Refused::Memory) => "baked_ao: no memory for the map's grid; not used",
        Why::Refused(Refused::Device) => "baked_ao: the render device made no 3D texture for the map's grid; not used",
        Why::DeviceLost => "baked_ao: the render device changed; the map's grid is let go",
    };
    log::line(&[Piece::Text(text)]);
}

/// Says why the map has no texels, and is that state.
fn no_texels(why: NoTexels) -> Texels {
    let text = match why {
        NoTexels::NoFile => "baked_ao: no surface index for this map in the game data; its occlusion is the screen's",
        NoTexels::NoBundle => "baked_ao: a bundle of this map's surface is not in the game data; not used",
        NoTexels::Refused(surface::Refused::File(_)) => "baked_ao: a file of the map's surface is not one this build reads; not used",
        NoTexels::Refused(surface::Refused::Block) => "baked_ao: a block of the map's surface is not the one its index names; not used",
        NoTexels::Refused(surface::Refused::Memory) => "baked_ao: no memory for the map's surface; not used",
        NoTexels::Refused(surface::Refused::Device) => "baked_ao: the render device made no pages or tables for the map's surface; not used",
        NoTexels::Refused(surface::Refused::Project) => "baked_ao: the map's render visuals or its grids are not of the surface's bake; its surface is not used",
        NoTexels::Refused(surface::Refused::Model) => "baked_ao: a drawn model is not the baked one; the map's surface is let go",
        NoTexels::DeviceLost => "baked_ao: the render device changed; the map's surface is let go",
    };
    log::line(&[Piece::Text(text)]);
    Texels::Without(why)
}

fn gone(ctx: &Context<'_>, project: Option<ProjectId>) {
    STATE.with(ctx.thread(), |state| {
        if project.is_some() && state.grid.map().map(|map| map.project) == project {
            state.grid = Grid::NoMap;
            retire(state);
        }
    });
}

/// `gbuffer.targets_set`, each frame the G-buffer stage draws, on the render thread: a surface whose map is gone
/// is let go; the loaded map's index is made pages and tables and its bundles are fed, some bytes a frame; and
/// while the map's whole baked occlusion is drawn, the fourth target takes the triangles' records.
pub fn on_targets_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let drawn = render_stage::drawn_scene(ctx, StageSite::GbufferTargets);
    STATE.with(ctx.thread(), |state| {
        if let Some(surface) = state.leaving.take() {
            surface::not_drawing(ctx);
            drop(surface);
        }
        let map = state.grid.map();
        state.texels = match core::mem::replace(&mut state.texels, Texels::None) {
            Texels::Indexed(index) => match map {
                Some(map) if !Surface::of_project(index.index(), map.visuals) => no_texels(NoTexels::Refused(surface::Refused::Project)),
                Some(_) => match Loading::begin(ctx, index) {
                    Ok(loading) => Texels::Loading(loading, Bundle::Wanted),
                    Err(refused) => no_texels(NoTexels::Refused(refused)),
                },
                None => Texels::None,
            },
            Texels::Loading(mut loading, Bundle::Arrived(file)) => {
                let mut sent = 0;
                loop {
                    match loading.feed(ctx, &file) {
                        Fed::More(bytes) if sent + bytes < FRAME_BYTES => sent += bytes,
                        Fed::More(_) => break Texels::Loading(loading, Bundle::Arrived(file)),
                        Fed::Bundle if loading.wanted().is_some() => break Texels::Loading(loading, Bundle::Wanted),
                        Fed::Bundle => break ready(ctx, loading),
                        Fed::Lost => break no_texels(NoTexels::DeviceLost),
                        Fed::Refused(refused) => break no_texels(NoTexels::Refused(refused)),
                    }
                }
            }
            // A map with an index and no bundle at all has nothing to wait for.
            Texels::Loading(loading, Bundle::Wanted) if loading.wanted().is_none() => ready(ctx, loading),
            Texels::Ready(surface, _) if !surface.usable(ctx) => {
                surface::not_drawing(ctx);
                no_texels(NoTexels::DeviceLost)
            }
            other => other,
        };
        // The grids and the surface are one bake's: of the same geometry.
        if let (Grid::Ready(_, textures), Texels::Ready(surface, _)) = (&state.grid, &state.texels) {
            if textures.geometry() != surface.geometry() {
                surface::not_drawing(ctx);
                state.texels = no_texels(NoTexels::Refused(surface::Refused::Project));
            }
        }
        let on = crate::hud_options::baked_ao(ctx.thread()) && ssao::drawn();
        let whole = matches!((&state.grid, &state.shapes, map), (Grid::Ready(..), Shapes::In(_), Some(map)) if on && drawn == Some(map.scene));
        // A map's surface is about to be recorded by programs of which one does not write the record: the game
        // data's G-buffer programs are not the pack surface-id's. The game stops, saying which.
        if whole && matches!(state.texels, Texels::Ready(..)) {
            if let Some((name, len)) = WITHOUT_RECORD.with(ctx.thread(), |first| *first) {
                let name = core::str::from_utf8(&name[..len]).unwrap_or("?");
                log::line(&[Piece::Text("baked_ao: the G-buffer program "), Piece::Text(name), Piece::Text(" does not write the triangle's record (no SV_Target3): the pack surface-id is not whole in this game data")]);
                panic!("a G-buffer pixel program without the record's output");
            }
        }
        state.recorded = match &state.texels {
            Texels::Ready(surface, _) if whole => {
                let size = surface::frame_size(ctx);
                if state.id.as_ref().map(IdTarget::size) != size {
                    state.id = size.and_then(|size| IdTarget::make(ctx, size));
                }
                match &state.id {
                    Some(id) if surface.drawing(ctx) => {
                        id.bind(ctx);
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        };
        state.recording = if state.recorded { Recording::FirstPerson } else { Recording::Done };
        if !state.recorded {
            surface::not_drawing(ctx);
        }
    });
    Flow::Continue
}

/// Every bundle is in: the surface, and room for the movers of its map.
fn ready(ctx: &Context<'_>, loading: Loading) -> Texels {
    let surface = loading.finish();
    match Movers::make(ctx, &surface) {
        Ok(movers) => {
            log::line(&[Piece::Text("baked_ao: the map's surface is loaded, video memory KiB "), Piece::Dec(((surface.bytes() + movers.bytes()) >> 10) as u32)]);
            Texels::Ready(surface, movers)
        }
        Err(refused) => no_texels(NoTexels::Refused(refused)),
    }
}

/// `model.added`: a model enters the scene.
pub fn on_model_added(ctx: &mut Context<'_>) -> Flow<NoExit> {
    STATE.with(ctx.thread(), |state| {
        if let Texels::Ready(_, movers) = &mut state.texels {
            movers.added(ctx);
        }
    });
    Flow::Continue
}

/// The families of pixel programs the G-buffer stage draws models, grass, particles and terrain with: each must
/// write the triangle's record into the fourth target (the pack surface-id, shaders/surface_id_pack.py).
const RECORDING: [&[u8]; 5] = [b"gbuffer_pass", b"gbuffer_spec_aa", b"gbuffer_nomaterial_pass", b"terrain_gbuffer_pass", b"terrain_gbuffer_spec_aa"];

/// A G-buffer program's name, as much of it as the log line takes.
type ProgramName = ([u8; 40], usize);

/// The first G-buffer pixel program the game made that does not write the record: with one, a pixel it draws
/// would keep the record of whatever was drawn there before.
static WITHOUT_RECORD: Lock<Option<ProgramName>> = Lock::new(None);

/// `shader_share.pixel_created`: a G-buffer pixel program without the record's output is remembered.
pub fn on_pixel_created(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let without = crate::vostok::shaders::created_pixel_code(ctx, |name, program| {
        let family = name.strip_suffix(b".ps").unwrap_or(name);
        (RECORDING.contains(&family) && !ao_grid::surface::writes_record(program)).then(|| {
            let mut kept = [0; 40];
            let len = name.len().min(kept.len());
            kept[..len].copy_from_slice(&name[..len]);
            (kept, len)
        })
    });
    if let Some(Some(name)) = without {
        WITHOUT_RECORD.with(ctx.thread(), |first| {
            first.get_or_insert(name);
        });
    }
    Flow::Continue
}

/// `gbuffer.draw` for a surface instance `baked_draw_026g.asm` does not know: its window is found and bound.
pub fn on_draw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    STATE.with(ctx.thread(), |state| {
        let (Texels::Ready(surface, movers), Some(map)) = (&mut state.texels, state.grid.map()) else { return };
        if let Drawn::Refused(refused) = surface.drawn(ctx, map.visuals, movers) {
            // On the render thread: nothing of the surface is bound once this returns.
            surface::not_drawing(ctx);
            state.recorded = false;
            state.texels = no_texels(NoTexels::Refused(refused));
        }
    });
    Flow::Continue
}

/// `gbuffer.models_drawn`: what the stage draws after a `render_models` reads no window.
pub fn on_models_drawn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    STATE.with(ctx.thread(), |state| {
        state.recording = match state.recording {
            Recording::FirstPerson => {
                surface::first_person_drawn(ctx);
                Recording::World
            }
            Recording::World => {
                surface::world_drawn(ctx);
                surface::recorded(ctx);
                Recording::Done
            }
            Recording::Done => Recording::Done,
        };
    });
    Flow::Continue
}

pub fn on_project_removed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::removed(ctx));
    Flow::Continue
}

pub fn on_project_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::destroyed(ctx));
    Flow::Continue
}

/// At the occlusion stage's start, each frame it draws, on the render thread: a file whose bytes came is made
/// textures, a few layers a frame. True when this frame's occlusion is the grids': whole textures of the scene
/// `drawn`, with the switch on. `alpha`: the scene is a 0.11 weather's.
pub(crate) fn frame(ctx: &Context<'_>, drawn: Option<RenderSceneId>, alpha: bool) -> bool {
    STATE.with(ctx.thread(), |state| {
        state.grid = match core::mem::replace(&mut state.grid, Grid::NoMap) {
            Grid::Arrived(map, file) => match Fill::begin(ctx, file) {
                Ok(fill) => Grid::Filling(map, fill),
                Err(refused) => {
                    said_without(Why::Refused(refused));
                    Grid::Without(map, Why::Refused(refused))
                }
            },
            Grid::Filling(map, fill) => match fill.send(ctx, FRAME_BYTES) {
                Filled::Partly(fill) => Grid::Filling(map, fill),
                Filled::Whole(textures) => {
                    let [[x, y, z], [fx, fy, fz]] = textures.layouts().map(|layout| layout.cells());
                    log::line(&[
                        Piece::Text("baked_ao: the map's grids are loaded, near cells "), Piece::Dec(x), Piece::Text(" x "), Piece::Dec(y),
                        Piece::Text(" x "), Piece::Dec(z), Piece::Text(", far cells "), Piece::Dec(fx), Piece::Text(" x "), Piece::Dec(fy),
                        Piece::Text(" x "), Piece::Dec(fz), Piece::Text(", video memory KiB "), Piece::Dec((textures.bytes() >> 10) as u32),
                    ]);
                    Grid::Ready(map, textures)
                }
                Filled::Lost => {
                    said_without(Why::DeviceLost);
                    Grid::Without(map, Why::DeviceLost)
                }
            },
            Grid::Ready(map, textures) if !textures.usable(ctx) => {
                said_without(Why::DeviceLost);
                Grid::Without(map, Why::DeviceLost)
            }
            other => other,
        };
        // The map's occlusion is drawn whole: its grids, and its surface, which this frame's G-buffer recorded.
        let ours = state.recorded && matches!(&state.grid, Grid::Ready(map, _) if drawn == Some(map.scene));
        state.drawing = ours.then_some(if alpha { V011_ENCODE } else { 1.0 });
        ours
    })
}

/// The baked draw's program is bound (`ssao.filter_applied` in a frame [`frame`] answered true for): it gets the
/// grids, the surface, the movers and its constants. In the glass layer's run (patch 447) the frame's records are of
/// what is behind the panes: a pane reads the grids at its place, and takes no mover's shade.
pub(crate) fn shade(ctx: &Context<'_>) {
    let scene = !crate::glass_layer::lighting(ctx.thread());
    STATE.with(ctx.thread(), |state| {
        let (Grid::Ready(map, textures), Some(encode)) = (&state.grid, state.drawing) else { return };
        stage::shade(ctx, textures, encode);
        let (Texels::Ready(surface, movers), Shapes::In(shapes), Some(id)) = (&mut state.texels, &state.shapes, &state.id) else { return };
        surface.shade(ctx, id, scene);
        if !scene {
            return;
        }
        if let Err(refused) = movers.cast(ctx, surface, map.visuals, shapes, id) {
            // This frame is drawn without them; the next ones are the screen's.
            state.texels = no_texels(NoTexels::Refused(refused));
        }
    });
}

/// After the draws of a frame [`frame`] answered true for: the grids and the surface are off the context again.
pub(crate) fn drawn(ctx: &Context<'_>) {
    stage::unbound(ctx);
    surface::unbound(ctx);
    movers::unbound(ctx);
}

/// What the console is told of the loaded map's grid.
fn describe(state: &State, on: bool, line: &mut Line) {
    line.push("baked occlusion: ");
    line.push(if on { "on; " } else { "off; " });
    match &state.grid {
        Grid::NoMap => line.push("no map loaded"),
        Grid::Asked(..) => line.push("the map's grid is being read"),
        Grid::Without(_, Why::NoFile) => line.push("this map has no grids (screen-space occlusion)"),
        Grid::Without(_, Why::Refused(Refused::File(_))) => line.push("this map's grid file is not one this build reads"),
        Grid::Without(_, Why::Refused(Refused::Memory)) => line.push("no memory for this map's grid"),
        Grid::Without(_, Why::Refused(Refused::Device)) => line.push("the render device made no 3D texture for this map's grid"),
        Grid::Without(_, Why::DeviceLost) => line.push("the render device changed; this map's grid was let go"),
        Grid::Arrived(_, file) => {
            line.push("the map's grid file is in, bytes ");
            line.number(file.size() as u32);
        }
        Grid::Filling(_, fill) => {
            line.push("the map's grid is filling, layers left ");
            line.number(fill.left());
        }
        Grid::Ready(_, texture) => {
            let [near, far] = texture.layouts();
            let [x, y, z] = near.cells();
            line.push("the map's grids are loaded, near ");
            line.number(x);
            line.push(" x ");
            line.number(y);
            line.push(" x ");
            line.number(z);
            line.push(" cells of ");
            line.fixed(near.cell(), 2);
            line.push(" m, far cells of ");
            line.fixed(far.cell(), 2);
            line.push(" m, ");
            line.number((texture.bytes() >> 20) as u32);
            line.push(" MiB of video memory");
            line.push(if state.drawing.is_some() { "; the occlusion is drawn from them" } else { "; not drawn from them" });
        }
    }
    line.push("; ");
    match &state.texels {
        Texels::None => line.push("no surface asked for"),
        Texels::Asked(_) => line.push("the map's surface index is being read"),
        Texels::Without(NoTexels::NoFile) => line.push("this map has no surface (screen-space occlusion)"),
        Texels::Without(_) => line.push("this map's surface is not used (the log says why)"),
        Texels::Indexed(_) => line.push("the map's surface index is in"),
        Texels::Loading(loading, _) => {
            line.push("the map's surface is loading, bundles left ");
            line.number(loading.left());
        }
        Texels::Ready(surface, _) => {
            line.push("the map's surface is loaded, ");
            line.number((surface.bytes() >> 20) as u32);
            line.push(" MiB of video memory");
            line.push(if state.recorded { "; its records are drawn" } else { "; not drawn" });
        }
    }
    line.push("; ");
    match &state.shapes {
        Shapes::NotAsked => line.push("no movers' shapes asked for"),
        Shapes::Asked(_) => line.push("the movers' shapes are being read"),
        Shapes::Without => line.push("no movers' shapes (screen-space occlusion; the log says why)"),
        Shapes::In(file) => {
            line.push("the movers' shapes are in, KiB ");
            line.number((file.size() >> 10) as u32);
        }
    }
}

/// The console executes `srp_baked_ao_status`: it says what the loaded map has.
pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, _: &ConsoleArguments<'_>) {
    let thread = command.thread();
    let on = crate::hud_options::baked_ao(thread);
    let mut line = Line::new();
    STATE.with(thread, |state| describe(state, on, &mut line));
    console::game_line(thread, line.c_str());
    log::line(&[Piece::Text(line.text())]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_names_its_grid_file() {
        let mut room = [0; PATH];
        assert_eq!(path(b"level_07/day_4", b".aogrid\0", &mut room), Some(c"resources/baked_ao/level_07/day_4.aogrid"));
        assert_eq!(path(b"store/00ff", b".aobundle\0", &mut room), Some(c"resources/baked_ao/store/00ff.aobundle"));
        assert_eq!(path(&[b'a'; PATH], b".aogrid\0", &mut room), None);
    }
}
