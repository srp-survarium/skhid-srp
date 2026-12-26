//! Patch 619: the things of a mission that the world shows in one of two states (docs/notes/client_patch.md). The
//! match's tables, patch 600's, say where each row is and what it looks like, the rule's state which of them are turned
//! from how they began (`mission_rule::State::is_second`). Each frame the game compares what it shows with what the two
//! say and puts in or takes out what differs: so a picture is the same in every game, right after a rollback and for a
//! game that comes back, and a row is never shown twice. A row is a model of its own here, a fire or a smoke
//! ([`crate::mission_effects`]), or a lamp of the map, which the breakable lamps' patch darkens ([`lamps_off`]).
//! Nothing is laid over a thing to point it out: no light and no particle of ours (the pins and circles of
//! [`crate::mission_pin`] and the use prompt do that).
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::{SCENERY, SceneryKind, scenery_rows};

use crate::mission_drawn;
use crate::mission_effects::{self, Effect, Wanted as WantedEffect};
use crate::mission_rule::with_rule;
use crate::vostok::artefact_hunt::ArtefactScene;
use crate::vostok::geometry::WorldPoint;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptModel, QueryResults, QueryTag, Serial};
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, Thread, mission_scenery_on_loaded_entry};

/// The two states of a row: its first and its second.
const STATES: usize = 2;
const ROWS: usize = SCENERY as usize;
const KINDS: usize = SceneryKind::ALL.len();

/// The model of a kind in each of its states; none where nothing of ours is there to see.
const fn models(kind: SceneryKind) -> [Option<&'static CStr>; STATES] {
    match kind {
        SceneryKind::Papers => [Some(c"props/mission/papers"), None],
        SceneryKind::Pass => [Some(c"props/mission/pass"), None],
        SceneryKind::Key => [Some(c"props/mission/key"), None],
        SceneryKind::Goggles => [Some(c"props/mission/goggles_stand"), None],
        SceneryKind::GogglesFirst => [Some(c"props/mission/goggles_stand_a"), None],
        SceneryKind::GogglesBag => [Some(c"props/mission/goggles_bag_closed"), None],
        SceneryKind::GogglesBagOpen => [Some(c"props/mission/goggles_bag"), None],
        // What fire hurts stands broken in its second state.
        SceneryKind::Relay => [Some(c"props/mission/relay"), Some(c"props/mission/relay_wrecked")],
        SceneryKind::Radio => [Some(c"props/mission/radio"), Some(c"props/mission/radio_wrecked")],
        SceneryKind::StashCrate => [Some(c"props/mission/stash_crate"), Some(c"props/mission/stash_crate_open")],
        // The map's own lamp is there; a fire's logs are the map's too.
        SceneryKind::Lamp | SceneryKind::Fire | SceneryKind::Smoke => [None, None],
    }
}

/// The kind whose row takes this one's place when both are switched in one step: a row of this kind goes out only when
/// that one's model is there to be drawn, so that no picture has neither.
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
/// takes its place, is not there yet. `coming`: the kinds of the wanted rows whose model has not arrived.
fn is_held(before: Option<usize>, wanted: Option<usize>, loaded: &[Instance; INSTANCES],
           coming: &[Option<SceneryKind>; ROWS]) -> bool {
    match wanted {
        Some(wanted) => matches!(loaded[wanted], Instance::Asked),
        None => before.and_then(|before| gives_way_to(kind_of_instance(before)))
            .is_some_and(|next| coming.contains(&Some(next))),
    }
}

/// An instance: asked for when it is first to be seen, kept for the process.
#[derive(Clone, Copy)]
enum Instance {
    Unasked,
    Asked,
    Model(KeptModel),
    /// Not in the game's data: the row shows nothing.
    Missing,
}

static LOADED: Lock<[Instance; INSTANCES]> = Lock::new([const { Instance::Unasked }; INSTANCES]);

/// What the world shows of each row: the instance that is in its scene, or is to be.
type InScene = [Option<usize>; ROWS];

static SHOWN: GameCell<InScene> = GameCell::new([None; ROWS]);

/// What is to be seen of a row, on its point of the match's table.
#[derive(Clone, Copy)]
struct Wanted {
    instance: usize,
    at: [f32; 3],
    yaw: f32,
}

/// What the rule says is to be seen of each row.
fn wanted(thread: &Thread) -> [Option<Wanted>; ROWS] {
    let mut wanted = [None; ROWS];
    with_rule(thread, |rule, tables| {
        for row in scenery_rows() {
            let at = usize::from(row.get());
            wanted[at] = tables.scenery(row).zip(rule.is_second(tables, row)).and_then(|((point, scenery), second)| {
                models(scenery.kind)[usize::from(second)]?;
                let instance = instance(scenery.kind, at, second);
                Some(Wanted { instance, at: point.position(), yaw: point.yaw() })
            });
        }
    });
    wanted
}

/// Every model of every row of the match's table.
fn models_of_rows(thread: &Thread) -> [[Option<(usize, &'static CStr)>; STATES]; ROWS] {
    let mut all = [[None; STATES]; ROWS];
    with_rule(thread, |_, tables| {
        for row in scenery_rows() {
            let at = usize::from(row.get());
            let Some((_, scenery)) = tables.scenery(row) else { continue };
            let models = models(scenery.kind);
            all[at] = [false, true]
                .map(|second| models[usize::from(second)].map(|model| (instance(scenery.kind, at, second), model)));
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

/// Every frame after the simulation's move: the scene is made to show what the rule says.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    mission_effects::show(thread, &world, effects(thread));
    // All asked for as soon as the match's table is here, long before a scene turns a row: also the models of rows that
    // show nothing yet.
    for &(instance, model) in models_of_rows(thread).iter().flatten().flatten() {
        ask(thread, instance, model);
    }
    let before = SHOWN.get(thread);
    let wanted = wanted(thread);
    if wanted.iter().all(Option::is_none) && before.iter().all(Option::is_none) {
        return Flow::Continue;
    }
    let Some(scene) = ArtefactScene::of(&world, thread) else { return Flow::Continue };
    let loaded = LOADED.with(thread, |loaded| *loaded);
    let coming = wanted.map(|wanted| {
        wanted.filter(|wanted| matches!(loaded[wanted.instance], Instance::Asked))
            .map(|wanted| kind_of_instance(wanted.instance))
    });
    let shown = core::array::from_fn(|row| {
        let held = is_held(before[row], wanted[row].map(|wanted| wanted.instance), &loaded, &coming);
        show(&scene, &loaded, before[row], wanted[row], held)
    });
    SHOWN.set(thread, shown);
    Flow::Continue
}

/// One row brought to what is wanted of it: what of it is in the scene after.
///
/// `held`: what is to come after what stands there has not arrived ([`is_held`]).
fn show(scene: &ArtefactScene<'_>, loaded: &[Instance; INSTANCES], before: Option<usize>, wanted: Option<Wanted>,
        held: bool) -> Option<usize> {
    // The old model stands until the new one is there: never a frame with none.
    if before == wanted.map(|wanted| wanted.instance) || (before.is_some() && held) {
        return before;
    }
    if let Some(before) = before {
        take_out(scene, &loaded[before]);
    }
    let Wanted { instance, at, yaw, .. } = wanted?;
    let at = WorldPoint::parse(at)?.coordinates();
    let Instance::Model(model) = &loaded[instance] else { return None };
    scene.show_turned(*model, at, yaw);
    Some(instance)
}

fn take_out(scene: &ArtefactScene<'_>, instance: &Instance) {
    if let Instance::Model(model) = instance {
        scene.hide(*model);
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
        for instance in shown.into_iter().flatten() {
            take_out(&scene, &loaded[instance]);
        }
    }
    SHOWN.set(thread, [None; ROWS]);
    Flow::Continue
}

fn serial(instance: usize) -> Serial {
    (0..instance).fold(Serial::FIRST, |serial, _| serial.next())
}

/// Its line for each row whose model is in the scene.
pub fn log_drawn(thread: &Thread) {
    let shown = SHOWN.get(thread);
    with_rule(thread, |_, tables| {
        for row in scenery_rows() {
            let drawn = shown[usize::from(row.get())].zip(tables.scenery(row));
            let Some((instance, (point, _))) = drawn else { continue };
            if let Some(model) = models(kind_of_instance(instance))[instance % STATES] {
                mission_drawn::line(model, ", of scenery row ", u32::from(row.get()), point.position());
            }
        }
    });
}

/// Each instance is asked for once.
fn ask(thread: &Thread, instance: usize, model: &CStr) {
    let unasked = LOADED.with(thread, |loaded| {
        let unasked = matches!(loaded[instance], Instance::Unasked);
        if unasked {
            loaded[instance] = Instance::Asked;
        }
        unasked
    });
    if unasked {
        resources::query_model(thread, model, serial(instance), mission_scenery_on_loaded_entry());
    }
}

/// A model's query came back, or one of an effect's.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let (arrived, model) = match results.arrived(tag) {
        Arrived::Model(arrived, model) => (arrived, model),
        other => return mission_effects::on_loaded(results.thread(), other),
    };
    let Some(instance) = (0..INSTANCES).find(|&instance| serial(instance) == arrived) else { return };
    if model.is_none() {
        log::line(&[Text("mission scenery: a model did not load, so it is not seen")]);
    }
    LOADED.with(results.thread(), |all| all[instance] = model.map_or(Instance::Missing, Instance::Model));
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

    #[test]
    fn a_stashs_crate_is_there_closed_and_stays_opened() {
        let crates = [Some(c"props/mission/stash_crate"), Some(c"props/mission/stash_crate_open")];
        assert_eq!(models(SceneryKind::StashCrate), crates);
    }

    #[test]
    fn each_bag_and_the_first_pair_are_there_and_then_gone() {
        assert_eq!(models(SceneryKind::GogglesBag), [Some(c"props/mission/goggles_bag_closed"), None]);
        assert_eq!(models(SceneryKind::GogglesBagOpen), [Some(c"props/mission/goggles_bag"), None]);
        assert_eq!(models(SceneryKind::GogglesFirst), [Some(c"props/mission/goggles_stand_a"), None]);
    }

    #[test]
    fn the_closed_bag_stays_until_the_open_one_can_be_drawn() {
        let closed = instance(SceneryKind::GogglesBag, 0, false);
        let open = instance(SceneryKind::GogglesBagOpen, 1, false);
        assert_eq!(kind_of_instance(open), SceneryKind::GogglesBagOpen);
        let mut loaded = [Instance::Unasked; INSTANCES];
        loaded[open] = Instance::Asked;
        let mut coming = [None; ROWS];
        coming[1] = Some(SceneryKind::GogglesBagOpen);
        assert!(is_held(Some(closed), None, &loaded, &coming), "switched off while the open one loads");
        assert!(!is_held(Some(closed), None, &loaded, &[None; ROWS]), "the open one is there, or is not wanted");
        let pair = instance(SceneryKind::GogglesFirst, 2, false);
        assert!(!is_held(Some(pair), None, &loaded, &coming), "nothing takes a pair's place");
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
}
