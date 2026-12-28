use super::super::arc;
use super::super::live_grenades::Whose;
use super::super::objective::{Mode, TeamMode};
use super::super::plays::tests::Scenario;
use super::super::side::Side;
use super::super::view::Sound;
use super::*;

const PLAYER: Place = 1;

fn sound(from: Place, kind: SoundKind, x: f32, reach_m: Option<f32>) -> Sound {
    Sound { from, kind, at: Vec3::new(x, 0.0, 0.0), time: 900, reach_m }
}

/// A frag that the player pressed for at 1000, resting at `x`.
fn frag(by: Place, x: f32) -> LiveGrenade {
    let phase = Phase::Flying { launched: 2_100, lands: 2_600, rest: Vec3::new(x, 0.0, 0.0) };
    LiveGrenade { by, side: Side::FIRST, press: 1_000, phase, grenade: *arc::Grenade::bots(), whose: Whose::Human }
}

fn match_of_two() -> Scenario {
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.bot(0, 0, Vec3::new(33.0, 0.0, 12.0));
    s.bot(PLAYER, 1, Vec3::new(10.0, 0.0, 12.0));
    s
}

/// A shot of a silenced gun, a reload and a shot of one of the mission's men are no bang of a player's.
#[test]
fn a_players_loud_shot_is_heard_once() {
    let mut s = match_of_two();
    let mut bangs = Bangs::default();
    s.view.sounds.push(sound(PLAYER, SoundKind::Shot, 1.0, None));
    s.view.sounds.push(sound(PLAYER, SoundKind::Shot, 2.0, Some(10.0)));
    s.view.sounds.push(sound(PLAYER, SoundKind::Reload, 3.0, None));
    s.view.sounds.push(sound(0, SoundKind::Shot, 4.0, None));
    let heard = bangs.hear(&s.view, |place| place == PLAYER);
    assert_eq!(heard.shots, [Vec3::new(1.0, 0.0, 0.0)]);
    assert_eq!(bangs.hear(&s.view, |place| place == PLAYER), NewBangs::default());
}

#[test]
fn a_players_grenade_is_heard_once_as_it_goes_off() {
    let mut s = match_of_two();
    let mut bangs = Bangs::default();
    s.view.grenades = vec![frag(PLAYER, 5.0), frag(0, 6.0)];
    s.view.clock = frag(PLAYER, 0.0).blast_at() - 1;
    assert_eq!(bangs.hear(&s.view, |place| place == PLAYER), NewBangs::default());
    s.view.clock += 1;
    assert_eq!(bangs.hear(&s.view, |place| place == PLAYER).blasts, [Vec3::new(5.0, 0.0, 0.0)]);
    s.view.clock += 1;
    assert_eq!(bangs.hear(&s.view, |place| place == PLAYER), NewBangs::default());
}
