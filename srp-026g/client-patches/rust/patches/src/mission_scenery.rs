//! Patch 619: the things of a mission that the world shows in one of two states (docs/notes/client_patch.md). The
//! match's tables, patch 600's, say where each row is and what it looks like, the rule's state which of them are turned
//! from how they began (`mission_rule::State::is_second`). Each frame the game compares what it shows with what the two
//! say and puts in or takes out what differs: so a picture is the same in every game, right after a rollback and for a
//! game that comes back, and a row is never shown twice. A row is a model of its own here, a fire or a smoke
//! ([`crate::mission_effects`]), or a lamp of the map, which the breakable lamps' patch darkens ([`lamps_off`]).
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_rule::tables::Point;
use mission_rule::{SCENERY, SceneryKind, scenery_rows};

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

/// The model of a kind in each of its states; none where nothing is there to see.
const fn models(kind: SceneryKind) -> [Option<&'static CStr>; STATES] {
    match kind {
        SceneryKind::Papers => [Some(c"props/mission/papers"), None],
        SceneryKind::Pass => [Some(c"props/mission/pass"), None],
        SceneryKind::Key => [Some(c"props/mission/key"), None],
        // What fire hurts stands broken in its second state.
        SceneryKind::Relay => [Some(c"props/mission/relay"), Some(c"props/mission/relay_wrecked")],
        SceneryKind::Radio => [Some(c"props/mission/radio"), Some(c"props/mission/radio_wrecked")],
        // The map's own lamp is there; a fire's logs are the map's too.
        SceneryKind::Lamp | SceneryKind::Fire | SceneryKind::Smoke => [None, None],
    }
}

/// A model instance stands at one place at a time, so each row has its own, of each kind that it has been in a match
/// of this process and each of its states.
const INSTANCES: usize = KINDS * ROWS * STATES;

/// Which instance shows `row` of this kind in this state.
fn instance(kind: SceneryKind, row: usize, second: bool) -> usize {
    let kind = SceneryKind::ALL.iter().position(|&one| one == kind).unwrap_or_default();
    (kind * ROWS + row) * STATES + usize::from(second)
}

/// An instance: asked for when it is first to be seen, kept for the process.
enum Instance {
    Unasked,
    Asked,
    Ready(KeptModel),
    /// Not in the game's data: the row shows nothing.
    Missing,
}

static LOADED: Lock<[Instance; INSTANCES]> = Lock::new([const { Instance::Unasked }; INSTANCES]);

/// What the world shows of each row: the instance that is in the scene.
type InScene = [Option<usize>; ROWS];

static SHOWN: GameCell<InScene> = GameCell::new([None; ROWS]);

/// What is to be seen of a row, and where.
#[derive(Clone, Copy)]
struct Wanted {
    instance: usize,
    path: &'static CStr,
    point: Point,
}

fn wanted(thread: &Thread) -> [Option<Wanted>; ROWS] {
    let mut wanted = [None; ROWS];
    with_rule(thread, |rule, tables| {
        for row in scenery_rows() {
            let at = usize::from(row.get());
            wanted[at] = tables.scenery(row).zip(rule.is_second(tables, row)).and_then(|((point, scenery), second)| {
                let path = models(scenery.kind)[usize::from(second)]?;
                Some(Wanted { instance: instance(scenery.kind, at, second), path, point })
            });
        }
    });
    wanted
}

/// The fire or the smoke that each row is to show now.
fn effects(thread: &Thread) -> [Option<WantedEffect>; ROWS] {
    let mut effects = [None; ROWS];
    with_rule(thread, |rule, tables| {
        for row in scenery_rows() {
            let on = tables.scenery(row).filter(|_| rule.is_second(tables, row) == Some(false));
            effects[usize::from(row.get())] = on.and_then(|(point, scenery)| {
                let effect = match scenery.kind {
                    SceneryKind::Fire => Effect::Fire,
                    SceneryKind::Smoke => Effect::Smoke,
                    SceneryKind::Papers
                    | SceneryKind::Pass
                    | SceneryKind::Key
                    | SceneryKind::Relay
                    | SceneryKind::Radio
                    | SceneryKind::Lamp => return None,
                };
                Some(WantedEffect { effect, at: WorldPoint::parse(point.position())? })
            });
        }
    });
    effects
}

/// Where the mission has a lamp switched off now.
pub fn lamps_off(thread: &Thread) -> [Option<WorldPoint>; ROWS] {
    let mut off = [None; ROWS];
    with_rule(thread, |rule, tables| {
        for row in scenery_rows() {
            let lamp = tables.scenery(row).filter(|(_, scenery)| scenery.kind == SceneryKind::Lamp);
            off[usize::from(row.get())] = lamp
                .filter(|_| rule.is_second(tables, row) == Some(true))
                .and_then(|(point, _)| WorldPoint::parse(point.position()));
        }
    });
    off
}

/// Every frame after the simulation's move: the scene is made to show what the rule says.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    mission_effects::show(thread, &world, effects(thread));
    let wanted = wanted(thread);
    let before = SHOWN.get(thread);
    if wanted.iter().all(Option::is_none) && before.iter().all(Option::is_none) {
        return Flow::Continue;
    }
    for wanted in wanted.iter().flatten() {
        ask(thread, wanted.instance, wanted.path);
    }
    let Some(scene) = ArtefactScene::of(&world, thread) else { return Flow::Continue };
    let shown = LOADED.with(thread, |loaded| {
        core::array::from_fn(|row| show(&scene, loaded, before[row], wanted[row]))
    });
    SHOWN.set(thread, shown);
    Flow::Continue
}

/// One row brought to what is wanted of it: the instance that is in the scene after.
fn show(scene: &ArtefactScene<'_>, loaded: &[Instance; INSTANCES], before: Option<usize>, wanted: Option<Wanted>)
        -> Option<usize> {
    if before == wanted.map(|wanted| wanted.instance) {
        return before;
    }
    if let Some(Instance::Ready(model)) = before.map(|before| &loaded[before]) {
        scene.hide(*model);
    }
    let Wanted { instance, point, .. } = wanted?;
    let Instance::Ready(model) = &loaded[instance] else { return None };
    let at = WorldPoint::parse(point.position())?;
    scene.show_turned(*model, at.coordinates(), point.yaw());
    Some(instance)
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
        LOADED.with(thread, |loaded| {
            for instance in shown.into_iter().flatten() {
                if let Instance::Ready(model) = &loaded[instance] {
                    scene.hide(*model);
                }
            }
        });
    }
    SHOWN.set(thread, [None; ROWS]);
    Flow::Continue
}

fn serial(instance: usize) -> Serial {
    (0..instance).fold(Serial::FIRST, |serial, _| serial.next())
}

/// Each instance is asked for once.
fn ask(thread: &Thread, instance: usize, path: &CStr) {
    let unasked = LOADED.with(thread, |loaded| {
        let unasked = matches!(loaded[instance], Instance::Unasked);
        if unasked {
            loaded[instance] = Instance::Asked;
        }
        unasked
    });
    if unasked {
        resources::query_model(thread, path, serial(instance), mission_scenery_on_loaded_entry());
    }
}

/// A model's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let (arrived, model) = match results.arrived(tag) {
        Arrived::Model(arrived, model) => (arrived, model),
        other => return mission_effects::on_loaded(results.thread(), other),
    };
    let Some(instance) = (0..INSTANCES).find(|&instance| serial(instance) == arrived) else { return };
    if model.is_none() {
        log::line(&[Text("mission scenery: a model did not load, so its thing is not seen")]);
    }
    LOADED.with(results.thread(), |loaded| loaded[instance] = model.map_or(Instance::Missing, Instance::Ready));
}

#[cfg(test)]
mod tests {
    use super::*;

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
