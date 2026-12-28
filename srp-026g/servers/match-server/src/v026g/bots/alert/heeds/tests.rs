use mission::Metres;

use super::*;
use crate::v026g::bots::geom::yaw_to;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::Sound;

const HEEDS: Heeds = Heeds { near: Some(Metres(5.0)), noises: true, ducks: false, last: false };
const BACK: Heeds = Heeds { near: None, noises: false, ducks: false, last: true };

fn man(place: Place, x: f32) -> PlaceView {
    PlaceView::for_test(place, Side::of_byte(0), Vec3::new(x, 0.0, 0.0))
}

/// What a glance at the player who stands at `x` is given as: the view goes `LOOK_OVER_M` above it, to his eyes.
fn at_the_eyes_of(x: f32) -> Option<Vec3> {
    Some(man(1, x).eye() - Vec3::new(0.0, crate::v026g::bots::plays::LOOK_OVER_M, 0.0))
}

/// Where the man of place 0 looks, with the player of place 1 at `player_x`, at this moment.
fn looks(heeding: &mut Heeding, player_x: f32, at_ms: u32, sounds: &[Sound]) -> Option<Vec3> {
    let mut view = MatchView::for_test(at_ms, vec![man(0, 0.0), man(1, player_x)]);
    view.sounds = sounds.to_vec().into();
    let me = view.places[0].clone();
    heeding.go_on(HEEDS, &me, &view, Time::of_clock(at_ms), &|place| place == 1);
    heeding.look()
}

#[test]
fn a_player_who_comes_close_is_glanced_at_once_and_again_only_after_he_has_gone() {
    for step_ms in [25, 20] {
        let mut heeding = Heeding::default();
        assert_eq!(looks(&mut heeding, 8.0, 0, &[]), None);
        let mut glanced = 0;
        for at_ms in (step_ms..=5000).step_by(step_ms as usize) {
            glanced += u32::from(looks(&mut heeding, 4.0, at_ms, &[]).is_some()) * step_ms;
        }
        assert!((1500 - step_ms..=1500).contains(&glanced), "{glanced} ms");
        assert_eq!(looks(&mut heeding, 6.0, 5100, &[]), None);
        assert_eq!(looks(&mut heeding, 4.0, 5200, &[]), None, "he has hardly gone");
        looks(&mut heeding, 9.0, 5300, &[]);
        assert_eq!(looks(&mut heeding, 4.0, 5400, &[]), at_the_eyes_of(4.0));
    }
}

#[test]
fn a_shot_near_enough_and_a_word_turn_his_head() {
    let shot = |x, time| Sound { from: 2, kind: SoundKind::Shot, at: Vec3::new(x, 0.0, 0.0), time, reach_m: None };
    let mut heeding = Heeding::default();
    assert_eq!(looks(&mut heeding, 20.0, 100, &[shot(90.0, 100)]), None);
    let both = [shot(90.0, 100), shot(30.0, 200)];
    assert_eq!(looks(&mut heeding, 20.0, 200, &both), Some(Vec3::new(30.0, 0.0, 0.0)));
    assert_eq!(looks(&mut heeding, 20.0, 1800, &both), None, "a glance, and each shot is heard once");
    heeding.is_told(1);
    assert_eq!(looks(&mut heeding, 20.0, 1900, &both), at_the_eyes_of(20.0));
}

/// For how long of ten stops, a minute each, the man of place 0 looks back, with players at these places along the ground, and whether only at the
/// last of them. He walks `walks` metres a second, and stands turned `aside` degrees from the players.
fn looks_back(players: &[f32], walks: f32, aside: f32, step_ms: u32) -> (u32, bool) {
    let mut heeding = Heeding::default();
    let (mut looked, mut only_at_the_last) = (0, true);
    for at_ms in (0..600_000).step_by(step_ms as usize) {
        // A new stop each minute.
        if at_ms % 60_000 == 0 {
            heeding.drop_glance();
        }
        let mut men = vec![man(0, walks * (at_ms % 60_000) as f32 / 1000.0)];
        men.extend(players.iter().enumerate().map(|(n, &x)| man(n + 1, x)));
        men[0].yaw = yaw_to(men[0].feet, Vec3::new(-100.0, 0.0, 0.0)) + aside.to_radians();
        let view = MatchView::for_test(at_ms, men);
        let me = view.places[0].clone();
        heeding.go_on(BACK, &me, &view, Time::of_clock(at_ms), &|place| place > 0);
        if let Some(at) = heeding.look() {
            looked += step_ms;
            only_at_the_last &= heeding.looks_back() && Some(&at.x) == players.iter().max_by(|one, other| one.abs().total_cmp(&other.abs()));
        }
    }
    (looked, only_at_the_last)
}

#[test]
fn who_stands_and_waits_looks_back_at_the_last_player_now_and_then() {
    for step_ms in [25, 20] {
        for players in [&[-20.0][..], &[-8.0, -20.0]] {
            let (looked, only_at_the_last) = looks_back(players, 0.0, 50.0, step_ms);
            assert!((600..1200 * 150).contains(&looked), "{looked} ms of ten stops at a step of {step_ms} ms");
            assert!(only_at_the_last);
        }
        assert_eq!(looks_back(&[-3.0], 0.0, 0.0, step_ms).0, 0, "all are with him");
        assert_eq!(looks_back(&[-60.0], 0.0, 0.0, step_ms).0, 0, "too far to be seen coming");
        assert_eq!(looks_back(&[-20.0], 1.0, 0.0, step_ms * 20).0, 0, "he walks");
        assert_eq!(looks_back(&[-20.0], 0.0, 70.0, step_ms).0, 0, "further round than he turns");
    }
}
