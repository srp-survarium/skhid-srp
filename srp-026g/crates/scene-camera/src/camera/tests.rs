use mission_rule::tables::{Character, Point};
use mission_rule::{Eye, Height, Lasts, Lens, Look, Men, PointRow, Shot, Showing, Way};

use super::*;

fn row(n: u16) -> PointRow {
    PointRow::new(n).unwrap()
}

/// Shot 0 goes from the first point to the second in front of the third; shot 1 stands at the third and looks at a man.
fn tables() -> Tables {
    let points = [[0.0, 2.0, 0.0], [10.0, 2.0, 0.0], [10.0, 2.0, 10.0]].map(|at| Point::at(at, 0.0).unwrap());
    let lens = [Lens::new(45).unwrap(); 2];
    let film = Default::default();
    let glides = Shot { eye: Eye::On(Way::through(&[row(0), row(1)]).unwrap()), look: Look::At(row(2)), lens, film };
    let watches =
        Shot { eye: Eye::On(Way::through(&[row(2)]).unwrap()), look: Look::AtMan(Height::of(1.0).unwrap()), lens, film };
    let tables = Tables::of(Default::default(), &points, &[Character::default()], &[]).unwrap();
    tables.with_shots(&[glides, watches]).unwrap()
}

fn shot(n: u8, black: bool) -> View {
    let men = Men { looked_at: (n == 1).then(|| Place::new(7).unwrap()), followed: None };
    let showing = Showing { shot: ShotRow::new(n).unwrap(), lasts: Lasts::of_ms(2_000).unwrap(), men };
    View { black, shot: Some(showing), ..View::OWN }
}

/// A game's camera, frame by frame.
struct Game {
    camera: Option<Camera>,
    man: Man,
}

impl Game {
    fn new() -> Game {
        Game { camera: None, man: Man::new([0.0; 3], 0.0, 1.0) }
    }

    fn frame(&mut self, now: u32, held: Option<(View, u32)>) -> Option<Camera> {
        let man = self.man;
        self.camera = Camera::step(self.camera, held, &tables(), now, |_| Some(man));
        self.camera
    }

    /// The black, the eye's x if the camera is taken, and whether it cut.
    fn sees(&mut self, now: u32, held: Option<(View, u32)>) -> Option<(f32, Option<f32>, bool)> {
        self.frame(now, held).map(|camera| (camera.black(), camera.pose().map(|pose| pose.eye.x), camera.cut()))
    }
}

#[test]
fn a_scene_from_black_to_black_and_back_to_the_players() {
    let mut game = Game::new();
    assert_eq!(game.sees(900, None), None);
    assert_eq!(game.sees(1_000, Some((View::OWN, 1_000))), Some((0.0, None, false)), "held, their own picture");
    // the first shot waits behind the black: the camera is not there before it is whole
    let waits = Some((shot(0, true), 2_000));
    assert_eq!(game.sees(2_000, waits), Some((0.0, None, false)));
    assert_eq!(game.sees(2_350, waits), Some((0.5, None, false)));
    assert_eq!(game.sees(2_700, waits), Some((1.0, Some(0.0), true)));
    let glides = Some((shot(0, false), 2_800));
    assert_eq!(game.sees(2_800, glides).map(|(_, eye, cut)| (eye, cut)), Some((Some(0.0), false)));
    let (black, eye, cut) = game.sees(3_800, glides).unwrap();
    assert!(black == 0.0 && (eye.unwrap() - 5.0).abs() < 1e-3 && !cut, "half its way at half its time");
    // the black over the end: the camera stays where the shot left it
    let ends = Some((View::BLACK, 4_800));
    game.frame(4_800, glides);
    assert_eq!(game.sees(5_150, ends), Some((0.5, Some(10.0), false)));
    // behind the whole black the camera is home again, before anything of the picture is seen
    assert_eq!(game.sees(5_600, ends), Some((1.0, None, false)));
    // free again: at once the player's own picture, which comes out of the black
    assert_eq!(game.sees(5_950, None), Some((0.5, None, false)));
    assert_eq!(game.sees(6_300, None), None);
}

#[test]
fn a_direct_cut_is_one_frames() {
    let mut game = Game::new();
    game.frame(1_000, Some((shot(0, false), 1_000)));
    let next = Some((shot(1, false), 3_000));
    assert_eq!(game.sees(3_000, next), Some((0.0, Some(10.0), true)));
    assert_eq!(game.sees(3_020, next), Some((0.0, Some(10.0), false)));
}

#[test]
fn a_game_that_comes_in_is_where_the_others_are() {
    let late = Game::new().sees(9_000, Some((shot(0, false), 8_000))).unwrap();
    assert!(late.0 == 0.0 && (late.1.unwrap() - 5.0).abs() < 1e-3, "{late:?}");
    assert_eq!(Game::new().sees(9_000, Some((View::BLACK, 5_000))), Some((1.0, None, false)));
}

#[test]
fn a_man_who_jumps_is_followed_smoothly_and_one_who_is_gone_is_still_looked_at() {
    let mut game = Game::new();
    let held = Some((shot(1, false), 1_000));
    let at_first = game.frame(1_000, held).unwrap().pose().unwrap();
    let settled = game.frame(1_300, held).unwrap().pose().unwrap();
    assert!((settled.forward - at_first.forward).length() < 1e-3);
    game.man = Man::new([0.0, 0.0, 4.0], 0.0, 1.0);
    let soon = game.frame(1_320, held).unwrap().pose().unwrap();
    let mut later = soon;
    for now in (1_340..3_800).step_by(20) {
        later = game.frame(now, held).unwrap().pose().unwrap();
    }
    let turned = |pose: Pose| (pose.forward - at_first.forward).length();
    assert!(turned(soon) > 0.0 && turned(soon) < turned(later) / 5.0, "{} {}", turned(soon), turned(later));
    let gone = Camera::step(game.camera, held, &tables(), 3_820, |_| None).unwrap();
    assert_eq!(gone.pose().map(|pose| pose.eye), Some(later.eye));
    assert!(gone.pose().is_some_and(|pose| (pose.forward - later.forward).length() < 1e-3));
}

/// How long the players see their own picture, not yet black, after they have lost their controls, in frames of `tick`
/// from the tick at which the hold begins: with a black at once, and with their own picture for a second first.
fn own_picture_without_controls(tick: u32, own_first_ms: u32) -> u32 {
    let mut game = Game::new();
    let began = 1_000;
    let frames = (began..).step_by(tick as usize);
    let mut times = frames.map(|now| {
        let held = if now - began < own_first_ms {
            (View::OWN, began)
        } else {
            (shot(0, true), began + own_first_ms)
        };
        (now - began, game.sees(now, Some(held)).expect("held").0)
    });
    times.find(|&(_, black)| black >= 1.0).expect("black").0
}

#[test]
fn a_black_that_begins_a_hold_comes_in_a_quarter_of_a_second() {
    for tick in [25, 20] {
        let at_once = own_picture_without_controls(tick, 0);
        let own_first = own_picture_without_controls(tick, 1_000);
        println!("{tick} ms frames: controls lost to whole black: {at_once} ms (their own picture for 1000 ms first: {own_first} ms)");
        assert!((QUICK_FADE_MS..=QUICK_FADE_MS + tick).contains(&at_once), "{at_once}");
        assert!((1_000 + FADE_MS..=1_000 + FADE_MS + 2 * tick).contains(&own_first), "{own_first}");
    }
}

#[test]
fn a_black_that_begins_a_hold_is_as_quick_over_what_fades_out_of_the_last_one() {
    for tick in [25_u32, 20] {
        let mut game = Game::new();
        let mut sees = |now, held| game.sees(now, held).map(|seen| seen.0);
        for now in (1_000..2_000).step_by(tick as usize) {
            sees(now, Some((View::BLACK, 1_000)));
        }
        // free again, the last black almost gone
        for now in (2_000..2_680).step_by(tick as usize) {
            sees(now, None);
        }
        let began = 2_680;
        let whole = (began..).step_by(tick as usize).find(|&now| sees(now, Some((View::BLACK, began))).expect("held") >= 1.0);
        let after = whole.expect("black") - began;
        println!("{tick} ms frames: over a fade that runs out: whole black after {after} ms");
        assert!(after <= QUICK_FADE_MS + tick, "{after}");
    }
}
