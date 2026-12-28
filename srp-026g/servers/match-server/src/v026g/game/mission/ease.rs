//! A man of the mission who begins a motion that is drawn for an exact place and heading, a hand on a door or on what
//! another holds, is eased onto them as it begins ([`mission_rule::Spot`]): the server says where to, and each game moves
//! his body. A player is never moved so.

use std::time::Instant;

use mapdata::Vec3;
use mission_rule::{Command, EASE_REACH_M, Spot, runs_into};

use super::{Game, People, named};
use crate::v026g::missions::unseen::goes_on;

impl Game {
    /// The man at `place` begins a motion that is drawn for one who stands at `at` and looks along `yaw`. Nothing is done
    /// if he is farther off than a man is eased from, if the ground between cannot be walked or if the way would lead him
    /// into a body: then he plays from where he is. `partner`: who makes the motion with him, and is no such body: their
    /// places are as near to each other as the motion draws them, which may be nearer than other bodies can be.
    pub(super) fn eases_onto(&mut self, people: &mut People, place: usize, partner: Option<usize>, at: Vec3, yaw: f32, now: Instant) {
        let bots_clock = self.bots_clock(self.clock(now));
        let (Some(walkers), Some(map)) = (self.walkers.as_ref(), people.map()) else {
            return;
        };
        let view = walkers.bots.view(&bots_clock);
        let Some(man) = view.places.get(place).filter(|man| man.present && man.alive) else {
            return;
        };
        let over = Vec3::new(at.x - man.feet.x, 0.0, at.z - man.feet.z);
        // The real distance first: a spot says where it is only near a man.
        let to = Spot::at([at.x, at.z], yaw);
        if over.length() > EASE_REACH_M || to.off(man.feet.to_array(), man.yaw).is_none() {
            return;
        }
        let others = view.places.iter().filter(|other| other.present && other.alive && other.place != place && Some(other.place) != partner);
        let into_a_body = runs_into(man.feet.to_array(), [at.x, at.z], others.map(|other| other.feet.to_array()));
        if into_a_body || goes_on(&map, man.feet, over).is_none() {
            return;
        }
        self.command(people, Command::Ease { place: named(place), to }, now);
    }
}
