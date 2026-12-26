//! Patch 619: the things of a mission that the world shows in one of two states (docs/notes/client_patch.md). The
//! match's tables, patch 600's, say where each row is and what it looks like, the rule's state which of them are turned
//! from how they began (`mission_rule::State::is_second`). Each frame the game compares what it shows with what the two
//! say and puts in or takes out what differs: so a picture is the same in every game, right after a rollback and for a
//! game that comes back, and a row is never shown twice. A row is a model of its own here, specks of light over a
//! thing that is looked for (soft yellow, pack mission-glow, only for a camera near enough:
//! `mission_rule::SceneryKind::seen_within`; those on the carried thing stand where that lies in this game's world), a
//! fire or a smoke ([`crate::mission_effects`]), or a lamp of the map, which the breakable lamps' patch darkens
//! ([`lamps_off`]).
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::{SCENERY, SceneryKind, scenery_rows};

use crate::mission_effects::{self, Effect, Wanted as WantedEffect};
use crate::mission_rule::with_rule;
use crate::mission_thing;
use crate::vostok::artefact_hunt::{ArtefactScene, HuntWorld};
use crate::vostok::camera;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptModel, KeptParticle, QueryResults, QueryTag, Serial};
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_scenery_on_loaded_entry};

/// The two states of a row: its first and its second.
const STATES: usize = 2;
const ROWS: usize = SCENERY as usize;
const KINDS: usize = SceneryKind::ALL.len();

/// The specks: the pack mission-glow's yellow copy of the idle particle of the artefact that lies to be taken.
const SPECKS: &CStr = c"fx/mission/find_glow";
/// How far above the thing's foot the specks stand, metres.
const SPECKS_ABOVE: f32 = 0.1;
/// Specks that are seen stay until the camera is this much farther than it had to be to see them, metres, so that one
/// who stands at the edge does not see them come and go.
const LINGER: f32 = 1.0;

/// What a row looks like in one of its states.
#[derive(Clone, Copy)]
enum Look {
    Model(&'static CStr),
    Specks,
}

impl Look {
    const fn path(self) -> &'static CStr {
        match self {
            Look::Model(path) => path,
            Look::Specks => SPECKS,
        }
    }
}

/// The looks of a kind in each of its states; none where nothing is there to see.
const fn looks(kind: SceneryKind) -> [Option<Look>; STATES] {
    match kind {
        SceneryKind::Papers => [Some(Look::Model(c"props/mission/papers")), None],
        SceneryKind::Pass => [Some(Look::Model(c"props/mission/pass")), None],
        SceneryKind::Key => [Some(Look::Model(c"props/mission/key")), None],
        SceneryKind::Goggles => [Some(Look::Model(c"props/mission/goggles_stand")), None],
        SceneryKind::GogglesFirst => [Some(Look::Model(c"props/mission/goggles_stand_a")), None],
        SceneryKind::GogglesBag => [Some(Look::Model(c"props/mission/goggles_bag_closed")), None],
        SceneryKind::GogglesBagOpen => [Some(Look::Model(c"props/mission/goggles_bag")), None],
        // What fire hurts stands broken in its second state.
        SceneryKind::Relay => {
            [Some(Look::Model(c"props/mission/relay")), Some(Look::Model(c"props/mission/relay_wrecked"))]
        }
        SceneryKind::Radio => {
            [Some(Look::Model(c"props/mission/radio")), Some(Look::Model(c"props/mission/radio_wrecked"))]
        }
        SceneryKind::SpecksAfar | SceneryKind::SpecksNear | SceneryKind::SpecksOnCarried => {
            [Some(Look::Specks), None]
        }
        // The map's own lamp is there; a fire's logs are the map's too.
        SceneryKind::Lamp | SceneryKind::Fire | SceneryKind::Smoke => [None, None],
    }
}

/// The kind whose row takes this one's place when both are switched in one step: a row of this kind goes out only when
/// that one's look is there to be drawn, so that no picture has neither.
const fn gives_way_to(kind: SceneryKind) -> Option<SceneryKind> {
    match kind {
        SceneryKind::GogglesBag => Some(SceneryKind::GogglesBagOpen),
        _ => None,
    }
}

/// An instance stands at one place at a time, so each row has its own, of each kind that it has been in a match
/// of this process and each of its states.
const INSTANCES: usize = KINDS * ROWS * STATES;

/// Which instance shows `row` of this kind in this state.
fn instance(kind: SceneryKind, row: usize, second: bool) -> usize {
    let kind = SceneryKind::ALL.iter().position(|&one| one == kind).unwrap_or_default();
    (kind * ROWS + row) * STATES + usize::from(second)
}

/// The kind that [`instance`] is of.
fn kind_of_instance(instance: usize) -> SceneryKind {
    SceneryKind::ALL[instance / (ROWS * STATES)]
}

/// Whether what stands in a row has to stand on: what is to come after it, in this row or in the row of the kind that
/// takes its place, is not there yet. `coming`: the kinds of the wanted rows whose look has not arrived.
fn is_held(before: Option<Placed>, wanted: Option<Placed>, loaded: &[Instance; INSTANCES],
           coming: &[Option<SceneryKind>; ROWS]) -> bool {
    match wanted {
        Some(wanted) => matches!(loaded[wanted.instance], Instance::Asked),
        None => before.and_then(|before| gives_way_to(kind_of_instance(before.instance)))
            .is_some_and(|next| coming.contains(&Some(next))),
    }
}

/// An instance: asked for when it is first to be seen, kept for the process.
#[derive(Clone, Copy)]
enum Instance {
    Unasked,
    Asked,
    Model(KeptModel),
    Particle(KeptParticle),
    /// Not in the game's data: the row shows nothing.
    Missing,
}

static LOADED: Lock<[Instance; INSTANCES]> = Lock::new([const { Instance::Unasked }; INSTANCES]);

/// An instance that is in the scene, or is to be, and where.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placed {
    instance: usize,
    at: [f32; 3],
}

/// What the world shows of each row.
type InScene = [Option<Placed>; ROWS];

static SHOWN: GameCell<InScene> = GameCell::new([None; ROWS]);

/// What is to be seen of a row.
#[derive(Clone, Copy)]
struct Wanted {
    placed: Placed,
    look: Look,
    yaw: f32,
}

/// Where a row of this kind stands: on its point of the match's table, or, for the specks on the carried thing, where
/// that lies. None: nowhere, somebody has it.
fn stands(kind: SceneryKind, point: [f32; 3], thing_lies: Option<[f32; 3]>) -> Option<[f32; 3]> {
    match kind {
        SceneryKind::SpecksOnCarried => thing_lies,
        _ => Some(point),
    }
}

/// What the rule says is to be seen of each row by a camera at `eye`, knowing where the carried thing lies and what of
/// each row is seen now.
fn wanted(thread: &Thread, eye: Option<[f32; 3]>, thing_lies: Option<[f32; 3]>, shown: InScene)
          -> [Option<Wanted>; ROWS] {
    let mut wanted = [None; ROWS];
    with_rule(thread, |rule, tables| {
        for row in scenery_rows() {
            let at = usize::from(row.get());
            wanted[at] = tables.scenery(row).zip(rule.is_second(tables, row)).and_then(|((point, scenery), second)| {
                let look = looks(scenery.kind)[usize::from(second)]?;
                let instance = instance(scenery.kind, at, second);
                let place = stands(scenery.kind, point.position(), thing_lies)?;
                let near = scenery.kind.seen_within().is_none_or(|within| {
                    let is_shown = shown[at].is_some_and(|shown| shown.instance == instance);
                    let within = if is_shown { within + LINGER } else { within };
                    eye.is_some_and(|eye| is_within(eye, place, within))
                });
                near.then_some(Wanted { placed: Placed { instance, at: place }, look, yaw: point.yaw() })
            });
        }
    });
    wanted
}

/// Every look of every row of the match's table.
fn looks_of_rows(thread: &Thread) -> [[Option<(usize, Look)>; STATES]; ROWS] {
    let mut all = [[None; STATES]; ROWS];
    with_rule(thread, |_, tables| {
        for row in scenery_rows() {
            let at = usize::from(row.get());
            let Some((_, scenery)) = tables.scenery(row) else { continue };
            let looks = looks(scenery.kind);
            all[at] = [false, true]
                .map(|second| looks[usize::from(second)].map(|look| (instance(scenery.kind, at, second), look)));
        }
    });
    all
}

/// The effect that a row of this kind shows in this state, and how far above the row's point it stands, metres.
fn effect_of(kind: SceneryKind, second: bool) -> Option<(Effect, f32)> {
    match (kind, second) {
        (SceneryKind::Fire, false) => Some((Effect::Fire, 0.0)),
        (SceneryKind::Smoke, false) => Some((Effect::Smoke, 0.0)),
        // From the middle of the wrecked set.
        (SceneryKind::Relay | SceneryKind::Radio, true) => Some((Effect::Wisp, kind.hit_box()?.height / 2.0)),
        _ => None,
    }
}

/// The fire, the smoke or the wisp that each row is to show now.
fn effects(thread: &Thread) -> [Option<WantedEffect>; ROWS] {
    let mut effects = [None; ROWS];
    with_rule(thread, |rule, tables| {
        for row in scenery_rows() {
            let state = tables.scenery(row).zip(rule.is_second(tables, row));
            effects[usize::from(row.get())] = state.and_then(|((point, scenery), second)| {
                let (effect, above) = effect_of(scenery.kind, second)?;
                let [x, y, z] = point.position();
                Some(WantedEffect { effect, at: WorldPoint::parse([x, y + above, z])? })
            });
        }
    });
    effects
}

/// The points of the rows of this kind that are now in this state.
fn points_of(thread: &Thread, kind: SceneryKind, second: bool) -> [Option<WorldPoint>; ROWS] {
    let mut points = [None; ROWS];
    with_rule(thread, |rule, tables| {
        for row in scenery_rows() {
            let of_kind = tables.scenery(row).filter(|(_, scenery)| scenery.kind == kind);
            points[usize::from(row.get())] = of_kind
                .filter(|_| rule.is_second(tables, row) == Some(second))
                .and_then(|(point, _)| WorldPoint::parse(point.position()));
        }
    });
    points
}

/// Where the mission has a lamp switched off now.
pub fn lamps_off(thread: &Thread) -> [Option<WorldPoint>; ROWS] {
    points_of(thread, SceneryKind::Lamp, true)
}

/// Where a fire of the mission burns now.
pub fn fires_on(thread: &Thread) -> [Option<WorldPoint>; ROWS] {
    points_of(thread, SceneryKind::Fire, false)
}

fn is_within(eye: [f32; 3], point: [f32; 3], metres: f32) -> bool {
    let square: f32 = eye.iter().zip(point).map(|(a, b)| (a - b) * (a - b)).sum();
    square <= metres * metres
}

/// Where the camera of the last drawn frame stood; none before the first and after a match's scene is left.
static EYE: GameCell<Option<[f32; 3]>> = GameCell::new(None);

/// update_camera has written the view of this frame.
pub fn on_viewed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(view) = camera::viewed(ctx) {
        EYE.set(ctx.thread(), Some(view.eye));
    }
    Flow::Continue
}

/// Every frame after the simulation's move: the scene is made to show what the rule says.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    mission_effects::show(thread, &world, effects(thread));
    // All asked for as soon as the match's table is here, long before a scene turns a row: also the looks of rows that
    // show nothing yet.
    for &(instance, look) in looks_of_rows(thread).iter().flatten().flatten() {
        ask(thread, instance, look);
    }
    let before = SHOWN.get(thread);
    // Asked before the rule is held: the thing's patch asks the rule in turn.
    let thing_lies = HuntWorld::of_match(thread).and_then(|world| mission_thing::lies_at(thread, &world));
    let wanted = wanted(thread, EYE.get(thread), thing_lies, before);
    if wanted.iter().all(Option::is_none) && before.iter().all(Option::is_none) {
        return Flow::Continue;
    }
    for wanted in wanted.iter().flatten() {
        ask(thread, wanted.placed.instance, wanted.look);
    }
    let Some(scene) = ArtefactScene::of(&world, thread) else { return Flow::Continue };
    let loaded = LOADED.with(thread, |loaded| *loaded);
    let coming = wanted.map(|wanted| {
        wanted.filter(|wanted| matches!(loaded[wanted.placed.instance], Instance::Asked))
            .map(|wanted| kind_of_instance(wanted.placed.instance))
    });
    let shown = core::array::from_fn(|row| {
        let held = is_held(before[row], wanted[row].map(|wanted| wanted.placed), &loaded, &coming);
        show(&scene, &loaded, before[row], wanted[row], held)
    });
    SHOWN.set(thread, shown);
    Flow::Continue
}

/// What a frame does to the scene for one row.
#[derive(Debug, PartialEq)]
enum Change {
    Nothing,
    /// The same instance, at another place.
    Move(Placed),
    /// What was there goes out, and what is wanted, if anything, comes in.
    Replace,
}

/// `held`: what is to come after what stands there has not arrived ([`is_held`]).
fn change(before: Option<Placed>, wanted: Option<Placed>, held: bool) -> Change {
    match (before, wanted) {
        (before, wanted) if before == wanted => Change::Nothing,
        (Some(before), Some(wanted)) if before.instance == wanted.instance => Change::Move(wanted),
        // The old look stands until the new one is there: never a frame with none.
        (Some(_), _) if held => Change::Nothing,
        _ => Change::Replace,
    }
}

/// One row brought to what is wanted of it: what of it is in the scene after.
fn show(scene: &ArtefactScene<'_>, loaded: &[Instance; INSTANCES], before: Option<Placed>, wanted: Option<Wanted>,
        held: bool) -> Option<Placed> {
    match change(before, wanted.map(|wanted| wanted.placed), held) {
        Change::Nothing => return before,
        Change::Move(placed) => {
            // A model's row stands on its point: only specks are ever found elsewhere.
            if let Instance::Particle(specks) = &loaded[placed.instance] {
                scene.move_upright(*specks, above(WorldPoint::parse(placed.at)?.coordinates()));
            }
            return Some(placed);
        }
        Change::Replace => {}
    }
    if let Some(before) = before {
        take_out(scene, &loaded[before.instance]);
    }
    let Wanted { placed, yaw, .. } = wanted?;
    let at = WorldPoint::parse(placed.at)?.coordinates();
    match &loaded[placed.instance] {
        Instance::Model(model) => scene.show_turned(*model, at, yaw),
        Instance::Particle(specks) => scene.play(*specks, above(at)),
        Instance::Unasked | Instance::Asked | Instance::Missing => return None,
    }
    Some(placed)
}

/// Where the specks over a thing whose foot is at `at` stand.
fn above(at: [f32; 3]) -> [f32; 3] {
    [at[0], at[1] + SPECKS_ABOVE, at[2]]
}

fn take_out(scene: &ArtefactScene<'_>, instance: &Instance) {
    match instance {
        Instance::Model(model) => scene.hide(*model),
        Instance::Particle(specks) => scene.stop(*specks),
        Instance::Unasked | Instance::Asked | Instance::Missing => {}
    }
}

/// The match's scene is left: nothing of ours stays in it.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let shown = SHOWN.get(thread);
    let world = GameWorld::at_deactivate(ctx);
    if let Some(world) = &world {
        mission_effects::end(thread, world);
    }
    if let Some(world) = &world
        && let Some(scene) = ArtefactScene::of(world, thread)
    {
        let loaded = LOADED.with(thread, |loaded| *loaded);
        for placed in shown.into_iter().flatten() {
            take_out(&scene, &loaded[placed.instance]);
        }
    }
    SHOWN.set(thread, [None; ROWS]);
    EYE.set(thread, None);
    Flow::Continue
}

fn serial(instance: usize) -> Serial {
    (0..instance).fold(Serial::FIRST, |serial, _| serial.next())
}

/// Specks are particle systems, as the effects' are, and both come back to one entry: theirs are numbered after those.
fn specks_serial(instance: usize) -> Serial {
    serial(mission_effects::INSTANCES + instance)
}

/// The instance of the specks whose query this is; none for one of the effects'.
fn specks_of(arrived: Serial) -> Option<usize> {
    (0..INSTANCES).find(|&instance| specks_serial(instance) == arrived)
}

/// Each instance is asked for once.
fn ask(thread: &Thread, instance: usize, look: Look) {
    let unasked = LOADED.with(thread, |loaded| {
        let unasked = matches!(loaded[instance], Instance::Unasked);
        if unasked {
            loaded[instance] = Instance::Asked;
        }
        unasked
    });
    if unasked {
        let entry = mission_scenery_on_loaded_entry();
        match look {
            Look::Model(_) => resources::query_model(thread, look.path(), serial(instance), entry),
            Look::Specks => resources::query_particle(thread, look.path(), specks_serial(instance), entry),
        }
    }
}

/// A model's or a particle's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let (instance, loaded) = match results.arrived(tag) {
        Arrived::Model(arrived, model) => {
            let of_model = (0..INSTANCES).find(|&instance| serial(instance) == arrived);
            (of_model, model.map(Instance::Model))
        }
        Arrived::Particle(arrived, particle) => match specks_of(arrived) {
            Some(instance) => (Some(instance), particle.map(Instance::Particle)),
            None => return mission_effects::on_loaded(results.thread(), Arrived::Particle(arrived, particle)),
        },
        other => return mission_effects::on_loaded(results.thread(), other),
    };
    let Some(instance) = instance else { return };
    if loaded.is_none() {
        log::line(&[Text("mission scenery: a model or the specks did not load, so it is not seen")]);
    }
    LOADED.with(results.thread(), |all| all[instance] = loaded.unwrap_or(Instance::Missing));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fire_and_a_smoke_are_seen_while_on_and_a_wisp_over_a_destroyed_set_alone() {
        let effect = |kind, second| effect_of(kind, second).map(|(effect, _)| effect);
        assert_eq!([false, true].map(|second| effect(SceneryKind::Fire, second)), [Some(Effect::Fire), None]);
        assert_eq!([false, true].map(|second| effect(SceneryKind::Smoke, second)), [Some(Effect::Smoke), None]);
        for set in [SceneryKind::Relay, SceneryKind::Radio] {
            assert_eq!([false, true].map(|second| effect(set, second)), [None, Some(Effect::Wisp)]);
            assert!(effect_of(set, true).is_some_and(|(_, above)| above > 0.0), "over the wreck, not under it");
        }
        assert_eq!(effect(SceneryKind::Lamp, false), None);
    }

    /// A serial names one instance, so no model arrives as another's.
    #[test]
    fn every_kind_row_and_state_has_its_own_instance() {
        let mut seen = [false; INSTANCES];
        for kind in SceneryKind::ALL {
            for row in 0..ROWS {
                for second in [false, true] {
                    let at = instance(kind, row, second);
                    assert!(!seen[at]);
                    seen[at] = true;
                }
            }
        }
        assert!(seen.iter().all(|&seen| seen));
    }

    #[test]
    fn the_specks_on_the_carried_thing_stand_where_it_lies_and_nowhere_while_somebody_has_it() {
        let (start, fallen) = ([1.0, 2.0, 3.0], [4.0, 0.0, 5.0]);
        assert_eq!(stands(SceneryKind::SpecksOnCarried, start, Some(fallen)), Some(fallen));
        assert_eq!(stands(SceneryKind::SpecksOnCarried, start, None), None);
        assert_eq!(stands(SceneryKind::SpecksAfar, start, Some(fallen)), Some(start), "a find stays on its point");
    }

    #[test]
    fn what_is_shown_moves_with_its_place_and_is_replaced_only_by_another_instance() {
        let here = Placed { instance: 1, at: [0.0; 3] };
        let there = Placed { at: [1.0, 0.0, 0.0], ..here };
        assert_eq!(change(Some(here), Some(here), false), Change::Nothing);
        assert_eq!(change(Some(here), Some(there), false), Change::Move(there));
        assert_eq!(change(Some(here), Some(Placed { instance: 2, ..here }), false), Change::Replace);
        assert_eq!(change(Some(here), None, false), Change::Replace);
        assert_eq!(change(None, Some(here), false), Change::Replace);
        assert_eq!(change(None, None, false), Change::Nothing);
        // What is not there yet does not take the old one out.
        assert_eq!(change(Some(here), Some(Placed { instance: 2, ..here }), true), Change::Nothing);
        assert_eq!(change(Some(here), None, true), Change::Nothing);
    }

    #[test]
    fn each_bag_and_the_first_pair_are_there_and_then_gone() {
        let paths = |kind| looks(kind).map(|look| look.map(|look| look.path()));
        assert_eq!(paths(SceneryKind::GogglesBag), [Some(c"props/mission/goggles_bag_closed"), None]);
        assert_eq!(paths(SceneryKind::GogglesBagOpen), [Some(c"props/mission/goggles_bag"), None]);
        assert_eq!(paths(SceneryKind::GogglesFirst), [Some(c"props/mission/goggles_stand_a"), None]);
    }

    #[test]
    fn the_closed_bag_stays_until_the_open_one_can_be_drawn() {
        let closed = Placed { instance: instance(SceneryKind::GogglesBag, 0, false), at: [0.0; 3] };
        let open = instance(SceneryKind::GogglesBagOpen, 1, false);
        assert_eq!(kind_of_instance(open), SceneryKind::GogglesBagOpen);
        let mut loaded = [Instance::Unasked; INSTANCES];
        loaded[open] = Instance::Asked;
        let mut coming = [None; ROWS];
        coming[1] = Some(SceneryKind::GogglesBagOpen);
        assert!(is_held(Some(closed), None, &loaded, &coming), "switched off while the open one loads");
        assert!(!is_held(Some(closed), None, &loaded, &[None; ROWS]), "the open one is there, or is not wanted");
        let pair = Placed { instance: instance(SceneryKind::GogglesFirst, 2, false), at: [0.0; 3] };
        assert!(!is_held(Some(pair), None, &loaded, &coming), "nothing takes a pair's place");
    }
}
