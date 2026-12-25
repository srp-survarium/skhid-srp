//! Patch 622: a mission's doors in the game (docs/notes/door_body.md). The map holds each door's leaf as two parts,
//! one shut and one open, which come into every game with it. The rule (patch 600) says how each door stands: each
//! tick, after the commands, every game shuts those that are to shut and whose doorway is free in its own world, and
//! lets the part of the pose that a door stands in answer, and the other not. In a match without doors this does
//! nothing.
#![forbid(unsafe_code)]

use ::mission_rule::{Door, PLACES, Tables, doors};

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
    let Some(world) = tick.world() else { return };
    let Some(open) = shut_what_may(thread, &world, tick.time()) else { return };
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
        leaves.set(&world, &physics, |part| {
            let (door, pose_open) = (part / 2, part % 2 == 1);
            (open & (1 << door) != 0) == pose_open
        });
    });
}

/// Shuts each door that may, by where the men and the carried thing are in this game's world. Returns the doors that
/// stand open, a bit each.
fn shut_what_may(thread: &Thread, world: &HuntWorld<'_>, now: u32) -> Option<u32> {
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
        doors().zip(0..).fold(0, |open, (door, bit)| open | u32::from(rule.door_open(tables, door) == Some(true)) << bit)
    })
}

/// The parts of a match's doors: each door's shut leaf, then its open one.
struct Footprints {
    parts: [(u8, Footprint); 2 * ::mission_rule::DOORS as usize],
    count: usize,
}

fn footprints(tables: &Tables) -> Footprints {
    let none = (0, Footprint { middle: [0.0; 3], size: [0.0; 3] });
    let mut out = Footprints { parts: [none; 2 * ::mission_rule::DOORS as usize], count: 0 };
    for (number, door) in (0..).zip(doors().map_while(|door| tables.door(door))) {
        for open in [false, true] {
            out.parts[out.count] = (2 * number + u8::from(open), footprint(&door, open));
            out.count += 1;
        }
    }
    out
}

fn footprint(door: &Door, open: bool) -> Footprint {
    let (middle, size) = door.leaf_box(open);
    Footprint { middle, size }
}

/// The world is gone, and its bodies with it.
pub fn on_world_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    LEAVES.with(ctx.thread(), |leaves| *leaves = MapParts::new());
    Flow::Continue
}
