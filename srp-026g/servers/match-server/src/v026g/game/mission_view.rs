//! The places of a mission's match as the bots' tracker reckons them between the games' worlds, for the mission's observer.

use crate::v026g::missions::unseen::position;
use crate::v026g::bots::view::{MatchView, PlaceView};
use crate::v026g::missions::observer::Reckoned;
use crate::v026g::missions::watch::Eye;

/// By the match's places.
pub(super) fn reckoned(view: &MatchView) -> Vec<Reckoned> {
    view.places.iter().map(of_place).collect()
}

fn of_place(place: &PlaceView) -> Reckoned {
    if !place.present {
        Reckoned::Empty
    } else if place.alive {
        let eye = Eye {
            at: position(place.eye()),
            ahead: position(place.ahead()),
        };
        Reckoned::Alive {
            feet: position(place.feet),
            eye,
            health: f64::from(place.health) * 100.0,
        }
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
            fix_feet: None,
            colliding_with_player: false,
        };
        change(&mut view);
        of_place(&view)
    }

    #[test]
    fn a_living_body_is_where_the_tracker_has_it_and_looks_from_its_eyes() {
        let Reckoned::Alive { feet, eye, health } = place(|_| {}) else {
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
}
