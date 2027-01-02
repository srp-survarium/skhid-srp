//! The client's walk tick over a map's collision: the game's own step ([`physics::controller`]) with the map file as its
//! world.
//!
//! The sweeps cast [`Shape::CapsuleAt`] (the controller's own centre and dims) by the way from the start's origin to the
//! end's, so that [`super::Caster::Exe`] (the exe's own GJK and time of impact, bit for bit) gets the exe's numbers: with
//! it the step is the exe's bits in 991 of 1,000 traced steps of the game on equal triangles
//! (`docs/notes/exactness_rig.md` section 3b).
//!
//! Where this world still parts from the game's own:
//! - it knows no order of the objects (the broadphase's is the running game's), so between two objects met at one
//!   fraction it keeps the one it met first;
//! - of the contacts of a down sweep it judges the closest only, where the game's callback keeps the closest firm one and
//!   the closest steep one apart ([`physics::controller::GroundContacts`]);
//! - when a side slide clips a wall on the way off a ledge it keeps the slope for the fall. The published routes were
//!   walked that way. Using the wall instead changes where drops land and can cut off a whole set of floors;
//! - it casts the wall's second look at a ball too ([`World::is_ball`]), and its head-on look's two rays in the other
//!   order: the exe's cross product with z negated turns round.

use physics::controller::{Footing, Frame, Hit, Landed, SmallRound, Sweep, World};
pub use physics::controller::{
    Controller, CrouchInput, GRAVITY_MS2, LandingGround, MoveTest, Saved, Settings, SettingsBits, StepNotes, TickInput, WallNormal,
};

use super::sweep_memo::{self, Key};
use super::{Collision, Contact, Shape, SolidId, Surface};
use crate::math::Vec3;

/// The walk's console settings as the live game's `startup.cfg` sets them (its `cc_` lines, the file of revision 118):
/// the server's own copy. A game reads its own (the client patches' `vostok::controller::settings`); the server runs no
/// game, and its game data has of `startup.cfg` only the size and the sum a match checks (`resources_db::checked`). So
/// the bots' maps are built on these numbers and the bots walk by them: a release that changes a `cc_` line of the file
/// changes them here, and builds the bots' maps again.
///
/// The wall normal is not the game's but the port's first stand-in ([`WallNormal::FaceMadeHorizontal`]); [`RAYS`] is
/// the game's.
#[allow(clippy::approx_constant)]
pub const LIVE: Settings = Settings {
    step_height: 0.80,
    max_slope_cos: 0.57358,
    idle_max_slope_cos: 0.70711,
    on_ground_max_vertical_speed: 2.0,
    additional_down_speed: 0.05,
    min_walk_speed: 3.0,
    wall_slide: true,
    wall_slide_bouncing_factor: 0.080,
    wall_full_slide_dot: 0.50,
    move_step_margin: 0.040,
    stand_move_complex_test: true,
    crouch_move_complex_test: false,
    prevent_slope_acceleration: true,
    impassable_slope_side_slide: true,
    impassable_slope_down_slide: true,
    impassable_slope_down_slide_offset: 0.0,
    slope_slide_bouncing_factor: 0.50,
    slide_coefficient: 1.0,
    already_sliding_on_slope_dp: 0.20,
    ground_normal_via_ray_offset: 0.050,
    max_vertical_speed_to_can_jump: 4.0,
    low_ceiling_slide: true,
    low_ceiling_slide_bouncing_factor: 0.40,
    wall_normal: WallNormal::FaceMadeHorizontal,
    round_shapes_max_radius: 0.80,
    blocking_ceiling_normal_max_dot: 0.50,
    blocking_ceiling_slide_acceleration: 0.10,
    blocking_ceiling_slide_slowdown: 0.10,
};

/// The game's wall normal: `cc_wall_normal_via_ray on` with `cc_wall_normal_via_ray_offset 0.030`.
pub const RAYS: WallNormal = WallNormal::Rays { offset: 0.030 };

/// What a contact of the map's collision is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    object: Option<SolidId>,
    on: Surface,
}

impl Contact {
    /// The contact as the step reads it.
    fn hit(&self) -> Hit<Met> {
        Hit { t: self.t, point: self.point, normal: self.normal, met: Met { object: self.object, on: self.on } }
    }
}

/// The swept shape at the sweep's start.
fn shape_of(sweep: &Sweep) -> Shape {
    let centre = sweep.from;
    match sweep.shape {
        physics::controller::Shape::Capsule { radius, half_height } => Shape::CapsuleAt { centre, radius, half_height },
        physics::controller::Shape::Cylinder { half_height, radius, margin } => {
            Shape::Cylinder { centre, half: half_height, radius, margin }
        }
        physics::controller::Shape::Sphere { radius } => Shape::Sphere { centre, radius },
    }
}

impl World for Collision {
    const FRAME: Frame = Frame::Map;
    type Met = Met;

    fn closest(&self, sweep: &Sweep) -> Option<Hit<Met>> {
        let kept = sweep_memo::closest(
            || Key::of(self, sweep),
            || self.sweep_closest_to(shape_of(sweep), sweep.to, |c| sweep.takes(&c.hit())),
        );
        kept.map(|c| c.hit())
    }

    fn ground(&self, sweep: &Sweep, judge: impl Fn(&Hit<Met>) -> Footing) -> Option<Landed<Met>> {
        let hit = self.closest(sweep)?;
        Some(Landed { footing: judge(&hit), hit })
    }

    fn surface(&self, met: Met) -> physics::controller::Surface {
        let round: Option<SmallRound> = match met.on {
            Surface::Face { .. } => None,
            Surface::Primitive { round, .. } => round,
        };
        physics::controller::Surface { walker: met.on.walker(), round }
    }

    fn look(&self, met: Met, from: Vec3, to: Vec3) -> Option<Vec3> {
        self.look_ray(met.object, from, to)
    }

    fn is_ball(&self, _: Met) -> bool {
        false
    }

    fn slide_normal(&self, slope: Vec3, _: Vec3) -> Vec3 {
        slope
    }

    fn face_normal(&self, met: Met) -> Option<Vec3> {
        match met.on {
            Surface::Face { normal, .. } => Some(normal),
            Surface::Primitive { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Triangle, WalkerBehaviour};

    const UP: Vec3 = Vec3::Y;

    fn tri(a: Vec3, b: Vec3, c: Vec3, walker: WalkerBehaviour) -> Triangle {
        Triangle { v: [a, b, c], walker }
    }

    fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3, out: &mut Vec<Triangle>) {
        out.push(tri(a, b, c, WalkerBehaviour::BySlope));
        out.push(tri(a, c, d, WalkerBehaviour::BySlope));
    }

    fn ground(y: f32, x0: f32, x1: f32, out: &mut Vec<Triangle>) {
        quad(Vec3::new(x0, y, -10.0), Vec3::new(x0, y, 10.0), Vec3::new(x1, y, 10.0), Vec3::new(x1, y, -10.0), out);
    }

    /// [tie-safe] The down sweep's keeper marks a tie that turns on the order: over a tilted face laid twice (the same
    /// corners, once a face a body always walks on and once one no body walks on) the sweep meets both at one fraction with
    /// other surfaces and keeps the first; a watched sweep marks the thread, and the content order turned round keeps the
    /// other face, whose ground normal is another. Over the face laid once nothing is marked.
    #[test]
    fn the_down_sweep_marks_a_tie_between_two_surfaces() {
        use crate::controller::ties;
        let corners = [Vec3::new(-2.0, -0.2, -2.0), Vec3::new(-2.0, 0.2, 2.0), Vec3::new(2.0, 0.2, 2.0), Vec3::new(2.0, -0.2, -2.0)];
        let laid = |twin: bool| {
            let mut tris = Vec::new();
            for walker in [WalkerBehaviour::Walk, WalkerBehaviour::DontWalk].into_iter().take(1 + usize::from(twin)) {
                tris.push(tri(corners[0], corners[1], corners[2], walker));
                tris.push(tri(corners[0], corners[2], corners[3], walker));
            }
            Collision::build(&tris)
        };
        let s = LIVE;
        // Well inside one of the face's two triangles: the other is no tie of the face laid once.
        let c = Controller::standing_at(Vec3::new(1.5, 0.1, -1.0));
        let down = |world: &Collision| c.down_sweep(world, c.pos, -1.0, &s);
        // Whether a watched sweep is marked: no two answers are the same here, so the safer answer is asked for exactly then.
        let marked = |world: &Collision| {
            let mut marked = false;
            ties::settled_by(ties::Site::Other, 2, || down(world), |_, _| false, |first, _| {
                marked = true;
                first
            });
            marked
        };
        let twice = laid(true);
        let plays = [0u8, 1].map(|order| ties::with_order(order, || down(&twice)).expect("the ground under the body"));
        assert_eq!((plays[0].0, plays[0].1), (plays[1].0, plays[1].1), "one fraction and point");
        assert_ne!(plays[0].2, plays[1].2, "the two faces' ground normals: {plays:?}");
        assert!(plays.iter().any(|p| p.2 == UP), "one of them is the face a body walks on: {plays:?}");
        assert!(marked(&twice), "the tie is marked");
        let once = laid(false);
        assert!(down(&once).is_some() && !marked(&once), "no tie over the face laid once");
    }

    /// Walks a body east at 3.5 m/s in whole ticks for `ticks`; returns it.
    fn walk(world: &Collision, feet: Vec3, ticks: usize) -> Controller {
        let mut c = Controller::standing_at(feet);
        for _ in 0..ticks {
            c.walk = Vec3::new(3.5 * 0.05, 0.0, 0.0);
            c.step(world, 0.05, &LIVE);
        }
        c
    }

    /// The walker brushes a steep bank, slides sideways into the wall and finds no floor. The wall stops the slide,
    /// but the bank still decides the fall. Replacing it with the wall changed the drop routes on three maps.
    #[test]
    fn a_slide_off_a_bank_keeps_the_bank_for_the_fall() {
        let mut tris = Vec::new();
        quad(Vec3::new(0.4, -0.4, 0.0), Vec3::new(0.4, -0.4, 1.0), Vec3::new(0.5, 0.4, 1.0), Vec3::new(0.5, 0.4, 0.0), &mut tris);
        quad(Vec3::new(-1.0, -1.0, 0.46), Vec3::new(1.0, -1.0, 0.46), Vec3::new(1.0, 3.0, 0.46), Vec3::new(-1.0, 3.0, 0.46), &mut tris);
        let world = Collision::build(&tris);
        let mut body = Controller::standing_at(Vec3::ZERO);
        let input = TickInput {
            walk: Vec3::new(0.131, 0.0, 0.131),
            air_control: Vec3::ZERO,
            crouch: CrouchInput::Tested { key: false, legs_broken: false },
            sprinting: false,
        };
        let notes = body.tick(&world, 0.05, &LIVE, input);
        assert!(notes.side_slide && body.feet().y < 0.0, "{notes:?}");
        let n = body.contact_normal;
        assert!(n.x < -0.9 && n.y > 0.1 && n.z.abs() < 0.01, "{n:?}");
    }

    /// The sprint byte picks the forward step's move test only (0x7D33D); the impassable slope's side slide takes the
    /// console's (0x7D864..0x7D88A). The two differ by the cylinder's margin: a wall 0.40 m from the body's axis is met at
    /// once by the complex test (0.38 + 0.04 m) and only after 2 cm by the simple one (the capsule's 0.38 m). Case 15 of the
    /// drift lab (Chemical Plant, a body sprinting into a post): the exe's side slide met the post's mesh at 0 and the body
    /// stayed 3.3 s; with the sprint's simple test the port slid 0.25 m a tick (Unicorn on the traced steps).
    #[test]
    fn the_sprint_picks_the_forward_test_only() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        quad(Vec3::new(-5.0, -1.0, 0.40), Vec3::new(5.0, -1.0, 0.40), Vec3::new(5.0, 3.0, 0.40), Vec3::new(-5.0, 3.0, 0.40), &mut tris);
        let world = Collision::build(&tris);
        let c = Controller::standing_at(Vec3::ZERO);
        let s = LIVE;
        assert_eq!(c.forward_move_test(&s, true), MoveTest::Simple);
        assert_eq!(c.forward_move_test(&s, false), MoveTest::Complex);
        assert_eq!(c.console_move_test(&s), MoveTest::Complex);
        let from = c.origin + UP * 0.05;
        let to = from + Vec3::new(0.0, 0.0, 0.25);
        let (complex, _) = c.move_sweep(&world, from, to, MoveTest::Complex, &s).expect("the complex test meets the wall");
        let (simple, _) = c.move_sweep(&world, from, to, MoveTest::Simple, &s).expect("the simple test meets the wall");
        assert_eq!(complex, 0.0);
        assert!((simple * 0.25 - 0.02).abs() < 1e-3, "{simple}");
    }

    /// On flat ground the body walks at its speed and stays on the ground.
    /// [bot CPU] Walks with the sweep memo on (a first time and again: the second from the table) end in the bits of the walks
    /// with it off, on a world of steps and walls; and a second world's walks under the same keys are its own, not the first's.
    #[test]
    fn walks_with_the_sweep_memo_are_the_walks_without_it() {
        let world_of = |rise: f32, wall_z: f32| {
            let mut tris = Vec::new();
            ground(0.0, -10.0, 2.0, &mut tris);
            ground(rise, 2.0, 10.0, &mut tris);
            quad(Vec3::new(2.0, 0.0, -10.0), Vec3::new(2.0, rise, -10.0), Vec3::new(2.0, rise, 10.0), Vec3::new(2.0, 0.0, 10.0), &mut tris);
            quad(Vec3::new(-10.0, -1.0, wall_z), Vec3::new(10.0, -1.0, wall_z), Vec3::new(10.0, 3.0, wall_z), Vec3::new(-10.0, 3.0, wall_z), &mut tris);
            Collision::build(&tris)
        };
        let walks = |world: &Collision| -> Vec<String> {
            let mut out = Vec::new();
            for start in [Vec3::ZERO, Vec3::new(1.2, 0.0, 0.3), Vec3::new(-0.7, 0.0, -0.4)] {
                let mut c = Controller::standing_at(start);
                for k in 0..60 {
                    let side = if k % 20 < 10 { 0.6 } else { -0.6 };
                    c.walk = Vec3::new(3.5 * 0.05, 0.0, side * 0.05);
                    c.step(world, 0.05, &LIVE);
                    out.push(format!("{c:?}"));
                }
            }
            out
        };
        let (a, b) = (world_of(0.4, 0.9), world_of(0.25, 0.7));
        let (off_a, off_b) = (walks(&a), walks(&b));
        let _ = sweep_memo::clear_table();
        let _ = sweep_memo::take_counts();
        {
            let _on = sweep_memo::On::new();
            assert_eq!(walks(&a), off_a, "the first walks with the memo");
            let first = sweep_memo::counts();
            assert_eq!(walks(&a), off_a, "the walks again, from the table");
            let again = sweep_memo::counts();
            assert!(first.asked > 0, "{first:?}");
            assert_eq!(again.asked - first.asked, again.remembered - first.remembered, "every sweep of the walks again remembered");
            assert_eq!(walks(&b), off_b, "another world under the same keys");
        }
        let counts = sweep_memo::take_counts();
        assert!(counts.asked > 0, "{counts:?}");
        assert!(sweep_memo::held_entries() > 0, "take_counts keeps warm sweeps for concurrent matches on the same thread");
        assert!(sweep_memo::clear_table() > 0 && sweep_memo::held_entries() == 0, "clear_table drops the table when no match remains");
        assert_eq!(walks(&a), off_a, "off again");
        assert_eq!(sweep_memo::take_counts().asked, 0, "nothing asked with the memo off");
    }

    #[test]
    fn a_body_walks_on_flat_ground() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let c = walk(&world, Vec3::ZERO, 20);
        assert!((c.feet().x - 3.5).abs() < 0.02, "{:?}", c.feet());
        assert!(c.feet().y.abs() < 0.01, "{:?}", c.feet());
    }

    /// A 0.5 m step is walked up (the client steps 0.80); a 1.0 m ledge stops the body.
    #[test]
    fn a_step_under_the_step_height_is_climbed_and_a_ledge_over_it_is_not() {
        for (rise, climbed) in [(0.5f32, true), (1.0, false)] {
            let mut tris = Vec::new();
            ground(0.0, -10.0, 2.0, &mut tris);
            ground(rise, 2.0, 10.0, &mut tris);
            quad(Vec3::new(2.0, 0.0, -10.0), Vec3::new(2.0, rise, -10.0), Vec3::new(2.0, rise, 10.0), Vec3::new(2.0, 0.0, 10.0), &mut tris);
            let world = Collision::build(&tris);
            let c = walk(&world, Vec3::ZERO, 30);
            if climbed {
                assert!(c.feet().x > 4.0 && (c.feet().y - rise).abs() < 0.01, "rise {rise}: {:?}", c.feet());
            } else {
                assert!(c.feet().x < 2.0 && c.feet().y.abs() < 0.01, "rise {rise}: {:?}", c.feet());
            }
        }
    }

    /// The exe's own player_step run in Unicorn on this world (private/grid/controller/unicorn, 2026-11-05) climbs the 0.5 m step
    /// through these feet at ticks 10, 11, 12 and 13; the port agrees within its contact tolerance.
    #[test]
    fn the_step_climb_is_the_exes() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 2.0, &mut tris);
        ground(0.5, 2.0, 10.0, &mut tris);
        quad(Vec3::new(2.0, 0.0, -10.0), Vec3::new(2.0, 0.5, -10.0), Vec3::new(2.0, 0.5, 10.0), Vec3::new(2.0, 0.0, 10.0), &mut tris);
        let world = Collision::build(&tris);
        let exe = [(1.644244f32, 0.253557f32), (1.759254, 0.414009), (1.918323, 0.491118), (2.093098, 0.5)];
        let mut c = Controller::standing_at(Vec3::ZERO);
        for tick in 1..=13 {
            c.walk = Vec3::new(3.5 * 0.05, 0.0, 0.0);
            c.step(&world, 0.05, &LIVE);
            if tick >= 10 {
                let (x, y) = exe[tick - 10];
                let f = c.feet();
                assert!((f.x - x).abs() < 5e-4 && (f.y - y).abs() < 5e-4, "tick {tick}: {f:?} vs exe ({x}, {y})");
            }
        }
    }

    fn crouch_flags(c: &Controller) -> (bool, bool, bool, bool) {
        (c.input_crouch, c.want_crouch, c.can_stand, c.crouched)
    }

    /// The crouch key through the game's logic ([`Controller::crouch_key`]): the four flags before and after each step are
    /// the game's own bodies' (99 of 114 traced releases: held `il-c`; released `-l-c` > `-lsc`; then `--sc` > `--s-`). The
    /// body stands on the second step after the release, and no stand test is made while the key is held.
    #[test]
    fn a_released_crouch_stands_a_step_after_its_stand_test() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let mut c = Controller::standing_at(Vec3::ZERO);
        c.crouch_key(true);
        assert_eq!(crouch_flags(&c), (true, true, true, false));
        c.step(&world, 0.05, &LIVE);
        assert_eq!(crouch_flags(&c), (true, true, false, true));
        c.crouch_key(true);
        c.step(&world, 0.05, &LIVE);
        assert_eq!(crouch_flags(&c), (true, true, false, true), "held: +0x202 stays 0");
        c.crouch_key(false);
        assert_eq!(crouch_flags(&c), (false, true, false, true), "the logic keeps the crouch until the body may stand");
        c.step(&world, 0.05, &LIVE);
        assert_eq!(crouch_flags(&c), (false, true, true, true), "the stand test passes, the capsule is still down");
        c.crouch_key(false);
        assert_eq!(crouch_flags(&c), (false, false, true, true));
        c.step(&world, 0.05, &LIVE);
        assert_eq!(crouch_flags(&c), (false, false, true, false));
        assert!(c.feet().y.abs() < 0.01, "{:?}", c.feet());
    }

    /// Under a ceiling between the crouched and the standing height the released body stays down (18 traced steps
    /// `-l-c` > `-l-c`).
    #[test]
    fn a_crouch_under_a_low_ceiling_is_kept_after_the_release() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        ground(1.4, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let mut c = Controller::standing_at(Vec3::ZERO);
        // Put down as the game would have it there: crouched with the key held.
        c.crouch_key(true);
        c.set_crouched(true);
        for _ in 0..4 {
            c.crouch_key(false);
            c.step(&world, 0.05, &LIVE);
            assert_eq!(crouch_flags(&c), (false, true, false, true));
        }
    }

    /// A crouched body at rest skips its step while the key is held (`can_skip_player_step` 0x7C7E0 asks that the capsule
    /// agree with the key), and not on the step after the release, which makes the stand test.
    #[test]
    fn a_crouched_body_at_rest_skips_its_step_only_while_the_key_is_held() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let mut c = Controller::standing_at(Vec3::ZERO);
        c.crouch_key(true);
        c.step(&world, 0.05, &LIVE);
        c.crouch_key(true);
        assert!(c.step(&world, 0.05, &LIVE).skipped);
        c.crouch_key(false);
        assert!(!c.step(&world, 0.05, &LIVE).skipped);
        assert!(c.can_stand);
    }

    /// A body kept across ticks crouches with the key, walks on crouched, and stands on the second tick after the
    /// release: `tick` is the key, the walk vector and the step.
    #[test]
    fn a_kept_body_ticks_with_its_keys() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let input = |key: bool| TickInput {
            walk: Vec3::new(0.1, 0.0, 0.0),
            air_control: Vec3::ZERO,
            crouch: CrouchInput::Tested { key, legs_broken: false },
            sprinting: false,
        };
        let mut c = Controller::standing_at(Vec3::ZERO);
        let standing = c.dims;
        for _ in 0..4 {
            c.tick(&world, 0.05, &LIVE, input(true));
        }
        assert!(c.crouched && c.dims.1 < standing.1, "{:?}", c.dims);
        assert!((c.feet().x - 0.4).abs() < 1e-3, "{:?}", c.feet());
        c.tick(&world, 0.05, &LIVE, input(false));
        assert!(c.crouched, "the first tick after the release makes the stand test");
        c.tick(&world, 0.05, &LIVE, input(false));
        assert!(!c.crouched && c.dims == standing);
        // A sprinting body takes the simple move test: on open ground the same step.
        let mut a = Controller::standing_at(Vec3::ZERO);
        let mut b = a;
        a.tick(&world, 0.05, &LIVE, input(false));
        b.tick(&world, 0.05, &LIVE, TickInput { sprinting: true, ..input(false) });
        assert_eq!(a, b);
    }

    /// The logic's other crouch rules: a state that does not test the crouch (a jump until it has landed) takes the key
    /// and leaves the wish; both legs broken crouch the body without the key and keep it down; the take-off gives the
    /// wish up when the body may stand.
    #[test]
    fn the_logic_holds_forces_and_gives_up_a_crouch() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let step = |c: &mut Controller, crouch: CrouchInput| {
            c.tick(&world, 0.05, &LIVE, TickInput { walk: Vec3::ZERO, air_control: Vec3::ZERO, crouch, sprinting: false })
        };
        let tested = |key: bool, legs_broken: bool| CrouchInput::Tested { key, legs_broken };

        // In a jump the key is written and nothing else: the body crouches at the first tested frame after it.
        let mut c = Controller::standing_at(Vec3::ZERO);
        step(&mut c, CrouchInput::Held { key: true });
        assert_eq!(crouch_flags(&c), (true, false, true, false));
        step(&mut c, tested(true, false));
        assert_eq!(crouch_flags(&c), (true, true, false, true));
        // And a crouched body's wish is kept while the state does not test it, whatever the key.
        step(&mut c, CrouchInput::Held { key: false });
        assert!(c.want_crouch && c.crouched && !c.input_crouch);

        // Both legs broken: crouched with no key, and down for as long as they are (the key is up, so each step's tail
        // finds room to stand, and the wish stays).
        let mut c = Controller::standing_at(Vec3::ZERO);
        for _ in 0..4 {
            step(&mut c, tested(false, true));
            assert_eq!(crouch_flags(&c), (false, true, true, true));
        }
        // A leg back: the wish is given up, and that step's head stands the capsule.
        step(&mut c, tested(false, false));
        assert_eq!(crouch_flags(&c), (false, false, true, false));

        // The take-off gives the wish up only when the body may stand.
        let mut c = Controller::standing_at(Vec3::ZERO);
        c.crouch_key(true);
        c.jump();
        assert!(c.jumping && !c.want_crouch);
        let mut c = Controller::standing_at(Vec3::ZERO);
        c.crouch_key(true);
        c.can_stand = false;
        c.jump();
        assert!(c.jumping && c.want_crouch);
    }

    /// A body the world found overlapping an enemy's never skips its step again.
    #[test]
    fn a_body_that_met_an_enemy_does_not_skip_its_step() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let mut c = Controller::standing_at(Vec3::ZERO);
        c.step(&world, 0.05, &LIVE);
        assert!(c.step(&world, 0.05, &LIVE).skipped);
        c.colliding_with_player = true;
        assert!(!c.step(&world, 0.05, &LIVE).skipped);
        assert!(c.colliding_with_player);
    }

    /// A wall stops the body with its side 0.42 m off it (the cylinder 0.38 m plus the 0.04 m margin): the exe's too (Unicorn).
    #[test]
    fn a_wall_stops_the_body_at_the_cylinder_and_margin() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        quad(Vec3::new(3.0, 0.0, -10.0), Vec3::new(3.0, 3.0, -10.0), Vec3::new(3.0, 3.0, 10.0), Vec3::new(3.0, 0.0, 10.0), &mut tris);
        let world = Collision::build(&tris);
        let c = walk(&world, Vec3::ZERO, 40);
        assert!((3.0 - c.feet().x - 0.42).abs() < 0.01, "{:?}", c.feet());
    }

    /// A crouched body standing on flat walkable ground cannot jump (`on_ground` is false) but IS grounded (`on_ground_stance` is true).
    #[test]
    fn on_ground_stance_is_true_for_crouched_body_on_floor() {
        let mut tris = Vec::new();
        ground(0.0, -10.0, 10.0, &mut tris);
        let world = Collision::build(&tris);
        let mut c = Controller::standing_at(Vec3::ZERO);
        c.crouch_key(true);
        c.step(&world, 0.05, &LIVE);
        c.crouch_key(true);
        c.step(&world, 0.05, &LIVE);
        assert!(c.crouched);
        assert!(!c.on_ground(&LIVE));
        assert!(c.on_ground_stance(&LIVE));
    }
}
