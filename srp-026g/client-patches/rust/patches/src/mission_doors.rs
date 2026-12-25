//! Patch 622: a mission's doors in the game (docs/notes/door_body.md). The map holds each door's leaf as a part a
//! pose, from shut to open, which all come into every game with it. The rule (patch 600) says where each leaf stands:
//! each tick, after the commands, every game takes the leaves that are told to move a step further where the way is
//! free in its own world, and lets the part of the pose that a leaf stands in answer, and the others not. In a match
//! without doors this does nothing.
#![forbid(unsafe_code)]

mod leaves;

pub use leaves::{on_deactivate, on_frame, on_loaded};

use ::mission_rule::{DOORS, Door, PLACES, Tables, doors};

use crate::{mission_rule, mission_thing};
use crate::vostok::artefact_hunt::{HuntWorld, RespawnTick};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::map_parts::{Footprint, MapParts};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// The bodies of the doors' leaves in the world that is played.
static LEAVES: Lock<MapParts> = Lock::new(MapParts::new());

/// Each pose of a door has a body that walkers meet and one that bullets meet.
const BODIES_A_POSE: usize = 2;

/// The rule's step of a tick, after its commands, before anything moves.
pub fn on_tick(tick: &RespawnTick<'_>) {
    let thread = tick.thread();
    let Some(tables) = mission_rule::tables(thread).filter(|tables| doors().next().and_then(|d| tables.door(d)).is_some())
    else {
        return;
    };
    leaves::ticked(thread, tick.time());
    let Some(world) = tick.world() else { return };
    let Some(stands) = move_leaves(thread, &world, tick.time()) else { return };
    let Some(physics) = world.physics() else { return };
    LEAVES.with(thread, |leaves| {
        if leaves.is_empty() {
            let footprints = footprints(&tables);
            let found = leaves.find(&physics, &footprints.parts[..footprints.count]);
            if found != footprints.count * BODIES_A_POSE {
                log::refusal(thread, &[Text("mission doors: the map has "), Dec(found as u32),
                    Text(" bodies of the doors' leaves, and the doors ask for "), Dec((footprints.count * BODIES_A_POSE) as u32)]);
            }
        }
        leaves.set(&world, &physics, |part| stands[usize::from(part / Door::POSES)] == part % Door::POSES);
    });
}

/// Takes each leaf that may a step further, by where the men and the carried thing are in this game's world. Returns
/// the pose that each door's leaf stands in.
fn move_leaves(thread: &Thread, world: &HuntWorld<'_>, now: u32) -> Option<[u8; DOORS as usize]> {
    let mut men = [[0.0; 3]; PLACES as usize];
    let mut count = 0;
    for player in (0..PLACES).filter_map(|place| world.player(place)) {
        if player.alive() && player.inserted() {
            men[count] = player.feet();
            count += 1;
        }
    }
    let thing = mission_thing::lies_at(thread, world);
    mission_rule::with_rule(thread, |rule, tables| {
        rule.shut_doors(tables, now, &men[..count], thing.as_slice());
        let mut stands = [Door::SHUT; DOORS as usize];
        for (stands, door) in stands.iter_mut().zip(doors()) {
            *stands = rule.door_pose(tables, door).unwrap_or(Door::SHUT);
        }
        stands
    })
}

/// The parts that a match's doors can have: a door's poses after those of the door before it.
const PARTS: usize = DOORS as usize * Door::POSES as usize;

/// The parts of a match's doors.
struct Footprints {
    parts: [(u8, Footprint); PARTS],
    count: usize,
}

fn footprints(tables: &Tables) -> Footprints {
    let none = (0, Footprint { middle: [0.0; 3], size: [0.0; 3] });
    let mut out = Footprints { parts: [none; PARTS], count: 0 };
    for (number, door) in (0..).zip(doors().map_while(|door| tables.door(door))) {
        for pose in 0..Door::POSES {
            out.parts[out.count] = (Door::POSES * number + pose, footprint(&door, pose));
            out.count += 1;
        }
    }
    out
}

fn footprint(door: &Door, pose: u8) -> Footprint {
    let (middle, size) = door.leaf_box(pose);
    Footprint { middle, size }
}

/// The world is gone, and its bodies with it.
pub fn on_world_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    LEAVES.with(ctx.thread(), |leaves| *leaves = MapParts::new());
    Flow::Continue
}
