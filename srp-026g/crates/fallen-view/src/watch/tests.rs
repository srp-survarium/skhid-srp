use super::*;
use crate::orbit::{CLEAR_M, FULL_M, HIGHEST, LOWEST, OFF_BODY_M};

/// Planes (a point, a unit normal) a ray stops at, facing it: each a half-space of solid behind it.
struct Planes(&'static [([f32; 3], [f32; 3])]);

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, y, z)
}

impl Level for Planes {
    fn first_hit(&mut self, from: Vec3, to: Vec3) -> Option<f32> {
        let way = to - from;
        self.0
            .iter()
            .filter_map(|&(point, normal)| {
                let normal = vector(normal);
                let facing = way.dot(normal);
                let share = (vector(point) - from).dot(normal) / facing;
                (facing < 0.0 && (0.0..=1.0).contains(&share)).then_some(share)
            })
            .reduce(f32::min)
    }
}

impl Planes {
    /// How deep in the open `point` is: the least height over any plane.
    fn open(&self, point: Vec3) -> f32 {
        self.0.iter().map(|&(p, n)| (point - vector(p)).dot(vector(n))).fold(f32::MAX, f32::min)
    }
}

const FLOOR: ([f32; 3], [f32; 3]) = ([0.0; 3], [0.0, 1.0, 0.0]);
const OPEN: Planes = Planes(&[FLOOR]);
/// A wall 0.4 m beside the body; a slope of 20 degrees; a room 3 m wide under a roof; a crawl space 0.9 m high.
const WALL: Planes = Planes(&[FLOOR, ([0.4, 0.0, 0.0], [-1.0, 0.0, 0.0])]);
const SLOPE: Planes = Planes(&[([0.0, -0.05, 0.0], [0.0, 0.94, 0.342])]);
const ROOM: Planes = Planes(&[
    FLOOR,
    ([0.0, 2.2, 0.0], [0.0, -1.0, 0.0]),
    ([-1.5, 0.0, 0.0], [1.0, 0.0, 0.0]),
    ([1.5, 0.0, 0.0], [-1.0, 0.0, 0.0]),
]);
const LOW: Planes = Planes(&[FLOOR, ([0.0, 0.9, 0.0], [0.0, -1.0, 0.0])]);

/// He lies along +Z, head far from the start.
const BODY: Body = Body { head: Vec3 { x: 0.0, y: 0.18, z: 1.6 }, feet: Vec3 { x: 0.0, y: 0.08, z: 0.1 } };

/// On a slope that falls toward +Z's rise: the same body laid on it.
fn lying_on(planes: &Planes) -> Body {
    let [_, ny, nz] = planes.0[0].1;
    let lift = |p: Vec3| p + Vec3::Y * (-nz / ny * p.z).max(-p.y + 0.05);
    if ny < 1.0 { Body { head: lift(BODY.head) + Vec3::Y * 0.6, feet: lift(BODY.feet) + Vec3::Y * 0.1 } } else { BODY }
}

fn eyes() -> View {
    View::level(Vec3::new(0.0, 1.65, 0.0), Vec3::Z)
}

fn off_body(eye: Vec3, body: Body) -> f32 {
    let along = body.feet - body.head;
    let share = ((eye - body.head).dot(along) / along.length_squared()).clamp(0.0, 1.0);
    (eye - (body.head + along * share)).length()
}

/// Steps `watch` for `ms` in frames of `step` ms; every picture to `seen`.
fn play(watch: &mut Watch, level: &mut Planes, from_ms: u32, ms: u32, step: u32, fallen: Option<Fallen>, seen: &mut Vec<Shown>) {
    for now in (from_ms..from_ms + ms).step_by(step as usize) {
        seen.extend(watch.step(now, eyes(), fallen, level));
    }
}

fn fall(level: &mut Planes, body: Body, mate: Option<Vec3>, step: u32) -> (Watch, Vec<Shown>) {
    let (mut watch, mut seen) = (Watch::NEW, Vec::new());
    assert_eq!(watch.step(0, eyes(), None, level), None);
    play(&mut watch, level, step, 4000, step, Some(Fallen { body, mate, mouse: Mouse::default() }), &mut seen);
    (watch, seen)
}

#[test]
fn a_game_in_which_nobody_fell_keeps_its_own_view() {
    let (mut watch, mut seen) = (Watch::NEW, Vec::new());
    play(&mut watch, &mut Planes(OPEN.0), 0, 1000, 20, None, &mut seen);
    assert_eq!(seen, []);
}

#[test]
fn the_view_stays_in_the_open_off_the_body_and_comes_without_a_cut() {
    for (name, planes) in [("open", OPEN), ("wall", WALL), ("slope", SLOPE), ("room", ROOM), ("low roof", LOW)] {
        for step in [20, 25, 50] {
            let mut level = Planes(planes.0);
            let body = lying_on(&level);
            let (_, seen) = fall(&mut level, body, None, step);
            let mut last = eyes().eye;
            for (i, shown) in seen.iter().enumerate() {
                let eye = shown.view.eye;
                // under the low roof the eyes it starts from are over the roof
                if name != "low roof" || eye.y < 0.9 {
                    assert!(level.open(eye) > 0.05, "{name} {step} ms {i}: in a surface: {eye:?}");
                }
                let most = 9.0 * step as f32 / 1000.0;
                if name != "low roof" {
                    assert!((eye - last).length() <= most, "{name} {step} ms {i}: a jump from {last:?} to {eye:?}");
                }
                assert!(!shown.head || (eye - body.head).length() > HEAD_DRAWN_M);
                last = eye;
            }
            let settled = seen.last().unwrap();
            assert!(settled.head, "{name}: {settled:?}");
            assert!(off_body(settled.view.eye, body) >= OFF_BODY_M, "{name} {step} ms: in the body: {settled:?}");
            assert!((settled.view.eye - body.head).length() <= FULL_M + 1.5, "{name}: {settled:?}");
            // the body is in the middle half of the picture
            let to_body = (body.head.lerp(body.feet, 0.45) - settled.view.eye).direction().unwrap();
            assert!(to_body.dot(settled.view.forward) > 0.8, "{name}: {settled:?}");
            assert!(settled.view.up.y > 0.3, "{name}: {settled:?}");
        }
    }
}

#[test]
fn the_view_does_not_depend_on_how_often_it_is_asked() {
    for planes in [OPEN, ROOM] {
        let last = |step| fall(&mut Planes(planes.0), BODY, None, step).1.last().unwrap().view.eye;
        assert!((last(20) - last(25)).length() < 0.05);
        assert!((last(25) - last(50)).length() < 0.1);
    }
}

#[test]
fn a_mate_who_stands_is_seen_beyond_the_body() {
    for mate in [Vec3::new(12.0, 0.0, 1.0), Vec3::new(-9.0, 0.0, -7.0), Vec3::new(0.0, 0.0, 15.0)] {
        let (_, seen) = fall(&mut Planes(OPEN.0), BODY, Some(mate), 20);
        let view = seen.last().unwrap().view;
        let to_mate = (mate - view.eye).reject(Vec3::Y).direction().unwrap();
        let ahead = view.forward.reject(Vec3::Y).direction().unwrap();
        assert!(to_mate.dot(ahead) > 0.95, "{mate:?}: {view:?}");
    }
}

#[test]
fn standing_again_the_view_goes_back_into_the_eyes_without_a_cut() {
    let mut level = Planes(ROOM.0);
    let (mut watch, seen) = fall(&mut level, BODY, None, 20);
    let mut last = seen.last().unwrap().view.eye;
    let mut back = Vec::new();
    play(&mut watch, &mut level, 4020, 1500, 20, None, &mut back);
    assert!(!back.is_empty() && back.len() <= (BACK_MS / 20) as usize + 1);
    for shown in &back {
        assert!((shown.view.eye - last).length() < 0.25, "{shown:?} {last:?}");
        assert!(level.open(shown.view.eye) > 0.05);
        last = shown.view.eye;
    }
    assert!((last - eyes().eye).length() < 0.1, "{last:?}");
    assert_eq!(watch.step(6000, eyes(), None, &mut level), None);
}

#[test]
fn a_new_life_far_away_is_cut_to() {
    let mut level = Planes(OPEN.0);
    let (mut watch, _) = fall(&mut level, BODY, None, 20);
    let elsewhere = View::level(Vec3::new(60.0, 1.65, 0.0), Vec3::X);
    assert_eq!(watch.step(4020, elsewhere, None, &mut level), None);
}

#[test]
fn a_body_that_slides_to_a_wall_keeps_the_view_before_the_wall() {
    let mut level = Planes(WALL.0);
    let (mut watch, mut seen) = (Watch::NEW, Vec::new());
    for frame in 0..200u32 {
        // from 2 m off the wall to 10 cm off it
        let x = -1.6 + 1.9 * (frame as f32 / 100.0).min(1.0);
        let body = Body { head: BODY.head + Vec3::X * x, feet: BODY.feet + Vec3::X * x };
        seen.extend(watch.step(frame * 20, eyes(), Some(Fallen { body, mate: None, mouse: Mouse::default() }), &mut level));
    }
    assert!(seen.iter().all(|shown| level.open(shown.view.eye) > CLEAR_M * 0.5));
}

#[test]
fn bad_numbers_give_the_game_its_view() {
    let mut level = Planes(OPEN.0);
    let nan = Vec3::new(f32::NAN, 0.0, 0.0);
    let fallen = Fallen { body: Body { head: nan, feet: nan }, mate: None, mouse: Mouse::default() };
    let mut watch = Watch::NEW;
    assert_eq!(watch.step(0, eyes(), Some(fallen), &mut level), None);
}

/// The fall's four seconds on, `ms` more in frames of `step` ms with the mouse turning at `right` and `up` rad a second.
fn steer(watch: &mut Lying, level: &mut Planes, ms: u32, step: u32, mate: Option<Vec3>, (right, up): (f32, f32)) -> Vec<Shown> {
    let dt = step as f32 / 1000.0;
    let mouse = Mouse { right: right * dt, up: up * dt };
    let from = watch.tests_time.unwrap_or(4000);
    watch.tests_time = Some(from + ms);
    (from..from + ms)
        .step_by(step as usize)
        .filter_map(|now| watch.watch.step(now + step, eyes(), Some(Fallen { body: BODY, mate, mouse }), level))
        .collect()
}

/// A watch that lies, and how far its time has gone.
struct Lying {
    watch: Watch,
    tests_time: Option<u32>,
}

fn lying(level: &mut Planes, mate: Option<Vec3>, step: u32) -> Lying {
    Lying { watch: fall(level, BODY, mate, step).0, tests_time: None }
}

/// Where the camera stands about the body: its turn and its elevation over the point it turns about, rad.
fn standing(shown: &Shown) -> (f32, f32) {
    let out = shown.view.eye - (BODY.head.lerp(BODY.feet, 0.45) + Vec3::Y * 0.35);
    (out.x.atan2(out.z), (out.y / out.length()).asin())
}

fn turned(from: f32, to: f32) -> f32 {
    (to - from + 3.0 * core::f32::consts::PI) % (2.0 * core::f32::consts::PI) - core::f32::consts::PI
}

#[test]
fn the_side_chosen_is_the_start_and_the_mouse_turns_from_it() {
    for step in [20, 25] {
        let mut level = Planes(OPEN.0);
        let mate = Some(Vec3::new(12.0, 0.0, 1.0));
        let mut watch = lying(&mut level, mate, step);
        let start = standing(steer(&mut watch, &mut level, step, step, mate, (0.0, 0.0)).last().unwrap());
        // on the side away from the mate
        assert!(turned(-core::f32::consts::FRAC_PI_2, start.0).abs() < 0.1, "{start:?}");
        let seen = steer(&mut watch, &mut level, 1000, step, mate, (1.0, 0.0));
        let end = standing(seen.last().unwrap());
        assert!((turned(start.0, end.0) - 1.0).abs() < 0.05, "{step} ms: {start:?} {end:?}");
        // the first turned frame goes on from where it stood, and the view has no roll
        assert!(turned(start.0, standing(&seen[0]).0).abs() < 0.05);
        assert!(seen.iter().all(|shown| shown.view.up.cross(shown.view.forward).y.abs() < 1e-3));
    }
}

#[test]
fn once_the_mouse_has_moved_nothing_else_turns_the_camera() {
    let mut level = Planes(OPEN.0);
    let mut watch = lying(&mut level, Some(Vec3::new(12.0, 0.0, 1.0)), 20);
    steer(&mut watch, &mut level, 100, 20, Some(Vec3::new(12.0, 0.0, 1.0)), (1.0, 0.0));
    let held = standing(steer(&mut watch, &mut level, 20, 20, None, (0.0, 0.0)).last().unwrap());
    // the mate walks round; the camera stays
    let after = standing(steer(&mut watch, &mut level, 4000, 20, Some(Vec3::new(0.0, 0.0, -12.0)), (0.0, 0.0)).last().unwrap());
    assert!(turned(held.0, after.0).abs() < 0.02 && (held.1 - after.1).abs() < 0.02, "{held:?} {after:?}");
}

#[test]
fn the_elevation_stays_within_its_limits() {
    for step in [20, 25] {
        let mut level = Planes(OPEN.0);
        let mut watch = lying(&mut level, None, step);
        let down = steer(&mut watch, &mut level, 3000, step, None, (0.0, -1.0));
        let high = standing(down.last().unwrap()).1;
        assert!((high - HIGHEST).abs() < 0.05, "{step} ms: {high}");
        let up = steer(&mut watch, &mut level, 3000, step, None, (0.0, 1.0));
        let low = up.last().unwrap();
        // as low as the ground lets it, never under the limit
        assert!(standing(low).1 >= LOWEST - 0.02 && standing(low).1 < 0.0, "{step} ms: {:?}", standing(low));
        assert!(up.iter().chain(&down).all(|shown| level.open(shown.view.eye) > 0.05));
    }
}

#[test]
fn a_wall_during_a_turn_pulls_the_camera_in_and_lets_it_back() {
    for planes in [WALL, ROOM] {
        for step in [20, 25] {
            let mut level = Planes(planes.0);
            let mut watch = lying(&mut level, None, step);
            // once round and on, at a turn a player makes
            let seen = steer(&mut watch, &mut level, 5000, step, None, (1.5, 0.0));
            let mut last = seen[0].view.eye;
            for shown in &seen {
                let eye = shown.view.eye;
                assert!(level.open(eye) > 0.05, "{step} ms: in a wall: {eye:?}");
                assert!(off_body(eye, BODY) >= 0.3, "{step} ms: in the body: {eye:?}");
                // in at once, so only outward moves are held to a speed
                let out = |p: Vec3| (p - BODY.head.lerp(BODY.feet, 0.45)).length();
                assert!(out(eye) - out(last) < 0.2, "{step} ms: thrown out: {last:?} {eye:?}");
                last = eye;
            }
        }
    }
}

#[test]
fn the_mouse_turns_as_far_at_25_ms_as_at_20() {
    let last = |step| {
        let mut level = Planes(OPEN.0);
        let mut watch = lying(&mut level, None, step);
        steer(&mut watch, &mut level, 1000, step, None, (0.8, -0.3)).last().unwrap().view.eye
    };
    assert!((last(20) - last(25)).length() < 0.05);
}

#[test]
fn a_turn_left_over_from_before_the_fall_is_not_the_cameras() {
    let first = |mouse| {
        let mut watch = Watch::NEW;
        let fallen = Fallen { body: BODY, mate: None, mouse };
        watch.step(0, eyes(), Some(fallen), &mut Planes(OPEN.0));
        watch
    };
    assert_eq!(first(Mouse { right: 2.0, up: 1.0 }), first(Mouse::default()));
}
