//! The doors' leaves as they are seen: the map holds only their bodies, and the game draws each leaf itself, turning
//! about its hinge from the pose it left to the pose it stands in, by the time of the last tick. So every game sees the
//! same leaf, right after a rollback and for a game that comes back.

use core::ffi::CStr;

use ::mission_rule::{DOORS, Door, DoorRow, doors};

use crate::mission_rule::with_rule;
use crate::vostok::artefact_hunt::ArtefactScene;
use crate::vostok::log::{self, Piece::Text};
use crate::vostok::resources::{self, Arrived, KeptModel, QueryResults, QueryTag, Serial};
use crate::vostok::world::GameWorld;
use crate::vostok::{Context, Flow, Lock, NoExit, Thread, mission_doors_on_loaded_entry};

/// The leaf of pack `courier-door`: its origin the middle of its foot, its width along its own z.
const MODEL: &CStr = c"props/courier_door/leaf";
/// The model's height, metres: a door of another height has it stretched.
const MODEL_HIGH_M: f32 = 2.2;
const LEAVES: usize = DOORS as usize;

/// A model instance stands at one place at a time, so each door has its own: asked for when a match first has that
/// door, kept for the process.
#[derive(Clone, Copy)]
enum Instance {
    Unasked,
    Asked,
    Ready(KeptModel),
    /// Not in the game's data: the door is not seen.
    Missing,
}

static LOADED: Lock<[Instance; LEAVES]> = Lock::new([Instance::Unasked; LEAVES]);

/// Where each door's leaf is drawn now; none for one that is not in the scene.
static DRAWN: Lock<[Option<[f32; 16]>; LEAVES]> = Lock::new([None; LEAVES]);

/// The time of the simulation's last tick, the world's milliseconds.
static NOW: Lock<u32> = Lock::new(0);

pub fn ticked(thread: &Thread, now: u32) {
    NOW.with(thread, |time| *time = now);
}

/// Where the leaf of each of the match's doors is to be seen.
fn wanted(thread: &Thread) -> [Option<[f32; 16]>; LEAVES] {
    let now = NOW.with(thread, |now| *now);
    let mut wanted = [None; LEAVES];
    with_rule(thread, |rule, tables| {
        for (wanted, row) in wanted.iter_mut().zip(doors()) {
            *wanted = tables.door(row).zip(rule.door_swing(tables, now, row)).map(|(door, swing)| placed(&door, swing));
        }
    });
    wanted
}

/// The leaf's model (a row-major 4x4) with its middle at `swing` from the door's hinge, its width along that way.
fn placed(door: &Door, [half_x, half_z]: [f32; 2]) -> [f32; 16] {
    let [hinge_x, _, hinge_z] = door.hinge.position();
    let [_, foot, _] = door.middle(Door::SHUT);
    let long = ::ragdoll::math::sqrt(half_x * half_x + half_z * half_z);
    let (along_x, along_z) = if long > 0.0 { (half_x / long, half_z / long) } else { (1.0, 0.0) };
    let tall = f32::from(door.high) * Door::HEIGHT_STEP_M / MODEL_HIGH_M;
    [
        along_z, 0.0, -along_x, 0.0,
        0.0, tall, 0.0, 0.0,
        along_x, 0.0, along_z, 0.0,
        hinge_x + half_x, foot, hinge_z + half_z, 1.0,
    ]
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
    for (number, _) in wanted.iter().enumerate().filter(|(_, wanted)| wanted.is_some()) {
        ask(thread, number);
    }
    let Some(scene) = ArtefactScene::of(&world, thread) else { return Flow::Continue };
    let loaded = LOADED.with(thread, |loaded| *loaded);
    for ((drawn, wanted), instance) in drawn.iter_mut().zip(wanted).zip(loaded) {
        let Instance::Ready(model) = instance else { continue };
        if *drawn == wanted {
            continue;
        }
        match wanted {
            Some(matrix) => scene.show_placed(model, &matrix),
            None => scene.hide(model),
        }
        *drawn = wanted;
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
        for (drawn, instance) in drawn.iter().zip(loaded) {
            if let (Some(_), Instance::Ready(model)) = (drawn, instance) {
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

/// Each instance is asked for once.
fn ask(thread: &Thread, number: usize) {
    let unasked = LOADED.with(thread, |loaded| {
        let unasked = matches!(loaded[number], Instance::Unasked);
        if unasked {
            loaded[number] = Instance::Asked;
        }
        unasked
    });
    if unasked {
        resources::query_model(thread, MODEL, serial(number), mission_doors_on_loaded_entry());
    }
}

/// A model's query came back.
pub fn on_loaded(results: QueryResults<'_>, tag: QueryTag) {
    let Arrived::Model(arrived, model) = results.arrived(tag) else { return };
    let Some(number) = (0..LEAVES).find(|&number| serial(number) == arrived) else { return };
    if model.is_none() {
        log::line(&[Text("mission doors: the leaf's model did not load, so a door is not seen")]);
    }
    LOADED.with(results.thread(), |loaded| loaded[number] = model.map_or(Instance::Missing, Instance::Ready));
}

#[cfg(test)]
mod tests {
    use ::mission_rule::tables::Point;

    use super::*;

    #[test]
    fn the_model_has_its_width_from_the_hinge_and_its_middle_at_the_leafs() {
        let point = |x, z| Point::at([x, 1.0, z], 0.0).unwrap();
        let door = Door { hinge: point(2.0, 3.0), shut: point(2.56, 3.0), open: point(2.0, 3.56), high: 110, starts_open: false };
        let matrix = placed(&door, [0.0, 0.56]);
        // its own z, along which it is wide, leads from the hinge; its own x stands square to it
        let near = |from: usize, to: [f32; 3]| matrix[from..from + 3].iter().zip(to).all(|(one, other)| (one - other).abs() < 1e-5);
        assert!(near(8, [0.0, 0.0, 1.0]) && near(0, [1.0, 0.0, 0.0]) && near(4, [0.0, 1.0, 0.0]), "{matrix:?}");
        assert!(near(12, [2.0, 1.0, 3.56]), "{matrix:?}");
    }
}
