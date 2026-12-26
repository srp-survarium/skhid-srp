use mission_rule::tables::{Character, Point, Tables};
use mission_rule::{Eye, Film, Height, Lamp, LampAt, Lens, Look, Men, Mix, Place, PointRow, Shot, ShotRow, Showing, Way};
use mission_rule::{Beside, Focus, Lasts, Soft, Tenths, View};

use super::*;
use crate::Camera;

fn row(n: u16) -> PointRow {
    PointRow::new(n).unwrap()
}

/// The camera at the first point looks north; the second and third stand 2 and 10 m ahead of it.
fn tables() -> Tables {
    let points = [[0.0, 1.65, 0.0], [0.0, 1.65, 2.0], [0.0, 1.65, 10.0]].map(|at| Point::at(at, 0.0).unwrap());
    Tables::of(Default::default(), &points, &[Character::default()], &[]).unwrap()
}

fn shot(film: Film, degrees: u8) -> Shot {
    let lens = [Lens::new(degrees).unwrap(); 2];
    Shot { eye: Eye::On(Way::through(&[row(0)]).unwrap()), look: Look::At(row(2)), lens, film }
}

const AHEAD: Pose = Pose { eye: Vec3::new(0.0, 1.65, 0.0), forward: Vec3::Z, fov: 28.0 };

fn focus_of(film: Film, gone_ms: u32) -> Option<Optics> {
    optics(&shot(film, 28), &tables(), Moment { gone_ms, lasts_ms: 4_000 }, &AHEAD, None, None)
}

#[test]
fn the_focus_lies_where_the_shot_looks_and_passes_to_the_other() {
    assert_eq!(focus_of(Film::default(), 0).map(|optics| optics.focus), Some(10.0));
    let film = Film {
        focus: Focus::Point(row(1)),
        then: Some(Focus::Look),
        then_at: Tenths(10),
        then_over: Tenths(10),
        ..Film::default()
    };
    let at = |ms| focus_of(film, ms).unwrap().focus;
    assert_eq!([at(0), at(1_000)], [2.0, 2.0]);
    assert!((at(2_000) - 10.0).abs() < 1e-4 && at(1_500) > 3.0 && at(1_500) < 3.5, "{}", at(1_500));
    assert_eq!(focus_of(Film { soft: Soft::Sharp, ..Film::default() }, 0), None);
}

#[test]
fn a_long_lens_on_a_near_thing_is_soft_behind_and_a_wide_one_on_a_far_place_is_not() {
    // of the picture's height, for what is very far behind the focus
    let behind = |degrees, focus: f32| aperture(Soft::Usual, degrees) / focus;
    assert!(behind(28.0, 2.0) > 0.008 && behind(28.0, 2.0) < 0.012, "{}", behind(28.0, 2.0));
    assert!(behind(45.0, 10.0) < 0.001);
    assert!(aperture(Soft::More, 28.0) > aperture(Soft::Usual, 28.0));
}

#[test]
fn a_held_camera_sways_a_little_and_keeps_its_height_and_its_way() {
    let film = Film { breath: mission_rule::Breath::Held, ..Film::default() };
    let shot = shot(film, 28);
    let poses: Vec<Pose> = (0..600).map(|n| breathe(&shot, AHEAD, n * 100, None, None)).collect();
    let most = |of: fn(&Pose) -> f32| poses.iter().map(of).fold(0.0, f32::max);
    assert!(most(|pose| (pose.forward - AHEAD.forward).length()) > 0.0005);
    assert!(most(|pose| (pose.forward - AHEAD.forward).length()) < 0.004);
    assert!(most(|pose| (pose.eye - AHEAD.eye).length()) < 0.012);
    assert_eq!(breathe(&shot_without_breath(), AHEAD, 700, None, None), AHEAD);
}

fn shot_without_breath() -> Shot {
    shot(Film::default(), 28)
}

#[test]
fn a_lamp_by_a_man_turns_with_him_and_the_sounds_change_and_come_back_softly() {
    let beside = Beside::of(1.0, 0.0, Height::of(1.65).unwrap()).unwrap();
    let lamp = Lamp { at: LampAt::LookedAt(beside), colour: [255, 128, 0], strength: Lamp::PLAIN, radius: 30,
        on: Tenths(0), off: Tenths(0), fade: Tenths(3), to: None };
    let film = Film { lamp: Some(lamp), mix: Mix { music: 0, world: 50 }, ..Film::default() };
    let tables = tables().with_shots(&[shot(film, 28)]).unwrap();
    let men = Men { followed: None, looked_at: Place::new(3) };
    let showing = Showing { shot: ShotRow::new(0).unwrap(), lasts: Lasts::of_ms(4_000).unwrap(), men };
    let held = Some((View { black: false, shot: Some(showing), ..View::OWN }, 1_000));
    let man = Man::new([0.0, 0.0, 5.0], 1.0, 0.0);
    let mut camera = None;
    for now in (1_000..=2_000).step_by(25) {
        camera = Camera::step(camera, held, &tables, now, |_| Some(man));
    }
    let shown = camera.unwrap();
    let light = shown.light().unwrap();
    assert!((light.position - Vec3::new(1.0, 1.65, 5.0)).length() < 1e-3);
    assert!(light.colour[0] == 1.0 && light.colour[2] == 0.0 && light.radius == 3.0);
    assert_eq!(shown.mix(), [0.0, 0.5]);
    // free again: the sounds come back, and the camera goes once they have
    let mut back = camera;
    for now in (2_020..=2_400).step_by(20) {
        back = Camera::step(back, None, &tables, now, |_| Some(man));
    }
    assert!(back.unwrap().mix()[0] > 0.3 && back.unwrap().mix()[0] < 0.7);
    for now in (2_420..=3_600).step_by(20) {
        back = Camera::step(back, None, &tables, now, |_| Some(man));
    }
    assert_eq!(back, None);
}
