//! Patch 446: a map's ambient occlusion comes from its geometry, baked into grids, the same from every view
//! (docs/notes/baked-ao.md; #4567).
//!
//! `ao-bake` writes the grids of a map's project from its static render models
//! (`baked_ao/<level>/<weather>_<mode>.aogrid` in the game data, the `ao-grid` crate). When the game asks for a
//! match's project ([`on_load`]) the map's files are asked too; as they come the render thread makes textures of them,
//! at the end of its frames ([`on_frame_ended`]). The level's own query is not ended before the bake is whole or known
//! to have a fault ([`on_query_ready`]): the loading screen stays, and no baked map is seen without its shade. From then
//! on the occlusion stage draws its two targets from the grids and nothing of the
//! map from the screen (patch 240's baked frame, ao_contact.rs: it asks [`frame`] at the stage's start, calls [`shade`] when
//! the draw's program is bound and [`drawn`] after the stage's draws): what a surface gets is the same from every
//! view (the owner, 2026-12-22: "I would expect on to be only"), and every reader of the two targets reads it.
//! The Ambient occlusion setting says who gets it (`ssao::takes_bake`): Baked AO and Baked DO. With SSAO the stage draws
//! the game's own on every map and with Off nothing, and nothing of the bake is asked for, waited for or kept
//! ([`follow`]): raised in a match, the map's files are asked, and made textures over many frames.
//!
//! Nothing stands in for the bake ([`occlusion`]). While a baked map's files load (the setting raised in a match), or when one of them is missing or
//! refused, its occlusion is absent: full light, never the screen's. A surface whose own part is wrong is absent alone
//! ([`ABSENT`](ao_grid::surface::ABSENT)), and so is the movers' shade. Each such [`Fault`] is one red console line a
//! map load, naming the map. A map that was never baked is one too, and draws the game's own occlusion.
//!
//! The grids are what a thing without texels of its own reads at its place (a player, a prop that moves, grass,
//! particles). Every surface that stands still has texels, a leaf's card, a fence and a breakable fixture too, and one
//! drawn from both sides has them for each: `ao-bake` also writes the project's index
//! (`baked_ao/<project>.aosurf`) and the bundles of its placed models' blocks (`baked_ao/store/`,
//! `ao_grid::surface`). The index is asked with the grids; the render thread makes the pages and tables, and the
//! bundles come some at a time (asked at the game's tick), packed, and are unpacked on threads of their own
//! (`bake_unpack`): no frame waits for one. While the map is drawn
//! the G-buffer pass writes each pixel's triangle record into a fourth target (`gbuffer.targets_set`,
//! `gbuffer.draw` with `baked_draw_026g.asm`, `gbuffer.models_drawn`), and the stage's draw reads the texel by it.
//!
//! The game lights a two-sided surface by the light on the side seen and, through it, by the other side's. Each part gets
//! its own side's occlusion: the occlusion target holds the more open side's, a target of the patch's how much less each
//! of the two gets, which the ambient light's programs read (the pack two-sides).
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
//! The console's `srp_baked_ao on|off` (on at every start, not saved) chooses between the map's baked occlusion and the
//! screen-space one, from the next frame: both stay loaded, to be compared. `srp_baked_ao_status` says what the loaded map has.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::bake_unpack::Taken;
use crate::vostok::baked_ao::{self as stage, Fill, Filled, GridFile, Refused, Textures};
use crate::vostok::clock::RealTime;
use crate::vostok::baked_surface::{self as surface, BundleFile, Drawn, Fed, IndexFile, Loading, ProjectVisuals, Surface, Targets};
use crate::vostok::console::{self, Command, ConsoleArguments, ConsoleCommand, Line};
use crate::vostok::dispatch::{Level, Rest};
use crate::vostok::log::{self, Piece};
use crate::vostok::movers::{self, Missing, Movers, ShapesFile};
use crate::vostok::project::{ProjectId, ProjectView};
use crate::vostok::render_stage::{self, RenderSceneId, StageSite};
use crate::vostok::resources::{self, Arrived, QueryResults, QueryTag, Serial};
use crate::vostok::ssao;
use crate::vostok::unpacking::{Begun, PackedFile, Unpacking};
use crate::vostok::world::{LoadedMap, loaded_map, named_map};
use crate::vostok::{BakedAoOnQueryReadyExit, Context, Flow, Lock, NoExit, OrigCcDelegateExecute, Thread, baked_ao_methods_vtable_handle};

const NAME: &CStr = c"srp_baked_ao_status";

static COMMAND: Command = Command::new();

/// The bytes the render thread sends a frame while a match is shown.
const FRAME_BYTES: usize = 2 << 20;

/// The occlusion target's neutral value on a 0.11 weather's scene, whose programs read 2.5 times the target
/// (`ao_contact`'s clear).
const V011_ENCODE: f32 = 102.0 / 255.0;

/// Which map a grid is for.
#[derive(Clone, Copy)]
struct Map {
    loaded: LoadedMap,
    place: Place,
}

/// Where a map's project is.
#[derive(Clone, Copy)]
enum Place {
    /// Being loaded: the loading screen is up. `held`: since when its query is done and waits for the bake.
    Loading { held: Option<RealTime> },
    /// The bake is waited for no more: the load's end is under way.
    Ending,
    In(Inserted),
}

/// A project in the world.
#[derive(Clone, Copy)]
struct Inserted {
    project: ProjectId,
    scene: RenderSceneId,
    /// The project's render visuals, read only while the grid's state names this map (the project is alive
    /// until `gone` takes the map out of the state, under the state's lock).
    visuals: ProjectVisuals,
}

impl Map {
    fn inserted(&self) -> Option<Inserted> {
        match self.place {
            Place::In(inserted) => Some(inserted),
            Place::Loading { .. } | Place::Ending => None,
        }
    }

    /// The bytes a frame may send: with no match shown there is no frame to keep short.
    fn budget(&self) -> usize {
        if self.inserted().is_some() { FRAME_BYTES } else { usize::MAX }
    }

    /// How many bundles are asked for at a time.
    fn ahead(&self) -> usize {
        if self.inserted().is_some() { 1 } else { AHEAD }
    }
}

/// The loaded map's texels (its map is the grid's).
enum Texels {
    /// No map.
    None,
    /// Its index was asked of the resources.
    Asked(Serial),
    /// The game data has no index for it.
    NoFile,
    /// Its [`Fault`] is told: the map has no baked occlusion until it is loaded again.
    Faulty,
    /// The index's bytes are in; the render thread has yet to make the pages and tables.
    Indexed(IndexFile),
    Loading(Loading, Bundles),
    Ready(Surface, Casting),
}

/// What the things that are not in the bake cast on a loaded map.
enum Casting {
    Movers(Movers),
    /// Its [`Fault`] is told: they cast nothing until the map is loaded again.
    Faulty,
}

impl Casting {
    fn movers(&mut self) -> Option<&mut Movers> {
        match self {
            Casting::Movers(movers) => Some(movers),
            Casting::Faulty => None,
        }
    }
}

/// The movers' shapes: one file for every map, asked for with the first map and kept.
enum Shapes {
    NotAsked,
    Asked(Serial),
    /// Not in the game data, or not one this build reads: its [`Fault`] is every map's.
    Without(Fault),
    In(ShapesFile),
}

/// The most bundles asked for or held at a time: 4 MiB each on average, 48 the largest, a third of that packed. How many of
/// them are held unpacked `bake_unpack::HELD` says.
const AHEAD: usize = crate::bake_unpack::MOST;

/// The bundles a loading surface wants next, the one to feed first ([`Loading::wanted`]).
struct Bundles([Bundle; AHEAD]);

enum Bundle {
    /// To be asked of the resources at a tick of the game's.
    Wanted,
    Asked(Serial),
    /// Its file is in; the bundles before it hold the memory to unpack it into.
    Packed(PackedFile),
    Unpacking(Unpacking),
    /// The render thread feeds its blocks.
    Whole(BundleFile),
}

impl Bundles {
    const NONE: Bundles = Bundles([const { Bundle::Wanted }; AHEAD]);

    /// The first was fed: the next is the first.
    fn fed(&mut self) {
        self.0[0] = Bundle::Wanted;
        self.0.rotate_left(1);
    }

    fn asked(&self, serial: Serial) -> Option<usize> {
        self.0.iter().position(|bundle| matches!(bundle, Bundle::Asked(asked) if *asked == serial))
    }

    /// Those that came begin to be unpacked as far as there is memory for it. The number of one that is refused, and why.
    /// None begins before one ahead of it: it would hold the memory of the bundle that has to be fed first, and neither
    /// would ever go.
    fn unpack(&mut self) -> Result<(), (usize, surface::Refused)> {
        for (after, bundle) in self.0.iter_mut().enumerate() {
            let file = match core::mem::replace(bundle, Bundle::Wanted) {
                Bundle::Packed(file) => file,
                begun @ (Bundle::Unpacking(_) | Bundle::Whole(_)) => {
                    *bundle = begun;
                    continue;
                }
                not_here @ (Bundle::Wanted | Bundle::Asked(_)) => {
                    *bundle = not_here;
                    return Ok(());
                }
            };
            *bundle = match Unpacking::begin(file) {
                Begun::Begun(unpacking) => Bundle::Unpacking(unpacking),
                Begun::Later(file) => {
                    *bundle = Bundle::Packed(file);
                    return Ok(());
                }
                Begun::Refused(refused) => return Err((after, refused)),
            };
        }
        Ok(())
    }
}

/// A part of the baked occlusion, as a fault names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Grids,
    Index,
    Bundle(ao_grid::surface::Id),
    Surface,
    Movers,
    RecordTarget,
}

/// Why a part is not there though its files are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Missing,
    /// Not of a format this build reads, or damaged.
    Unreadable,
    Memory,
    /// The render device made no texture, buffer or view of its size.
    Device,
    /// The render device changed under it.
    DeviceLost,
}

/// What of a map's baked occlusion is not drawn, and why: a red console line each, once a map load.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// The game data has neither grids nor an index for the map: it was never baked.
    NeverBaked,
    /// The whole map's, or for [`Part::Movers`] the movers' shade alone.
    Part(Part, Why),
    /// The map's render visuals are not the baked ones.
    OtherMap,
    /// The grids and the surface were baked from different geometry.
    OtherGeometry,
    /// A G-buffer program that does not write the triangle's record.
    Program(ProgramName),
    /// A drawn model that is not the baked one, by its render visual: its surfaces have no occlusion.
    Model(u32),
    /// A model that movers.shapes does not have, by its key: it casts nothing.
    Shape(u64),
    /// More persons in the scene than have a number: those past it lack their own body's shade.
    Crowded,
}

impl From<Refused> for Why {
    fn from(refused: Refused) -> Why {
        match refused {
            Refused::File(_) => Why::Unreadable,
            Refused::Memory => Why::Memory,
            Refused::Device => Why::Device,
        }
    }
}

impl From<surface::Refused> for Why {
    fn from(refused: surface::Refused) -> Why {
        match refused {
            surface::Refused::File(_) | surface::Refused::Block => Why::Unreadable,
            surface::Refused::Memory => Why::Memory,
            surface::Refused::Device => Why::Device,
        }
    }
}

impl From<crate::bake_unpack::Refused> for Why {
    fn from(refused: crate::bake_unpack::Refused) -> Why {
        match refused {
            crate::bake_unpack::Refused::Damaged => Why::Unreadable,
            crate::bake_unpack::Refused::Memory => Why::Memory,
        }
    }
}

impl Fault {
    fn write(self, map: &str, line: &mut Line) {
        let file = |line: &mut Line, ending: &str| {
            line.push("resources/baked_ao/");
            line.push(map);
            line.push(ending);
        };
        line.push("baked occlusion, ");
        line.push(map);
        line.push(": ");
        match self {
            Fault::NeverBaked => line.push("this map was never baked (no .aogrid, no .aosurf); the game's own occlusion is drawn"),
            Fault::Part(part, why) => {
                match part {
                    Part::Grids => file(line, ".aogrid"),
                    Part::Index => file(line, ".aosurf"),
                    Part::Bundle(id) => {
                        line.push("resources/baked_ao/store/");
                        for digit in digits(&id) {
                            line.push(core::str::from_utf8(&[digit]).unwrap_or("?"));
                        }
                        line.push(".aobundle");
                    }
                    Part::Surface => line.push("its surface's pages and tables"),
                    Part::Movers => line.push("resources/baked_ao/movers.shapes"),
                    Part::RecordTarget => line.push("the target of the triangles' records"),
                }
                line.push(match why {
                    Why::Missing => " is missing",
                    Why::Unreadable => " is not one this build reads",
                    Why::Memory => ": no memory",
                    Why::Device => ": the render device refused it",
                    Why::DeviceLost => ": the render device changed",
                });
                line.push(if part == Part::Movers { "; people and things cast no occlusion" } else { "; no occlusion is drawn" });
            }
            Fault::OtherMap => line.push("its .aosurf was baked from other render models than the map has; no occlusion is drawn"),
            Fault::OtherGeometry => line.push("its .aogrid and .aosurf are of different bakes; no occlusion is drawn"),
            Fault::Program((name, len)) => {
                line.push("the G-buffer program ");
                line.push(core::str::from_utf8(&name[..len]).unwrap_or("?"));
                line.push(" does not write the triangle's record (pack surface-id); no occlusion is drawn");
            }
            Fault::Model(visual) => {
                line.push("render model ");
                line.number(visual);
                line.push(" is not the baked one; it has no occlusion (nor has any other such model)");
            }
            Fault::Shape(key) => {
                line.push("a model is not in movers.shapes, key ");
                for at in (0..16).rev() {
                    line.push(core::str::from_utf8(&[HEX[(key >> (4 * at)) as usize & 15]]).unwrap_or("?"));
                }
                line.push("; it casts no occlusion (nor does any other such model)");
            }
            Fault::Crowded => line.push("more people in the scene than can be told apart; those past the 64th lack their own body's shade"),
        }
    }
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn digits(id: &ao_grid::surface::Id) -> [u8; 32] {
    core::array::from_fn(|at| HEX[usize::from(if at % 2 == 0 { id[at / 2] >> 4 } else { id[at / 2] & 15 })])
}

/// The loaded map's faults, one of a kind.
struct Faults {
    list: [Option<Fault>; Faults::MOST],
    /// How many of them the console was told.
    told: usize,
}

impl Faults {
    /// More than one map can have: one of each kind, a part's each its own.
    const MOST: usize = 16;
    const NONE: Faults = Faults { list: [None; Faults::MOST], told: 0 };

    fn add(&mut self, fault: Fault) {
        let same = |known: &Fault| match (known, &fault) {
            (Fault::Part(a, _), Fault::Part(b, _)) => core::mem::discriminant(a) == core::mem::discriminant(b),
            _ => core::mem::discriminant(known) == core::mem::discriminant(&fault),
        };
        for slot in &mut self.list {
            match slot {
                Some(known) if same(known) => return,
                Some(_) => {}
                None => {
                    *slot = Some(fault);
                    return;
                }
            }
        }
    }

    /// The G-buffer pass cannot write the records, without which nothing of a whole bake is drawn.
    fn unrecorded(&self) -> bool {
        self.list.iter().flatten().any(|fault| matches!(fault, Fault::Program(_) | Fault::Part(Part::RecordTarget, _)))
    }

    /// The next one the console was not told of.
    fn untold(&mut self) -> Option<Fault> {
        let fault = self.list.get(self.told).copied().flatten()?;
        self.told += 1;
        Some(fault)
    }
}

/// The loaded map's grid.
enum Grid {
    /// No match is in or being loaded.
    NoMap,
    /// The Ambient occlusion setting takes no bake, or its files are yet to be asked at the game's next tick.
    Unasked(Map),
    /// Its file was asked of the resources.
    Asked(Map, Serial),
    /// The game data has no grid for it.
    NoFile(Map),
    /// Its [`Fault`] is told: the map has no baked occlusion until it is loaded again.
    Faulty(Map),
    /// Its file's bytes are in; the render thread has yet to make the texture.
    Arrived(Map, GridFile),
    Filling(Map, Fill),
    Ready(Map, Textures),
}

impl Grid {
    fn map(&self) -> Option<Map> {
        match self {
            Grid::NoMap => None,
            Grid::Unasked(map) | Grid::Asked(map, _) | Grid::NoFile(map) | Grid::Faulty(map) | Grid::Arrived(map, _) | Grid::Filling(map, _) | Grid::Ready(map, _) => Some(*map),
        }
    }

    fn set_place(&mut self, to: Place) {
        match self {
            Grid::NoMap => {}
            Grid::Unasked(map) | Grid::Asked(map, _) | Grid::NoFile(map) | Grid::Faulty(map) | Grid::Arrived(map, _) | Grid::Filling(map, _) | Grid::Ready(map, _) => map.place = to,
        }
    }
}

/// The patch's targets for one size of the G-buffer.
enum Record {
    None,
    Made(Targets),
    /// The device refused ones of this size.
    Refused([u32; 2]),
}

impl Record {
    /// The targets of `size`, made when they are not.
    fn of(&mut self, ctx: &Context<'_>, size: [u32; 2]) -> Option<&Targets> {
        let known = match self {
            Record::Made(targets) => targets.size() == size,
            Record::Refused(refused) => *refused == size,
            Record::None => false,
        };
        if !known {
            // The old ones go first.
            *self = Record::None;
            *self = Targets::make(ctx, size).map_or(Record::Refused(size), Record::Made);
        }
        self.made()
    }

    fn made(&self) -> Option<&Targets> {
        match self {
            Record::Made(targets) => Some(targets),
            Record::None | Record::Refused(_) => None,
        }
    }
}

/// Where the target of the two sides' shares is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sides {
    /// Nowhere: every surface has the occlusion target's value on both.
    Even,
    /// The resolve's draw at hand writes it.
    Written,
    /// The ambient light's programs read it.
    Read,
}

/// What the occlusion stage draws of a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Occlusion {
    /// The game's own: a map that was never baked, no match's map, the setting on SSAO, or the console's switch off.
    Game,
    /// The map's bake.
    Baked,
    /// Full light: a baked map whose bake is not whole, or not yet.
    Absent,
}

/// How far the map's bake is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bake {
    Never,
    /// Its files are being read or made textures.
    Coming,
    Faulty,
    Whole,
}

struct State {
    grid: Grid,
    faults: Faults,
    /// The next query's serial.
    serial: Serial,
    /// What the occlusion target holds for "open" on the scene being drawn, and what is drawn into it.
    drawing: (Occlusion, f32),
    texels: Texels,
    shapes: Shapes,
    /// A surface whose map is gone: the render thread lets it go (its views may be bound until then).
    leaving: Option<Surface>,
    /// The targets of the frame, made when a map's surface is first drawn, made again at another size.
    targets: Record,
    /// Those of the glass layer's run where it is drawn at another size than the frame.
    pane_targets: Record,
    sides: Sides,
    /// Whether this frame's G-buffer wrote the triangles' records: the map's surface is drawn.
    recorded: bool,
    /// Which `render_models` are still to draw with the fourth target bound in this frame's G-buffer stage.
    recording: Recording,
}

static STATE: Lock<State> = Lock::new(State {
    grid: Grid::NoMap,
    faults: Faults::NONE,
    serial: Serial::FIRST,
    drawing: (Occlusion::Game, 1.0),
    texels: Texels::None,
    shapes: Shapes::NotAsked,
    leaving: None,
    targets: Record::None,
    pane_targets: Record::None,
    sides: Sides::Even,
    recorded: false,
    recording: Recording::Done,
});

impl State {
    /// The targets of the run of the stage being drawn, the glass layer's (`panes`) or the frame's own.
    fn drawn_targets(&self, panes: bool) -> Option<&Targets> {
        match &self.pane_targets {
            Record::Made(targets) if panes => Some(targets),
            _ => self.targets.made(),
        }
    }

    fn bake(&self) -> Bake {
        match (&self.grid, &self.texels) {
            (Grid::Unasked(_), _) => Bake::Coming,
            (Grid::NoFile(_), Texels::NoFile) => Bake::Never,
            (Grid::Faulty(_), _) | (_, Texels::Faulty) => Bake::Faulty,
            // One file of the two; until the other's answer is in, a missing one says nothing.
            (Grid::NoFile(_), Texels::Asked(_)) | (Grid::Asked(..), Texels::NoFile) => Bake::Coming,
            (Grid::NoFile(_), _) | (_, Texels::NoFile) => Bake::Faulty,
            (Grid::Ready(..), Texels::Ready(..)) => Bake::Whole,
            _ => Bake::Coming,
        }
    }

    /// Both of the map's files were asked and one of the answers came: what is missing is known once both are in.
    fn answered(&mut self) {
        match (&self.grid, &self.texels) {
            (Grid::NoFile(_), Texels::NoFile) => self.faults.add(Fault::NeverBaked),
            (Grid::NoFile(_) | Grid::Asked(..), Texels::Asked(_)) | (Grid::Asked(..), Texels::NoFile) => {}
            (Grid::NoFile(_), _) => self.faults.add(Fault::Part(Part::Grids, Why::Missing)),
            (_, Texels::NoFile) => self.faults.add(Fault::Part(Part::Index, Why::Missing)),
            _ => {}
        }
        let asked = matches!(self.grid, Grid::Asked(..)) || matches!(self.texels, Texels::Asked(_));
        if let Shapes::Without(fault) = self.shapes
            && !asked
            && self.bake() != Bake::Never
        {
            self.faults.add(fault);
        }
    }

    /// Whether the player would see more of the bake come after the map: a part of it is still on its way.
    fn coming(&self) -> bool {
        match self.bake() {
            Bake::Coming => true,
            Bake::Whole => matches!(self.shapes, Shapes::Asked(_)),
            Bake::Never | Bake::Faulty => false,
        }
    }

    /// The map's surface has a fault: it has none until it is loaded again.
    fn surface_fault(&mut self, fault: Fault) -> Texels {
        self.faults.add(fault);
        Texels::Faulty
    }
}

/// What a finished level's query does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// It waits for the bake, from the first dispatch that finds it done.
    Wait,
    /// It ends as the game's, `waited` on for the bake or not.
    Now { waited: Option<RealTime> },
}

/// A map's place and the end of its level's query, when a dispatch finds the query done: `coming`, a part of its bake
/// is still on its way; `wanted`, the Ambient occlusion setting takes it.
fn level_done(place: Place, coming: bool, wanted: bool, now: RealTime) -> (Place, End) {
    match place {
        Place::Loading { held } if coming && wanted => (Place::Loading { held: held.or(Some(now)) }, End::Wait),
        Place::Loading { held } => (Place::Ending, End::Now { waited: held }),
        Place::Ending | Place::In(_) => (place, End::Now { waited: None }),
    }
}

/// Whether a map's bake is drawn: the setting takes it and the console's switch is on.
fn on(thread: &Thread) -> bool {
    ssao::takes_bake() && crate::hud_options::baked_ao(thread)
}

/// What the stage draws of a scene: with the bake `on` ([`on`]) the bake's or nothing on a baked map, else the game's own.
fn occlusion(bake: Bake, recorded: bool, on: bool, of_map: bool) -> Occlusion {
    match bake {
        _ if !of_map || !on => Occlusion::Game,
        Bake::Never => Occlusion::Game,
        Bake::Whole if recorded => Occlusion::Baked,
        Bake::Whole | Bake::Coming | Bake::Faulty => Occlusion::Absent,
    }
}

/// Runs `f` on the state; what it found wrong is told to the console after, in red.
fn with_state<R>(thread: &Thread, f: impl FnOnce(&mut State) -> R) -> R {
    let result = STATE.with(thread, f);
    while let Some((fault, map)) = STATE.with(thread, |state| state.grid.map().and_then(|map| Some((state.faults.untold()?, map.loaded)))) {
        tell(thread, fault, &map);
    }
    result
}

fn tell(thread: &Thread, fault: Fault, map: &LoadedMap) {
    let mut line = Line::new();
    fault.write(map.name(), &mut line);
    console::game_error(thread, line.c_str());
    log::line(&[Piece::Text(line.text())]);
}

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

/// `game_world.load`: a match's project is about to be asked for, and its bake with it.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    // Missions compose extra parts into the map project (patch 623); skip baked AO so they use SSAO cleanly.
    let map = (!crate::mission_rule::running(thread))
        .then(|| named_map(thread))
        .flatten()
        .map(|loaded| Map { loaded, place: Place::Loading { held: None } });
    STATE.with(thread, |state| let_go(state, map.map_or(Grid::NoMap, Grid::Unasked)));
    follow(thread);
    Flow::Continue
}

/// `resources.query_ready`: the level's query is done. While its bake is on its way it waits, back at the end of its list
/// for the next dispatch: the loading screen stays, the match's link is served, and to the game it is a load that takes
/// longer. Every file asked is answered, one that is not in the game data too, and what a device refuses is a fault: the
/// wait ends.
pub fn on_query_ready(ctx: &mut Context<'_>) -> Flow<BakedAoOnQueryReadyExit> {
    let Some(level) = Level::at(ctx) else { return Flow::Continue };
    let thread = ctx.thread();
    let now = RealTime::now(thread);
    let end = STATE.with(thread, |state| {
        let Some(map) = state.grid.map() else { return End::Now { waited: None } };
        let (place, end) = level_done(map.place, state.coming(), ssao::takes_bake(), now);
        state.grid.set_place(place);
        end
    });
    match end {
        End::Wait => match level.put_off(ctx) {
            Rest::Next => Flow::Continue,
            Rest::Done => Flow::Exit(BakedAoOnQueryReadyExit::Left),
        },
        End::Now { waited } => {
            if let Some(since) = waited {
                log::line(&[Piece::Text("baked_ao: the level waited for its bake, ms "), Piece::Dec(now.since(since))]);
            }
            Flow::Continue
        }
    }
}

/// project.insert: a match's project is in. (The lobby's scenes are no map.)
pub fn on_project_insert(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if crate::mission_rule::running(thread) {
        STATE.with(thread, |state| let_go(state, Grid::NoMap));
        return Flow::Continue;
    }
    let Some(loaded) = loaded_map(thread) else { return Flow::Continue };
    let project = ProjectView::at_insert(ctx).expect("project.insert's project");
    let Some(scene) = project.render_scene() else { return Flow::Continue };
    let inserted = Inserted { project: project.id(), scene, visuals: project.baked_visuals() };
    with_state(thread, |state| {
        if !state.grid.map().is_some_and(|map| map.loaded.name() == loaded.name()) {
            let_go(state, Grid::Unasked(Map { loaded, place: Place::In(inserted) }));
            return;
        }
        state.grid.set_place(Place::In(inserted));
        let known = match &state.texels {
            Texels::Loading(loading, _) => loading.of_project(inserted.visuals),
            Texels::Ready(surface, _) => surface.of_project(inserted.visuals),
            // Looked at when the index comes to the render thread.
            Texels::None | Texels::Asked(_) | Texels::NoFile | Texels::Faulty | Texels::Indexed(_) => true,
        };
        if !known {
            retire(state);
            state.texels = state.surface_fault(Fault::OtherMap);
        }
    });
    follow(thread);
    Flow::Continue
}

/// Nothing of a map's bake is kept.
fn let_go(state: &mut State, grid: Grid) {
    state.grid = grid;
    state.faults = Faults::NONE;
    retire(state);
}

/// The Ambient occlusion setting as it is now: Off or SSAO, nothing of the map's bake is kept; else its files are asked for.
fn follow(thread: &Thread) {
    let wanted = ssao::takes_bake();
    let asked = STATE.with(thread, |state| {
        let map = state.grid.map()?;
        match (wanted, &state.grid) {
            (false, Grid::Unasked(_)) => return None,
            (false, _) => {
                let_go(state, Grid::Unasked(map));
                return None;
            }
            (true, Grid::Unasked(_)) => {}
            (true, _) => return None,
        }
        let serial = state.serial;
        let index_serial = serial.next();
        let shapes_serial = index_serial.next();
        state.serial = shapes_serial.next();
        state.grid = Grid::Asked(map, serial);
        state.texels = Texels::Asked(index_serial);
        let shapes = matches!(state.shapes, Shapes::NotAsked);
        if shapes {
            state.shapes = Shapes::Asked(shapes_serial);
        }
        Some((map.loaded, [serial, index_serial], shapes.then_some(shapes_serial)))
    });
    let Some((loaded, [serial, index_serial], shapes_serial)) = asked else { return };
    let (mut room, mut index_room) = ([0; PATH], [0; PATH]);
    let name = loaded.name().as_bytes();
    let (Some(path), Some(index_path)) = (path(name, b".aogrid\0", &mut room), path(name, b".aosurf\0", &mut index_room)) else { return };
    resources::query_data(thread, path, serial, crate::vostok::baked_ao_on_loaded_entry());
    resources::query_data(thread, index_path, index_serial, crate::vostok::baked_ao_on_loaded_entry());
    if let Some(serial) = shapes_serial {
        resources::query_data(thread, SHAPES, serial, crate::vostok::baked_ao_on_loaded_entry());
    }
}

/// The map's texels are let go: a surface that may be drawn goes to the render thread for that.
fn retire(state: &mut State) {
    if let Texels::Ready(surface, _) = core::mem::replace(&mut state.texels, Texels::None)
        && let Some(older) = state.leaving.replace(surface)
    {
        // Two maps gone with no frame drawn between them: the older one's views may still be bound, so it
        // is never released rather than released under the render thread.
        log::line(&[Piece::Text("baked_ao: a map's surface was not let go before the next map's; kept")]);
        core::mem::forget(older);
    }
}

/// `game.tick`: the setting is followed, and the bundles a loading surface wants are asked of the resources.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    STATE.with(thread, |state| {
        // A tick after the load's end with no project in: the game gave the match up (the lobby had moved on).
        if state.grid.map().is_some_and(|map| matches!(map.place, Place::Ending)) {
            let_go(state, Grid::NoMap);
        }
    });
    follow(thread);
    while let Some((serial, id)) = STATE.with(thread, next_bundle) {
        let mut name = [0u8; 6 + 32];
        name[..6].copy_from_slice(b"store/");
        name[6..].copy_from_slice(&digits(&id));
        let mut room = [0; PATH];
        let path = path(&name, b".aobundle\0", &mut room).expect("a bundle's path fits");
        resources::query_data(thread, path, serial, crate::vostok::baked_ao_on_loaded_entry());
    }
    Flow::Continue
}

/// The next bundle to ask for, now asked with this serial.
fn next_bundle(state: &mut State) -> Option<(Serial, ao_grid::surface::Id)> {
    let ahead = state.grid.map()?.ahead();
    let Texels::Loading(loading, bundles) = &mut state.texels else { return None };
    let (after, bundle) = bundles.0.iter_mut().enumerate().take(ahead).find(|(_, bundle)| matches!(bundle, Bundle::Wanted))?;
    let id = loading.wanted(after)?;
    let serial = state.serial;
    state.serial = serial.next();
    *bundle = Bundle::Asked(serial);
    Some((serial, id))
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
        (Texels::Loading(_, bundles), _) if bundles.asked(serial).is_some() => Some(Asked::Bundle),
        (_, Grid::Asked(_, asked)) if *asked == serial => Some(Asked::Grids),
        _ => None,
    });
    match asked {
        Some(Asked::Index) => {
            let file = results.data(tag, |bytes| bytes.map(IndexFile::copy_of));
            with_state(thread, |state| {
                if matches!(state.texels, Texels::Asked(asked) if asked == serial) {
                    state.texels = match file {
                        Some(Ok(file)) => Texels::Indexed(file),
                        Some(Err(refused)) => state.surface_fault(Fault::Part(Part::Index, refused.into())),
                        None => Texels::NoFile,
                    };
                    state.answered();
                }
            });
        }
        Some(Asked::Bundle) => {
            let file = results.data(tag, |bytes| bytes.map(PackedFile::copy_of));
            with_state(thread, |state| {
                let Texels::Loading(loading, bundles) = &mut state.texels else { return };
                let Some(after) = bundles.asked(serial) else { return };
                let (after, why) = match file {
                    Some(Ok(file)) => {
                        bundles.0[after] = Bundle::Packed(file);
                        match bundles.unpack() {
                            Ok(()) => return,
                            Err((after, refused)) => (after, refused.into()),
                        }
                    }
                    Some(Err(refused)) => (after, refused.into()),
                    None => (after, Why::Missing),
                };
                let id = loading.wanted(after).expect("the bundle asked for");
                state.texels = state.surface_fault(Fault::Part(Part::Bundle(id), why));
            });
        }
        Some(Asked::Shapes) => {
            let shapes = match results.data(tag, |bytes| bytes.map(ShapesFile::copy_of)) {
                Some(Ok(file)) => Shapes::In(file),
                Some(Err(refused)) => Shapes::Without(Fault::Part(Part::Movers, refused.into())),
                None => Shapes::Without(Fault::Part(Part::Movers, Why::Missing)),
            };
            with_state(thread, |state| {
                state.shapes = shapes;
                state.answered();
            });
        }
        Some(Asked::Grids) => {
            let file = results.data(tag, |bytes| bytes.map(GridFile::copy_of));
            with_state(thread, |state| {
                // A query of a map since gone, or asked again: its bytes are let go.
                let Grid::Asked(map, asked) = state.grid else { return };
                if asked != serial {
                    return;
                }
                state.grid = match file {
                    Some(Ok(file)) => {
                        let [[x, y, z], [fx, fy, fz]] = file.layouts().map(|layout| layout.cells());
                        log::line(&[
                            Piece::Text("baked_ao: the map's grid file, bytes "), Piece::Dec(file.size() as u32), Piece::Text(", near cells "),
                            Piece::Dec(x), Piece::Text(" x "), Piece::Dec(y), Piece::Text(" x "), Piece::Dec(z), Piece::Text(", far cells "),
                            Piece::Dec(fx), Piece::Text(" x "), Piece::Dec(fy), Piece::Text(" x "), Piece::Dec(fz),
                        ]);
                        Grid::Arrived(map, file)
                    }
                    Some(Err(refused)) => {
                        state.faults.add(Fault::Part(Part::Grids, refused.into()));
                        Grid::Faulty(map)
                    }
                    None => Grid::NoFile(map),
                };
                state.answered();
            });
        }
        None => {}
    }
}

fn gone(ctx: &Context<'_>, project: Option<ProjectId>) {
    STATE.with(ctx.thread(), |state| {
        if project.is_some() && state.grid.map().and_then(|map| map.inserted()).map(|inserted| inserted.project) == project {
            let_go(state, Grid::NoMap);
        }
    });
}

/// `render.frame_ended`, on the render thread after each frame, one without a scene too (the loading screen's): a surface
/// whose map is gone is let go, and what came of the map's files is made textures.
pub fn on_frame_ended(ctx: &mut Context<'_>) -> Flow<NoExit> {
    with_state(ctx.thread(), |state| {
        if let Some(surface) = state.leaving.take() {
            surface::not_drawing(ctx);
            drop(surface);
            // The next map without a bake has no use for them; one with a bake makes them again.
            state.targets = Record::None;
            state.pane_targets = Record::None;
        }
        let Some(map) = state.grid.map() else { return };
        fill(ctx, state, map.budget());
        load(ctx, state, &map);
        // The grids and the surface are one bake's: of the same geometry.
        if let (Grid::Ready(_, textures), Texels::Ready(surface, _)) = (&state.grid, &state.texels)
            && textures.geometry() != surface.geometry()
        {
            surface::not_drawing(ctx);
            state.texels = state.surface_fault(Fault::OtherGeometry);
        }
    });
    Flow::Continue
}

/// `gbuffer.targets_set`, each frame the G-buffer stage draws, on the render thread: while the map's whole baked occlusion
/// is drawn, the fourth target takes the triangles' records.
pub fn on_targets_set(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let drawn = render_stage::drawn_scene(ctx, StageSite::GbufferTargets);
    with_state(ctx.thread(), |state| {
        if state.sides != Sides::Even {
            surface::sides_unread(ctx);
            state.sides = Sides::Even;
        }
        // The render device may have been made again since the last frame.
        if matches!(&state.texels, Texels::Ready(surface, _) if !surface.usable(ctx)) {
            surface::not_drawing(ctx);
            state.texels = state.surface_fault(Fault::Part(Part::Surface, Why::DeviceLost));
        }
        if let Grid::Ready(map, textures) = &state.grid
            && !textures.usable(ctx)
        {
            state.grid = Grid::Faulty(*map);
            state.faults.add(Fault::Part(Part::Grids, Why::DeviceLost));
        }
        state.recorded = on(ctx.thread()) && matches!(&state.grid, Grid::Ready(map, _) if drawn.is_some() && map.inserted().map(|inserted| inserted.scene) == drawn) && record(ctx, state);
        state.recording = if state.recorded { Recording::FirstPerson } else { Recording::Done };
        if !state.recorded {
            surface::not_drawing(ctx);
        }
    });
    Flow::Continue
}

/// The map's grids, a frame's step further: `budget` bytes of them at most.
fn fill(ctx: &Context<'_>, state: &mut State, budget: usize) {
    let (grid, why) = match core::mem::replace(&mut state.grid, Grid::NoMap) {
        Grid::Arrived(map, file) => match Fill::begin(ctx, file) {
            Ok(fill) => (Grid::Filling(map, fill), None),
            Err(refused) => (Grid::Faulty(map), Some(refused.into())),
        },
        Grid::Filling(map, fill) => match fill.send(ctx, budget) {
            Filled::Partly(fill) => (Grid::Filling(map, fill), None),
            Filled::Whole(textures) => {
                let [[x, y, z], [fx, fy, fz]] = textures.layouts().map(|layout| layout.cells());
                log::line(&[
                    Piece::Text("baked_ao: the map's grids are loaded, near cells "), Piece::Dec(x), Piece::Text(" x "), Piece::Dec(y),
                    Piece::Text(" x "), Piece::Dec(z), Piece::Text(", far cells "), Piece::Dec(fx), Piece::Text(" x "), Piece::Dec(fy),
                    Piece::Text(" x "), Piece::Dec(fz), Piece::Text(", video memory KiB "), Piece::Dec((textures.bytes() >> 10) as u32),
                ]);
                (Grid::Ready(map, textures), None)
            }
            Filled::Lost => (Grid::Faulty(map), Some(Why::DeviceLost)),
        },
        other => (other, None),
    };
    state.grid = grid;
    if let Some(why) = why {
        state.faults.add(Fault::Part(Part::Grids, why));
    }
}

/// The map's surface, a frame's step further.
fn load(ctx: &Context<'_>, state: &mut State, map: &Map) {
    state.texels = match core::mem::replace(&mut state.texels, Texels::None) {
        // A map still being loaded is looked at when its project is in.
        Texels::Indexed(index) if map.inserted().is_some_and(|inserted| !index.of_project(inserted.visuals)) => state.surface_fault(Fault::OtherMap),
        Texels::Indexed(index) => match Loading::begin(ctx, index) {
            Ok(loading) => Texels::Loading(loading, Bundles::NONE),
            Err(surface::Refused::Block) => state.surface_fault(Fault::Part(Part::Index, Why::Unreadable)),
            Err(refused) => state.surface_fault(Fault::Part(Part::Surface, refused.into())),
        },
        Texels::Loading(loading, bundles) => feed(ctx, state, loading, bundles, map.budget()),
        other => other,
    };
}

/// The bundles that came go to the pages and the tables, in their order, `budget` bytes of them.
fn feed(ctx: &Context<'_>, state: &mut State, mut loading: Loading, mut bundles: Bundles, budget: usize) -> Texels {
    let mut sent = 0;
    loop {
        let Some(id) = loading.wanted(0) else { return ready(ctx, state, loading) };
        if let Bundle::Unpacking(unpacking) = &bundles.0[0] {
            match unpacking.take() {
                Taken::Coming => return Texels::Loading(loading, bundles),
                Taken::Whole(file) => bundles.0[0] = Bundle::Whole(file),
                Taken::Refused(refused) => return state.surface_fault(Fault::Part(Part::Bundle(id), refused.into())),
            }
        }
        let Bundle::Whole(file) = &mut bundles.0[0] else { return Texels::Loading(loading, bundles) };
        match loading.feed(ctx, file) {
            Fed::More(bytes) => {
                sent += bytes;
                if sent >= budget {
                    return Texels::Loading(loading, bundles);
                }
            }
            Fed::Bundle => {
                bundles.fed();
                if let Err((after, refused)) = bundles.unpack() {
                    let id = loading.wanted(after).expect("a bundle that came was asked for");
                    return state.surface_fault(Fault::Part(Part::Bundle(id), refused.into()));
                }
            }
            Fed::Lost => return state.surface_fault(Fault::Part(Part::Surface, Why::DeviceLost)),
            Fed::Refused(refused) => return state.surface_fault(Fault::Part(Part::Bundle(id), refused.into())),
        }
    }
}

/// The fourth target is bound for the map's surface: true when each pixel's record is written this frame.
fn record(ctx: &Context<'_>, state: &mut State) -> bool {
    let Texels::Ready(surface, _) = &state.texels else { return false };
    // With one program that does not write it, a pixel it draws would keep the record of what was drawn there before.
    if let Some(name) = WITHOUT_RECORD.with(ctx.thread(), |first| *first) {
        state.faults.add(Fault::Program(name));
        return false;
    }
    let Some(size) = surface::frame_size(ctx) else { return false };
    let Some(targets) = state.targets.of(ctx, size) else {
        state.faults.add(Fault::Part(Part::RecordTarget, Why::Device));
        return false;
    };
    if !surface.drawing(ctx) {
        state.faults.add(Fault::Part(Part::Surface, Why::Memory));
        return false;
    }
    targets.bind_records(ctx);
    true
}

/// The glass layer's panes are drawn next into the G-buffer (patch 447, its targets just set): their records go over
/// those of what is behind them, for the layer's own run of the stage.
pub(crate) fn record_panes(ctx: &Context<'_>) {
    with_state(ctx.thread(), |state| {
        if !state.recorded || !matches!(state.texels, Texels::Ready(..)) {
            return;
        }
        let Some(size) = surface::frame_size(ctx) else { return };
        let same = state.targets.made().is_some_and(|targets| targets.size() == size);
        if same {
            state.pane_targets = Record::None;
        }
        let panes = if same { state.targets.made() } else { state.pane_targets.of(ctx, size) };
        let Some(panes) = panes else {
            state.recorded = false;
            state.faults.add(Fault::Part(Part::RecordTarget, Why::Device));
            return;
        };
        if same {
            panes.add_records(ctx);
        } else {
            panes.bind_records(ctx);
        }
        surface::recording(ctx);
        state.recording = Recording::World;
    });
}

/// Every bundle is in: the surface, and room for the movers of its map.
fn ready(ctx: &Context<'_>, state: &mut State, loading: Loading) -> Texels {
    let surface = loading.finish();
    let casting = match Movers::make(ctx, &surface) {
        Ok(movers) => Casting::Movers(movers),
        Err(refused) => {
            state.faults.add(Fault::Part(Part::Movers, refused.into()));
            Casting::Faulty
        }
    };
    let movers = if let Casting::Movers(movers) = &casting { movers.bytes() } else { 0 };
    log::line(&[Piece::Text("baked_ao: the map's surface is loaded, video memory KiB "), Piece::Dec(((surface.bytes() + movers) >> 10) as u32)]);
    Texels::Ready(surface, casting)
}

/// `model.added`: a model enters the scene.
pub fn on_model_added(ctx: &mut Context<'_>) -> Flow<NoExit> {
    STATE.with(ctx.thread(), |state| {
        if let Texels::Ready(_, casting) = &mut state.texels {
            surface::model_added(ctx);
            if let Casting::Movers(movers) = casting {
                movers.added(ctx);
            }
        }
    });
    Flow::Continue
}

/// A G-buffer program's name, as much of it as the log line takes.
type ProgramName = ([u8; 40], usize);

/// The first G-buffer pixel program the game made that does not write the record: with one, a pixel it draws
/// would keep the record of whatever was drawn there before.
static WITHOUT_RECORD: Lock<Option<ProgramName>> = Lock::new(None);

/// `shader_share.pixel_created`: a G-buffer pixel program without the record's output is remembered.
pub fn on_pixel_created(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let without = crate::vostok::shaders::created_pixel_code(ctx, |name, program| {
        let family = name.strip_suffix(b".ps").unwrap_or(name);
        let records = ao_grid::surface::RECORDING.iter().any(|name| name.as_bytes() == family);
        (records && !ao_grid::surface::writes_record(program)).then(|| {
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
    with_state(ctx.thread(), |state| {
        let (Texels::Ready(surface, casting), Some(inserted)) = (&mut state.texels, state.grid.map().and_then(|map| map.inserted())) else { return };
        match surface.drawn(ctx, inserted.visuals, casting.movers()) {
            Drawn::Entered => {}
            Drawn::OtherModel(visual) => state.faults.add(Fault::Model(visual)),
            Drawn::NoPerson(refused) => {
                surface::views_changed(ctx);
                *casting = Casting::Faulty;
                state.faults.add(Fault::Part(Part::Movers, refused.into()));
            }
            Drawn::Refused(refused) => {
                // On the render thread: nothing of the surface is bound once this returns.
                surface::not_drawing(ctx);
                state.recorded = false;
                state.texels = state.surface_fault(Fault::Part(Part::Surface, refused.into()));
            }
        }
    });
    Flow::Continue
}

/// `gbuffer.models_drawn`: what the stage draws after a `render_models` reads no window.
pub fn on_models_drawn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    STATE.with(ctx.thread(), |state| {
        state.recording = match state.recording {
            Recording::FirstPerson => {
                surface::recording(ctx);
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

/// At the occlusion stage's start, each frame it draws, on the render thread: what this frame's occlusion is, for the
/// scene `drawn`; `alpha`: a 0.11 weather's.
pub(crate) fn frame(ctx: &Context<'_>, drawn: Option<RenderSceneId>, alpha: bool) -> Occlusion {
    with_state(ctx.thread(), |state| {
        let of_map = drawn.is_some() && state.grid.map().and_then(|map| map.inserted()).map(|inserted| inserted.scene) == drawn;
        let drawing = occlusion(state.bake(), state.recorded, on(ctx.thread()), of_map);
        state.drawing = (drawing, if alpha { V011_ENCODE } else { 1.0 });
        drawing
    })
}

/// The baked draw's program is bound (`ssao.filter_applied` in a frame that is not the game's own): it gets the
/// grids, the surface, the movers and its constants, or, where the bake is absent, full light alone. In the glass
/// layer's run (patch 447) the records are the panes' ([`record_panes`]) and the movers those of the frame's own run.
pub(crate) fn shade(ctx: &Context<'_>) {
    let panes = crate::glass_layer::lighting(ctx.thread());
    with_state(ctx.thread(), |state| {
        let targets = if panes { state.pane_targets.made().or(state.targets.made()) } else { state.targets.made() };
        let (Grid::Ready(map, textures), Texels::Ready(surface, casting), Some(targets), (Occlusion::Baked, encode)) =
            (&state.grid, &mut state.texels, targets, state.drawing)
        else {
            stage::absent(ctx, state.drawing.1);
            return;
        };
        stage::shade(ctx, textures, encode);
        surface.shade(ctx, targets);
        state.sides = Sides::Written;
        movers::none(ctx);
        let (Shapes::In(shapes), Casting::Movers(movers), Some(inserted)) = (&state.shapes, &mut *casting, map.inserted()) else { return };
        let cast = if panes { movers.cast_again(ctx).map(|()| Missing::default()) } else { movers.cast(ctx, surface, inserted.visuals, shapes, targets) };
        match cast {
            Ok(missing) => {
                if let Some(key) = missing.shape {
                    state.faults.add(Fault::Shape(key));
                }
                if missing.crowded {
                    state.faults.add(Fault::Crowded);
                }
            }
            Err(refused) => {
                surface::views_changed(ctx);
                *casting = Casting::Faulty;
                state.faults.add(Fault::Part(Part::Movers, refused.into()));
            }
        }
    });
}

/// `ssao.spatial_targets`: the targets of the draw [`shade`] made ready are being given to it.
pub fn on_spatial_targets(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let panes = crate::glass_layer::lighting(ctx.thread());
    STATE.with(ctx.thread(), |state| {
        if state.sides == Sides::Written
            && let Some(targets) = state.drawn_targets(panes)
        {
            // What the frame's own run left there may be the same target.
            surface::sides_unread(ctx);
            targets.bind_sides(ctx);
        }
    });
    Flow::Continue
}

/// After the draws of a frame that is not the game's own: the grids and the surface are off the context again, and the
/// lights read what each side gets.
pub(crate) fn drawn(ctx: &Context<'_>) {
    let panes = crate::glass_layer::lighting(ctx.thread());
    STATE.with(ctx.thread(), |state| {
        if state.sides == Sides::Written
            && let Some(targets) = state.drawn_targets(panes)
        {
            targets.read_sides(ctx);
            state.sides = Sides::Read;
        }
    });
    stage::unbound(ctx);
    surface::unbound(ctx);
    movers::unbound(ctx);
}

/// What the console is told of the loaded map's bake.
fn describe(state: &State, on: bool, line: &mut Line) {
    line.push("baked occlusion: ");
    line.push(if on { "on; " } else { "off (the game's own is drawn); " });
    let Some(map) = state.grid.map() else {
        line.push("no map loaded");
        return;
    };
    line.push(map.loaded.name());
    line.push(match state.bake() {
        _ if !ssao::takes_bake() => " is not looked up: Ambient occlusion is below Baked AO",
        Bake::Never => " was never baked: the game's own occlusion is drawn",
        Bake::Coming => " is loading: no occlusion until it is whole",
        Bake::Faulty => " has a bake that is not whole: no occlusion is drawn",
        Bake::Whole if state.faults.unrecorded() => " is baked, but its surfaces cannot be told apart: no occlusion is drawn",
        Bake::Whole => " is baked",
    });
    match &state.grid {
        Grid::Filling(_, fill) => {
            line.push("; grid layers left ");
            line.number(fill.left());
        }
        Grid::Ready(_, textures) => {
            line.push("; grids, cells of ");
            line.fixed(textures.layouts()[0].cell(), 2);
            line.push(" m, MiB ");
            line.number((textures.bytes() >> 20) as u32);
        }
        _ => {}
    }
    match &state.texels {
        Texels::Loading(loading, _) => {
            line.push("; bundles left ");
            line.number(loading.left());
        }
        Texels::Ready(surface, _) => {
            line.push("; surface, MiB ");
            line.number((surface.bytes() >> 20) as u32);
            line.push(if state.recorded { ", drawn" } else { ", not drawn" });
        }
        _ => {}
    }
}

/// The console executes `srp_baked_ao_status`: it says what the loaded map has, and again what is wrong with it.
pub fn on_execute(_: &OrigCcDelegateExecute, command: &mut ConsoleCommand<'_>, _: &ConsoleArguments<'_>) {
    let thread = command.thread();
    let on = crate::hud_options::baked_ao(thread);
    let mut line = Line::new();
    let (map, faults) = STATE.with(thread, |state| {
        describe(state, on, &mut line);
        (state.grid.map().map(|map| map.loaded), state.faults.list)
    });
    console::game_line(thread, line.c_str());
    log::line(&[Piece::Text(line.text())]);
    if let Some(map) = map {
        faults.into_iter().flatten().for_each(|fault| tell(thread, fault, &map));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_baked_map_never_draws_the_games_occlusion_while_it_is_on() {
        for recorded in [false, true] {
            for bake in [Bake::Coming, Bake::Faulty, Bake::Whole] {
                let drawn = occlusion(bake, recorded, true, true);
                assert_eq!(drawn, if bake == Bake::Whole && recorded { Occlusion::Baked } else { Occlusion::Absent });
                assert_eq!(occlusion(bake, recorded, false, true), Occlusion::Game);
                assert_eq!(occlusion(bake, recorded, true, false), Occlusion::Game);
            }
            assert_eq!(occlusion(Bake::Never, recorded, true, true), Occlusion::Game);
        }
    }

    #[test]
    fn a_level_waits_for_its_bake_and_then_ends_once() {
        let [first, later] = [1, 2].map(RealTime::at);
        let done = |place, coming, wanted, now| level_done(place, coming, wanted, now);
        let (place, end) = done(Place::Loading { held: None }, true, true, first);
        assert!(matches!((place, end), (Place::Loading { held: Some(since) }, End::Wait) if since == first));
        // Each dispatch asks again; the wait counts from the first.
        let (place, end) = done(place, true, true, later);
        assert!(matches!((place, end), (Place::Loading { held: Some(since) }, End::Wait) if since == first));
        for (coming, wanted) in [(false, true), (true, false), (false, false)] {
            let (place, end) = done(place, coming, wanted, later);
            assert!(matches!(place, Place::Ending));
            assert_eq!(end, End::Now { waited: Some(first) });
        }
        // Whole before the level is: no wait.
        assert_eq!(done(Place::Loading { held: None }, false, true, first).1, End::Now { waited: None });
        assert_eq!(done(Place::Ending, true, true, later).1, End::Now { waited: None });
    }

    #[test]
    fn a_fault_is_told_once() {
        let mut faults = Faults::NONE;
        let bundle = |id| Fault::Part(Part::Bundle([id; 16]), Why::Missing);
        for fault in [bundle(1), Fault::Model(3), Fault::Model(4), bundle(2), Fault::Part(Part::Movers, Why::Missing)] {
            faults.add(fault);
        }
        assert_eq!([(); 4].map(|()| faults.untold()), [Some(bundle(1)), Some(Fault::Model(3)), Some(Fault::Part(Part::Movers, Why::Missing)), None]);
        faults.add(Fault::Model(5));
        assert_eq!(faults.untold(), None);
    }

    #[test]
    fn a_fault_names_the_map_and_the_file() {
        let mut line = Line::new();
        Fault::Part(Part::Bundle([0xA5; 16]), Why::Missing).write("v011w_level_03_rain/rain_ah", &mut line);
        assert_eq!(line.text(), "baked occlusion, v011w_level_03_rain/rain_ah: resources/baked_ao/store/a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5.aobundle is missing; no occlusion is drawn");
    }

    #[test]
    fn a_map_names_its_grid_file() {
        let mut room = [0; PATH];
        assert_eq!(path(b"level_07/day_4", b".aogrid\0", &mut room), Some(c"resources/baked_ao/level_07/day_4.aogrid"));
        assert_eq!(path(b"store/00ff", b".aobundle\0", &mut room), Some(c"resources/baked_ao/store/00ff.aobundle"));
        assert_eq!(path(&[b'a'; PATH], b".aogrid\0", &mut room), None);
    }
}
