use std::time::Duration;

use mission::map::Position;

use super::super::watch::{Eye, Lying, Player, Sight};
use super::*;

const FIRST: usize = 0;
const SECOND: usize = 1;

fn east(metres: f64) -> Position {
    Position { x: metres, y: 0.0, z: 0.0 }
}

/// The squad and the enemy as the director sees them; what is changed stays so.
struct Fight {
    director: Director,
    second: u64,
    /// The health of the players who stand, by their places; each stands so many metres east as ten times his place.
    stands: BTreeMap<usize, f64>,
    down: BTreeSet<usize>,
    under_fire: BTreeSet<usize>,
    men: BTreeMap<usize, Position>,
    dead_men: BTreeSet<usize>,
}

impl Fight {
    fn of(players: &[usize]) -> Fight {
        let mut fight = Fight {
            director: Director::default(),
            second: 0,
            stands: players.iter().map(|&place| (place, 100.0)).collect(),
            down: BTreeSet::new(),
            under_fire: BTreeSet::new(),
            men: BTreeMap::new(),
            dead_men: BTreeSet::new(),
        };
        fight.look();
        fight
    }

    /// The director looks, a second after the last time.
    fn look(&mut self) -> Option<u16> {
        self.second += 1;
        let at = Duration::from_secs(self.second);
        let player = |(&place, &health): (&usize, &f64)| {
            let feet = east(10.0 * place as f64);
            let eye = Eye { at: feet, ahead: east(1.0) };
            (place, Player { feet, eye, medkit: false, aims: false, health, presses: Vec::new() })
        };
        let lies = |&place: &usize| (place, Lying { feet: east(10.0 * place as f64), medkit: false });
        self.director.round(&Sight {
            at,
            players: self.stands.iter().map(player).collect(),
            down: self.down.iter().map(lies).collect(),
            dead: BTreeSet::new(),
            dead_men: self.dead_men.clone(),
            men: self.men.clone(),
            under_fire: self.under_fire.clone(),
            shots: Vec::new(),
            blasts: Vec::new(),
            threatened: Default::default(), alerted: Default::default(),
            threatened_men: Default::default(),
            speaking: Default::default(),
            characters: BTreeMap::new(),
            friends: BTreeMap::new(),
            groups_call: Vec::new(),
            things: BTreeMap::new(),
            doors: Default::default(),
            waiting: Default::default(),
            is_clear: &|_, _| true,
        })
    }

    /// The director looks every second for so long. Gives the waves that it let come, each with the second.
    fn goes_on(&mut self, seconds: u64) -> Vec<(u64, u16)> {
        (0..seconds).filter_map(|_| self.look().map(|wave| (self.second, wave))).collect()
    }

    fn sends(&mut self, wave: u16) {
        self.director.holds(wave, Duration::from_secs(self.second));
    }

    fn loses(&mut self, place: usize, health: f64) {
        *self.stands.get_mut(&place).expect("he stands") -= health;
    }

    fn stress(&self, place: usize) -> f64 {
        self.director.players[&place].stress
    }
}

fn is_about(stress: f64, expected: f64) -> bool {
    (stress - expected).abs() < 1e-9
}

#[test]
fn a_wave_comes_at_once_to_a_squad_that_nobody_presses() {
    let mut fight = Fight::of(&[FIRST]);
    fight.sends(4);
    assert_eq!(fight.look(), Some(4));
    assert_eq!(fight.look(), None, "once");
}

#[test]
fn two_waves_that_wait_do_not_come_as_one() {
    let mut fight = Fight::of(&[FIRST]);
    fight.sends(0);
    fight.sends(1);
    assert_eq!(fight.goes_on(30), [(2, 0), (17, 1)]);
}

#[test]
fn a_wave_waits_for_the_moment_that_the_story_names() {
    let mut fight = Fight::of(&[FIRST]);
    fight.director.holds(0, Duration::from_secs(6));
    assert_eq!(fight.goes_on(10), [(6, 0)]);
}

/// After a peak it holds, fades and rests; only then does the wave come.
#[test]
fn a_pressed_squad_gets_no_wave_until_it_has_rested() {
    let mut fight = Fight::of(&[FIRST, SECOND]);
    fight.loses(SECOND, 80.0);
    assert_eq!(fight.look(), None);
    fight.sends(0);
    // The most pressed counts: five seconds of peak, until the stress is under the line of a faded one, then the rest.
    let came = fight.goes_on(120);
    let fades = ((0.8 - FADED) / WEARS_OFF).ceil() as u64;
    let rested = 2 + fades + REST.as_secs();
    assert!(matches!(came[..], [(second, 0)] if (rested..=rested + 2).contains(&second)), "{came:?} {rested}");
}

#[test]
fn stress_wears_off_only_while_nobody_shoots_at_the_player() {
    let mut fight = Fight::of(&[FIRST, SECOND]);
    fight.loses(FIRST, 40.0);
    fight.loses(SECOND, 40.0);
    fight.look();
    fight.under_fire.insert(FIRST);
    fight.goes_on(4);
    assert!(is_about(fight.stress(FIRST), 0.4));
    assert!(is_about(fight.stress(SECOND), 0.4 - 4.0 * WEARS_OFF));
}

#[test]
fn health_that_comes_back_takes_no_stress_away_and_adds_none() {
    let mut fight = Fight::of(&[FIRST]);
    fight.loses(FIRST, 30.0);
    fight.look();
    fight.loses(FIRST, -30.0);
    fight.look();
    assert!(is_about(fight.stress(FIRST), 0.3 - WEARS_OFF));
}

#[test]
fn a_death_is_felt_by_who_stands_near_it() {
    let mut fight = Fight::of(&[FIRST, SECOND, 5]);
    fight.men.insert(3, east(5.0));
    fight.look();
    fight.men.clear();
    fight.dead_men.insert(3);
    fight.look();
    fight.look();
    assert!(is_about(fight.stress(FIRST), KILL_NEAR - WEARS_OFF), "once, and it wears off");
    assert!(is_about(fight.stress(SECOND), KILL_NEAR - WEARS_OFF));
    assert!(is_about(fight.stress(5), 0.0), "he is 45 metres off");
}

#[test]
fn a_mate_who_falls_presses_those_near_and_he_carries_it_when_he_is_helped_up() {
    let mut fight = Fight::of(&[FIRST, SECOND]);
    fight.stands.remove(&SECOND);
    fight.down.insert(SECOND);
    fight.look();
    assert!(is_about(fight.stress(FIRST), MATE_FALLS_NEAR));
    assert!(is_about(fight.stress(SECOND), 1.0), "the whole of the health that he had");
    fight.down.clear();
    fight.stands.insert(SECOND, 50.0);
    fight.look();
    assert!(is_about(fight.stress(SECOND), 1.0 - WEARS_OFF));
}

#[test]
fn what_is_called_off_never_comes() {
    let mut fight = Fight::of(&[FIRST]);
    fight.director.holds(0, Duration::from_secs(5));
    fight.director.calls_off();
    assert_eq!(fight.goes_on(10), []);
}

#[test]
fn a_checkpoint_keeps_the_waves_that_wait_and_nobodys_stress() {
    let mut fight = Fight::of(&[FIRST]);
    fight.loses(FIRST, 90.0);
    fight.look();
    fight.sends(2);
    fight.director = fight.director.as_kept();
    assert_eq!(fight.look(), Some(2));
}
