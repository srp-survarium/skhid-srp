//! Patch 622: a mission's doors in the game (docs/notes/door_body.md). The map holds each leaf of a door as a part a
//! pose, from shut to open, which all come into every game with it. The rule (patch 600) says at which pose each door
//! stands: each tick, after the commands, every game takes the doors that are told to move a step further where the way
//! is free in its own world, and lets the parts of the pose that a door stands in answer, and the others not. In a
//! match without doors this does nothing.
#![forbid(unsafe_code)]

mod leaves;

pub use leaves::{on_deactivate, on_frame, on_loaded};

use ::mission_rule::{DOORS, Door, PLACES, Swing, Tables, doors};

use crate::{mission_rule, mission_thing};
use crate::vostok::artefact_hunt::{HuntWorld, RespawnTick};
use crate::vostok::collection::BoundedVec;
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::map_parts::{Footprint, MapParts};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

/// The bodies of the doors' leaves in the world that is played.
static LEAVES: Lock<MapParts> = Lock::new(MapParts::new());

/// The parts that a match's doors can have.
const PARTS: usize = DOORS as usize * Door::LEAVES * Door::POSES as usize;

/// Whether the bodies are still looked for.
static SEARCH: Lock<Search> = Lock::new(Search::new());

/// So long after the first look, in milliseconds, a body that is still not there is given up: a part of the map can
/// come into the physics world a little after the others.
const LOOK_MS: u32 = 10_000;

/// The looking for the leaves' bodies: from a match's first tick until all that are asked for are found, or
/// [`LOOK_MS`] have passed.
#[derive(Clone, Copy)]
struct Search {
    since: Option<u32>,
    over: bool,
}

impl Search {
    const fn new() -> Search {
        Search { since: None, over: false }
    }

    /// Takes in a look at `now` that left `found` of the `asked` bodies in hand. True once: when the time is over and
    /// some are still missing.
    fn looked(&mut self, now: u32, found: usize, asked: usize) -> bool {
        let since = *self.since.get_or_insert(now);
        // a game that takes ticks again after a rollback has an earlier time: that is no time passed
        let late = now.saturating_sub(since) >= LOOK_MS;
        self.over = found >= asked || late;
        found < asked && late
    }
}

/// The box round each leaf in each pose, by which the bodies are found: kept here, not on the stack, for its size.
static FOOTPRINTS: Lock<BoundedVec<(u8, Footprint), PARTS>> = Lock::new(BoundedVec::new());

/// Each pose of a leaf has a body that walkers meet and one that bullets meet.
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
    // the bodies and the footprints are taken out of their locks while the game's world is asked and set
    let mut leaves = LEAVES.replace(thread, MapParts::new());
    let mut search = SEARCH.with(thread, |search| *search);
    if !search.over {
        let mut kept = FOOTPRINTS.replace(thread, BoundedVec::new());
        lay_footprints(&tables, &mut kept);
        let asked = kept.len() * BODIES_A_POSE;
        let found = leaves.find(&physics, &kept);
        if search.looked(tick.time(), found, asked) {
            log::refusal(thread, &[Text("mission doors: the map has "), Dec(found as u32),
                Text(" bodies of the doors' leaves, and the doors ask for "), Dec(asked as u32)]);
        }
        drop(FOOTPRINTS.replace(thread, kept));
        SEARCH.with(thread, |kept| *kept = search);
    }
    leaves.set(&world, &physics, |part| stands[door_of(part)][leaf_of(part)] == pose_of(part));
    drop(LEAVES.replace(thread, leaves));
}

/// The pose that each leaf of each door stands in.
type Stands = [[u8; Door::LEAVES]; DOORS as usize];

/// Takes each door that may a step further, by where the men and the carried thing are in this game's world. Returns
/// where its leaves stand then.
fn move_leaves(thread: &Thread, world: &HuntWorld<'_>, now: u32) -> Option<Stands> {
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
        let mut stands = [[Door::SHUT; Door::LEAVES]; DOORS as usize];
        for (stands, door) in stands.iter_mut().zip(doors()) {
            for (leaf, stands) in stands.iter_mut().enumerate() {
                *stands = rule.door_pose(tables, door, leaf).unwrap_or(Door::SHUT);
            }
        }
        stands
    })
}

/// A leaf in a pose is one part of the map's: a door's leaves after those of the door before it, each leaf's poses
/// after those of the leaf before it.
fn part(door: usize, leaf: usize, pose: u8) -> u8 {
    const _: () = assert!(DOORS as usize * Door::LEAVES * Door::POSES as usize <= 1 << u8::BITS);
    ((door * Door::LEAVES + leaf) * usize::from(Door::POSES)) as u8 + pose
}

fn door_of(part: u8) -> usize {
    usize::from(part / Door::POSES) / Door::LEAVES
}

fn leaf_of(part: u8) -> usize {
    usize::from(part / Door::POSES) % Door::LEAVES
}

fn pose_of(part: u8) -> u8 {
    part % Door::POSES
}

/// Lays out the box round each leaf of the match's doors in each pose, with its part's number.
fn lay_footprints(tables: &Tables, out: &mut BoundedVec<(u8, Footprint), PARTS>) {
    *out = BoundedVec::new();
    for (door, row) in doors().map_while(|door| tables.door(door)).enumerate() {
        for (leaf, swing) in row.leaves().enumerate() {
            for pose in 0..Door::POSES {
                // there is room for every leaf that a match's doors can have
                let _ = out.push((part(door, leaf, pose), footprint(&swing, pose)));
            }
        }
    }
}

fn footprint(leaf: &Swing, pose: u8) -> Footprint {
    let (middle, size) = leaf.leaf_box(pose);
    Footprint { middle, size }
}

/// The world is gone, and its bodies with it.
pub fn on_world_destroyed(ctx: &mut Context<'_>) -> Flow<NoExit> {
<<<<<<< HEAD
    drop(LEAVES.replace(ctx.thread(), MapParts::new()));
=======
    let thread = ctx.thread();
    LEAVES.with(thread, |leaves| *leaves = MapParts::new());
    SEARCH.with(thread, |search| *search = Search::new());
>>>>>>> pve/next-6
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_that_come_late_are_looked_for_until_all_are_there() {
        let mut search = Search::new();
        assert!(!search.looked(400, 28, 30) && !search.over);
        assert!(!search.looked(450, 30, 30) && search.over);
    }

    #[test]
    fn a_body_that_never_comes_is_told_of_once_after_the_time() {
        let mut search = Search::new();
        assert!(!search.looked(400, 28, 30));
        // an earlier tick, taken again, is no time passed
        assert!(!search.looked(350, 28, 30) && !search.over);
        assert!(!search.looked(400 + LOOK_MS - 1, 28, 30) && !search.over);
        assert!(search.looked(400 + LOOK_MS, 28, 30) && search.over);
    }

    #[test]
    fn a_part_names_its_door_and_its_pose() {
        for (door, leaf, pose) in [(0, 0, 0), (0, 1, 4), (1, 0, 0), (DOORS as usize - 1, Door::LEAVES - 1, Door::OPEN)] {
            let part = part(door, leaf, pose);
            assert_eq!((door_of(part), leaf_of(part), pose_of(part)), (door, leaf, pose));
        }
    }
}
