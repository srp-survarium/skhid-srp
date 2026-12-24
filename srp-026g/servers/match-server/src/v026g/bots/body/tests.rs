use mapdata::LinkKind;
use survarium::v026g::match_msgs::TICK_MS;
use super::super::jump_arc::JumpArc;
use super::super::kin::{Kinematics, SpeedBonuses};
use super::super::legs::LegDamage;
use super::advance::{StepWorld, advance, client_steps, fall_step, put_down};
use super::press::{PRESS_FALL_STEPS, PressToken};
use super::slide::{WalkOffs, slide_supported_by};
use super::stop::REST_PUT_OVER_M;
use super::track::StandsBy;
use super::*;
use crate::v026g::drive::key;
use mapdata::{Body, Triangle, WalkerBehaviour};

/// [fix-lip] The margin is `RECKONING_M` until three worlds of the life were measured, then their largest error, capped; a new
/// life starts again.
#[test]
fn the_margin_is_the_largest_of_the_last_three_worlds_errors() {
    let mut error = MeasuredError::default();
    assert_eq!(error.margin_m(0.0), RECKONING_M);
    error.world(0.02);
    error.world(0.05);
    assert_eq!(error.margin_m(0.0), RECKONING_M);
    error.world(0.04);
    assert_eq!(error.margin_m(0.0), 0.05);
    error.world(0.01);
    error.world(0.03);
    assert_eq!(error.margin_m(0.0), 0.04);
    // [body physics S3] At least one step's travel at the body's speed: a sprint's 5 m/s gives 0.25 m.
    assert!((error.margin_m(5.0) - 0.25).abs() < 1e-6);
    assert_eq!(error.margin_m(10.0), RECKONING_M);
    error.world(0.9);
    assert_eq!(error.margin_m(0.0), RECKONING_M);
    error.new_life();
    assert_eq!(error.margin_m(0.0), RECKONING_M);
}

/// [F42] Both legs broken: the forced crouch puts the body on site; each selector event flips run <-> on site while the crouch
/// key and a move are held; with no move the run ends at the next event and on site stays; no event, no change. Unbroken legs:
/// free.
#[test]
fn a_broken_legs_crouch_flips_at_each_selector_event() {
    let creep = key::CROUCH | key::FORWARD;
    assert_eq!(Creep::OnSite.next(creep, true, true), Creep::Run);
    assert_eq!(Creep::Run.next(creep, true, true), Creep::OnSite);
    assert_eq!(Creep::Run.next(creep, false, true), Creep::Run, "steady keys: no event");
    assert_eq!(Creep::OnSite.next(key::FORWARD, true, true), Creep::OnSite, "no crouch key: crouch_run refuses");
    assert_eq!(Creep::OnSite.next(key::CROUCH | key::FORWARD | key::BACK, true, true), Creep::OnSite, "forward and back: no move");
    assert_eq!(Creep::Unknown.next(creep, true, true), Creep::Unknown);
    assert_eq!(Creep::Free.next(creep, true, true), Creep::OnSite, "the legs break: the forced crouch, on site");
    assert_eq!(Creep::OnSite.next(creep, false, false), Creep::Free);
    assert_eq!(Creep::Free.target([2.0, 0.0]), [2.0, 0.0]);
    assert_eq!(Creep::OnSite.target([2.0, 0.0]), [0.0, 0.0]);
    assert_eq!(Creep::Run.target([2.0, 0.0]), [2.0, 0.0]);
    use creep_steps::Against;
    assert_eq!(Against::of(Some(Creep::OnSite), Creep::OnSite), Against::Agreed);
    assert_eq!(Against::of(Some(Creep::Run), Creep::Run), Against::Agreed);
    assert_eq!(Against::of(Some(Creep::OnSite), Creep::Run), Against::MissedRun);
    assert_eq!(Against::of(Some(Creep::Run), Creep::OnSite), Against::MissedOnSite);
    assert_eq!(Against::of(Some(Creep::Unknown), Creep::Run), Against::NotReckoned);
    assert_eq!(Against::of(Some(Creep::Free), Creep::OnSite), Against::NotReckoned, "the legs broke after the reckoned tick");
    assert_eq!(Against::of(None, Creep::OnSite), Against::NotReckoned);
}

/// A flat floor from (x0, z0) to (x1, z1) at height y (as the mapdata
/// crate's tests make one).
pub(crate) fn floor(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) -> [Triangle; 2] {
    let walker = WalkerBehaviour::BySlope;
    let (a, b, c, d) = (
        Vec3::new(x0, y, z0),
        Vec3::new(x1, y, z0),
        Vec3::new(x1, y, z1),
        Vec3::new(x0, y, z1),
    );
    [
        Triangle {
            v: [a, b, c],
            walker,
        },
        Triangle {
            v: [a, c, d],
            walker,
        },
    ]
}

/// [POCKETS (b)] A lip whose drop is an off-mesh walk-off landing cells out (here 2 m down onto a floor 1.8 m past the
/// edge), over a lower ledge 0.75 m past the edge that no link reaches (Vector Laboratory's 20.6 lip, the 17.80 landing and the
/// 16.22 ledge): a body that goes over at a slip comes down on the walk-off's landing as before, and with
/// [`WalkOffLanding::BySpeed`] on the ledge under it; at the walk it takes the landing either way.
#[test]
fn a_body_that_slips_off_a_walk_off_lip_comes_down_under_the_edge_by_its_speed() {
    let mut tris = Vec::new();
    tris.extend(floor(0.0, 0.0, 10.0, 8.0, 4.0));
    tris.extend(floor(10.75, 0.0, 11.0, 4.0, 0.5));
    tris.extend(floor(11.8, 0.0, 20.0, 4.0, 2.0));
    // The way back up (a gap link is kept only where it saves a walk round): a ramp from the far floor to a top that walks
    // back to the lip's floor along a walkway beside the gap.
    tris.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 0.0), Vec3::new(24.0, 4.0, 4.0)], walker: WalkerBehaviour::BySlope });
    tris.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 4.0), Vec3::new(20.0, 2.0, 4.0)], walker: WalkerBehaviour::BySlope });
    tris.extend(floor(24.0, 0.0, 26.0, 8.0, 4.0));
    tris.extend(floor(10.0, 6.0, 24.0, 8.0, 4.0));
    let grid = WalkGrid::build(&tris, [0.0, -1.0, 27.0, 9.0], 0.25, Body::default());
    let ledge = |n: NodeId| (grid.position(n).y - 0.5).abs() < 0.05;
    let landing = |n: NodeId| (grid.position(n).y - 2.0).abs() < 0.05;
    // The grid's way down is the walk-off onto the far floor (one a metre of edge: from one of the lip's last floors);
    // nothing links the ledge.
    let edge = grid
        .off_links()
        .iter()
        .find(|l| l.press == mapdata::grid::gap::Takeoff::WalkOff && landing(l.to) && grid.position(l.from).y > 3.9)
        .map(|l| l.from)
        .unwrap_or_else(|| panic!("no walk-off from the lip: {:?}", grid.off_links()));
    assert!(!(0..grid.len() as NodeId).any(|n| grid.links(n).any(|(to, _)| ledge(to) && !ledge(n))));
    // A slip east at 0.1 m/s a tick (0.005 m), from the floor's centre over its edge.
    let slip = |offs: WalkOffs| {
        let (mut node, mut feet) = (edge, grid.position(edge));
        for _ in 0..400 {
            let to = Vec3::new(feet.x + 0.005, feet.y, feet.z);
            (node, feet, _) = slide_supported_by(&grid, node, feet, to, f32::INFINITY, SUPPORT_M, offs, Bridges::Leap);
            if feet.y < 3.9 {
                break;
            }
        }
        node
    };
    assert!(landing(slip(WalkOffs::Landings)), "today: the walk-off's landing");
    let under = slip(WalkOffs::Under);
    let ledges: Vec<Vec3> = (0..grid.len() as NodeId).filter(|&n| ledge(n)).map(|n| grid.position(n)).take(4).collect();
    assert!(ledge(under), "by speed: the ledge under the edge, not {:?} (from {:?}; ledge floors {ledges:?})", grid.position(under), grid.position(edge));
    // A step slower than the walk's 3.0 m/s comes down under the edge; a walk takes the link.
    assert_eq!(WalkOffs::of(0.1), WalkOffs::Under);
    assert_eq!(WalkOffs::of(3.0), WalkOffs::Landings);
}

/// [A313] A floor at 0 and a top `rise` up past one 0.25 m cell holding only the riser (x 5.0-5.25), built with the client's
/// body and the controller pass: the walk-off bridge the grid keeps over it (standing or crouched), if any, and the grid.
fn riser_bridge(rise: f32) -> (WalkGrid, Option<mapdata::OffLink>) {
    let mut tris = Vec::new();
    tris.extend(floor(0.0, 0.0, 5.0, 6.0, 0.0));
    tris.extend(floor(5.25, 0.0, 10.0, 6.0, rise));
    tris.push(Triangle { v: [Vec3::new(5.25, 0.0, 0.0), Vec3::new(5.25, rise, 0.0), Vec3::new(5.25, rise, 6.0)], walker: WalkerBehaviour::BySlope });
    tris.push(Triangle { v: [Vec3::new(5.25, 0.0, 0.0), Vec3::new(5.25, rise, 6.0), Vec3::new(5.25, 0.0, 6.0)], walker: WalkerBehaviour::BySlope });
    let body = Body::client();
    let grid = WalkGrid::build(&tris, [0.0, 0.0, 10.0, 6.0], 0.25, body);
    let bridge = grid.off_links().iter().copied().find(|l| {
        l.kind == LinkKind::GapJump
            && l.press.is_walk_off()
            && grid.position(l.from).y.abs() < 0.05
            && (grid.position(l.to).y - rise).abs() < 0.05
    });
    (grid, bridge)
}

/// A body walked from `l`'s take-off along it to twice its length, 40 steps, with `bridges`: its node and feet.
fn walked_along(grid: &WalkGrid, l: mapdata::OffLink, bridges: Bridges) -> (NodeId, Vec3) {
    let (a, b) = (grid.position(l.from), grid.position(l.to));
    let (mut node, mut feet) = (l.from, a);
    let to = Vec3::new(b.x + (b.x - a.x), a.y, b.z + (b.z - a.z));
    for _ in 0..40 {
        let step = Vec3::new(feet.x + (to.x - a.x) / 40.0, feet.y, feet.z + (to.z - a.z) / 40.0);
        (node, feet, _) = slide_supported_by(grid, node, feet, step, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, bridges);
    }
    (node, feet)
}

/// [A318, `kin.fix_blend`] The blend a world finds the body in is the keys of its last ticks played through the mixer: three
/// ticks forward then four left, a world at the next tick, and the replay is the straight play of those keys from rest (the
/// forward layer still under the left one); with too few ticks there is no replay.
#[test]
fn a_fix_replays_the_blend_from_the_last_ticks() {
    let kin = Kinematics::default();
    let keys = [key::FORWARD, key::FORWARD, key::FORWARD, key::LEFT, key::LEFT, key::LEFT, key::LEFT];
    let mut track = BodyTrack::default();
    for (k, &keys) in keys.iter().enumerate() {
        track.decided(1_000 + k as u32 * TICK_MS, keys, (0.0, 0.0), 0.0, &kin, None);
    }
    let time = 1_000 + keys.len() as u32 * TICK_MS;
    let replayed = track.replayed_blend(time, &kin, 1.0).expect("seven ticks");
    let mut straight = Blend::at(kin.target_local(keys[0], 1.0));
    for &k in &keys[1..] {
        straight.tick(kin.target_local(k, 1.0), kin.blend_ticks);
    }
    assert_eq!(replayed.now(kin.blend_ticks), straight.now(kin.blend_ticks));
    let [ahead, left] = replayed.now(kin.blend_ticks);
    assert!(ahead > 0.5 && left > 0.5, "both layers show: {ahead} {left}");
    assert!(track.replayed_blend(1_000 + 3 * TICK_MS, &kin, 1.0).is_none(), "too few ticks");
}

/// [A318] A body walking at 45 degrees into a wall the grid draws as a diagonal staircase slides along the wall;
/// square into an axis wall it does not slide.
#[test]
fn a_step_into_a_diagonal_wall_slides_along_it_with_diagonal_wall_slide() {
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    // The floor where z < x - 2, and a wall over its edge.
    let tris = vec![
        Triangle { v: [p(2.0, 0.0, 0.0), p(12.0, 0.0, 10.0), p(12.0, 0.0, 0.0)], walker: WalkerBehaviour::BySlope },
        Triangle { v: [p(2.0, 0.0, 0.0), p(2.0, 3.0, 0.0), p(12.0, 3.0, 10.0)], walker: WalkerBehaviour::BySlope },
        Triangle { v: [p(2.0, 0.0, 0.0), p(12.0, 3.0, 10.0), p(12.0, 0.0, 10.0)], walker: WalkerBehaviour::BySlope },
    ];
    let grid = WalkGrid::build(&tris, [0.0, -2.0, 14.0, 12.0], 0.25, Body::client());
    // Off the cells' boundaries (a start on one stands where the diagonal's first step meets an eroded cell).
    let mut feet = p(8.1, 0.0, 3.1);
    let mut node = grid.locate(feet, 0.5).expect("a floor at the start");
    for _ in 0..40 {
        let to = p(feet.x, feet.y, feet.z + 0.1);
        (node, feet, _) = slide_supported_by(&grid, node, feet, to, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, Bridges::Leap);
    }
    assert!(feet.x > 8.6 && feet.z > 5.0, "slides along the diagonal wall, at {feet:?}");
    // Square into a wall along an axis, no slide (the capsule's projection on that wall is nil).
    let square = WalkGrid::build(
        &[floor(0.0, 0.0, 10.0, 5.0, 0.0).as_slice(), &[
            Triangle { v: [p(0.0, 0.0, 5.0), p(10.0, 0.0, 5.0), p(10.0, 3.0, 5.0)], walker: WalkerBehaviour::BySlope },
            Triangle { v: [p(0.0, 0.0, 5.0), p(10.0, 3.0, 5.0), p(0.0, 3.0, 5.0)], walker: WalkerBehaviour::BySlope },
        ]]
        .concat(),
        [0.0, 0.0, 10.0, 5.0],
        0.25,
        Body::client(),
    );
    let mut feet = p(5.1, 0.0, 3.1);
    let mut node = square.locate(feet, 0.5).expect("a floor at the start");
    for _ in 0..40 {
        let to = p(feet.x, feet.y, feet.z + 0.1);
        (node, feet, _) = slide_supported_by(&square, node, feet, to, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, Bridges::Leap);
    }
    assert!((feet.x - 5.1).abs() < 0.05, "square into an axis wall: no slide, at {feet:?}");
}

/// [A313] Over a level crack of one 0.25 m cell (x 5.0-5.25, a pit 3 m deep) the controller pass makes a standing walk-off
/// bridge: a body walked from the bridge's take-off toward the far floor stalls at the face with [`Bridges::Leap`] (as the bench's
/// missed jumps) and is on the far floor with [`Bridges::Walked`].
#[test]
fn a_walk_off_bridge_over_a_crack_is_walked_only_with_walk_bridges() {
    let mut tris = Vec::new();
    tris.extend(floor(0.0, 0.0, 5.0, 6.0, 0.0));
    tris.extend(floor(5.25, 0.0, 10.0, 6.0, 0.0));
    tris.extend(floor(5.0, 0.0, 5.25, 6.0, -3.0));
    let grid = WalkGrid::build(&tris, [0.0, 0.0, 10.0, 6.0], 0.25, Body::client());
    let l = grid
        .off_links()
        .iter()
        .copied()
        .find(|l| {
            let (a, b) = (grid.position(l.from), grid.position(l.to));
            l.kind == LinkKind::GapJump
                && l.press == mapdata::grid::gap::Takeoff::WalkOff
                && a.y.abs() < 0.05
                && b.y.abs() < 0.05
                && a.x < 5.0
                && b.x > 5.25
                && (b.z - a.z).abs() < 0.01
        })
        .unwrap_or_else(|| panic!("no walk-off bridge over the crack: {:?}", grid.off_links()));
    let (_, stalled) = walked_along(&grid, l, Bridges::Leap);
    assert!(stalled.x < 5.01, "Leap: held at the face, at {stalled:?}");
    let (node, over) = walked_along(&grid, l, Bridges::Walked);
    assert!(grid.position(node).y.abs() < 0.05 && over.x > 5.25, "Walked: on the far floor, at {over:?}");
}

/// [A313, `drop_lands`] Up a 0.75 m riser the controller pass bridges the riser cell, and the drop check walks the bridge as it
/// walks every walk-off: the standing lines stop at the face and the crouched one lands on the top, so the bridge carries the
/// crouched walk-off ([`mapdata::grid::gap::Takeoff::WalkOffCrouched`]), a key script, not a walk: a body walked from its
/// take-off toward the top stalls at the face with [`Bridges::Leap`] and with [`Bridges::Walked`] (it walks standing walk-offs
/// only).
#[test]
fn a_riser_bridge_walked_off_crouched_is_not_walked() {
    let (grid, bridge) = riser_bridge(0.75);
    let l = bridge.unwrap_or_else(|| panic!("no walk-off bridge up the 0.75 m riser: {:?}", grid.off_links()));
    assert_eq!(l.press, mapdata::grid::gap::Takeoff::WalkOffCrouched);
    for bridges in [Bridges::Leap, Bridges::Walked] {
        let (node, feet) = walked_along(&grid, l, bridges);
        assert!(grid.position(node).y < 0.05 && feet.y < 0.05 && feet.x < 5.26, "{bridges:?}: held at the face, at {feet:?}");
    }
}

/// [A313] A 1.0 m riser is over the client's step (0.80): the pass makes no walk-off bridge up it, so a body walked into it with
/// [`Bridges::Walked`] still stays below: it needs the jump.
#[test]
fn a_riser_over_the_step_still_needs_the_jump() {
    let (grid, bridge) = riser_bridge(1.0);
    assert!(bridge.is_none(), "no walk-off up 1.0 m: {bridge:?}");
    let start = (0..grid.len() as NodeId)
        .filter(|&n| grid.position(n).y.abs() < 0.05 && (grid.position(n).z - 3.0).abs() < 0.2)
        .max_by(|&p, &q| grid.position(p).x.total_cmp(&grid.position(q).x))
        .expect("a floor at the foot");
    let a = grid.position(start);
    let (mut node, mut feet) = (start, a);
    for _ in 0..40 {
        let step = Vec3::new(feet.x + 0.05, feet.y, feet.z);
        (node, feet, _) = slide_supported_by(&grid, node, feet, step, f32::INFINITY, SUPPORT_M, WalkOffs::Landings, Bridges::Walked);
    }
    assert!(grid.position(node).y < 0.05 && feet.x < 5.25, "below the 1.0 m riser, at {feet:?}");
}

/// A wall across x at `x` from z0 to z1, 3 m high.
pub(crate) fn wall_x(x: f32, z0: f32, z1: f32) -> [Triangle; 2] {
    let walker = WalkerBehaviour::BySlope;
    let (a, b, c, d) = (
        Vec3::new(x, 0.0, z0),
        Vec3::new(x, 0.0, z1),
        Vec3::new(x, 3.0, z1),
        Vec3::new(x, 3.0, z0),
    );
    [
        Triangle {
            v: [a, b, c],
            walker,
        },
        Triangle {
            v: [a, c, d],
            walker,
        },
    ]
}

/// A 40 x 40 m floor with a wall along x = 20 from z = 0 to z = 30:
/// the way round is past z = 30.
pub(crate) fn walled() -> WalkGrid {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 40.0, 40.0, 0.0).to_vec();
    triangles.extend(wall_x(20.0, 0.0, 30.0));
    WalkGrid::build(&triangles, [0.0, 0.0, 40.0, 40.0], 0.25, Body::default())
}

pub(super) fn fix(time: u32, feet: Vec3, yaw: f32) -> Fix {
    Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        time,
        alive: true,
        inserted: 100,
        feet: Some(feet),
        yaw,
        pitch: 0.0,
        keys: 0,
        speed: None,
    }
}

/// A302: between two worlds, the decided ticks with a walk key held and those the walk grid held the reckoning on (walked
/// head-on into a wall: the slide stops it there); a body that stands is held on none, whatever is in its way.
#[test]
fn the_span_counts_walk_keys_and_the_ticks_the_grid_held() {
    let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
    let grid = walled();
    let mut track = BodyTrack::default();
    // Facing +x (forward is (-sin a, cos a)), 2 m short of the wall at x = 20.
    let yaw = -std::f32::consts::FRAC_PI_2;
    let start = Vec3::new(18.0, 0.0, 10.0);
    track.fixed(fix(1_000, start, yaw), &kin, Some(&grid));
    assert_eq!(track.last_interval(), None, "a life's first world");
    for time in (1_050..=2_500).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    track.fixed(fix(2_500, Vec3::new(19.6, 0.0, 10.0), yaw), &kin, Some(&grid));
    let walked = track.last_interval().unwrap();
    assert_eq!((walked.ticks, walked.walk_ticks), (30, 30));
    // About 2 m of walking reaches the wall well inside 1.5 s; the rest is held.
    assert!(walked.held_ticks >= 10 && walked.held_ticks < 30, "{walked:?}");
    for time in (2_550..=4_000).step_by(50) {
        track.decided(time, 0, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    track.fixed(fix(4_000, Vec3::new(19.6, 0.0, 10.0), yaw), &kin, Some(&grid));
    let stood = track.last_interval().unwrap();
    // The first tick after the world still moves by the keys the world showed (none): nothing held, no walk key.
    assert_eq!((stood.ticks, stood.walk_ticks, stood.held_ticks), (30, 0, 0));
}

/// Between two worlds the keys meant a walk's length (the stuck
/// watch compares it with how far the worlds show the body went), and
/// nothing while it stood.
#[test]
fn the_way_the_keys_meant_between_two_worlds_is_kept() {
    let kin = Kinematics {
        blend_ticks: 1,
        ..Kinematics::default()
    };
    let mut track = BodyTrack::default();
    let at = Vec3::new(5.0, 0.0, 5.0);
    track.fixed(fix(1_000, at, 0.0), &kin, None);
    assert_eq!(track.last_meant(), None, "a life's first world");
    for time in (1_050..=3_000).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    }
    // The world shows it where it was: caught.
    track.fixed(fix(2_500, at, 0.0), &kin, None);
    let meant = track.last_meant().unwrap();
    assert!((meant - kin.walk[0] * 1.40).abs() < 1e-3, "{meant}");
    for time in (3_050..=4_500).step_by(50) {
        track.decided(time, 0, (0.0, 0.0), 0.0, &kin, None);
    }
    track.fixed(fix(4_000, at, 0.0), &kin, None);
    let meant = track.last_meant().unwrap();
    // The forward ticks up to 3 000 only (previous-step input shifts by one tick).
    assert!((meant - kin.walk[0] * 0.55).abs() < 1e-3, "{meant}");
    track.fixed(fix(4_500, at, 0.0), &kin, None);
    assert!(track.last_meant().unwrap() < 1e-3, "it stood");
}

/// A world whose tick is not one the bot decided (it came newer than
/// the last tick, or between two) has no reckoning to compare: the way
/// the keys meant is unknown even for a body that stood (A87: four bots
/// at rest were flagged stuck by a burst of such worlds; the stuck watch
/// reads an unknown way by the keys, `unknown_meant_needs_keys`).
#[test]
fn a_world_off_the_decided_ticks_has_no_way_even_for_a_body_at_rest() {
    let kin = Kinematics {
        blend_ticks: 1,
        ..Kinematics::default()
    };
    let mut track = BodyTrack::default();
    let at = Vec3::new(5.0, 0.0, 5.0);
    track.fixed(fix(1_000, at, 0.0), &kin, None);
    for time in (1_050..=3_000).step_by(50) {
        track.decided(time, 0, (0.0, 0.0), 0.0, &kin, None);
    }
    track.fixed(fix(2_000, at, 0.0), &kin, None);
    assert!(track.last_meant().unwrap() < 1e-3, "on a tick: it stood");
    // Between two ticks, and past the last one.
    track.fixed(fix(2_525, at, 0.0), &kin, None);
    assert_eq!(track.last_meant(), None);
    track.fixed(fix(3_400, at, 0.0), &kin, None);
    assert_eq!(track.last_meant(), None);
}

/// The time since the world before is kept for the world that came, of the same life only, and an older world
/// than the last has none.
#[test]
fn the_time_since_the_world_before_is_kept_for_the_world_that_came() {
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    let at = Vec3::new(5.0, 0.0, 5.0);
    track.fixed(fix(1_000, at, 0.0), &kin, None);
    assert_eq!(track.gap_of(1_000), None, "a life's first world");
    track.fixed(fix(1_150, at, 0.0), &kin, None);
    assert_eq!(track.gap_of(1_150), Some(150));
    assert_eq!(track.gap_of(1_000), None, "only the last world's");
    track.fixed(fix(9_150, at, 0.0), &kin, None);
    assert_eq!(track.gap_of(9_150), Some(8_000));
    // An older world is not used.
    assert!(!track.fixed(fix(9_000, at, 0.0), &kin, None));
    assert_eq!(track.gap_of(9_000), None);
    assert_eq!(track.gap_of(9_150), Some(8_000));
}

#[test]
fn the_body_is_moved_on_by_its_inputs_and_put_back_by_a_world() {
    // Speeds reached at once, to count the metres.
    let kin = Kinematics {
        blend_ticks: 1,
        ..Kinematics::default()
    };
    let mut track = BodyTrack::default();
    assert!(track.estimate().is_none());
    // Inputs before any world are kept for when one comes.
    for time in (1_050..=2_000).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    }
    assert!(track.fixed(fix(1_000, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, None));
    let at = *track.estimate().unwrap();
    assert_eq!(at.time, 2_000);
    // Forward at yaw 0 is +z; under previous-step timing, 18 ticks of walking.
    assert!(
        (at.feet.z - (5.0 + kin.walk[0] * 0.90)).abs() < 1e-3,
        "{at:?}"
    );
    assert!((at.feet.x - 5.0).abs() < 1e-3);
    // A world of a later tick: the body is put where it shows, the
    // ticks after it played again, and how far off the reckoning was is
    // kept.
    track.decided(2_050, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    // The world has its tick's keys: forward.
    let walking = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        keys: key::FORWARD,
        ..fix(1_500, Vec3::new(5.0, 0.0, 6.0), 0.0)
    };
    assert!(!track.fixed(walking, &kin, None));
    let error = track.last_error().unwrap();
    assert!(
        (error - (kin.walk[0] * 0.40 - 1.0).abs()).abs() < 1e-3,
        "{error}"
    );
    let at = *track.estimate().unwrap();
    assert!(
        (at.feet.z - (6.0 + kin.walk[0] * 0.55)).abs() < 1e-3,
        "{at:?}"
    );
    // An older world is not used.
    assert!(!track.fixed(fix(1_400, Vec3::new(0.0, 0.0, 0.0), 0.0), &kin, None));
    // A turn is applied at its tick: a quarter turn, then forward goes
    // to -x (under previous-step timing, two ticks later).
    track.decided(
        2_100,
        0,
        (std::f32::consts::FRAC_PI_2, 0.0),
        0.0,
        &kin,
        None,
    );
    track.decided(2_150, 0, (0.0, 0.0), 0.0, &kin, None);
    let before = track.estimate().unwrap().feet;
    track.decided(2_200, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    assert_eq!(
        track.estimate().unwrap().feet,
        before,
        "the keys move it two ticks later"
    );
    track.decided(2_250, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    assert_eq!(
        track.estimate().unwrap().feet,
        before,
        "the keys move it two ticks later"
    );
    track.decided(2_300, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    let after = track.estimate().unwrap().feet;
    assert!(after.x < before.x - 0.1 && (after.z - before.z).abs() < 1e-3);
    // Dead: nothing reckoned; alive again with a new spawn time is a
    // new life.
    track.fixed(
        Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            alive: false,
            feet: None,
            ..fix(2_000, Vec3::ZERO, 0.0)
        },
        &kin,
        None,
    );
    assert!(track.dead() && track.estimate().is_none());
    assert!(track.fixed(
        Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            inserted: 3_000,
            ..fix(3_200, Vec3::new(1.0, 0.0, 1.0), 0.0)
        },
        &kin,
        None
    ));
}

/// A body moves at its profile's speed level (its skills, its weight)
/// until a world shows the life's own; a new life starts from the
/// profile's again.
#[test]
fn a_body_moves_at_its_profiles_level_until_a_world_shows_its_own() {
    // Speeds reached at once, to count the metres.
    let kin = Kinematics {
        blend_ticks: 1,
        ..Kinematics::default()
    };
    let walk = |track: &mut BodyTrack, from: u32, to: u32| {
        for time in (from..=to).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        }
    };
    let mut track = BodyTrack::default();
    assert_eq!(track.level(), 1.0);
    track.set_prior_level(Some(0.9));
    assert_eq!(track.level(), 0.9);
    track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
    walk(&mut track, 50, 1_000);
    // 18 ticks of walking at 0.9 of the walk (previous-step input).
    let z = track.estimate().unwrap().feet.z;
    assert!((z - kin.walk[0] * 0.9 * 0.90).abs() < 1e-3, "{z}");
    // A world shows it walking at 1.1: that is the life's level.
    let walking = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        keys: key::FORWARD,
        speed: Some(kin.walk[0] * 1.1),
        ..fix(1_000, Vec3::ZERO, 0.0)
    };
    track.fixed(walking, &kin, None);
    assert!((track.level() - 1.1).abs() < 1e-5);
    // A new life: the profile's again.
    track.fixed(
        Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
            inserted: 5_000,
            ..fix(5_000, Vec3::ZERO, 0.0)
        },
        &kin,
        None,
    );
    assert_eq!(track.level(), 0.9);
    // Nonsense is not taken.
    track.set_prior_level(Some(f32::NAN));
    assert_eq!(track.level(), 1.0);
}

/// [A313] With the legs' term set, a world's speed is read without it (the level stays the rest of the factor) and the body
/// moves by both: a leg under 20 % (0.9) and a world showing it walk at 0.9 of the walk is a level of 1; at 0.81 a level of 0.9.
#[test]
fn a_hurt_legs_term_is_kept_out_of_the_level_and_moves_the_body() {
    let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
    let mut track = BodyTrack::default();
    track.set_legs(Some(0.9));
    assert!((track.level() - 0.9).abs() < 1e-6);
    let walking = |speed: f32, time: u32| Fix { fall: None, controller: None, gates: None, jump: None, carried: None, keys: key::FORWARD, speed: Some(speed), ..fix(time, Vec3::ZERO, 0.0) };
    track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
    for k in 1..=7u32 {
        track.decided(k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    }
    track.fixed(walking(kin.walk[0] * 0.9, 400), &kin, None);
    assert!((track.level() - 0.9).abs() < 1e-5, "the level is 1, the legs 0.9: {}", track.level());
    for k in 9..=19u32 {
        track.decided(k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    }
    track.fixed(walking(kin.walk[0] * 0.81, 1_000), &kin, None);
    assert!((track.level() - 0.81).abs() < 1e-5, "{}", track.level());
    // The leg mended: the level alone.
    track.set_legs(Some(1.0));
    assert!((track.level() - 0.9).abs() < 1e-5);
    track.set_legs(None);
    assert!((track.level() - 0.9).abs() < 1e-5);
}

/// [A388 (e) gap 18] A body the bots believe carries a battery moves at its kit's empty-hands level (the last computed value) with
/// the battery's term from the game data, never under 0; back at the kit's own once it holds none.
#[test]
fn a_carriers_level_is_its_kits_empty_hands_level_with_the_batterys_term() {
    let mut track = BodyTrack::default();
    track.set_speed_candidates(vec![0.83, 0.78]);
    let kit = track.level();
    track.set_carried(Carried::Battery(0), 0.0);
    let expected = survarium::v026g::bot_skills::carried_battery_term().map_or(kit, |term| (0.78 + term).max(0.0));
    assert!((track.level() - expected).abs() < 1e-6, "{} {expected}", track.level());
    track.set_carried(Carried::Nothing, 0.0);
    assert!((track.level() - kit).abs() < 1e-6);
}

/// The artefact's carriers of 14 recorded matches of Artifact Hunt, walking (`tests/data/hunt_carrier_speeds.tsv`: each world's kit factor
/// and speed): reckoned at the kit's factor with the artefact's term, before any world has told, he goes within 0.03 of the speed's
/// share in two thirds of the worlds, and the middle world is met within 0.01. A world's reading is taken in nine of ten, and leaves
/// him his kit's own factor when he has the artefact no more. Without the term every one of these holds for under a tenth.
#[test]
fn a_recorded_carrier_of_the_artefact_goes_at_his_kits_factor_with_its_term() {
    let kin = Kinematics::default();
    let rows: Vec<(f32, f32)> = include_str!("../tests/data/hunt_carrier_speeds.tsv")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let (factor, speed) = line.split_once('\t').expect("two columns");
            (factor.parse().expect("a factor"), speed.parse().expect("a speed"))
        })
        .collect();
    assert_eq!(rows.len(), 191);
    // Each world's error of the reckoned share, and whether its own reading was taken.
    let told = |carried: Carried, term: f32| -> (Vec<f32>, usize) {
        let mut errors = Vec::new();
        let mut taken = 0;
        for &(factor, speed) in &rows {
            let mut track = BodyTrack::default();
            track.set_speed_candidates(vec![factor]);
            track.set_carried(carried, term);
            errors.push((track.level() - speed / kin.walk[0]).abs());
            taken += usize::from(track.read_level(&kin, key::FORWARD, speed).is_some());
            track.set_carried(Carried::Nothing, 0.0);
            assert_eq!(track.level(), factor, "his kit's own again");
        }
        errors.sort_by(f32::total_cmp);
        (errors, taken)
    };
    let near = |errors: &[f32]| errors.iter().filter(|&&error| error <= 0.03).count();
    let (errors, taken) = told(Carried::Artefact, -0.2);
    assert!(errors[95] < 0.01 && near(&errors) >= 127 && taken >= 172, "{} {} {taken}", errors[95], near(&errors));
    let (errors, taken) = told(Carried::Nothing, 0.0);
    assert!(errors[95] > 0.15 && near(&errors) < 19 && taken < 19, "{} {} {taken}", errors[95], near(&errors));
}

/// The artefact's carrier walks with the sprint key held, at his kit's factor with the artefact's term, and no slower for a battery's
/// reasons: his sights go up.
#[test]
fn the_artefacts_carrier_gets_no_sprint_and_keeps_his_sights() {
    let mut track = BodyTrack::default();
    track.set_speed_candidates(vec![1.02]);
    track.set_carried(Carried::Artefact, -0.2);
    assert!((track.level() - 0.82).abs() < 1e-6, "{}", track.level());
    let tick = |keys: u32| Tick { time: 1_000, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
    let taken = |keys: u32| track.as_taken(tick(keys)).keys;
    assert_eq!(taken(key::FORWARD | key::SPRINT), key::FORWARD);
    assert_eq!(taken(key::FORWARD | key::AIM), key::FORWARD | key::AIM);
}

/// [A331] [`LevelSource::Computed`]: a settled world's reading takes the nearest of the kit's values when within
/// [`LEVEL_SNAP`], stands when farther (a battery's -0.05), and is dropped beyond [`LEVEL_REACH`]; before any, the primary's.
#[test]
fn a_reading_picks_the_kits_computed_level() {
    let kin = Kinematics::default();
    let walked = |track: &mut BodyTrack, at: u32, speed: f32| {
        for k in 1..=7u32 {
            track.decided(at + k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
        }
        track.fixed(Fix { fall: None, controller: None, gates: None, jump: None, carried: None, keys: key::FORWARD, speed: Some(speed), ..fix(at + 400, Vec3::ZERO, 0.0) }, &kin, None);
        track.level()
    };
    let mut track = BodyTrack::default();
    track.set_speed_candidates(vec![0.83, 0.78]);
    assert!((track.level() - 0.83).abs() < 1e-6, "the primary's before any reading");
    track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
    assert!((walked(&mut track, 0, 3.71 * 0.79) - 0.78).abs() < 1e-6, "snapped to the other weapon's");
    assert!((walked(&mut track, 1_000, 3.71 * 0.73) - 0.73).abs() < 1e-5, "a battery's -0.05 stands");
    assert!((walked(&mut track, 2_000, 3.71 * 0.5) - 0.73).abs() < 1e-5, "beyond the reach: dropped");
}

/// [A318] [`LevelRead::Settled`]: a world in the fade after a key change (its speed between the two keys') leaves the level as it
/// was; once the last `blend_ticks` ticks held the same keys, the world's speed over those keys' sets it.
#[test]
fn the_level_is_read_only_from_a_settled_world() {
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
    let world = |time: u32, speed: f32| Fix { fall: None, controller: None, gates: None, jump: None, carried: None, keys: key::FORWARD, speed: Some(speed), ..fix(time, Vec3::ZERO, 0.0) };
    // Two ticks into a walk from rest: in the fade (3.18 m/s of 3.71 would read 0.857).
    for k in 1..=2u32 {
        track.decided(k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    }
    track.fixed(world(150, 3.18), &kin, None);
    assert!((track.level() - 1.0).abs() < 1e-6, "a fade's speed is no level: {}", track.level());
    // Settled: six ticks of the same keys before the world.
    for k in 3..=9u32 {
        track.decided(k * 50, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    }
    track.fixed(world(500, 3.71 * 0.95), &kin, None);
    assert!((track.level() - 0.95).abs() < 1e-5, "settled: {}", track.level());
}

#[test]
fn a_wall_stops_the_reckoned_body_and_it_slides_along() {
    let grid = walled();
    // Speeds reached at once, to count the metres.
    let kin = Kinematics {
        blend_ticks: 1,
        ..Kinematics::default()
    };
    let mut track = BodyTrack::default();
    // At x = 17, facing +x (yaw -π/2), walking into the wall for 2 s.
    let yaw = -std::f32::consts::FRAC_PI_2;
    assert!((crate::v026g::bots::kin::forward(yaw)[0] - 1.0).abs() < 1e-5);
    track.fixed(fix(0, Vec3::new(17.0, 0.0, 10.0), yaw), &kin, Some(&grid));
    assert!(track.estimate().unwrap().node.is_some());
    for time in (50..=2_000).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = track.estimate().unwrap();
    // The body's radius keeps it short of the wall.
    assert!(at.feet.x < 19.8 && at.feet.x > 19.0, "{at:?}");
    assert!((at.feet.z - 10.0).abs() < 0.2);
    // Diagonally into it: it slides along the wall in z.
    let yaw = -std::f32::consts::FRAC_PI_4;
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(18.5, 0.0, 10.0), yaw), &kin, Some(&grid));
    for time in (50..=2_000).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = track.estimate().unwrap();
    assert!(at.feet.x < 19.8 && at.feet.z > 13.0, "{at:?}");
}

/// [press forecast] A wall across x (a vertical quad from z0 to z1, y0 up to y1): the pit's sides the capsule meets.
fn pit_wall(x: f32, z0: f32, z1: f32, y0: f32, y1: f32) -> [Triangle; 2] {
    let walker = WalkerBehaviour::BySlope;
    let (a, b, c, d) = (Vec3::new(x, y0, z0), Vec3::new(x, y0, z1), Vec3::new(x, y1, z1), Vec3::new(x, y1, z0));
    [Triangle { v: [a, b, c], walker }, Triangle { v: [a, c, d], walker }]
}

/// [press forecast] A gap with the client's walker: the floor at y 0 to x 10, a pit 1 m deep from 10 to 11.2 with its two
/// walls, the far floor at y 0 again from 11.2 on (z 0..10); a body walked +x from x 6 for 0.4 s with forward held (at the cap
/// from its 6th step), as the reckoning has it; the press's link across the pit.
fn press_gap() -> (WalkGrid, Kinematics, Estimate) {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 11.2, 10.0, -1.0));
    triangles.extend(floor(11.2, 0.0, 20.0, 10.0, 0.0));
    triangles.extend(pit_wall(10.0, 0.0, 10.0, -1.0, 0.0));
    triangles.extend(pit_wall(11.2, 0.0, 10.0, -1.0, 0.0));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let yaw = -std::f32::consts::FRAC_PI_2;
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(6.0, 0.0, 5.0), yaw), &kin, Some(&grid));
    for time in (50..=400).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    (grid, kin, *track.estimate().unwrap())
}

fn gap_plan(walk: u32, press_in: u32) -> PressPlan {
    PressPlan { walk, press_in, take_off: Vec3::new(9.9, 0.0, 5.0), landing: Vec3::new(11.7, 0.0, 5.0), after: AfterLanding::Hold }
}

/// Where a forecast ends: the rest, or the feet still in the air; none with no flight.
fn end_of(outcome: PressOutcome) -> Option<Vec3> {
    match outcome {
        PressOutcome::Lands { rest } | PressOutcome::Short { rest } | PressOutcome::Over { rest } => Some(rest),
        PressOutcome::NotDown { at } => Some(at),
        PressOutcome::NoFlight => None,
    }
}

/// [press forecast] The match's one forecast a poll: taken once in a poll, free again in the next.
#[test]
fn the_press_token_gives_one_forecast_a_poll() {
    let mut token = PressToken::default();
    token.begin(50);
    assert!(token.take());
    assert!(!token.take(), "the second forecast of the poll");
    token.begin(50);
    assert!(!token.take(), "the same poll begun again by the next bot");
    token.begin(100);
    assert!(token.take(), "the next poll");
}

/// [press forecast] On the gap, from the walking body: some press lands on the far floor and stays (`body::is_up`), and every
/// press called a landing rests on the far floor; every press that ends in the pit or on the near floor is neither a landing
/// nor `Over`. A press with a side key starts no flight of the client's.
#[test]
fn a_press_forecast_tells_a_landing_press_from_a_short_one() {
    let (grid, kin, at) = press_gap();
    let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
    let outcomes: Vec<PressOutcome> = (0..20).map(|k| press_forecast(&at, &gap_plan(key::FORWARD, k), &world)).collect();
    let lands: Vec<usize> = (0..outcomes.len()).filter(|&k| matches!(outcomes[k], PressOutcome::Lands { .. })).collect();
    assert!(!lands.is_empty(), "from {:?}: {outcomes:?}", at.feet);
    for (k, outcome) in outcomes.iter().enumerate() {
        let end = end_of(*outcome).unwrap_or_else(|| panic!("press {k}: no flight"));
        // On the far floor: at its height, past where the near floor's rim holds the capsule (its edge at x 10, the capsule's
        // radius under 0.4 m); a capsule may stand on the far rim with its centre short of x 11.2.
        let on_far_floor = end.x > 10.5 && end.y.abs() < 0.05;
        // A landing is on the far floor; a press that ends in the pit or on the near floor is never one. One far past the
        // landing is `Over` (the motor's `is_up` keeps to `UP_NEAR_M` of it).
        if matches!(outcome, PressOutcome::Lands { .. }) {
            assert!(on_far_floor, "press {k}: {outcome:?}");
        }
        if !on_far_floor {
            assert!(!matches!(outcome, PressOutcome::Lands { .. } | PressOutcome::Over { .. }), "press {k}: {outcome:?}");
        }
    }
    assert_eq!(press_forecast(&at, &gap_plan(key::FORWARD | key::RIGHT, 0), &world), PressOutcome::NoFlight, "a side key");
}

/// [press forecast] The cost of a forecast on the gap: 20 presses (0-19 ground ticks before the press), 50 times, twice; the
/// clock is around the loop alone. Prints ms a forecast and the press clock's ns a controller step.
#[test]
#[ignore = "a measurement"]
fn press_forecast_cost() {
    let (grid, kin, at) = press_gap();
    let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
    let _ = kept_clock::take(kept_clock::Of::Press);
    for round in 0..2 {
        let started = std::time::Instant::now();
        let mut forecasts = 0u32;
        for _ in 0..50 {
            for k in 0..20 {
                std::hint::black_box(press_forecast(&at, &gap_plan(key::FORWARD, k), &world));
                forecasts += 1;
            }
        }
        let ns = started.elapsed().as_nanos() as f64;
        let kept_clock::Counted { steps, ns: step_ns, .. } = kept_clock::take(kept_clock::Of::Press);
        eprintln!(
            "PRESS COST round {round}: {forecasts} forecasts, {:.3} ms a forecast (the loop), {} controller steps, {:.1} a forecast, {} ns a step (the press clock)",
            ns / 1e6 / f64::from(forecasts),
            steps,
            steps as f64 / f64::from(forecasts),
            step_ns.checked_div(steps).unwrap_or(0)
        );
    }
}

/// [A318] The jump arc and the reckoning's fall do not overlap (fx-zones' review): a world 820 ms into a sprint jump (past the old
/// 800 ms air window, inside its air phase: 845 ms, [A364 P6]) with the body 1 m over its floor keeps the arc and no fall, and its feet follow the arc, not the floor; a
/// press while the body falls starts no jump (`on_ground`).
#[test]
fn a_jump_arc_and_a_fall_do_not_overlap() {
    let grid = walled();
    let kin = Kinematics::default();
    let run = key::FORWARD | key::SPRINT;
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, Some(&grid));
    for time in (50..=300).step_by(50) {
        track.decided(time, run, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    track.decided(350, run | key::JUMP, (0.0, 0.0), 0.0, &kin, Some(&grid));
    for time in (400..=1_150).step_by(50) {
        track.decided(time, run, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    track.fixed(fix(1_170, Vec3::new(5.0, 1.0, 9.0), 0.0), &kin, Some(&grid));
    let at = *track.estimate().unwrap();
    assert!(at.arc.is_some() && at.fall == Fall::Ground, "the arc's, not a fall: {at:?}");
    track.decided(1_200, run, (0.0, 0.0), 0.0, &kin, Some(&grid));
    let next = *track.estimate().unwrap();
    assert!(next.feet.y > 0.5, "the feet follow the arc, not the floor: {next:?}");
    // A press while falling starts nothing.
    let falling = Estimate { fall: Fall::Falling { speed: 1.0 }, arc: None, ..at };
    let pressed = advance(
        falling,
        Tick { time: at.time + TICK_MS, keys: key::JUMP, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false },
        &StepWorld::forecast(&kin, 1.0, &grid),
        Role::Reckoning,
        false,
    );
    assert!(pressed.arc.is_none(), "{pressed:?}");
}

/// [A325f] Two legs holding `leg_damage`: the walk keys move the body nowhere until the first affect ends, then it walks;
/// one leg: the sprint keys move it at the run's speed, not the sprint's. The world's leg state holds over the ticks that came
/// before it was known (a world fixes the body and its ticks are played again under it).
#[test]
fn leg_damage_stands_the_body_on_two_legs_and_stops_the_sprint_on_one() {
    let grid = walled();
    let kin = Kinematics::default();
    let walk = |legs: LegDamage, keys: u32, until: u32| {
        let mut track = BodyTrack::default();
        track.fixed(fix(1_000, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, Some(&grid));
        for time in (1_050..=until).step_by(50) {
            track.decided(time, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        // The world that shows the legs comes after those ticks (a later world: an older one is not taken).
        track.set_leg_damage(legs);
        track.fixed(fix(1_050, Vec3::new(5.0, 0.0, 5.0), 0.0), &kin, Some(&grid));
        track.estimate().unwrap().feet.distance_xz(Vec3::new(5.0, 0.0, 5.0))
    };
    let both = LegDamage::Both { first: 2_000, second: 3_000 };
    assert!(walk(both, key::FORWARD, 2_000) < 1e-3, "no walk while both legs hold it");
    assert!(walk(both, key::FORWARD, 2_500) > 0.5, "it walks once the first ends");
    let run = key::FORWARD | key::SPRINT;
    let (sound, one) = (walk(LegDamage::Sound, run, 3_000), walk(LegDamage::One { until: 9_000 }, run, 3_000));
    assert!(one < sound - 1.0, "one leg runs, the sound body sprints: {one} {sound}");
    assert!((walk(LegDamage::One { until: 9_000 }, key::FORWARD, 3_000) - one).abs() < 1e-3, "one leg's sprint is its run");
}

/// [A318] A press in place starts the client's jump (the body rises, then stands where it was at the
/// clip's end) unless the gate is shut (a carrier, a low bar): then the press does nothing.
#[test]
fn a_jump_arc_starts_only_through_the_gate() {
    let grid = walled();
    let on = Kinematics::default();
    let run = |kin: &Kinematics, may: bool| {
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(10.0, 0.0, 10.0), 0.0), kin, Some(&grid));
        track.set_may_jump(may);
        track.decided(50, key::JUMP, (0.0, 0.0), 0.0, kin, Some(&grid));
        let mut top = 0.0f32;
        for time in (100..=1_000).step_by(50) {
            track.decided(time, 0, (0.0, 0.0), 0.0, kin, Some(&grid));
            top = top.max(track.estimate().unwrap().feet.y);
        }
        (top, *track.estimate().unwrap())
    };
    let (top, at) = run(&on, true);
    assert!(top > 0.9, "the clip's rise: {top}");
    assert!(at.arc.is_none() && at.feet.y.abs() < 1e-3 && at.node.is_some(), "{at:?}");
    assert!(at.feet.distance_xz(Vec3::new(10.0, 0.0, 10.0)) < 0.05, "no keys: no travel, {at:?}");
    let (top, at) = run(&on, false);
    assert!(top.abs() < 1e-3 && at.arc.is_none(), "shut gate: {top} {at:?}");
}

/// A body that walks off a ledge lands on the floor below, though the
/// drop skips the cells eroded at the ledge's edge.
#[test]
fn a_body_walks_off_a_ledge_to_the_floor_below() {
    // A block 2 m high from x 0 to 10.1 (its top and its face) on the
    // ground: the ground at the face's foot is eroded, and the drop
    // from the top's last floor skips that cell.
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
    triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
        t
    }));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    let start = grid.locate(Vec3::new(8.0, 2.0, 5.0), 0.5).unwrap();
    let skips = (0..grid.len() as NodeId).any(|n| {
        grid.links(n).any(|(m, kind)| {
            // A Drop, or the walk-off GapDrop the rim pass and the drop check make of it (S5c).
            matches!(kind, LinkKind::Drop | LinkKind::GapDrop) && grid.position(n).distance_xz(grid.position(m)) > 0.4
        })
    });
    assert!(skips, "the drops here skip a cell");
    let (mut node, mut feet) = (start, grid.position(start));
    // At a slant to the edge, as a body steering rarely walks square
    // to it: it goes over, not along.
    for _ in 0..40 {
        let to = feet + Vec3::new(0.25, 0.0, 0.03);
        (node, feet, _) = slide(&grid, node, feet, to);
    }
    assert!(feet.x > 11.0 && feet.y.abs() < 0.1, "{feet:?}");
    assert_eq!(grid.locate(feet, 0.5), Some(node));
}

/// The stand-in's body at a ledge is held by the client's capsule: [`slide_supported`] lets the feet go past the last floor's
/// boundary and drops them only [`SUPPORT_M`] past its centre, where [`slide_capped`] falls at the cell boundary; a body walking
/// along the edge stays up.
#[test]
fn a_body_at_a_ledge_is_held_to_the_clients_support_not_the_lattices_boundary() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
    triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
        t
    }));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    let start = grid.locate(Vec3::new(8.0, 2.0, 5.0), 0.5).unwrap();
    // The last floor cell centre of the top along the walk.
    let last = (0..grid.len() as NodeId)
        .map(|n| grid.position(n))
        .filter(|p| p.y > 1.9 && (p.z - 5.0).abs() < 0.2)
        .map(|p| p.x)
        .fold(f32::MIN, f32::max);
    let first_fall = |held: bool| {
        let (mut node, mut feet) = (start, grid.position(start));
        for _ in 0..80 {
            let (before, to) = (feet, feet + Vec3::new(0.05, 0.0, 0.0));
            (node, feet, _) = if held { slide_supported(&grid, node, feet, to, grid.body().step, SUPPORT_M) } else { slide_capped(&grid, node, feet, to, grid.body().step) };
            if feet.y < 1.0 {
                // Where the feet were the tick before the fall (the fall puts them on the landing).
                return Some(before.x - last);
            }
        }
        None
    };
    let (lattice, held) = (first_fall(false).expect("falls"), first_fall(true).expect("falls"));
    assert!(lattice < 0.2, "the lattice drops the body at the boundary: {lattice}");
    assert!(held > SUPPORT_M - 0.1 && held < SUPPORT_M + 0.35, "the capsule holds it to about the support: {held}");
    // Along the edge at 0.3 m past the last centre, it stays up for 4 m.
    let mut node = grid.locate(Vec3::new(last, 2.0, 5.0), 0.5).unwrap();
    let mut feet = Vec3::new(last + 0.3, 2.0, 5.0);
    for _ in 0..80 {
        let to = feet + Vec3::new(0.0, 0.0, 0.05);
        (node, feet, _) = slide_supported(&grid, node, feet, to, grid.body().step, SUPPORT_M);
    }
    assert!(feet.y > 1.9, "along the edge it stays up: {feet:?}");
}

/// [A318] The client's fall ([`fall_step`]): a body going over a 3 m drop sinks 0.05 m a tick for five ticks (the speed at each tick's start
/// under 2 m/s: 0, 0.49, 0.98, 1.47, 1.96), then by the speed at the tick's start (2.45, 2.94 m/s, ...), as fx-gear-2's probe of
/// the port's `step_down` 0x7E1B0 shows; it lands on the floor and stays.
#[test]
fn the_client_fall_starts_with_five_slow_ticks() {
    let (top0, floor) = (3.0f32, 0.0f32);
    let mut fall = Fall::Ground;
    let mut top = top0;
    let mut drops = Vec::new();
    for _ in 0..40 {
        let mut feet = Vec3::new(0.0, floor, 0.0);
        fall = fall_step(fall, top, &mut feet, 0.8);
        drops.push(top - feet.y);
        top = feet.y;
        if fall == Fall::Ground {
            break;
        }
    }
    for d in &drops[..5] {
        assert!((d - 0.05).abs() < 1e-5, "slow: {drops:?}");
    }
    assert!((drops[5] - 2.45 * TICK_S).abs() < 1e-4 && (drops[6] - 2.94 * TICK_S).abs() < 1e-4, "then the start speed * dt: {drops:?}");
    assert_eq!(fall, Fall::Ground);
    assert!(top.abs() < 1e-6, "on the floor: {top}");
    // A walk across a floor no lower than the step stays on the ground.
    let mut feet = Vec3::new(0.0, 0.5, 0.0);
    assert_eq!(fall_step(Fall::Ground, 1.0, &mut feet, 0.8), Fall::Ground);
}

/// [A318] A sprint released moves at the walk's cap (3.71 m/s) on its first tick, the client's `max_speed`
/// 0x2DC010, while the blend still carries the sprint's speed; a sprint is not cut.
#[test]
fn a_released_sprint_drops_to_the_walk_cap_at_once() {
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(0.0, 0.0, 0.0), 0.0), &kin, None);
    let mut speeds = Vec::new();
    for k in 1..=30u32 {
        let keys = if k <= 20 { key::FORWARD | key::SPRINT } else { key::FORWARD };
        track.decided(k * 50, keys, (0.0, 0.0), 0.0, &kin, None);
        let v = track.estimate().unwrap().velocity;
        speeds.push(v[0].hypot(v[1]));
    }
    // Tick 21 releases the sprint; under previous-step timing, the move into tick 23 is the first by its keys (speeds[22]).
    assert!((speeds[20] - 5.2562).abs() < 1e-3, "sprinting: {speeds:?}");
    assert!((speeds[22] - 3.71).abs() < 1e-3, "the walk cap at once: {speeds:?}");
    assert!(speeds.iter().all(|v| *v <= 5.3 + 1e-3));
}

/// [A366] A body walking into cells the grid has no floor in, where the client's walker still has the ground (a beam eroded the
/// cells; a floor 5 m down under them), stays on the ground: no fall through it. Without the walker it falls (the grid alone).
#[test]
fn a_body_walks_over_a_grid_hole_on_the_walkers_ground() {
    let mut grid_tris: Vec<Triangle> = floor(0.0, 0.0, 4.0, 10.0, 5.0).to_vec();
    grid_tris.extend(floor(6.0, 0.0, 12.0, 10.0, 5.0));
    grid_tris.extend(floor(0.0, 0.0, 12.0, 10.0, 0.0));
    let ground: Vec<Triangle> = floor(0.0, 0.0, 12.0, 10.0, 5.0).to_vec();
    let bare = WalkGrid::build(&grid_tris, [0.0, 0.0, 12.0, 10.0], 0.25, Body::default());
    let walker = WalkGrid::build(&grid_tris, [0.0, 0.0, 12.0, 10.0], 0.25, Body::default()).with_client_walker(&ground);
    let yaw = -std::f32::consts::FRAC_PI_2;
    // Walking +x from x 2 for 1.5 s (into the hole's cells): the lowest height the feet had.
    let lowest = |grid: &WalkGrid| {
        let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(2.0, 5.0, 5.0), yaw), &kin, Some(grid));
        let mut low = f32::INFINITY;
        for time in (50..=1_500).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(grid));
            low = low.min(track.estimate().unwrap().feet.y);
        }
        (low, track.estimate().unwrap().feet.x)
    };
    let (held, x) = lowest(&walker);
    // On the ground over the hole's edge cells (the grid's slide holds the walk short of the cells it has no floor in, as at a
    // wall: across it the client's own step carries it, the kept controller).
    assert!(held > 4.9 && x > 4.5, "on the ground over the hole: {held} at x {x}");
    let (fell, _) = lowest(&bare);
    assert!(fell < 4.8, "the grid alone falls: {fell}");
}

/// The kept controller starts at a world from the client's own saved block (exactness, Mamayev Kurgan cases 12 and 14): a body
/// crouched under a beam with the key released and no room to stand starts crouched at the world's feet and stays down while it
/// walks under it; a world without the block puts the client's body down crouched there too, the floor leaving a standing
/// capsule no room ([`put_down`]).
#[test]
fn a_world_that_saved_a_crouched_controller_keeps_the_body_crouched() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    // A beam 1.3 m up over x 2-8: room for the crouched capsule (1.1 m), none for the standing one (1.8 m).
    triangles.extend(floor(2.0, 0.0, 8.0, 10.0, 1.3));
    let walker = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
    let feet = Vec3::new(4.0, 0.0, 5.0);
    let saved = Saved {
        feet,
        jumping: false,
        input_crouch: false,
        logic_crouch: true,
        capsule_crouch: true,
        can_stand: false,
        colliding_with_player: false,
        velocity: Vec3::ZERO,
        support_normal: Vec3::new(0.0, 1.0, 0.0),
        ceiling_normal: Vec3::new(0.0, -1.0, 0.0),
        ceiling_slide: Vec3::ZERO,
    };
    let yaw = -std::f32::consts::FRAC_PI_2;
    let mut track = BodyTrack::default();
    track.fixed(Fix { controller: Some(saved), ..fix(0, feet, yaw) }, &kin, Some(&walker));
    let kept = track.estimate().unwrap().kept.unwrap();
    assert!(kept.controller.crouched && !kept.controller.can_stand);
    assert!((kept.feet - feet).length() < 1e-4, "at the world's feet: {:?}", kept.feet);
    for time in (50..=500).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&walker));
    }
    let at = track.estimate().unwrap();
    assert!(at.kept.is_some_and(|kept| kept.controller.crouched), "still crouched under the beam");
    assert!(at.feet.x > feet.x + 0.3, "it walks on: {:?}", at.feet);
    // No block: put down crouched where a standing capsule has no room.
    let mut plain = BodyTrack::default();
    plain.fixed(fix(0, feet, yaw), &kin, Some(&walker));
    assert!(plain.estimate().unwrap().kept.is_some_and(|kept| kept.controller.crouched), "{:?}", plain.estimate());
}

/// [A390] A press starts no jump while the capsule is crouched with the key up (`on_ground` 0x7EF90 is false for it): the kept
/// controller crouched under a beam with no room to stand, or, without it, a floor a standing capsule does not fit. On open
/// ground the same press starts the jump.
#[test]
fn a_crouched_capsule_starts_no_jump() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    // A beam 1.3 m up over x 2-8: room for the crouched capsule (1.1 m), none for the standing one (1.8 m).
    triangles.extend(floor(2.0, 0.0, 8.0, 10.0, 1.3));
    let walker = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let yaw = -std::f32::consts::FRAC_PI_2;
    let saved = |feet: Vec3| Saved {
        feet,
        jumping: false,
        input_crouch: false,
        logic_crouch: true,
        capsule_crouch: true,
        can_stand: false,
        colliding_with_player: false,
        velocity: Vec3::ZERO,
        support_normal: Vec3::new(0.0, 1.0, 0.0),
        ceiling_normal: Vec3::new(0.0, -1.0, 0.0),
        ceiling_slide: Vec3::ZERO,
    };
    // Whether a jump press at 50 ms (after a world at `feet`) starts the client's jump.
    let jumps = |feet: Vec3, crouched: bool| {
        let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        let world = if crouched { Fix { controller: Some(saved(feet)), ..fix(0, feet, yaw) } } else { fix(0, feet, yaw) };
        track.fixed(world, &kin, Some(&walker));
        track.decided(50, key::JUMP, (0.0, 0.0), 0.0, &kin, Some(&walker));
        track.estimate().unwrap().in_jump()
    };
    let under = Vec3::new(4.0, 0.0, 5.0);
    let open = Vec3::new(14.0, 0.0, 5.0);
    assert!(!walker.can_stand(walker.locate(under, 1.5).unwrap()), "the beam leaves no standing room");
    assert!(!jumps(under, true), "the kept controller crouched under the beam");
    assert!(!jumps(under, false), "a floor a standing capsule does not fit");
    assert!(jumps(open, false), "open ground: it jumps");
}

/// [A318] The client's step into the feet at N moves with input N-100's keys and its yaw after
/// that input's turn.
#[test]
fn the_step_moves_with_the_input_before() {
    let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(10.0, 0.0, 10.0), 0.0), &kin, None);
    let mut previous = vec![];
    for time in (50..=250).step_by(50) {
        let turn = if time == 100 { std::f32::consts::FRAC_PI_2 } else { 0.0 };
        track.decided(time, key::FORWARD, (turn, 0.0), 0.0, &kin, None);
        previous.push(track.estimate().unwrap().feet);
    }
    let moved = |feet: &[Vec3], i: usize| feet[i].distance_xz(feet[i - 1]) > 1e-3;
    let way = |feet: &[Vec3], i: usize| (feet[i].x - feet[i - 1].x, feet[i].z - feet[i - 1].z);
    // First moves on the step into 150 (previous[2]).
    assert!(!moved(&previous, 1));
    assert!(moved(&previous, 2));
    // The turn at 100: the step into 150 still goes the old way, into 200 the new one.
    let old = way(&previous, 2);
    let new = way(&previous, 3);
    assert!((old.0 - new.0).abs() + (old.1 - new.1).abs() > 0.05, "{previous:?}");
}

/// [A318] A stall (no input decided for several ticks) moves its first step with the input held
/// back, the rest with the newest, as the client holds it.
#[test]
fn a_stall_holds_the_input_back_for_its_first_step_only() {
    let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(10.0, 0.0, 10.0), 0.0), &kin, None);
    track.decided(50, 0, (0.0, 0.0), 0.0, &kin, None);
    track.decided(100, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    let at = track.estimate().unwrap().feet;
    // Nothing decided from 150 to 550: ten steps, the first with input 50's stand, nine with input 100's forward.
    track.decided(600, key::FORWARD, (0.0, 0.0), 0.0, &kin, None);
    let gone = track.estimate().unwrap().feet.distance_xz(at);
    let tick = track.estimate().unwrap().velocity[0].hypot(track.estimate().unwrap().velocity[1]) * TICK_S;
    assert!((gone - 9.0 * tick).abs() < 0.02, "gone {gone} tick {tick}");
}

/// [A318] A world that has the body 0.5 m over its floor (under the step) going down at 3 m/s starts the reckoned fall at that
/// speed.
#[test]
fn a_world_falling_body_keeps_its_speed_down() {
    let grid = walled();
    let world = Fix { fall: Some(3.0), ..fix(0, Vec3::new(10.0, 0.5, 10.0), 0.0) };
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(world.clone(), &kin, Some(&grid));
    assert_eq!(track.estimate().unwrap().fall, Fall::Falling { speed: 3.0 });
    // Going up or still: no fall.
    let mut track = BodyTrack::default();
    track.fixed(Fix { fall: Some(-1.0), ..world }, &kin, Some(&grid));
    assert_eq!(track.estimate().unwrap().fall, Fall::Ground);
}

/// [A318] The reckoned body walking off a 2 m ledge (a grid with no client walker: the grid's steps) comes down by the client's
/// fall ([`fall_step`]) and stays on the floor below. The stop forecast plays a falling body from its floor.
#[test]
fn the_reckoned_body_falls_down_a_drop_and_the_stop_forecast_plays_it_from_its_floor() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
    triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
        t
    }));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    let yaw = -std::f32::consts::FRAC_PI_2;
    // The heights and x of the feet each tick, walking out +x for 3 s.
    let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(8.0, 2.0, 5.0), yaw), &kin, Some(&grid));
    let falling: Vec<_> = (50..=3_000)
        .step_by(50)
        .map(|time| {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
            let e = track.estimate().unwrap();
            (time, e.feet, e.fall)
        })
        .collect();
    let over = falling.iter().position(|(_, _, fall)| *fall != Fall::Ground).expect("falls");
    let down = falling.iter().position(|(_, feet, _)| feet.y < 0.01).expect("comes down");
    assert!(down > over, "comes down after it goes over: {over} {down}");
    assert!(falling[down..].iter().all(|(_, _, fall)| *fall == Fall::Ground), "and stays on it");
    // The stop forecast of a falling body is the landed body's.
    let mid = falling[over + 2];
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(8.0, 2.0, 5.0), yaw), &kin, Some(&grid));
    let falling = Estimate { feet: mid.1, fall: mid.2, node: grid.locate(Vec3::new(mid.1.x, 0.0, mid.1.z), 0.5), ..*track.estimate().unwrap() };
    let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold: 2, margin: RECKONING_M };
    assert_eq!(
        stays_up(&falling, key::FORWARD, 0.0, &stop),
        stays_up(&falling.landed(&grid), key::FORWARD, 0.0, &stop),
        "the forecast plays it from its floor"
    );
    // [#2081] `stop_path` walks the same forecast: with the key held 8 ticks from 0.6 m short of the rim its last point is down
    // the ledge, where `stays_up` says the stop falls; from 5 m short it is on the top, where `stays_up` says it keeps up.
    let held = Stop { hold: 8, ..stop };
    for (x, up) in [(5.0, true), (9.5, false)] {
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(x, 2.0, 5.0), yaw), &kin, Some(&grid));
        let at = *track.estimate().unwrap();
        let path = stop_path(&at, key::FORWARD, 0.0, &held);
        let last = *path.last().unwrap();
        assert_eq!(path.len() as u32, kin.blend_ticks + held.hold + 3);
        assert_eq!(stays_up(&at, key::FORWARD, 0.0, &held), up, "at x {x}");
        assert_eq!(last.y > 2.0 - mapdata::grid::LIP_DROP_M, up, "at x {x}: {last:?}");
    }
}

/// A ledge 6 m high, deeper than the harmless drop, has no link off it. With no client walker, the reckoned body walking
/// out stays on the top as at a wall.
#[test]
fn the_reckoned_body_walks_off_an_open_side_with_no_link_as_the_capsule_does() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 6.0));
    let bare = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    let last = (0..bare.len() as NodeId).map(|n| bare.position(n)).filter(|p| p.y > 5.9 && (p.z - 5.0).abs() < 0.2).map(|p| p.x).fold(f32::MIN, f32::max);
    let rim = bare.locate(Vec3::new(last, 6.0, 5.0), 0.3).unwrap();
    assert!(bare.links(rim).all(|(b, _)| bare.position(b).y > 5.0), "no link off the 6 m edge");
    let open = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_open_sides(&triangles, SUPPORT_M);
    let yaw = -std::f32::consts::FRAC_PI_2;
    let first_down = |grid: &WalkGrid| {
        let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(8.0, 6.0, 5.0), yaw), &kin, Some(grid));
        let mut before = 8.0;
        for time in (50..=4_000).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(grid));
            let at = track.estimate().unwrap().feet;
            if at.y < 5.99 {
                return Some(before - last);
            }
            before = at.x;
        }
        None
    };
    assert_eq!(first_down(&open), None, "held on the top as at a wall");
    assert_eq!(first_down(&bare), None, "no table: held on the top");
}

/// A world with the body in the air beside a top it left (no jump of its own) puts it on the floor
/// under its feet; a body standing on the top at its edge keeps the top.
#[test]
fn a_world_in_the_air_out_of_its_own_jump_takes_the_floor_under_its_feet() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.3));
    triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(1.3));
        t
    }));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    let yaw = -std::f32::consts::FRAC_PI_2;
    let floor_of = |feet: Vec3, fall: Option<f32>| {
        let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
        let mut track = BodyTrack::default();
        for time in (0..=1_000).step_by(50) {
            track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        track.fixed(Fix { fall, ..fix(1_000, feet, yaw) }, &kin, Some(&grid));
        grid.position(track.estimate().unwrap().node.unwrap()).y
    };
    // 1 m over the floor, 0.6 m from the face: more than a step over the floor under it.
    let aside = Vec3::new(9.4, 1.0, 5.0);
    assert!(floor_of(aside, None) < 0.1, "in the air: the floor under its feet");
    // Going down 0.5 m over its floor at the face, the top's cells under its hold points but over its feet.
    assert!(floor_of(Vec3::new(9.8, 0.5, 5.0), Some(3.0)) < 0.1);
    // On the top at its edge, not going down: the top.
    assert!(floor_of(Vec3::new(10.1, 1.3, 5.0), Some(0.0)) > 1.2);
}

/// [fix-lip] Keeps a standing body at its height ([`StillKept`]): over no floor of its column (a rim
/// the grid lacks, the combined bench's drop tops), a world whose feet are where the world before had them, or whose controller
/// block stands, is on the nearest floor (the top) with no fall; the first world there, with nothing to say it stands, is in
/// the air as before.
#[test]
fn a_standing_body_over_no_floor_of_its_column_is_kept_at_its_height() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 1.3));
    triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(1.3));
        t
    }));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    let yaw = -std::f32::consts::FRAC_PI_2;
    let kin = Kinematics { blend_ticks: 1, ..Kinematics::default() };
    // 1 m over the floor, 0.6 m from the face: more than a step over the floor under its column.
    let aside = Vec3::new(9.4, 1.0, 5.0);
    let worlds = |fixes: &[Fix]| {
        let mut track = BodyTrack::default();
        for fix in fixes {
            for time in (fix.time.saturating_sub(950)..=fix.time).step_by(50) {
                track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
            }
            track.fixed(fix.clone(), &kin, Some(&grid));
        }
        let estimate = *track.estimate().unwrap();
        (grid.position(estimate.node.unwrap()).y, estimate.fall, track.still_kept())
    };
    let (first, fall, kept) = worlds(&[fix(1_000, aside, yaw)]);
    assert!(first < 0.1 && matches!(fall, Fall::Falling { .. }) && kept.is_none(), "one world: in the air, as before");
    let (still, fall, kept) = worlds(&[fix(1_000, aside, yaw), fix(2_000, aside, yaw)]);
    assert!(still > 1.2, "still since the world before: the top");
    assert_eq!(fall, Fall::Ground, "no fall");
    let kept = kept.expect("kept");
    assert_eq!(kept.by, StandsBy::Still);
    assert!(kept.under_m.is_some_and(|m| (m - 1.0).abs() < 0.05), "{kept:?}");
    assert!(super::super::nav_log::still_kept_line(kept).contains("kept at its height"));
    // Moved since the world before: in the air, as before.
    let (moved, _, kept) = worlds(&[fix(1_000, Vec3::new(9.4, 1.6, 5.0), yaw), fix(2_000, aside, yaw)]);
    assert!(moved < 0.1 && kept.is_none());
    let saved = |velocity: Vec3| Saved {
        feet: aside,
        jumping: false,
        input_crouch: false,
        logic_crouch: false,
        capsule_crouch: false,
        can_stand: true,
        colliding_with_player: false,
        velocity,
        support_normal: Vec3::Y,
        ceiling_normal: Vec3::ZERO,
        ceiling_slide: Vec3::ZERO,
    };
    // Its controller stands (no velocity): kept at the first world.
    let (stands, _, kept) = worlds(&[Fix { controller: Some(saved(Vec3::ZERO)), ..fix(1_000, aside, yaw) }]);
    assert!(stands > 1.2 && kept.is_some_and(|k| k.by == StandsBy::Controller));
    // Its controller falls: in the air, still feet or not.
    let falling = Fix { controller: Some(saved(Vec3::new(0.0, -0.5, 0.0))), ..fix(2_000, aside, yaw) };
    let (falls, _, kept) = worlds(&[fix(1_000, aside, yaw), falling]);
    assert!(falls < 0.1 && kept.is_none());
}

/// A held body walking out over the edge at any slant comes down: it neither freezes past the support (the drop-link line of
/// [`dropped_to`] ends at the landing, short of where a held body is) nor stays up.
#[test]
fn a_held_body_walking_out_over_a_ledge_at_any_slant_comes_down() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
    triangles.extend(wall_x(10.1, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(2.0));
        t
    }));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    for deg in [-60.0_f32, -45.0, -30.0, -15.0, 0.0, 15.0, 30.0, 45.0, 60.0] {
        let start = grid.locate(Vec3::new(8.0, 2.0, 5.0), 0.5).unwrap();
        let (mut node, mut feet) = (start, grid.position(start));
        let (s, c) = deg.to_radians().sin_cos();
        for _ in 0..120 {
            let to = feet + Vec3::new(c * 0.05, 0.0, s * 0.05);
            (node, feet, _) = slide_supported(&grid, node, feet, to, grid.body().step, SUPPORT_M);
        }
        assert!(feet.y < 1.0, "at {deg} degrees the body comes down: {feet:?}");
    }
}

/// The reckoned body walking into a 0.9 m ledge stops at its foot;
/// with jump pressed, it gets up it within [`JUMP_AIR_MS`], also when
/// a world of a tick after the press puts it back at the foot (the
/// ticks since played again). A world after the jump showing it still
/// below keeps it there.
#[test]
fn a_jump_pressed_takes_the_reckoned_body_up_a_ledge() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 20.0, 10.0, 0.9));
    triangles.extend(wall_x(10.0, 0.0, 10.0).map(|mut t| {
        t.v.iter_mut().for_each(|v| v.y = v.y.min(0.9));
        t
    }));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default());
    let kin = Kinematics {
        blend_ticks: 1,
        ..Kinematics::default()
    };
    // Facing +x.
    let yaw = -std::f32::consts::FRAC_PI_2;
    let start = |track: &mut BodyTrack| {
        track.fixed(fix(0, Vec3::new(8.0, 0.0, 5.0), yaw), &kin, Some(&grid));
    };
    let walk = |track: &mut BodyTrack, from: u32, to: u32, jump_at: Option<u32>| {
        for time in (from..=to).step_by(50) {
            let jump = if jump_at == Some(time) { key::JUMP } else { 0 };
            track.decided(
                time,
                key::FORWARD | jump,
                (0.0, 0.0),
                0.0,
                &kin,
                Some(&grid),
            );
        }
    };
    let mut track = BodyTrack::default();
    start(&mut track);
    walk(&mut track, 50, 2_000, None);
    let at = track.estimate().unwrap();
    assert!(at.feet.x < 10.0 && at.feet.y.abs() < 0.1, "no jump: {at:?}");
    let mut track = BodyTrack::default();
    start(&mut track);
    walk(&mut track, 50, 2_000, Some(450));
    let at = *track.estimate().unwrap();
    assert!(
        at.feet.x > 11.0 && (at.feet.y - 0.9).abs() < 0.1,
        "jumped: {at:?}"
    );
    assert_eq!(at.air_until, 0);
    // A world after the jump: it did not get up.
    let below = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        keys: key::FORWARD,
        ..fix(2_000, Vec3::new(9.6, 0.0, 5.0), yaw)
    };
    track.fixed(below, &kin, Some(&grid));
    walk(&mut track, 2_050, 3_000, None);
    let at = track.estimate().unwrap();
    assert!(
        at.feet.x < 10.0 && at.feet.y.abs() < 0.1,
        "shown below: {at:?}"
    );
    // A world in the jump's air, at the foot: up again.
    let mut track = BodyTrack::default();
    start(&mut track);
    walk(&mut track, 50, 1_000, Some(450));
    let foot = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        keys: key::FORWARD,
        ..fix(600, Vec3::new(9.4, 0.0, 5.0), yaw)
    };
    track.fixed(foot, &kin, Some(&grid));
    let at = track.estimate().unwrap();
    assert!((at.feet.y - 0.9).abs() < 0.1, "in the air: {at:?}");
}

#[test]
fn the_view_is_the_base_pitch_and_the_kick_of_the_last_tick() {
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::ZERO, 0.0), &kin, None);
    // Up 0.02 with no kick; then the kick at 0.03 and a pull of 0.01
    // all taken off it (the base turn 0).
    track.decided(50, 0, (0.0, 0.02), 0.0, &kin, None);
    track.decided(100, key::FIRE, (0.0, 0.0), 0.03, &kin, None);
    track.decided(150, key::FIRE, (0.0, 0.0), 0.02, &kin, None);
    let at = track.estimate().unwrap();
    assert!((at.pitch - 0.02).abs() < 1e-6 && (at.view().units() - 0.04).abs() < 1e-6);
    // A world of tick 100: its base pitch, the bot's kick of that tick,
    // the ticks after played again.
    let world = Fix { fall: None, controller: None, gates: None, jump: None, carried: None,
        pitch: 0.025,
        ..fix(100, Vec3::ZERO, 0.0)
    };
    track.fixed(world, &kin, None);
    let at = track.estimate().unwrap();
    assert!((at.view().units() - 0.045).abs() < 1e-6, "{at:?}");
    // The view is clamped as the client clamps it.
    track.decided(200, 0, (0.0, 0.97), 0.1, &kin, None);
    assert_eq!(track.estimate().unwrap().view().units(), 1.0);
}

/// [body physics S3] The gap-and-shelf world of fix-lip's #2562 (a 0.15 m gap past a 2 m top, a shelf 0.15 m lower beyond it).
fn gap_and_shelf() -> WalkGrid {
    let clamp = |h: f32| {
        move |mut t: Triangle| {
            t.v.iter_mut().for_each(|v| v.y = v.y.min(h));
            t
        }
    };
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.1, 10.0, 2.0));
    triangles.extend(wall_x(10.1, 0.0, 10.0).map(clamp(2.0)));
    triangles.extend(floor(10.25, 0.0, 20.0, 10.0, 1.85));
    triangles.extend(wall_x(10.25, 0.0, 10.0).map(clamp(1.85)));
    WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles)
}

/// [body physics S3] (fix-lip's #2562 case, batt-m7-s1 bot 0's 44.0-47.7 s in small) The client's body walking over a narrow gap
/// leaves the ground, sinks and is caught on the shelf beyond: the reckoned body goes where its controller goes, never down onto the
/// floor under the gap (the lattice put it on floors 0.87-4.45 m down there), and the floor it names is the shelf's.
#[test]
fn the_client_body_sinks_over_a_gap_and_is_caught_on_the_shelf() {
    let grid = gap_and_shelf();
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(8.0, 2.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    let mut low = f32::MAX;
    for time in (50..=4_000).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        let at = track.estimate().unwrap();
        low = low.min(at.feet.y);
        assert!(at.client.is_some(), "the client's body moves it: {at:?}");
        if at.feet.x > 12.0 {
            break;
        }
    }
    let at = track.estimate().unwrap();
    assert!(at.feet.x > 12.0 && (at.feet.y - 1.85).abs() < 0.05, "on the shelf past the gap: {:?}", at.feet);
    assert!(low > 1.7, "never down onto the floor under the gap: lowest {low}");
    assert!(
        at.node.is_some_and(|node| (grid.position(node).y - 1.85).abs() < 0.1),
        "the shelf's floor named: {:?}",
        at.node.map(|n| grid.position(n))
    );
}

/// [body physics S3] One model: the reckoned body is the client's body (`client_body::ClientBody` on the grid's client walker, as
/// the bench's stand-in moves its bodies) to the bit, through changing keys, turns, a sprint and a stop.
#[test]
fn the_reckoned_body_is_the_client_body_to_the_bit() {
    let grid = gap_and_shelf();
    let kin = Kinematics::default();
    let (feet, yaw) = (Vec3::new(2.0, 2.0, 5.0), -std::f32::consts::FRAC_PI_2);
    let mut track = BodyTrack::default();
    track.fixed(fix(0, feet, yaw), &kin, Some(&grid));
    let walker = super::super::client_walker::GridWalker(&grid);
    let mut body = client_body::ClientBody::placed(feet, wrap(yaw));
    let mut now_yaw = wrap(yaw);
    // The reckoning's body takes each tick's input on the step after it (its stream one input behind, as a world shows the body).
    let mut before = client_body::Input { keys: 0, yaw: wrap(yaw) };
    for k in 1..=60u32 {
        let keys = match k {
            1..=10 => key::FORWARD,
            11..=25 => key::FORWARD | key::SPRINT,
            26..=35 => key::FORWARD | key::LEFT,
            36..=45 => key::BACK,
            _ => 0,
        };
        let turn = if (20..30).contains(&k) { 0.03 } else { 0.0 };
        track.decided(k * 50, keys, (turn, 0.0), 0.0, &kin, Some(&grid));
        now_yaw = wrap(now_yaw + turn);
        let t = body.tick(&walker, client_body::Kin { level: 1.0, legs_broken: false }, before);
        before = client_body::Input { keys, yaw: now_yaw };
        let at = track.estimate().unwrap();
        assert_eq!(at.feet, t.feet, "tick {k}: the reckoning {:?}, the client's body {:?}", at.feet, t.feet);
    }
}

/// [body physics S3] A forward press of the reckoning is flown by the client's body itself (no `FlownJump`, no clip): in the jump
/// until it lands on the floor ahead, on the ground after.
#[test]
fn a_forward_press_is_flown_by_the_client_body() {
    let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    for time in (50..=500).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let from = track.estimate().unwrap().feet;
    track.decided(550, key::FORWARD | key::JUMP, (0.0, 0.0), 0.0, &kin, Some(&grid));
    let at = track.estimate().unwrap();
    assert!(at.in_jump() && at.arc.is_none(), "the client's body flies it: {at:?}");
    let (mut time, mut top) = (550, 0.0f32);
    while track.estimate().unwrap().in_jump() && time < 2_000 {
        time += 50;
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
        top = top.max(track.estimate().unwrap().feet.y);
    }
    assert!(!track.estimate().unwrap().in_jump(), "landed");
    // The landing step leaves the capsule a few cm over the floor; the ground steps after it settle it.
    for _ in 0..3 {
        time += 50;
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = track.estimate().unwrap();
    assert!(at.feet.y.abs() < 0.01 && at.feet.x - from.x > 2.0 && top > 0.5, "landed ahead: top {top}, {from:?} -> {at:?}");
    assert_eq!(at.fall, Fall::Ground);
}

/// [lip client rest cache] A rest's answer depends only on its snapped key: two points in one 5 cm cell, asked in either order and
/// with the cache emptied or not, get the rest made at the snapped point itself.
#[test]
fn a_rest_is_made_at_the_snapped_point_on_a_hit_and_a_miss() {
    let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let snapped = Vec3::new(5.0, 0.0, 5.0);
    let direct = client_body::ClientBody::at_rest(
        &super::super::client_walker::GridWalker(&grid),
        Vec3::new(snapped.x, REST_PUT_OVER_M - client_body::PUT_OVER_M, snapped.z),
        0.0,
    )
    .map(|b| b.feet());
    assert!(direct.is_some(), "a body comes to rest on the floor");
    clear_rests();
    let a = client_rest_at(&grid, Vec3::new(5.012, 0.0, 4.989), 0.004);
    let b = client_rest_at(&grid, Vec3::new(4.981, 0.0, 5.021), -0.006);
    clear_rests();
    let c = client_rest_at(&grid, Vec3::new(4.981, 0.0, 5.021), -0.006);
    assert_eq!((a, b, c), (direct, direct, direct));
}

/// [lip client] The lip guard's stop forecast from the reckoned estimate (`Bot::reckoned`, a client body) is the reckoning's own
/// steps: a run reckoned tick by tick, then the guard's `stop_path` of its keys (held `hold` ticks, then let go) ends tick for tick
/// where the reckoning stepped through the same keys ends.
#[test]
fn the_lip_guards_stop_forecast_from_the_reckoned_body_is_the_reckonings_own_steps() {
    let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    let mut time = 0;
    for _ in 0..10 {
        time += 50;
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = *track.estimate().unwrap();
    assert!(at.client.is_some(), "the reckoning keeps the client's body: {at:?}");
    let hold = 2;
    let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold, margin: RECKONING_M };
    let forecast = stop_path(&at, key::FORWARD, 0.0, &stop);
    let mut reckoned = vec![at.landed(&grid).feet];
    for k in 0..kin.blend_ticks + hold + 2 {
        time += 50;
        let keys = if k < hold { key::FORWARD } else { 0 };
        track.decided(time, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
        reckoned.push(track.estimate().unwrap().feet);
    }
    assert_eq!(forecast.len(), reckoned.len());
    for (k, (f, r)) in forecast.iter().zip(&reckoned).enumerate() {
        assert!((*f - *r).length() < 1e-3, "tick {k}: the forecast {f:?}, the reckoning {r:?} ({forecast:?} against {reckoned:?})");
    }
    assert!(forecast.last().unwrap().x - forecast[0].x > 0.3, "it slid on: {forecast:?}");
}

/// [body physics S3] A world inside a forward flight (its controller block mid-air) resumes the client body's flight at its step:
/// the body lands where the unbroken reckoning lands.
#[test]
fn a_world_inside_a_flight_resumes_it() {
    let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let yaw = -std::f32::consts::FRAC_PI_2;
    let keys_at = |time: u32| if time == 550 { key::FORWARD | key::JUMP } else { key::FORWARD };
    let run = |world_at: Option<u32>| {
        let mut track = BodyTrack::default();
        track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), yaw), &kin, Some(&grid));
        for time in (50..=1_600).step_by(50) {
            track.decided(time, keys_at(time), (0.0, 0.0), 0.0, &kin, Some(&grid));
            if world_at == Some(time) {
                let at = *track.estimate().unwrap();
                let body = at.client.expect("the client's body");
                assert!(body.flying(), "the world is inside the flight: {at:?}");
                let world = Fix { controller: Some(body.save()), keys: keys_at(time), ..fix(time, at.feet, yaw) };
                track.fixed(world, &kin, Some(&grid));
                let resumed = track.estimate().unwrap();
                assert!(resumed.in_jump() && resumed.arc.is_none(), "resumed in the client's body, not the clip: {resumed:?}");
            }
        }
        track.estimate().unwrap().feet
    };
    let whole = run(None);
    for world_at in [650, 800, 950] {
        // Within 0.1 mm: the world's body has its walk blend replayed from the inputs before it, not the live body's own.
        let resumed = run(Some(world_at));
        assert!((resumed - whole).length() < 1e-4, "a world at {world_at}: {resumed:?} against {whole:?}");
    }
}

/// [body physics S4] With the client's body, the press forecast is the reckoning's own steps to the bit: on `press_gap`'s pit,
/// each press timing 0..20 forecast ends (its rest, or its feet still in the air) where the reckoning ends, playing the same keys
/// (the walk, the press, forward in the air, let go at the landing tick, falling on, the stay steps).
#[test]
fn a_client_press_forecast_is_the_reckonings_own_steps() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 11.2, 10.0, -1.0));
    triangles.extend(floor(11.2, 0.0, 20.0, 10.0, 0.0));
    triangles.extend(pit_wall(10.0, 0.0, 10.0, -1.0, 0.0));
    triangles.extend(pit_wall(11.2, 0.0, 10.0, -1.0, 0.0));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(6.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    for time in (50..=400).step_by(50) {
        track.decided(time, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = *track.estimate().unwrap();
    assert!(at.client.is_some(), "the client's body");
    let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
    let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
    let step = |at: Estimate, keys: u32| advance(at, tick(&at, keys), &StepWorld::forecast(&kin, 1.0, &grid), Role::Reckoning, false);
    let mut landed = 0;
    for press_in in 0..20 {
        let outcome = press_forecast(&at, &gap_plan(key::FORWARD, press_in), &world);
        let end = end_of(outcome).unwrap_or_else(|| panic!("press {press_in}: no flight"));
        let mut r = at;
        for _ in 0..press_in {
            r = step(r, key::FORWARD);
        }
        r = step(r, key::FORWARD | key::JUMP);
        assert!(r.in_jump() && r.arc.is_none(), "press {press_in}: the client's body flies it: {r:?}");
        let mut n = 0;
        while r.in_jump() && n < PRESS_FLIGHT_STEPS {
            r = step(r, key::FORWARD);
            n += 1;
        }
        r.keys = 0;
        let mut n = 0;
        while r.fall != Fall::Ground && n < PRESS_FALL_STEPS {
            r = step(r, 0);
            n += 1;
        }
        r.keys = 0;
        if r.fall == Fall::Ground && !r.in_jump() {
            for _ in 0..mapdata::controller::jump::STAY_STEPS {
                r = step(r, 0);
            }
        }
        assert_eq!(end, r.feet, "press {press_in}: the forecast ends where the reckoning does ({outcome:?})");
        landed += u32::from(matches!(outcome, PressOutcome::Lands { .. }));
    }
    assert!(landed > 0 && landed < 20, "some timings land and some do not: {landed} of 20");
}

/// [jump start] A forward press of the client's body reads player+334h as the jump state does: the move of the step before the
/// press tick's own (`initialize` 0x337040 at 0x33705A; the census of 116 traced jumps, `notes-jump-state.md` §8.3), not the
/// press tick's own step. Two bodies alike but for the step before (4.9 m/s, at the sprint; 1.0 m/s) pressing the sprint jump:
/// the first flies the sprint jump and the second the short one, so they come down apart; reading the press tick's own step
/// (the same for both) flew them alike.
#[test]
fn a_client_press_reads_the_step_before_the_press_ticks_own() {
    let triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(3.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    track.decided(50, 0, (0.0, 0.0), 0.0, &kin, Some(&grid));
    let rest = *track.estimate().unwrap();
    assert!(rest.client.is_some(), "the client's body");
    let tick = |at: &Estimate, keys: u32| Tick { time: at.time + TICK_MS, keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false };
    let sprint = key::FORWARD | key::SPRINT;
    let flown = |before: f32| {
        let mut at = Estimate { velocity: [before, 0.0], keys: sprint, client_due: Some(ClientPress::of(sprint)), ..rest };
        let t = tick(&at, sprint);
        client_steps(&mut at, t.legs_broken, &StepWorld::forecast(&kin, 1.0, &grid), &grid, 1, Role::Reckoning);
        assert!(at.client.is_some_and(|c| c.flying()), "{before} m/s: the press is flown");
        for _ in 0..30 {
            at = advance(at, tick(&at, key::FORWARD), &StepWorld::forecast(&kin, 1.0, &grid), Role::Reckoning, false);
        }
        at.feet
    };
    let (fast, slow) = (flown(4.9), flown(1.0));
    assert!(fast.x > slow.x + 0.5, "the sprint jump from the step before goes on past the short one: {fast:?} {slow:?}");
}

/// [body physics S4] A press lands only if the client's body is up where it comes down: on a two-step riser a standing press comes
/// down on the middle step, and the stay steps of a route that walks on (`AfterLanding::WalkOn`) walk it up the next step onto the
/// landing; the forecast says short (the S4a gate's level_05 riser: down at 7.22 under the 7.90 landing).
#[test]
fn a_client_press_down_short_is_short_though_the_walk_on_goes_up() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 11.6, 10.0, 0.75));
    triangles.extend(floor(11.6, 0.0, 20.0, 10.0, 1.45));
    triangles.extend(pit_wall(10.0, 0.0, 10.0, 0.0, 0.75));
    triangles.extend(pit_wall(11.6, 0.0, 10.0, 0.75, 1.45));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(9.8, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    for time in (50..=400).step_by(50) {
        track.decided(time, 0, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = *track.estimate().unwrap();
    assert!(at.client.is_some(), "the client's body");
    let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
    let (take_off, landing) = (Vec3::new(9.9, 0.0, 5.0), Vec3::new(12.1, 1.45, 5.0));
    let plan = |press_in, after| PressPlan { walk: key::FORWARD, press_in, take_off, landing, after };
    let mut short_walked_up = 0;
    for press_in in 0..2 {
        let walk_on = press_forecast(&at, &plan(press_in, AfterLanding::WalkOn), &world);
        let hold = press_forecast(&at, &plan(press_in, AfterLanding::Hold), &world);
        let PressOutcome::Short { rest } = hold else { panic!("press {press_in}: down on the middle step: {hold:?}") };
        assert!((rest.y - 0.75).abs() < 0.1, "press {press_in}: on the middle step: {rest:?}");
        match walk_on {
            PressOutcome::Short { rest } => short_walked_up += u32::from(rest.y > 1.3),
            other => panic!("press {press_in}: down short is short, whatever the stay walk: {other:?}"),
        }
    }
    assert_eq!(short_walked_up, 2, "the stay walk went up the step on both presses");
}

#[test]
fn stop_path_fixpoint_matches_full_step_by_step_forecast() {
    let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(5.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    let at = *track.estimate().unwrap();
    let hold = 2;
    let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold, margin: RECKONING_M };
    for keys in [0, key::FORWARD] {
        let fast = stop_path(&at, keys, 0.0, &stop);
        let mut cur = at.landed(&grid);
        let mut naive = vec![cur.feet];
        for k in 0..kin.blend_ticks + hold + 2 {
            let held = if k < hold { keys } else { keys & !MOVE_KEYS };
            cur = advance(cur, Tick { time: cur.time + TICK_MS, keys: held, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false }, &StepWorld::forecast(&kin, 1.0, &grid), Role::Forecast, false);
            naive.push(cur.feet);
        }
        assert_eq!(fast.len(), naive.len(), "keys={keys:#x}");
        for (k, (a, b)) in fast.iter().zip(&naive).enumerate() {
            assert_eq!(a.to_array().map(f32::to_bits), b.to_array().map(f32::to_bits), "tick {k} keys={keys:#x}");
        }
    }
}

#[test]
fn stop_step0_hoist_matches_stays_up_across_edges_and_keys() {
    // Raised slab at y = 3.0 over a lower floor at y = 0.0: tests both safe interior, rim approach,
    // and immediate k=0 fail-fast past the rim.
    let mut triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.0, 10.0, 3.0));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let yaw_east = -std::f32::consts::FRAC_PI_2;
    let candidates = [
        0,
        key::FORWARD,
        key::FORWARD | key::SPRINT,
        key::FORWARD | key::CROUCH,
        key::BACK,
        key::LEFT,
        key::FORWARD | key::RIGHT,
    ];
    // Test interior (safe), approaching rim (some swap, some fall), and right at rim (k=0 fail-fast).
    let starts = [
        (Vec3::new(5.0, 3.0, 5.0), 0),
        (Vec3::new(9.55, 3.0, 5.0), key::FORWARD),
        (Vec3::new(9.75, 3.0, 5.0), key::FORWARD | key::SPRINT),
        (Vec3::new(9.95, 3.0, 5.0), key::FORWARD | key::SPRINT),
    ];
    for (pos, prev_keys) in starts {
        let mut track = BodyTrack::default();
        track.fixed(fix(0, pos, yaw_east), &kin, Some(&grid));
        for t in (50..=250).step_by(50) {
            track.decided(t, prev_keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let at = *track.estimate().unwrap();
        for hold in [1, 2] {
            let stop = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold, margin: RECKONING_M };
            let step0 = StopStep0::of(&at, &stop);
            for &keys in &candidates {
                for turn in [0.0, 0.25, -0.25] {
                    let direct = stays_up(&at, keys, turn, &stop);
                    let hoisted = step0.stays_up(keys, turn, &stop);
                    assert_eq!(
                        hoisted, direct,
                        "pos={pos:?} prev={prev_keys:#x} hold={hold} keys={keys:#x} turn={turn}"
                    );
                }
            }
        }
    }
}

#[test]
fn under_edge_before_bvh_matches_planned_and_unplanned_drops() {
    let mut triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(0.0, 0.0, 10.0, 10.0, 3.0));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let yaw_east = -std::f32::consts::FRAC_PI_2;
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(9.35, 3.0, 5.0), yaw_east), &kin, Some(&grid));
    for t in (50..=250).step_by(50) {
        track.decided(t, key::FORWARD | key::SPRINT, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = *track.estimate().unwrap();
    let unplanned = Stop { kin: &kin, level: 1.0, grid: &grid, planned: &[], hold: 2, margin: RECKONING_M };
    assert!(!stays_up(&at, key::FORWARD | key::SPRINT, 0.0, &unplanned), "unplanned drop off 3 m slab must fail");
    // The route's drop: the grid's walk-offs off the slab's edge (GapDrops since S5c), each landing where the client's walk off
    // comes down.
    let landing: Vec<Vec3> = grid
        .off_links()
        .iter()
        .filter(|l| l.kind == mapdata::LinkKind::GapDrop && grid.position(l.from).y > 2.9 && grid.position(l.to).y < 0.1)
        .map(|l| grid.position(l.to))
        .filter(|p| (p.z - 5.0).abs() < 1.0)
        .collect();
    assert!(!landing.is_empty(), "the slab's walk-offs");
    let planned = Stop { planned: &landing, ..unplanned };
    assert!(stays_up(&at, key::FORWARD | key::SPRINT, 0.0, &planned), "planned drop landing must be allowed");
}

#[test]
fn client_steps_sweep_memo_hits_on_repeated_reckoning_step() {
    let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(5.0, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    // Walk a few ticks so the body is moving and issues ground/move sweeps on every tick.
    for t in (50..=250).step_by(50) {
        track.decided(t, key::FORWARD, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let start = *track.estimate().unwrap();
    let _ = mapdata::controller::sweep_memo::clear_table();
    let _ = mapdata::controller::sweep_memo::take_counts();
    let mut a = start;
    let mut b = start;
    client_steps(&mut a, false, &StepWorld::forecast(&kin, 1.0, &grid), &grid, 1, Role::Reckoning);
    let after_first = mapdata::controller::sweep_memo::counts();
    client_steps(&mut b, false, &StepWorld::forecast(&kin, 1.0, &grid), &grid, 1, Role::Reckoning);
    let after_second = mapdata::controller::sweep_memo::counts();
    assert_eq!(a.feet.to_array().map(f32::to_bits), b.feet.to_array().map(f32::to_bits));
    assert!(
        after_first.asked > 0 && after_second.remembered > after_first.remembered,
        "second identical Reckoning client_steps should hit sweep_memo: {after_first:?} -> {after_second:?}"
    );
}

#[test]
fn carrier_level_uses_explicit_none_speed_level_over_single_held_candidate() {
    let mut track = BodyTrack::default();
    // Single-element held-weapon candidate (hands_slot = Some(slot)) with explicit KitSpeeds::none.
    track.set_speed_candidates(vec![1.05]);
    track.set_none_speed_level(Some(0.986));
    track.set_carried(Carried::Battery(0), 0.0);
    if let Some(term) = survarium::v026g::bot_skills::carried_battery_term() {
        let expected = (0.986 + term).max(0.0);
        assert!(
            (track.level() - expected).abs() < 1e-6,
            "carrier_level should use none_level (0.986), not held candidate (1.05): got {}, expected {expected}",
            track.level()
        );
    } else {
        assert_eq!(track.none_level, Some(0.986));
    }
    track.set_carried(Carried::Nothing, 0.0);
    assert!((track.level() - 1.05).abs() < 1e-6);
}

#[test]
fn aim_held_world_lets_aim_out_ms_unlock_sprint_after_release() {
    use super::super::sprint_gates::{AimAt, GunGate, HandsState, WorldGates, WorldHands};
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.set_aim_out_ms(200);
    let aim_keys = key::FORWARD | key::AIM;
    let sprint_keys = key::FORWARD | key::SPRINT;
    let aim_gates = WorldGates {
        sprinting: false,
        hands: WorldHands::Gun(GunGate { state: HandsState::Idle, aim: AimAt::Up, sprint_wait: None, aimed: true }),
    };
    track.decided(1_000, aim_keys, (0.0, 0.0), 0.0, &kin, None);
    track.fixed(Fix { keys: aim_keys, gates: Some(aim_gates), ..fix(1_000, Vec3::ZERO, 0.0) }, &kin, None);
    // Release AIM at 1_050 and try to sprint: as_taken strips SPRINT for 200 ms (through 1_200), then unlocks at 1_250.
    for t in (1_050..=1_250).step_by(50) {
        track.decided(t, sprint_keys, (0.0, 0.0), 0.0, &kin, None);
    }
    let sample = |time| {
        track
            .as_taken(Tick { time, keys: sprint_keys, turn: (0.0, 0.0), kick: 0.0, jump: JumpGate::Open, legs_broken: false })
            .keys
    };
    assert_eq!(sample(1_150), key::FORWARD, "within 200 ms aim_out_ms after releasing AIM");
    assert_eq!(sample(1_250), sprint_keys, "sprint unlocks past 200 ms aim_out_ms instead of 1 Hz lockout");
}

#[test]
fn client_body_honors_creep_on_site_in_steps_and_from_saved() {
    let triangles = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let start = Vec3::new(5.0, 0.0, 5.0);
    let yaw = -std::f32::consts::FRAC_PI_2;
    let keys = key::CROUCH | key::FORWARD;

    // 1. Steady Creep::OnSite via client_steps: stays crouched and stationary.
    let mut track = BodyTrack::default();
    track.set_leg_damage(LegDamage::of(&[10_000, 10_000], 0));
    track.set_creep(0, Creep::OnSite);
    track.fixed(Fix { keys, ..fix(0, start, yaw) }, &kin, Some(&grid));
    for t in (50..=500).step_by(50) {
        track.decided(t, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = track.estimate().unwrap();
    assert!(at.client.is_some());
    assert!(at.kept.is_some_and(|k| k.controller.crouched && k.controller.input_crouch), "CROUCH preserved");
    assert!(
        at.feet.distance_xz(start) < 1e-3,
        "Creep::OnSite must keep ClientBody stationary: moved {:.4} m to {:?}",
        at.feet.distance_xz(start),
        at.feet
    );

    // 2. Saved controller at W with W-50 holding CROUCH|FORWARD while step_creep == Creep::OnSite:
    //    client_at masks W-50 so body.moving does not carry an unmasked move key into W+50.
    let saved = at.client.unwrap().save();
    let mut from_world = BodyTrack::default();
    from_world.set_leg_damage(LegDamage::of(&[10_000, 10_000], 0));
    from_world.decided(950, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
    from_world.decided(1_000, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
    from_world.set_creep(1_000, Creep::OnSite);
    from_world.fixed(Fix { controller: Some(saved), keys, ..fix(1_000, start, yaw) }, &kin, Some(&grid));
    for t in (1_050..=1_300).step_by(50) {
        from_world.decided(t, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let after = from_world.estimate().unwrap();
    assert!(
        after.feet.distance_xz(start) < 1e-3,
        "client_at must mask OnSite W-50 input: moved {:.4} m to {:?}",
        after.feet.distance_xz(start),
        after.feet
    );
}

#[test]
fn put_down_preserves_legs_broken_and_failed_resume_jump_keeps_arc() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 20.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(2.0, 0.0, 8.0, 10.0, 1.3));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let under = Vec3::new(4.0, 0.0, 5.0);
    let yaw = -std::f32::consts::FRAC_PI_2;
    let crouched = put_down(&grid, under, yaw, 1.0, true);
    assert!(crouched.controller().crouched && !crouched.controller().can_stand);

    // Standing JUMP (no FORWARD) passes Direction::Forward in client_at, then resume_jump returns Err(Unported).
    // `*arc` must NOT be cleared before resume_jump succeeds.
    let open = Vec3::new(14.0, 0.0, 5.0);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.decided(1_000, key::JUMP, (0.0, 0.0), 0.0, &kin, Some(&grid));
    let world = fix(1_100, open, yaw);
    let mut arc = Some(Jump::Clip(JumpArc::pressed(1_000, key::JUMP, [0.0, 0.0], open, yaw)));
    let mut due = None;
    let body = track.client_at(&world, open, 1.0, Creep::Free, &grid, (&mut arc, &mut due));
    assert!(body.is_none(), "standing jump resume_jump returns Err(Unported)");
    assert!(arc.is_some(), "failed resume_jump must preserve *arc fallback");
    assert!(due.is_none());
}

#[test]
fn client_body_tracks_aim_speed_bonuses_in_decided_and_from_saved() {
    let triangles = floor(0.0, 0.0, 30.0, 10.0, 0.0).to_vec();
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 30.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let start = Vec3::new(3.0, 0.0, 5.0);
    let yaw = -std::f32::consts::FRAC_PI_2; // facing +x
    let keys = key::FORWARD | key::AIM;
    let run = |bonuses: SpeedBonuses| {
        let mut track = BodyTrack::default();
        track.set_speed_bonuses(bonuses);
        track.fixed(Fix { keys, ..fix(0, start, yaw) }, &kin, Some(&grid));
        for t in (50..=1_000).step_by(50) {
            track.decided(t, keys, (0.0, 0.0), 0.0, &kin, Some(&grid));
        }
        let est = *track.estimate().unwrap();
        (est.feet.x - start.x, est.velocity[0])
    };
    let (dx_zero, v_zero) = run(SpeedBonuses::default());
    let (dx_bonus, v_bonus) = run(SpeedBonuses { aim_sum: 0.12, ..SpeedBonuses::default() });
    assert!((v_zero - 3.18).abs() < 0.05, "steady zero-bonus aimed speed {v_zero}");
    assert!((v_bonus - 3.18 * 1.12).abs() < 0.05, "steady +0.12 aimed speed {v_bonus}");
    assert!(dx_bonus > dx_zero + 0.30, "aim_sum +0.12 should travel farther: {dx_bonus:.3} vs {dx_zero:.3}");
}

/// `AfterLanding::Held { steps }` plays `steps` forward ground steps after landing then `STAY_STEPS` let-go,
/// and does not reject a touchdown on a lower rim/step when the held steps finish up on the landing (`touched_up`
/// is gated to `AfterLanding::WalkOn` only).
#[test]
fn after_landing_held_steps_climb_onto_landing_while_walk_on_keeps_touchdown_gate() {
    let mut triangles: Vec<Triangle> = floor(0.0, 0.0, 10.0, 10.0, 0.0).to_vec();
    triangles.extend(floor(10.0, 0.0, 11.6, 10.0, 0.75));
    triangles.extend(floor(11.6, 0.0, 20.0, 10.0, 1.45));
    triangles.extend(pit_wall(10.0, 0.0, 10.0, 0.0, 0.75));
    triangles.extend(pit_wall(11.6, 0.0, 10.0, 0.75, 1.45));
    let grid = WalkGrid::build(&triangles, [0.0, 0.0, 20.0, 10.0], 0.25, Body::default()).with_client_walker(&triangles);
    let kin = Kinematics::default();
    let mut track = BodyTrack::default();
    track.fixed(fix(0, Vec3::new(9.8, 0.0, 5.0), -std::f32::consts::FRAC_PI_2), &kin, Some(&grid));
    for time in (50..=400).step_by(50) {
        track.decided(time, 0, (0.0, 0.0), 0.0, &kin, Some(&grid));
    }
    let at = *track.estimate().unwrap();
    let world = PressWorld { kin: &kin, level: 1.0, grid: &grid };
    let (take_off, landing) = (Vec3::new(9.9, 0.0, 5.0), Vec3::new(12.1, 1.45, 5.0));
    let walk_on = press_forecast(&at, &PressPlan { walk: key::FORWARD, press_in: 0, take_off, landing, after: AfterLanding::WalkOn }, &world);
    assert!(matches!(walk_on, PressOutcome::Short { .. }), "WalkOn keeps touched_up gate: {walk_on:?}");
    // Holding forward for 7 steps (matching WalkOn's climb distance) lands and stays via AfterLanding::Held.
    let held = press_forecast(&at, &PressPlan { walk: key::FORWARD, press_in: 0, take_off, landing, after: AfterLanding::Held { steps: 7 } }, &world);
    assert!(matches!(held, PressOutcome::Lands { rest } if rest.y > 1.3), "Held must climb onto top and land: {held:?}");
}

