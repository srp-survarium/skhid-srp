//! The doors' leaves as they are seen: the map holds only their bodies, and the game draws each leaf itself, turning
//! about its hinge from the pose it left to the pose it stands in, by the time of the last tick. So every game sees the
//! same leaf, right after a rollback and for a game that comes back.

use core::ffi::CStr;

use ::mission_rule::{DOORS, Door, LeafModel, Swing, doors};

use crate::mission_rule::with_rule;
use crate::vostok::artefact_hunt::ArtefactScene;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptModel, QueryResults, QueryTag, Serial};
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread, mission_doors_on_loaded_entry};

/// The model of a leaf in the game's data: its origin the middle of its foot, its width along its own z.
const fn path(model: LeafModel) -> &'static CStr {
    match model {
        // pack courier-door
        LeafModel::Pale => c"props/courier_door/leaf",
        // pack church-door
        LeafModel::OldLeft => c"props/church_door/left",
        LeafModel::OldRight => c"props/church_door/right",
    }
}

/// The leaves that a match can have, two for each of its doors.
const LEAVES: usize = DOORS as usize * Door::LEAVES;
const MODELS: usize = LeafModel::ALL.len();

/// A model instance stands at one place at a time, so each leaf has its own of each model: asked for when a match first
/// has a leaf of that model there, kept for the process.
#[derive(Clone, Copy)]
enum Instance {
    Unasked,
    Asked,
    Ready(KeptModel),
    /// Not in the game's data: the leaf is not seen.
    Missing,
}

static LOADED: Lock<[[Instance; MODELS]; LEAVES]> = Lock::new([[Instance::Unasked; MODELS]; LEAVES]);

/// A leaf as it is drawn: its model and where it stands.
#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    model: LeafModel,
    matrix: [f32; 16],
}

/// What each leaf is drawn as now; none for one that is not in the scene.
static DRAWN: Lock<[Option<Drawn>; LEAVES]> = Lock::new([None; LEAVES]);

/// The time of the simulation's last tick, the world's milliseconds.
static NOW: Lock<u32> = Lock::new(0);

pub fn ticked(thread: &Thread, now: u32) {
    NOW.with(thread, |time| *time = now);
}

/// How each leaf of the match's doors is to be seen.
fn wanted(thread: &Thread) -> [Option<Drawn>; LEAVES] {
    let now = NOW.with(thread, |now| *now);
    let mut wanted = [None; LEAVES];
    with_rule(thread, |rule, tables| {
        for (wanted, row) in wanted.chunks_exact_mut(Door::LEAVES).zip(doors()) {
            let Some(door) = tables.door(row) else { continue };
            for (number, (wanted, leaf)) in wanted.iter_mut().zip(door.leaves()).enumerate() {
                *wanted = rule.door_swing(tables, now, row, number).map(|swing| placed(&leaf, swing));
            }
        }
    });
    wanted
}

/// The leaf's model (a row-major 4x4) with its middle at `swing` from its hinge, its width along that way.
fn placed(leaf: &Swing, [half_x, half_z]: [f32; 2]) -> Drawn {
    let [hinge_x, _, hinge_z] = leaf.hinge.position();
    let [_, foot, _] = leaf.middle(Door::SHUT);
    let long = ::ragdoll::math::sqrt(half_x * half_x + half_z * half_z);
    let (along_x, along_z) = if long > 0.0 { (half_x / long, half_z / long) } else { (1.0, 0.0) };
    let tall = f32::from(leaf.high) * Door::HEIGHT_STEP_M / leaf.model.high_m();
    let matrix = [
        along_z, 0.0, -along_x, 0.0,
        0.0, tall, 0.0, 0.0,
        along_x, 0.0, along_z, 0.0,
        hinge_x + half_x, foot, hinge_z + half_z, 1.0,
    ];
    Drawn { model: leaf.model, matrix }
}

/// Every frame after the simulation's move: each leaf is put where the rule has it.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let ctx = &*ctx;
    let thread = ctx.thread();
    let Some(world) = GameWorld::at_after_move(ctx) else { return Flow::Continue };
    let wanted = wanted(thread);
    let mut drawn = DRAWN.with(thread, |drawn| *drawn);
    if wanted == drawn {
        return Flow::Continue;
    }
    for (leaf, wanted) in wanted.iter().enumerate() {
        if let Some(wanted) = wanted {
            ask(thread, leaf, wanted.model);
        }
    }
    let Some(scene) = ArtefactScene::of(&world, thread) else { return Flow::Continue };
    let loaded = LOADED.with(thread, |loaded| *loaded);
    for ((drawn, wanted), instances) in drawn.iter_mut().zip(wanted).zip(loaded) {
        if *drawn == wanted {
            continue;
        }
        // another match can have a leaf of another model here
        if let Some(old) = drawn.filter(|old| wanted.is_none_or(|wanted| wanted.model != old.model)) {
            if let Instance::Ready(model) = instances[old.model as usize] {
                scene.hide(model);
            }
            *drawn = None;
        }
        let Some(leaf) = wanted else { continue };
        if let Instance::Ready(model) = instances[leaf.model as usize] {
            scene.show_placed(model, &leaf.matrix);
            *drawn = wanted;
        }
    }
    DRAWN.with(thread, |kept| *kept = drawn);
    Flow::Continue
}

/// The match's scene is left: nothing of ours stays in it.
pub fn on_deactivate(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let drawn = DRAWN.with(thread, |drawn| *drawn);
    if let Some(world) = GameWorld::at_deactivate(ctx)
        && let Some(scene) = ArtefactScene::of(&world, thread)
    {
        let loaded = LOADED.with(thread, |loaded| *loaded);
        for (drawn, instances) in drawn.iter().zip(loaded) {
            if let Some(Instance::Ready(model)) = drawn.map(|leaf| instances[leaf.model as usize]) {
                scene.hide(model);
            }
        }
    }
    DRAWN.with(thread, |drawn| *drawn = [None; LEAVES]);
    Flow::Continue
}

fn serial(number: usize) -> Serial {
    (0..number).fold(Serial::FIRST, |serial, _| serial.next())
}

/// The number of a leaf's instance of a model, by which its query is told apart.
fn number(leaf: usize, model: LeafModel) -> usize {
    leaf * MODELS + model as usize
}

/// Each instance is asked for once.
fn ask(thread: &Thread, leaf: usize, model: LeafModel) {
    let unasked = LOADED.with(thread, |loaded| {
        let instance = &mut loaded[leaf][model as usize];
        let unasked = matches!(instance, Instance::Unasked);
        if unasked {
            *instance = Instance::Asked;
        }
        unasked
    });
    if unasked {
        resources::query_model(thread, path(model), serial(number(leaf, model)), mission_doors_on_loaded_entry());
    }
}

/// A model's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Model(arrived, model) = results.arrived(tag) else { return };
    let mut instances = (0..LEAVES).flat_map(|leaf| LeafModel::ALL.map(|model| (leaf, model)));
    let Some((leaf, of)) = instances.find(|&(leaf, of)| serial(number(leaf, of)) == arrived) else { return };
    if model.is_none() {
        log::line(&[Text("mission doors: a leaf's model did not load, so it is not seen")]);
    }
    LOADED.with(results.thread(), |loaded| {
        loaded[leaf][of as usize] = model.map_or(Instance::Missing, Instance::Ready);
    });
}

#[cfg(test)]
mod tests {
    use ::mission_rule::tables::Point;

    use super::*;

    #[test]
    fn the_model_has_its_width_from_the_hinge_and_its_middle_at_the_leafs() {
        let point = |x, z| Point::at([x, 1.0, z], 0.0).unwrap();
        let leaf = Swing {
            hinge: point(2.0, 3.0),
            shut: point(2.56, 3.0),
            open: point(2.0, 3.56),
            high: 110,
            model: LeafModel::Pale,
        };
        let matrix = placed(&leaf, [0.0, 0.56]).matrix;
        // its own z, along which it is wide, leads from the hinge; its own x stands square to it
        let near = |from: usize, to: [f32; 3]| matrix[from..from + 3].iter().zip(to).all(|(one, other)| (one - other).abs() < 1e-5);
        assert!(near(8, [0.0, 0.0, 1.0]) && near(0, [1.0, 0.0, 0.0]) && near(4, [0.0, 1.0, 0.0]), "{matrix:?}");
        assert!(near(12, [2.0, 1.0, 3.56]), "{matrix:?}");
    }
}
