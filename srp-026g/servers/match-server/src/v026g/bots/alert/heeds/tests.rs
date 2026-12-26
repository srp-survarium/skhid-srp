use mission::Metres;

use super::*;
use crate::v026g::bots::side::Side;
use crate::v026g::bots::view::Sound;

const HEEDS: Heeds = Heeds { near: Some(Metres(5.0)), noises: true, ducks: false };

fn man(place: Place, x: f32) -> PlaceView {
    PlaceView::for_test(place, Side::of_byte(0), Vec3::new(x, 0.0, 0.0))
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
        assert_eq!(looks(&mut heeding, 4.0, 5400, &[]), Some(Vec3::new(4.0, 0.0, 0.0)));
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
    assert_eq!(looks(&mut heeding, 20.0, 1900, &both), Some(Vec3::new(20.0, 0.0, 0.0)));
}
