//! The places of a mission's match as the bots' tracker reckons them between the games' worlds, for the mission's observer,
//! and which of them the mission's rule has down.

use ::mission::map::Position;
use mission_rule::{Place, Stance, State};

use crate::v026g::missions::unseen::position;
use crate::v026g::bots::view::{MatchView, PlaceView};
use crate::v026g::missions::observer::Reckoned;
use mission_run::watch::{Eye, Lying};

/// By the match's places. `lies`: where the player at a place lies, if he has fallen. `is_killed`: whether the rule has let
/// the game kill him. `medkit`: whether he has one.
pub(super) fn reckoned(
    view: &MatchView,
    lies: impl Fn(usize) -> Option<Position>,
    is_killed: impl Fn(usize) -> bool,
    medkit: impl Fn(usize) -> bool,
) -> Vec<Reckoned> {
    let places = view.places.iter().enumerate();
    places.map(|(number, place)| of_place(place, lies(number), is_killed(number), medkit(number))).collect()
}

/// Whether the player at `place` is down by the rule: he lies, or the rule has let the game kill him. To the bots he is
/// not alive then. One who is getting up is alive to them again, in the same life.
pub(super) fn is_down(rule: Option<&State>, place: usize) -> bool {
    let stance = u8::try_from(place).ok().and_then(Place::new).zip(rule).map(|(place, rule)| rule.stance(place));
    matches!(stance, Some(Stance::Down { .. } | Stance::Dying))
}

fn of_place(place: &PlaceView, lies: Option<Position>, is_killed: bool, medkit: bool) -> Reckoned {
    if !place.present {
        Reckoned::Empty
    } else if let Some(feet) = lies {
        Reckoned::Fallen(Lying { feet, medkit })
    } else if place.alive {
        let eye = Eye {
            at: position(place.eye()),
            ahead: position(place.ahead()),
        };
        Reckoned::Alive {
            feet: position(place.feet),
            eye,
            health: f64::from(place.health) * 100.0,
            medkit,
        }
    } else if is_killed {
        Reckoned::Killed
    } else if place.spawned == 0 {
        // No world has shown a life of this body yet.
        Reckoned::Unseen
    } else {
        Reckoned::Dead
    }
}

#[cfg(test)]
mod tests {
    use mapdata::Vec3;

    use super::*;
    use crate::v026g::bots::body::Carried;
    use crate::v026g::bots::side::{Part, Side};

    fn place(change: impl FnOnce(&mut PlaceView)) -> Reckoned {
        lying(None, change)
    }

    fn lying(lies: Option<Position>, change: impl FnOnce(&mut PlaceView)) -> Reckoned {
        let mut view = PlaceView {
            place: 0,
            side: Side::of_byte(0),
            part: Part::Whole,
            bot: false,
            present: true,
            alive: true,
            feet: Vec3::new(1.0, 2.0, 3.0),
            yaw: 0.0,
            pitch: 0.0,
            velocity: [0.0, 0.0],
            keys: 0,
            health: 0.5,
            spawned: 700,
            kills: 0,
            deaths: 0,
            streak: 0,
            carried: Carried::Nothing,
            seen_at: 0,
            late_ms: 0,
            known_at: 0,
            quiet_steps: 0.0,
            capsule_crouched: false,
            seat_height_m: None,
            fix_feet: None,
            colliding_with_player: false,
            by_night: Default::default(),
        };
        change(&mut view);
        of_place(&view, lies, false, true)
    }

    #[test]
    fn a_living_body_is_where_the_tracker_has_it_and_looks_from_its_eyes() {
        let Reckoned::Alive { feet, eye, health, medkit: true } = place(|_| {}) else {
            panic!("he lives");
        };
        assert_eq!((feet.x, feet.y, feet.z, health), (1.0, 2.0, 3.0, 50.0));
        assert!((eye.at.y - 3.46).abs() < 1e-3, "{}", eye.at.y);
        let length = (eye.ahead.x.powi(2) + eye.ahead.y.powi(2) + eye.ahead.z.powi(2)).sqrt();
        assert!((length - 1.0).abs() < 1e-6 && eye.ahead.y.abs() < 1e-6);
    }

    #[test]
    fn whoever_no_world_has_shown_yet_is_not_dead() {
        assert!(matches!(place(|view| view.present = false), Reckoned::Empty));
        assert!(matches!(place(|view| view.alive = false), Reckoned::Dead));
        let not_shown = place(|view| {
            view.alive = false;
            view.spawned = 0;
        });
        assert!(matches!(not_shown, Reckoned::Unseen));
    }

    #[test]
    fn whoever_the_rule_has_killed_is_dead_by_it() {
        let mut shown = None;
        place(|view| {
            view.alive = false;
            shown = Some(view.clone());
        });
        assert!(matches!(of_place(&shown.expect("a place"), None, true, false), Reckoned::Killed));
    }

    /// The tracker has no feet for a place that is not alive to it: the fallen player's come from the world.
    #[test]
    fn a_fallen_player_lies_where_the_world_has_him() {
        let there = Position { x: 4.0, y: 0.0, z: 2.0 };
        let reckoned = lying(Some(there), |view| (view.alive, view.feet) = (false, Vec3::ZERO));
        assert!(matches!(reckoned, Reckoned::Fallen(Lying { feet, medkit: true }) if feet == there), "{reckoned:?}");
    }
}
