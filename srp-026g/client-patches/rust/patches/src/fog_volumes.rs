//! Patch 590: fog volumes (docs/notes/fog-volumes.md).
//!
//! Heavy smoke as particles costs by its cards: each is sorted, built and
//! lit, and drawn over the others. A fog volume costs by the screen's pixels:
//! the engine's volume-fog stage (slot 21) draws every volume of the frame in
//! one pass at half the screen's size, lit by the sun through its shadow maps
//! (shaders/sm_4_0/fog_volume.h), then lays it over the scene.
//!
//! Where they are is the project's to say: the table [`MAP_KEY`] at its root,
//! a volume a key ([`Volume::parse`]). A volume is there always, or grows by
//! stages, each brought by one of the project's damage zones: it reaches as
//! far as the zones that are on, and a new one's part comes in the stage's
//! seconds. Nothing here keeps a time of its own: a game that joins late, a
//! replay and a seek see what the zones say.
//!
//! Presentation only: nothing a match computes reads any of it.

#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::collection::BoundedVec;
use crate::vostok::config::{ConfigTable, ConfigValue};
use crate::vostok::effect_compile::{self, CompileSite, End, PassSite, Rounds};
use crate::vostok::fog_volume::{self as stage, ZonesOn};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::project::{ProjectId, ProjectView};
use crate::vostok::render_stage::{self, RenderSceneId, StageSite};
use crate::vostok::{self, Context, Flow, Lock, NoExit};

/// The key of a project config's root that holds its fog volumes.
pub const MAP_KEY: &CStr = c"srp_fog_volumes";
/// A project's volumes at most: what the programs have room for.
pub const VOLUMES: usize = 8;
/// A volume's stages at most.
const STAGES: usize = 32;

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

    /// Whether a view can show any of it: not when all its corners are
    /// outside one side of the view (`view_projection` takes a row vector to
    /// clip space).
    pub fn in_view(&self, view_projection: &[f32; 16]) -> bool {
        let m = view_projection;
        let mut outside = [true; 5];
        for corner in 0..8 {
            let [x, y, z]: [f32; 3] = core::array::from_fn(|axis| if corner >> axis & 1 == 0 { self.low[axis] } else { self.high[axis] });
            let [cx, cy, _, cw]: [f32; 4] = core::array::from_fn(|i| x * m[i] + y * m[4 + i] + z * m[8 + i] + m[12 + i]);
            for (side, out) in outside.iter_mut().zip([cw <= 0.0, cx < -cw, cx > cw, cy < -cw, cy > cw]) {
                *side &= out;
            }
        }
        !outside.contains(&true)
    }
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
    /// Its light in the shade.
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
#[derive(Clone, Copy)]
enum Extent {
    Always(Bounds),
    Grows { stages: BoundedVec<Stage, STAGES>, seconds: f32, grown: Grown },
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
    fn reach(self, stages: &BoundedVec<Stage, STAGES>) -> Option<(Bounds, f32)> {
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

#[derive(Clone, Copy)]
struct Volume {
    look: Look,
    extent: Extent,
}

/// A volume as a frame draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub bounds: Bounds,
    pub look: Look,
    /// How far its swirls have drifted, in swirls, 0 to 1.
    pub drifted: [f32; 3],
}

type Volumes = BoundedVec<Volume, VOLUMES>;
/// The volumes of a frame.
pub type Frame = BoundedVec<Drawn, VOLUMES>;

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
                let mut stages = BoundedVec::new();
                for stage in list.entries().expect("a fog volume's stages are a list").iter() {
                    let stage = stage.and_then(ConfigValue::table).expect("a fog volume's stage is a table");
                    let name = stage.required(c"zone").and_then(ConfigValue::text).expect("a fog volume's stage names its zone");
                    let zone = zone(name).unwrap_or_else(|| panic!("no damage zone {name:?} for a fog volume's stage"));
                    stages.push(Stage { zone, bounds: bounds(&stage) }).expect("a fog volume has 32 stages at most");
                }
                Extent::Grows { stages, seconds: above_0(c"seconds"), grown: Grown::Unseen }
            }
            _ => panic!("a fog volume has a box or stages, one of the two"),
        };
        Volume { look, extent }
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
        Some(Drawn { bounds, look, drifted })
    }
}

/// The map whose fog is drawn, if one with fog is loaded.
#[derive(Clone, Copy)]
enum Map {
    Clear,
    Fogged { project: ProjectId, scene: RenderSceneId, volumes: Volumes, clock: f64 },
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
    let mut volumes = Volumes::new();
    for volume in table.entries().expect("srp_fog_volumes is a table").iter() {
        let volume = volume.and_then(ConfigValue::table).expect("a fog volume is a table");
        volumes.push(Volume::parse(&volume, zone)).expect("a project has 8 fog volumes at most");
    }
    let scene = project.render_scene().expect("a project being inserted has its scene");
    log::line(&[Text("fog volumes: "), Dec(volumes.len() as u32)]);
    MAP.with(ctx.thread(), |map| *map = Map::Fogged { project: project.id(), scene, volumes, clock: 0.0 });
    Flow::Continue
}

fn gone(ctx: &Context<'_>, project: Option<ProjectId>) {
    let ended = MAP.with(ctx.thread(), |map| match *map {
        Map::Fogged { project: own, .. } if Some(own) == project => {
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
        let mut frame = Frame::new();
        for drawn in volumes.iter_mut().filter_map(|volume| volume.step(&zones, elapsed, *clock)) {
            frame.push(drawn).expect("as many as the map's volumes");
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
    /// The fog at half the screen's size.
    Fog,
    /// That over the scene.
    Apply,
}

impl Pass {
    pub const fn technique(self) -> u32 {
        match self {
            Pass::Fog => 1,
            Pass::Apply => 2,
        }
    }

    fn shader(self) -> &'static CStr {
        match self {
            Pass::Fog => c"fog_volume",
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
        Pass::Fog => vostok::FogVolumesOnTexturesExit::End,
        Pass::Apply => vostok::FogVolumesOnTexturesExit::Blend,
    })
}

/// `volume_fog.compiled`: back to the technique's start for each of ours.
pub fn on_compiled(ctx: &mut Context<'_>) -> Flow<vostok::FogVolumesOnCompiledExit> {
    use vostok::FogVolumesOnCompiledExit as Exit;
    let compiler = effect_compile::compiler_id(ctx, CompileSite::VolumeFogEnd);
    let end = ROUNDS_NOW.with(ctx.thread(), |rounds| {
        rounds.end_rounds(compiler, Pass::Fog, |pass| match pass {
            Pass::Fog => Some(Pass::Apply),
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

/// `volume_fog.execute`: the frame's volumes over its scene, whatever the
/// console says of the engine's own fog stage: a player cannot see through.
pub fn on_execute(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match SHOWN.with(ctx.thread(), |shown| *shown) {
        Shown::Nothing => stage::let_go(ctx.thread()),
        Shown::In { scene, frame } => {
            if render_stage::drawn_scene(ctx, StageSite::VolumeFog) == Some(scene) {
                stage::draw(ctx, &frame);
            }
        }
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(to: f32) -> Bounds {
        Bounds::new([0.0, 0.0, 0.0], [10.0, 5.0, to]).unwrap()
    }

    fn stages() -> BoundedVec<Stage, STAGES> {
        let mut stages = BoundedVec::new();
        for i in 0..3 {
            stages.push(Stage { zone: ZoneIndex(i), bounds: slab(10.0 * (f32::from(i) + 1.0)) }).unwrap();
        }
        stages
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
