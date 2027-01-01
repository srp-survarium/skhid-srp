//! Patch 590: fog volumes (docs/notes/fog-volumes.md).
//!
//! Heavy smoke as particles costs by its cards: each is sorted, built and
//! lit, and drawn over the others. A fog volume costs by the screen's pixels:
//! the engine's volume-fog stage (slot 21) makes the fog of the whole view
//! once a frame, by depth, lit by the sun through its shadow maps
//! (shaders/sm_4_0/fog_volume.h), then lays it over the scene.
//!
//! Where they are is the project's to say: the table [`MAP_KEY`] at its root,
//! a volume a key ([`Volume::parse`]). A volume is there always, or grows by
//! stages, each brought by one of the project's damage zones: it reaches as
//! far as the zones that are on, and a new one's part comes in the stage's
//! seconds. Nothing here keeps a time of its own: a game that joins late, a
//! replay and a seek see what the zones say.
//!
//! The particles are drawn before the fog, which so lies over them all: over
//! a muzzle flash before it too. An unlit emitter that is before the fog is
//! therefore held back at the particle stage and drawn after the fog
//! ([`on_partition`]).
//!
//! Presentation only: nothing a match computes reads any of it.

#![forbid(unsafe_code)]

use alloc::vec::Vec;
use core::f32::math::sqrt;
use core::ffi::CStr;

use crate::vostok::collection::BoundedVec;
use crate::vostok::config::{ConfigTable, ConfigValue};
use crate::vostok::effect_compile::{self, CompileSite, End, PassSite, Rounds};
use crate::vostok::fog_volume::{self as stage, ZonesOn};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::project::{ProjectId, ProjectView};
use crate::vostok::render_stage::RenderSceneId;
use crate::vostok::{self, Context, Flow, Lock, NoExit, particle_draw, smoke_card};

/// The key of a project config's root that holds its fog volumes.
pub const MAP_KEY: &CStr = c"srp_fog_volumes";
/// A project's volumes at most: what the programs have room for.
pub const VOLUMES: usize = 8;

/// A box of the world, its low corner below its high one on every axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    low: [f32; 3],
    high: [f32; 3],
}

impl Bounds {
    fn new(low: [f32; 3], high: [f32; 3]) -> Option<Bounds> {
        (0..3).all(|axis| low[axis].is_finite() && high[axis].is_finite() && low[axis] < high[axis]).then_some(Bounds { low, high })
    }

    pub fn low(&self) -> [f32; 3] {
        self.low
    }

    pub fn high(&self) -> [f32; 3] {
        self.high
    }

    /// The box of a smoke grenade's cloud at `at`: its cards reach 10 m around
    /// it and 6 m up (smoke_pattern.rs; cloud_middle of fog_volume.h has the
    /// ellipsoid in it).
    pub fn of_cloud([x, y, z]: [f32; 3]) -> Bounds {
        Bounds { low: [x - 10.0, y - 2.0, z - 10.0], high: [x + 10.0, y + 6.0, z + 10.0] }
    }

    /// The box `reach` metres around a place on every axis.
    pub fn around(at: [f32; 3], reach: f32) -> Bounds {
        Bounds { low: at.map(|part| part - reach), high: at.map(|part| part + reach) }
    }

    /// `part` of the way from this box to the other.
    fn toward(&self, other: &Bounds, part: f32) -> Bounds {
        let mix = |a: [f32; 3], b: [f32; 3]| core::array::from_fn(|axis| a[axis] + (b[axis] - a[axis]) * part);
        Bounds { low: mix(self.low, other.low), high: mix(self.high, other.high) }
    }

    /// The least box with both.
    pub fn with(&self, other: &Bounds) -> Bounds {
        Bounds {
            low: core::array::from_fn(|axis| self.low[axis].min(other.low[axis])),
            high: core::array::from_fn(|axis| self.high[axis].max(other.high[axis])),
        }
    }

    /// Its corners in a view's clip space (`view_projection` takes a row
    /// vector there; w is the view depth).
    fn corners(&self, view_projection: &[f32; 16]) -> impl Iterator<Item = [f32; 4]> {
        let m = *view_projection;
        let (low, high) = (self.low, self.high);
        (0..8).map(move |corner| {
            let [x, y, z]: [f32; 3] = core::array::from_fn(|axis| if corner >> axis & 1 == 0 { low[axis] } else { high[axis] });
            core::array::from_fn(|i| x * m[i] + y * m[4 + i] + z * m[8 + i] + m[12 + i])
        })
    }

    /// Whether a view can show any of it: not when all its corners are
    /// outside one side of the view.
    pub fn in_view(&self, view_projection: &[f32; 16]) -> bool {
        let mut outside = [true; 5];
        for [cx, cy, _, cw] in self.corners(view_projection) {
            for (side, out) in outside.iter_mut().zip([cw <= 0.0, cx < -cw, cx > cw, cy < -cw, cy > cw]) {
                *side &= out;
            }
        }
        !outside.contains(&true)
    }

    /// What of a view it is in, none behind the eye. One that comes within
    /// [`Span::NEAREST`] of the eye's own plane can be anywhere across.
    pub fn span(&self, view_projection: &[f32; 16]) -> Option<Span> {
        let (mut across, mut depths, mut near) = ([f32::INFINITY, f32::NEG_INFINITY], [f32::INFINITY, f32::NEG_INFINITY], false);
        for [cx, _, _, cw] in self.corners(view_projection) {
            depths = [depths[0].min(cw), depths[1].max(cw)];
            if cw > Span::NEAREST {
                let at = (cx / cw * 0.5 + 0.5).clamp(0.0, 1.0);
                across = [across[0].min(at), across[1].max(at)];
            } else {
                near = true;
            }
        }
        (depths[1] > 0.0).then_some(Span { across: if near { [0.0, 1.0] } else { across }, depths: [depths[0].max(0.0), depths[1]] })
    }
}

/// What of a view a box is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// Across the screen: 0 its left side, 1 its right.
    pub across: [f32; 2],
    /// The view depths, in metres.
    pub depths: [f32; 2],
}

impl Span {
    /// The view depth, in metres, under which a corner says nothing of
    /// where across the screen its box is.
    const NEAREST: f32 = 0.1;
}

/// How a volume's fog looks: what the programs read of it but its box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The part of the light it takes from a ray, a metre, where it is whole.
    pub extinction: f32,
    /// The height it is whole up to; it thins out from there to the box's top.
    pub whole_to: f32,
    /// The metres it thins out over at the box's sides.
    pub edge: f32,
    /// What it scatters of the sun's light.
    pub sun: [f32; 3],
    /// What it scatters of the light of the probe it stands in, its light in
    /// the shade.
    pub shade: [f32; 3],
    /// The metres its swirls repeat after.
    pub swirl: f32,
    /// How fast they drift, metres a second.
    pub drift: [f32; 3],
}

/// One of the project's damage zones, by its place among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZoneIndex(u8);

impl ZoneIndex {
    pub fn new(index: usize) -> Option<ZoneIndex> {
        u8::try_from(index).ok().map(ZoneIndex)
    }

    pub fn get(self) -> usize {
        usize::from(self.0)
    }
}

/// A stage of a volume that grows: its box once the zone is on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stage {
    zone: ZoneIndex,
    bounds: Bounds,
}

/// How far a volume reaches.
enum Extent {
    Always(Bounds),
    Grows { stages: Vec<Stage>, seconds: f32, grown: Grown },
}

/// How many of its stages a volume has grown by, a part of one on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grown {
    /// Not looked at yet: the map is new here.
    Unseen,
    By(f32),
}

impl Grown {
    /// A frame later: `on` stages are on, and one takes `seconds` to come.
    /// Only the next stage comes by and by. A change that is more than that,
    /// a stage gone or a map just met, is a game that joined or a replay
    /// moved, not fog that spreads.
    fn step(self, on: usize, seconds: f32, elapsed: f32) -> Grown {
        let on = on as f32;
        Grown::By(match self {
            Grown::By(grown) if on >= grown && on - grown < 2.0 => (grown + elapsed / seconds).min(on),
            Grown::Unseen | Grown::By(_) => on,
        })
    }

    /// The box and how much of the fog is there: the first stage thickens in
    /// its box, each later one moves the box on to its own.
    fn reach(self, stages: &[Stage]) -> Option<(Bounds, f32)> {
        let Grown::By(grown) = self else { return None };
        let whole = grown as usize;
        let part = grown - whole as f32;
        let next = stages.get(whole).map(|stage| stage.bounds);
        match (whole.checked_sub(1).and_then(|last| stages.get(last)).map(|stage| stage.bounds), next) {
            (Some(last), Some(next)) => Some((last.toward(&next, part), 1.0)),
            (Some(last), None) => Some((last, 1.0)),
            (None, Some(next)) if part > 0.0 => Some((next, part)),
            (None, _) => None,
        }
    }
}

struct Volume {
    look: Look,
    extent: Extent,
    /// Where the probe that lights it is asked for: the middle of all it can
    /// reach, so its light does not change as it grows.
    heart: [f32; 3],
}

/// A volume as a frame draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub bounds: Bounds,
    pub look: Look,
    /// How far its swirls have drifted, in swirls, 0 to 1.
    pub drifted: [f32; 3],
    pub heart: [f32; 3],
}

/// The volumes of a frame.
pub type Volumes = BoundedVec<Drawn, VOLUMES>;

/// How much fog the mean of the swirls leaves at a place, of a volume's
/// whole: fog_there of fog_volume.h with a shape of 0.5.
fn body(volume: &Drawn, at: [f32; 3]) -> f32 {
    let (low, high, look) = (volume.bounds.low, volume.bounds.high, &volume.look);
    if at[1] <= low[1] {
        return 0.0;
    }
    let side = (at[0] - low[0]).min(high[0] - at[0]).min(at[2] - low[2]).min(high[2] - at[2]);
    let body = (side / look.edge).clamp(0.0, 1.0) * ((high[1] - at[1]) / (high[1] - look.whole_to)).clamp(0.0, 1.0);
    ((body - 0.5) * 3.5).clamp(0.0, 1.0)
}

/// The part of the way from `eye` by `way` that is in a box, 0 to 1 of it;
/// none for a way that misses it.
fn way_through(eye: [f32; 3], way: [f32; 3], bounds: &Bounds) -> Option<(f32, f32)> {
    let (mut enter, mut leave) = (0.0f32, 1.0f32);
    for axis in 0..3 {
        let (low, high) = (bounds.low[axis] - eye[axis], bounds.high[axis] - eye[axis]);
        if way[axis] == 0.0 {
            if low > 0.0 || high < 0.0 {
                return None;
            }
        } else {
            let (a, b) = (low / way[axis], high / way[axis]);
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
    }
    (enter < leave).then_some((enter, leave))
}

/// The fog between the eye and a place, as the exponent of what it lets
/// through: the walk of fog_volume.h without its swirls and its light.
fn fog_between(volumes: &Volumes, eye: [f32; 3], to: [f32; 3]) -> f32 {
    const STEPS: usize = 16;
    let way: [f32; 3] = core::array::from_fn(|axis| to[axis] - eye[axis]);
    let length = sqrt(way.iter().map(|part| part * part).sum::<f32>());
    volumes.iter().map(|volume| {
        let Some((enter, leave)) = way_through(eye, way, &volume.bounds) else { return 0.0 };
        (0..STEPS).map(|step| {
            let part = enter + (leave - enter) * (step as f32 + 0.5) / STEPS as f32;
            // Thinner right before the eye, as the walk has it.
            let near = (part * length / 1.9).clamp(0.0, 1.0);
            body(volume, core::array::from_fn(|axis| eye[axis] + way[axis] * part)) * near * near * (3.0 - 2.0 * near)
        }).sum::<f32>() * volume.look.extinction * (leave - enter) * length / STEPS as f32
    }).sum()
}

/// Whether a particle emitter is before the fog from the eye: the fog between
/// the two lets more than half through. `low` and `high`: its box; one that
/// is no box (an emitter that has drawn nothing) is not.
fn before_the_fog(volumes: &Volumes, eye: [f32; 3], low: [f32; 3], high: [f32; 3]) -> bool {
    let middle: [f32; 3] = core::array::from_fn(|axis| (low[axis] + high[axis]) * 0.5);
    middle.iter().all(|part| part.is_finite()) && fog_between(volumes, eye, middle) < core::f32::consts::LN_2
}

/// The entries of a particle stage that are drawn after the fog: the unlit
/// ones before the fog. One with a lit emitter before the fog nearer to the
/// eye stays: lit particles (a grenade's smoke) are drawn in one piece with
/// the stage, and what is behind them must be drawn before them.
fn after_fog(nearest_lit_before: Option<f32>, entry: &particle_draw::Seen, before: impl Fn(&particle_draw::Seen) -> bool) -> bool {
    !entry.lit && nearest_lit_before.is_none_or(|lit| entry.distance_squared < lit) && before(entry)
}

/// The smoke grenades' clouds the programs have room for.
pub const CLOUDS: usize = 15;

/// What a frame draws.
#[derive(Clone, Copy)]
pub struct Frame {
    pub volumes: Volumes,
    /// Where the clouds of smoke grenades lie. Their smoke is drawn before
    /// the volumes: what is behind it is drawn before it.
    pub clouds: BoundedVec<[f32; 3], CLOUDS>,
}

/// Which side of the clouds a draw is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Behind them, before the particles are drawn.
    Behind,
    /// Before them, and where there is none.
    Over,
}

/// What a probe lights: a sphere, or a box of any turn.
#[derive(Clone, Copy, Debug)]
pub struct ProbeReach {
    middle: [f32; 3],
    /// From the middle to its sides; a sphere's are its radius long.
    sides: [[f32; 3]; 3],
    round: bool,
}

impl ProbeReach {
    /// `world` as the engine keeps a matrix: the axes, then the middle.
    pub fn cuboid(world: [f32; 16]) -> ProbeReach {
        let row = |r: usize| core::array::from_fn(|axis| world[r * 4 + axis]);
        ProbeReach { middle: row(3), sides: [row(0), row(1), row(2)], round: false }
    }

    pub fn sphere(world: [f32; 16], radius: f32) -> ProbeReach {
        let side = |r: usize| core::array::from_fn(|axis| if r == axis { radius } else { 0.0 });
        ProbeReach { middle: ProbeReach::cuboid(world).middle, sides: [side(0), side(1), side(2)], round: true }
    }

    fn has(&self, at: [f32; 3]) -> bool {
        let along = self.sides.map(|side| {
            let sum = |of: &dyn Fn(usize) -> f32| (0..3).map(of).sum::<f32>();
            sum(&|i| (at[i] - self.middle[i]) * side[i]) / sum(&|i| side[i] * side[i])
        });
        if self.round { along.iter().map(|part| part * part).sum::<f32>() < 1.0 } else { along.iter().all(|part| part.abs() < 1.0) }
    }

    /// How much it lights: the sides' squares, whose order is their boxes'.
    fn size(&self) -> f32 {
        self.sides.iter().map(|side| side.iter().map(|part| part * part).sum::<f32>()).product()
    }

    /// The one that lights a place comes first: of those that have it the
    /// smallest, of the others the largest.
    pub fn before(&self, other: &ProbeReach, at: [f32; 3]) -> core::cmp::Ordering {
        match (self.has(at), other.has(at)) {
            (true, true) => self.size().total_cmp(&other.size()),
            (false, false) => other.size().total_cmp(&self.size()),
            (own, _) => other.has(at).cmp(&own),
        }
    }
}

impl Volume {
    /// From its table: the look's keys, then either `box` or `stages` with
    /// their `seconds`. `zone` finds a damage zone of the project by name.
    /// A table that is not one stops the game at the map's load.
    fn parse(table: &ConfigTable<'_>, zone: impl Fn(&CStr) -> Option<ZoneIndex>) -> Volume {
        let value = |key: &CStr| table.get(key).expect("a project's config reads");
        let number = |key: &CStr| {
            value(key).and_then(|v| v.number().ok()).filter(|n| n.is_finite()).unwrap_or_else(|| panic!("a fog volume's {key:?} is a number"))
        };
        let above_0 = |key: &CStr| Some(number(key)).filter(|n| *n > 0.0).unwrap_or_else(|| panic!("a fog volume's {key:?} is above 0"));
        let vector = |key: &CStr| {
            value(key).and_then(|v| v.vector().ok()).filter(|v| v.iter().all(|n| n.is_finite()))
                .unwrap_or_else(|| panic!("a fog volume's {key:?} is three numbers"))
        };
        let look = Look {
            extinction: above_0(c"extinction"),
            whole_to: number(c"whole_to"),
            edge: above_0(c"edge"),
            sun: vector(c"sun"),
            shade: vector(c"shade"),
            swirl: above_0(c"swirl"),
            drift: vector(c"drift"),
        };
        let bounds = |table: &ConfigTable<'_>| {
            let corner = |key: &CStr| table.required(key).and_then(ConfigValue::vector).expect("a fog volume's box has its low and high corners");
            let bounds = Bounds::new(corner(c"low"), corner(c"high")).expect("a fog volume's low corner is below its high one");
            assert!(look.whole_to < bounds.high[1], "a fog volume is whole up to a height below its box's top");
            bounds
        };
        let extent = match (value(c"box"), value(c"stages")) {
            (Some(ConfigValue::Table(whole)), None) => Extent::Always(bounds(&whole)),
            (None, Some(list)) => {
                let mut stages = Vec::new();
                for stage in list.entries().expect("a fog volume's stages are a list").iter() {
                    let stage = stage.and_then(ConfigValue::table).expect("a fog volume's stage is a table");
                    let name = stage.required(c"zone").and_then(ConfigValue::text).expect("a fog volume's stage names its zone");
                    let zone = zone(name).unwrap_or_else(|| panic!("no damage zone {name:?} for a fog volume's stage"));
                    stages.push(Stage { zone, bounds: bounds(&stage) });
                }
                assert!(!stages.is_empty(), "a fog volume's stages are one or more");
                Extent::Grows { stages, seconds: above_0(c"seconds"), grown: Grown::Unseen }
            }
            _ => panic!("a fog volume has a box or stages, one of the two"),
        };
        let whole = match &extent {
            Extent::Always(bounds) => *bounds,
            Extent::Grows { stages, .. } => stages.iter().map(|stage| stage.bounds).reduce(|all, one| all.with(&one)).expect("one or more"),
        };
        let heart = core::array::from_fn(|axis| (whole.low[axis] + whole.high[axis]) * 0.5);
        Volume { look, extent, heart }
    }

    /// A frame later, as it is drawn then; none while no stage is on.
    fn step(&mut self, zones: &ZonesOn, elapsed: f32, clock: f64) -> Option<Drawn> {
        let (bounds, thickness) = match &mut self.extent {
            Extent::Always(bounds) => (*bounds, 1.0),
            Extent::Grows { stages, seconds, grown } => {
                let on = stages.iter().take_while(|stage| zones.has(stage.zone)).count();
                *grown = grown.step(on, *seconds, elapsed);
                grown.reach(stages)?
            }
        };
        let look = Look { extinction: self.look.extinction * thickness, ..self.look };
        let drifted = look.drift.map(|speed| {
            let swirls = f64::from(speed / look.swirl) * clock;
            (swirls - (swirls as i64) as f64) as f32
        });
        Some(Drawn { bounds, look, drifted, heart: self.heart })
    }
}

/// The map whose fog is drawn, if one with fog is loaded.
enum Map {
    Clear,
    Fogged { project: ProjectId, scene: RenderSceneId, volumes: Vec<Volume>, clock: f64 },
}

static MAP: Lock<Map> = Lock::new(Map::Clear);

/// What the render thread draws: the game thread's last frame.
#[derive(Clone, Copy)]
enum Shown {
    /// No map with fog: the stage keeps no target.
    Nothing,
    In { scene: RenderSceneId, frame: Frame },
}

static SHOWN: Lock<Shown> = Lock::new(Shown::Nothing);

/// `project.insert`: the project's table, parsed once.
pub fn on_project_insert(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let project = ProjectView::at_insert(ctx).expect("project.insert's project");
    let root = project.root().ok().and_then(|root| root.table().ok()).expect("a project's config has a root table");
    let Some(table) = root.get(MAP_KEY).expect("a project's config reads") else { return Flow::Continue };
    let objects = root.get(c"client_objects").expect("a project's config reads");
    let zone = |name: &CStr| {
        let mut zones = objects.as_ref()?.as_entries()?.iter().filter_map(|object| object.ok()?.table().ok()).filter(|object| {
            matches!(object.get(c"game_object_type"), Ok(Some(ConfigValue::Text(kind))) if kind == c"damage_zone")
        });
        zones.position(|object| matches!(object.get(c"full_name"), Ok(Some(ConfigValue::Text(own))) if own == name)).and_then(ZoneIndex::new)
    };
    let mut volumes = Vec::new();
    for volume in table.entries().expect("srp_fog_volumes is a table").iter() {
        let volume = volume.and_then(ConfigValue::table).expect("a fog volume is a table");
        volumes.push(Volume::parse(&volume, zone));
    }
    assert!(volumes.len() <= VOLUMES, "a project has 8 fog volumes at most");
    let scene = project.render_scene().expect("a project being inserted has its scene");
    log::line(&[Text("fog volumes: "), Dec(volumes.len() as u32)]);
    MAP.with(ctx.thread(), |map| *map = Map::Fogged { project: project.id(), scene, volumes, clock: 0.0 });
    Flow::Continue
}

fn gone(ctx: &Context<'_>, project: Option<ProjectId>) {
    let ended = MAP.with(ctx.thread(), |map| match map {
        Map::Fogged { project: own, .. } if Some(*own) == project => {
            *map = Map::Clear;
            true
        }
        Map::Fogged { .. } | Map::Clear => false,
    });
    if ended {
        SHOWN.with(ctx.thread(), |shown| *shown = Shown::Nothing);
    }
}

/// `project.removed`.
pub fn on_project_removed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::removed(ctx));
    Flow::Continue
}

/// `project.destroy`.
pub fn on_project_destroy(ctx: &mut Context<'_>) -> Flow<NoExit> {
    gone(ctx, ProjectId::destroyed(ctx));
    Flow::Continue
}

/// `game.frame_end`: the volumes as this frame's zones have them, for the
/// render thread.
pub fn on_frame_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let elapsed = stage::frame_milliseconds(ctx) as f32 * 0.001;
    let shown = MAP.with(ctx.thread(), |map| {
        let Map::Fogged { scene, volumes, clock, .. } = map else { return None };
        *clock += f64::from(elapsed);
        let zones = ZonesOn::now(ctx.thread());
        let mut frame = Frame { volumes: BoundedVec::new(), clouds: BoundedVec::new() };
        for drawn in volumes.iter_mut().filter_map(|volume| volume.step(&zones, elapsed, *clock)) {
            frame.volumes.push(drawn).expect("as many as the map's volumes");
        }
        for cloud in smoke_card::clouds(ctx.thread(), elapsed) {
            frame.clouds.push(cloud).expect("as many as are kept");
        }
        Some(Shown::In { scene: *scene, frame })
    });
    if let Some(now) = shown {
        SHOWN.with(ctx.thread(), |shown| *shown = now);
    }
    Flow::Continue
}

// ---------------------------------------------------------------------------
// The programs.

/// The techniques appended to the engine's one, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// The fog of each slice of the view.
    Fog,
    /// Its slices summed from the eye on.
    Sum,
    /// That over the scene.
    Apply,
}

impl Pass {
    pub const fn technique(self) -> u32 {
        match self {
            Pass::Fog => 1,
            Pass::Sum => 2,
            Pass::Apply => 3,
        }
    }

    fn shader(self) -> &'static CStr {
        match self {
            Pass::Fog => c"fog_volume",
            Pass::Sum => c"fog_volume_sum",
            Pass::Apply => c"fog_volume_apply",
        }
    }
}

static ROUNDS_NOW: Lock<Rounds<Pass>> = Lock::new(Rounds::new());

fn round(ctx: &Context<'_>, site: CompileSite) -> Option<Pass> {
    let compiler = effect_compile::compiler_id(ctx, site);
    ROUNDS_NOW.with(ctx.thread(), |rounds| rounds.twins(compiler))
}

/// `volume_fog.begin_pass`: a round's own pixel program; the engine's vertex
/// program draws the box for each.
pub fn on_begin_pass(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(pass) = round(ctx, CompileSite::VolumeFogPass) {
        effect_compile::set_pixel_shader(ctx, PassSite::VolumeFog, pass.shader());
    }
    Flow::Continue
}

/// `volume_fog.textures`: a round's textures; the fog is written as it is, not
/// blended.
pub fn on_textures(ctx: &mut Context<'_>) -> Flow<vostok::FogVolumesOnTexturesExit> {
    let Some(pass) = round(ctx, CompileSite::VolumeFogTextures) else { return Flow::Continue };
    effect_compile::bind_fog_volume(ctx);
    Flow::Exit(match pass {
        Pass::Fog | Pass::Sum => vostok::FogVolumesOnTexturesExit::End,
        Pass::Apply => vostok::FogVolumesOnTexturesExit::Blend,
    })
}

/// `volume_fog.compiled`: back to the technique's start for each of ours.
pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::FogVolumesOnCompiledExit> {
    use vostok::FogVolumesOnCompiledExit as Exit;
    let compiler = effect_compile::compiler_id(ctx, CompileSite::VolumeFogEnd);
    let end = ROUNDS_NOW.with(ctx.thread(), |rounds| {
        rounds.end_rounds(compiler, Pass::Fog, |pass| match pass {
            Pass::Fog => Some(Pass::Sum),
            Pass::Sum => Some(Pass::Apply),
            Pass::Apply => None,
        })
    });
    match end {
        End::Return => Flow::Continue,
        End::Twins => Flow::Exit(match effect_compile::pass(ctx, CompileSite::VolumeFogEnd) {
            effect_compile::Pass::Building => Exit::Begin,
            effect_compile::Pass::Caching => Exit::Cached,
        }),
    }
}

/// `volume_fog.constructed`.
pub fn on_constructed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    stage::register(ctx);
    Flow::Continue
}

/// The render thread's frame, taken once for its two draws.
static TAKEN: Lock<Shown> = Lock::new(Shown::Nothing);

/// The slot before the particles', the distortion's.
const DISTORTION: usize = 19;

/// The particles are next, the frame's or those behind the panes of the glass
/// layer: what of the fog is behind the smoke of a grenade goes under it. At
/// `glass_layer.stage_done`.
pub(crate) fn before_particles(ctx: &Context<'_>) {
    let shown = SHOWN.with(ctx.thread(), |shown| *shown);
    TAKEN.with(ctx.thread(), |taken| *taken = shown);
    if let Shown::In { scene, frame } = shown
        && !frame.clouds.is_empty()
    {
        stage::draw(ctx, scene, &frame, Side::Behind);
    }
}

/// `particles.partitioned`, after patch 429's order: the stage after the
/// distortion (slot 20) is about to draw its two unlit lists around the lit
/// particles. The fog is drawn after it, over them all; the entries that are
/// before the fog leave the lists here and are drawn after the fog
/// ([`on_execute`]).
pub fn on_partition(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Shown::In { scene, frame } = TAKEN.with(ctx.thread(), |taken| *taken) else { return Flow::Continue };
    let Some((eye, volumes)) = stage::at_particles(ctx, scene, &frame) else { return Flow::Continue };
    let before = |entry: &particle_draw::Seen| before_the_fog(&volumes, eye, entry.low, entry.high);
    let mut nearest_lit = None::<f32>;
    particle_draw::for_each(ctx, |entry| {
        if entry.lit && before(&entry) {
            nearest_lit = Some(nearest_lit.map_or(entry.distance_squared, |nearest| nearest.min(entry.distance_squared)));
        }
    });
    particle_draw::hold_back(ctx, |entry| after_fog(nearest_lit, entry, before));
    Flow::Continue
}

/// `glass_layer.stage_done`.
pub fn on_stage_done(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if vostok::glass_layer::slot_done(ctx) == DISTORTION {
        before_particles(ctx);
    }
    Flow::Continue
}

/// `volume_fog.execute`: the frame's volumes over its scene, whatever the
/// console says of the engine's own fog stage: a player cannot see through.
/// Then the particles before the fog, which the particle stage held back.
pub fn on_execute(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match TAKEN.with(ctx.thread(), |taken| *taken) {
        Shown::Nothing => stage::let_go(ctx.thread()),
        Shown::In { scene, frame } => stage::draw(ctx, scene, &frame, Side::Over),
    }
    particle_draw::draw_held(ctx.thread());
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(to: f32) -> Bounds {
        Bounds::new([0.0, 0.0, 0.0], [10.0, 5.0, to]).unwrap()
    }

    fn stages() -> Vec<Stage> {
        (0..3).map(|i| Stage { zone: ZoneIndex(i), bounds: slab(10.0 * (f32::from(i) + 1.0)) }).collect()
    }

    #[test]
    fn a_box_has_a_low_and_a_high_corner() {
        assert!(Bounds::new([0.0; 3], [1.0, 1.0, 0.0]).is_none());
        assert!(Bounds::new([0.0; 3], [1.0, f32::NAN, 1.0]).is_none());
    }

    #[test]
    fn a_stage_comes_in_its_seconds_and_no_farther_than_the_zones() {
        let grown = Grown::Unseen.step(0, 15.0, 0.02);
        assert_eq!((grown, grown.reach(&stages())), (Grown::By(0.0), None));
        let first = grown.step(1, 15.0, 7.5);
        assert_eq!(first.reach(&stages()), Some((slab(10.0), 0.5)));
        let whole = first.step(1, 15.0, 100.0);
        assert_eq!(whole.reach(&stages()), Some((slab(10.0), 1.0)));
        assert_eq!(whole.step(2, 15.0, 3.0).reach(&stages()), Some((slab(12.0), 1.0)));
        assert_eq!(Grown::By(3.0).reach(&stages()), Some((slab(30.0), 1.0)));
    }

    #[test]
    fn a_late_join_and_a_seek_are_there_at_once() {
        assert_eq!(Grown::Unseen.step(3, 15.0, 0.02), Grown::By(3.0));
        assert_eq!(Grown::By(0.5).step(3, 15.0, 0.02), Grown::By(3.0));
        assert_eq!(Grown::By(2.5).step(1, 15.0, 0.02), Grown::By(1.0));
        assert_eq!(Grown::By(2.5).step(0, 15.0, 0.02).reach(&stages()), None);
    }

    #[test]
    fn a_place_has_the_light_of_the_smallest_probe_around_it() {
        let at = |x: f32, half: [f32; 3]| ProbeReach::cuboid([half[0], 0.0, 0.0, 0.0, 0.0, half[1], 0.0, 0.0, 0.0, 0.0, half[2], 0.0, x, 0.0, 0.0, 1.0]);
        let world = ProbeReach::sphere([0.0; 16], 300.0);
        let probes = [at(40.0, [2.0; 3]), at(0.0, [30.0; 3]), world, at(1.0, [9.0, 4.0, 30.0])];
        let lit = |place| (0..4).min_by(|a, b| probes[*a].before(&probes[*b], place)).expect("four");
        assert_eq!((lit([0.0; 3]), lit([0.0, 20.0, 0.0]), lit([0.0, 100.0, 0.0]), lit([0.0, 900.0, 0.0])), (3, 1, 2, 2));
    }

    fn fog() -> Volumes {
        let look = Look { extinction: 1.2, whole_to: 3.7, edge: 3.5, sun: [0.0; 3], shade: [0.0; 3], swirl: 11.0, drift: [0.0; 3] };
        let mut volumes = Volumes::new();
        volumes.push(Drawn { bounds: Bounds::new([0.0, 0.0, 0.0], [20.0, 7.4, 100.0]).unwrap(), look, drifted: [0.0; 3], heart: [0.0; 3] }).unwrap();
        volumes
    }

    #[test]
    fn the_fog_between_is_none_before_it_and_much_deep_in_it() {
        let eye = [10.0, 3.0, -10.0];
        assert_eq!(fog_between(&fog(), eye, [10.0, 3.0, -1.0]), 0.0);
        assert_eq!(fog_between(&fog(), [10.0, 9.0, -10.0], [10.0, 8.0, 50.0]), 0.0, "over its top");
        let (edge, deep) = (fog_between(&fog(), eye, [10.0, 3.0, 2.5]), fog_between(&fog(), eye, [10.0, 3.0, 10.0]));
        assert!(edge > 0.0 && edge < core::f32::consts::LN_2, "{edge}");
        assert!((deep - 1.2 * 7.75).abs() < 0.3, "{deep}: whole from 2.75 m in, half of it from 1.75 m");
    }

    #[test]
    fn an_emitter_is_before_the_fog_while_the_fog_lets_half_through() {
        let before = |eye: [f32; 3], x: f32, z: f32| before_the_fog(&fog(), eye, [x - 0.2, 2.8, z - 0.2], [x + 0.2, 3.2, z + 0.2]);
        let eye = [10.0, 3.0, -10.0];
        assert!(before(eye, 10.0, -5.0) && before(eye, 10.0, 2.5) && !before(eye, 10.0, 4.0) && !before(eye, 10.0, 30.0));
        // A flash a metre before an eye in the fog: the fog is thin before the eye.
        assert!(before([10.0, 3.0, 50.0], 10.0, 51.0) && !before([10.0, 3.0, 50.0], 10.0, 53.0));
        assert!(!before_the_fog(&fog(), eye, [f32::NAN; 3], [0.0; 3]));
    }

    #[test]
    fn an_unlit_emitter_before_the_fog_is_drawn_after_it_unless_smoke_before_the_fog_is_nearer() {
        let entry = |distance_squared: f32, lit: bool| particle_draw::Seen { low: [0.0; 3], high: [0.0; 3], distance_squared, lit };
        let (before, within) = (|_: &particle_draw::Seen| true, |_: &particle_draw::Seen| false);
        assert!(after_fog(None, &entry(100.0, false), before));
        assert!(!after_fog(None, &entry(100.0, false), within), "in the fog: under it");
        assert!(!after_fog(None, &entry(100.0, true), before), "lit: with the stage's resolve");
        assert!(after_fog(Some(400.0), &entry(100.0, false), before) && !after_fog(Some(400.0), &entry(900.0, false), before));
    }

    #[test]
    fn a_box_before_the_eye_is_a_part_of_the_screen_and_of_the_depth() {
        // clip x, y = x, y and w = z: a view along z, 90 degrees wide
        let view = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        let span = |low, high| Bounds::new(low, high).unwrap().span(&view);
        assert_eq!(span([-1.0, -1.0, 4.0], [1.0, 1.0, 8.0]), Some(Span { across: [0.375, 0.625], depths: [4.0, 8.0] }));
        assert_eq!(span([-1.0, -1.0, -5.0], [1.0, 1.0, 5.0]), Some(Span { across: [0.0, 1.0], depths: [0.0, 5.0] }), "the eye is in it");
        assert_eq!(span([-1.0, -1.0, -5.0], [1.0, 1.0, -4.0]), None);
    }

    #[test]
    fn a_box_beside_or_behind_the_view_is_not_drawn() {
        // clip x, y = x, y and w = z: a view along z, 90 degrees wide
        let view = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
        let at = |low, high| Bounds::new(low, high).unwrap().in_view(&view);
        assert!(at([-1.0, -1.0, 5.0], [1.0, 1.0, 6.0]));
        assert!(at([-1.0, -1.0, -5.0], [1.0, 1.0, 5.0]), "the eye is in it");
        assert!(!at([-1.0, -1.0, -5.0], [1.0, 1.0, -4.0]));
        assert!(!at([10.0, -1.0, 5.0], [12.0, 1.0, 6.0]));
    }
}
