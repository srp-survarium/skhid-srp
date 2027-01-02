//! [body physics S6b] A body come to rest where a layer puts it, as the client's walk tick brings it down (the builder's rest
//! tests: `grid::rest_floors`, `grid::held_floors`, `grid::line_tops`, `grid::wall_give_back`).

use crate::controller::tick::{Controller, CrouchInput, Settings, TickInput};
use crate::controller::Collision;
use crate::grid::controlled::out_of_walls;
use crate::Vec3;

/// The client's step, s (0x9CC878; every step of the traces is 50 ms).
const DT: f32 = 0.05;
/// The most steps the rest test runs (2 s: A385's settle, `controller::jump`'s `SETTLE_STEPS_MAX`) …
const REST_STEPS_MAX: usize = 40;
/// … until the body has been on the ground with its feet moving under a millimetre a step for this many steps in a row (a body
/// sliding off a broken edge is still moving after 1 s: Chemical Plant's slab). Our
/// choice: the bound of the test, not a client value.
const STILL_STEPS: usize = 4;
/// The test body is put this far over the floor and comes down onto it, m (the stand feeds and the flyer's run-up,
/// `controller::jump`'s `RUN_UP_DROP_M`): a body arrives at a place by a move. Put at the floor's own point it may overlap faces
/// over it (a capsule at the height of Chemical Plant's broken slab is inside its steep faces) and both ticks keep that pose,
/// its steps skipped (exactness 2026-11-14, the Chemical Plant slab recheck: settled from
/// 0.55 m above, the exe and the port drop the body off all 7 slab floors; put on them, both hold 4). Less where the room over
/// the floor is shorter than a standing body and this.
const PUT_OVER_M: f32 = 0.6;
/// The body comes down at least this fast on every step, m/s, so no step is skipped (`can_skip_player_step` 0x7C7E0 skips a
/// body with no speed: `grid::wall_give_back`; the flyer's settle sets the same).
const FALL_MPS: f32 = 0.01;

/// Where the client's walk tick rests a standing body come down onto `feet` (module documentation): put [`PUT_OVER_M`] over it
/// (at most `room` m: the floor's room over a standing body) out of the walls, it falls with no keys; its feet once it has stood
/// still on the ground [`STILL_STEPS`] steps in a row; None when it has not within [`REST_STEPS_MAX`] (it falls on, slides on).
fn rests_at(world: &Collision, s: &Settings, feet: Vec3, room: f32) -> Option<Vec3> {
    let over = PUT_OVER_M.min(room).max(0.005);
    let start = out_of_walls(world, feet + Vec3::new(0.0, over, 0.0));
    let mut body = Controller::standing_at(start);
    let still = TickInput { walk: Vec3::ZERO, air_control: Vec3::ZERO, crouch: CrouchInput::Tested { key: false, legs_broken: false }, sprinting: false };
    let mut run = 0;
    for _ in 0..REST_STEPS_MAX {
        let before = body.feet();
        body.velocity.y = body.velocity.y.min(-FALL_MPS);
        body.tick(world, DT, s, still);
        run = if !body.jumping && body.on_ground(s) && (body.feet() - before).length() < 1e-3 { run + 1 } else { 0 };
        if run >= STILL_STEPS {
            return Some(body.feet());
        }
    }
    None
}

/// The own-point test's put over the floor, m: the exactness rig's (`held_spot_v2.py`, put 5 mm up).
const PUT_OWN_M: f32 = 0.005;
/// How far a body that rests must have come down from its put, m: a supported body settles the put's 5 mm (0 to 42 mm on the
/// exactness rig's 36 holding floors); a body jammed in faces never moves (the rig's 13 jammed floors stay at +0.005).
const CAME_DOWN_M: f32 = 0.001;

/// How the own-point test ended ([`settle`], [`settle_near`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Settle {
    /// Came down onto the ground and stood still there: where the body was put (5 mm over the floor's point, or a ring put
    /// around it) and its feet.
    Rests { put: Vec3, at: Vec3 },
    /// Stood still where it was put, never coming down: held by the faces it overlaps, not by a floor.
    Jammed,
    /// Never stood still (it falls, it slides on).
    Moving,
}

/// [the own-point stand test] Where the client's walk tick rests a standing body set on the floor's own point `feet`: put
/// [`PUT_OWN_M`] over it with no push out of the walls (the client's world sets a body where it is put: the exe never moves it
/// sideways), no keys, the rest test's steps. The exactness rig ran the exe's own tick so on 53 floors the wall give-back brought
/// back (rig/s7-20261114/own-point-all-20261116.tsv): it holds 36, jams 13 and drops 4 (on a slab's underside, or down a slope);
/// this test, standing, gives the same class on 52 (nav-builder phase4/settle-20261116.txt; the one other is a box's underside,
/// which the ground filter takes out). Put over the floor and pushed out of the walls (before), it agreed on 18 to 41 of them: a
/// pushed body rests 0.25-0.40 m from the floor's point, where the exe's body never goes.
///
/// Standing only: the port's crouched body never stands still in the rest test's steps (`Moving` on all 53), where the exe's
/// holds on most of them, so a crouched test would refuse every floor it ran on.
///
/// The put's downward speed ([`FALL_MPS`]) is given once, before the first tick, and the controller's own speed is left alone
/// after: a body at rest in the game has speed 0 and skips its steps (`can_skip_player_step` 0x7C7E0), so a speed forced before
/// every tick runs steps the game never runs. Forced so, the exactness rig's ring11 (own point) is lifted 0.8 m onto a ledge
/// under a ceiling on tick 2, in the exe as in the port, where the game's body lands on tick 1 on a rim 6.7 cm up and stays
/// (exactness, wsl-out/bench/exactness-20261115/put-trace/ROOT-CAUSE.md).
fn settle(world: &Collision, s: &Settings, feet: Vec3) -> Settle {
    let put = feet + Vec3::new(0.0, PUT_OWN_M, 0.0);
    let mut body = Controller::standing_at(put);
    let input = TickInput { walk: Vec3::ZERO, air_control: Vec3::ZERO, crouch: CrouchInput::Tested { key: false, legs_broken: false }, sprinting: false };
    let mut run = 0;
    body.velocity.y = -FALL_MPS;
    for _ in 0..REST_STEPS_MAX {
        let before = body.feet();
        body.tick(world, DT, s, input);
        run = if !body.jumping && body.on_ground(s) && (body.feet() - before).length() < 1e-3 { run + 1 } else { 0 };
        if run >= STILL_STEPS {
            let at = body.feet();
            return if at.y < put.y - CAME_DOWN_M { Settle::Rests { put, at } } else { Settle::Jammed };
        }
    }
    Settle::Moving
}

/// The ring of [`settle_near`]: how far around a jammed point the body is put again, m, nearest first, and in how many ways:
/// the exactness rig's push-out ring (rig/s7-20261114/ring-give-back-20261116.txt: 16 ways at 0.05 m, then at 0.10 m), on
/// which 9 of 10 floors the exe's body jams on at their point rest from a put 0.05-0.10 m out. No further: the exe sets a body
/// where it is put, never 0.3 m out of the walls.
const RING_M: [f32; 2] = [0.05, 0.10];
const RING_WAYS: usize = 16;

/// [`settle`] at the floor's own point `feet`, and where the body jams there, at the ring's puts around it ([`RING_M`],
/// [`RING_WAYS`], nearest first) until it rests where the caller takes a rest (`takes(put, at)`): a floor whose own point is
/// closer to a face than a standing body fits stands where the body fits a few cm out, as the exe's ring finds. A ring put whose
/// body slides or drops past the caller's bounds is not the floor's place; the next is tried. A body that falls or slides on
/// from the floor's own point is not put again.
pub(crate) fn settle_near(world: &Collision, s: &Settings, feet: Vec3, takes: impl Fn(Vec3, Vec3) -> bool) -> Settle {
    match settle(world, s, feet) {
        Settle::Jammed => RING_M
            .iter()
            .flat_map(|&r| {
                (0..RING_WAYS).map(move |k| {
                    let t = k as f32 * std::f32::consts::TAU / RING_WAYS as f32;
                    feet + Vec3::new(r * t.cos(), 0.0, r * t.sin())
                })
            })
            .map(|put| settle(world, s, put))
            .find(|rest| matches!(*rest, Settle::Rests { put, at } if takes(put, at)))
            .unwrap_or(Settle::Jammed),
        other => other,
    }
}

/// [tie-safe] How far from where it was put a body the faces keep still may end, across and in height, m ([`Wedge`]):
/// level_05's passage floors keep it 3-4 cm over the floor, put 5-12 cm over it. Our choice: a bound of the test.
const JAM_M: f32 = 0.15;
/// [tie-safe] ... and how far its feet may move over the test's last [`JAM_STEPS`] steps in all, m: a body creeping down a
/// face under the millimetre a step [`STILL_STEPS`] reads as still (2 cm/s) is on its way down, not kept.
const JAM_CREEP_M: f32 = 1e-3;
/// [tie-safe] The steps [`JAM_CREEP_M`] is read over (1 s).
const JAM_STEPS: usize = 20;

/// What the hold test saw of a standing body come down onto a floor ([`held`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hold {
    /// It landed, and never dropped more than a step under the ground it last stood on.
    Held,
    /// It never came onto the ground and the faces kept it where it was put ([`Wedge::jammed`]). Not a floor's hold, and not
    /// a fall.
    Jammed,
    /// It dropped more than a step under the ground it last stood on (it falls off), or it never came onto the ground and
    /// was not kept where it was put: it ended away from there, across or in height, or was still moving at the end.
    Fell,
}

/// [tie-safe] What [`held`] saw of a body that never came onto the ground: how far from where it was put (over the floor's
/// point, out of the walls: the test's start) it ended, across and in height, how far its feet moved over the last
/// [`JAM_STEPS`] steps in all, and whether it stood still at the end ([`STILL_STEPS`] steps).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wedge {
    pub(crate) across: f32,
    pub(crate) height: f32,
    pub(crate) crept: f32,
    pub(crate) still: bool,
}

impl Wedge {
    /// Whether the faces kept the body where it was put: still at the end, no more than [`JAM_M`] from there across or in
    /// height, and not creeping ([`JAM_CREEP_M`]). A body that slid down a slot and stuck 0.6-0.79 m lower (under the
    /// step the fall is measured by), one that came down the 0.6 m it is put over a floor with room and stuck short of
    /// the ground, one that ended aside, or one inching down a face, went somewhere: a fall for the tied floors' rule
    /// (`grid::held_floors`), which keeps a floor only where no order's body leaves where it was put.
    pub(crate) fn jammed(&self) -> bool {
        self.still && self.across <= JAM_M && self.height <= JAM_M && self.crept <= JAM_CREEP_M
    }
}

/// [A389] What the client's walk tick does with a standing body come down onto `feet` (as [`rests_at`] brings it, `room` the
/// floor's room over a standing body): in [`REST_STEPS_MAX`] steps with no keys, [`Hold::Held`] when it has landed and never
/// drops more than `step` under the ground it last stood on while off the ground (it falls off: [`Hold::Fell`]). A body
/// sliding down a slope steeper than standing still holds (`need_slide` 0x7BC20, from 40 deg) stays on the ground: held, the
/// slope is walked (Chemical Plant (33.18, 12.28, -14.32), a ramp 3 players stood on: it slides at 1 m/s, on the ground every
/// step). Chemical Plant's broken slab drops it 4-5 m to the ground: not held.
///
/// A body that never lands is told apart ([`Hold::Jammed`], [`Hold::Fell`]) for the tied floors' rule
/// (`grid::held_floors`): level_05 (-15.62, 4.61, 2.41), a floor under a ceiling 5 cm over a standing body, holds it in seven
/// orders of a tie's contacts and in the eighth keeps it still 3 cm over the floor with no step finding ground. Where no
/// order plays otherwise the two read alike (not held).
pub(crate) fn held(world: &Collision, s: &Settings, feet: Vec3, room: f32, step: f32) -> Hold {
    held_seen(world, s, feet, room, step).0
}

/// [`held`], with what the body did from where it was put ([`Wedge`]: read where it never landed).
fn held_seen(world: &Collision, s: &Settings, feet: Vec3, room: f32, step: f32) -> (Hold, Wedge) {
    let over = PUT_OVER_M.min(room).max(0.005);
    let start = out_of_walls(world, feet + Vec3::new(0.0, over, 0.0));
    let mut body = Controller::standing_at(start);
    // [tie-safe] Where it was put, and what a body that never lands did from there ([`Wedge`]).
    let put = body.feet();
    let mut wedge = Wedge { across: 0.0, height: 0.0, crept: 0.0, still: false };
    let mut late = put;
    let still = TickInput { walk: Vec3::ZERO, air_control: Vec3::ZERO, crouch: CrouchInput::Tested { key: false, legs_broken: false }, sprinting: false };
    // The fall is measured from the floor's own height until a step finds ground: a body that slides off on a steep way down with
    // no step finding ground on it (`step_down` 0x7E1B0 finds none there) lands 1.7-2.0 m lower and would set the ground there,
    // held (the exe review of #1914, Mamayev Kurgan (-22.851, 121.875): 1.73 m under the floor, counted held).
    let mut ground = feet.y;
    let mut landed = false;
    let mut stood = 0;
    for i in 0..REST_STEPS_MAX {
        let before = body.feet();
        if i + JAM_STEPS == REST_STEPS_MAX {
            late = before;
        }
        body.velocity.y = body.velocity.y.min(-FALL_MPS);
        let notes = body.tick(world, DT, s, still);
        let y = body.feet().y;
        stood = if (body.feet() - before).length() < 1e-3 { stood + 1 } else { 0 };
        wedge.across = body.feet().distance_xz(put);
        wedge.height = (y - put.y).abs();
        // On the ground only where the step's own down sweep found it (`step_down` 0x7E1B0): `on_ground` 0x7EF90 is the jump's
        // gate and stays true while a body walked off an edge falls its first 0.69 m (the exe's tick, a 2 m ledge).
        if !notes.airborne && !body.jumping && body.on_ground(s) {
            if ground - y > step {
                return (Hold::Fell, wedge);
            }
            ground = y;
            landed = true;
        } else if ground - y > step {
            return (Hold::Fell, wedge);
        }
    }
    wedge.crept = (body.feet() - late).length();
    wedge.still = stood >= STILL_STEPS;
    let hold = match landed {
        true => Hold::Held,
        // Never landed: kept where it was put, or gone from there.
        false if wedge.jammed() => Hold::Jammed,
        false => Hold::Fell,
    };
    (hold, wedge)
}

/// [A389] Whether the client's walk tick holds a standing body come down onto `feet` ([`held`]: [`Hold::Held`]).
#[cfg(test)]
pub(crate) fn holds(world: &Collision, s: &Settings, feet: Vec3, room: f32, step: f32) -> bool {
    held(world, s, feet, room, step) == Hold::Held
}

/// [body physics S6b] Where the client's walk tick rests a standing body come down onto `feet` ([`rests_at`]).
pub(crate) fn rest_spot(world: &Collision, s: &Settings, feet: Vec3, room: f32) -> Option<Vec3> {
    rests_at(world, s, feet, room)
}

/// [body physics S6b] The own-point stand test at `feet` ([`settle`]).
pub(crate) fn settled_at(world: &Collision, s: &Settings, feet: Vec3) -> Settle {
    settle(world, s, feet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Triangle, WalkerBehaviour};

    /// [tie-safe] What counts as a jam for the tied floors' rule ([`Wedge::jammed`]). level_05's passage floor under its low
    /// ceiling: put 5-12 cm over the floor, the body is kept still 3-4 cm over it. A body that slid 0.6-0.79 m down a slot and stuck
    /// there (under the step the fall is measured by, so no fall by that), one that came 0.2 m aside, one inching down
    /// under the millimetre a step that reads as still, and one still moving at the end all went somewhere: falls.
    #[test]
    fn a_jam_is_a_body_kept_where_it_was_put() {
        let kept = Wedge { across: 0.0, height: 0.09, crept: 0.0, still: true };
        assert!(kept.jammed(), "the passage's low ceiling");
        assert!(Wedge { height: 0.02, across: 0.01, ..kept }.jammed());
        for height in [0.6, 0.79] {
            assert!(!Wedge { height, ..kept }.jammed(), "a wedge {height} m under where it was put");
        }
        assert!(!Wedge { across: 0.2, ..kept }.jammed(), "aside");
        assert!(!Wedge { crept: 20.0 * 0.000_75, ..kept }.jammed(), "a slow slide: 1.5 cm/s for the last second");
        assert!(!Wedge { still: false, ..kept }.jammed(), "moving at the end");
    }

    /// A slot between two faces no body walks on, 75 degrees steep, along z; its bottom line at the origin's height.
    fn slot() -> Vec<Triangle> {
        let (rise, half) = (4.0f32, 4.0 / 75f32.to_radians().tan());
        let mut tris = Vec::new();
        for side in [-1.0f32, 1.0] {
            let (a, b, c, d) = (Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 0.0, 3.0), Vec3::new(side * half, rise, 3.0), Vec3::new(side * half, rise, -3.0));
            tris.push(Triangle { v: [a, b, c], walker: WalkerBehaviour::DontWalk });
            tris.push(Triangle { v: [a, c, d], walker: WalkerBehaviour::DontWalk });
        }
        tris
    }

    /// [tie-safe] The tick's own body in the slot: the faces take it 1.09 m over the bottom line with no ground under it. A
    /// floor's point 6 cm over that under a low ceiling (5 cm of room): put 11 cm over where the faces take it, the body
    /// is kept there, a jam. The same point with room to be put 0.6 m over it: the body comes down 0.66 m before it
    /// sticks: a fall. A floor's point 0.71 m up the slot: the body slides down, sticks as still, and has dropped less
    /// than the step a fall is measured by: no jam, a fall; so with one 0.21 m up. A point lower than the faces take the
    /// body: it lands on them as the tick reads them, held.
    #[test]
    fn a_body_the_slot_keeps_is_a_jam_and_one_that_slides_down_it_is_a_fall() {
        let world = Collision::build(&slot());
        let s = crate::controller::tick::LIVE;
        let step = 0.8;
        let seen = |y: f32, room: f32| held_seen(&world, &s, Vec3::new(0.0, y, 0.0), room, step);
        let (hold, wedge) = seen(1.15, 0.05);
        assert_eq!(hold, Hold::Jammed, "{wedge:?}");
        assert!(wedge.still && (0.09..0.13).contains(&wedge.height) && wedge.across < 0.01 && wedge.crept == 0.0, "{wedge:?}");
        let (hold, wedge) = seen(1.15, 0.6);
        assert_eq!(hold, Hold::Fell, "put 0.6 m over the point: {wedge:?}");
        assert!(wedge.still && (0.6..0.7).contains(&wedge.height), "{wedge:?}");
        let (hold, wedge) = seen(1.8, 0.05);
        assert_eq!(hold, Hold::Fell, "{wedge:?}");
        assert!(wedge.still && (0.6..0.79).contains(&wedge.height), "wedged under the step, away from where it was put: {wedge:?}");
        assert!(!wedge.jammed());
        assert_eq!(seen(1.3, 0.05).0, Hold::Fell, "0.26 m down from where it was put: past the bound");
        assert_eq!(seen(1.0, 0.05).0, Hold::Held);
    }
}
