//! The players' fire on their own side as a trusted world shows it (`mission_run::blame` decides what it means), and
//! the player who is put out of the mission for it.

use std::time::Instant;

use ::mission::map::Position;
use ::mission::words::Relation;
use mission_rule::{FRIENDLY_PLAYERS, Friendly};
use mission_run::blame::{ENEMY_NEAR_M, Fire, NeededFriend, Stands};
use survarium::v026g::match_msgs::snapshot::Rules;

use super::{Game, People};
use crate::v026g::missions::unseen::position;
use crate::v026g::registry::PutOut;
use crate::v026g::shown::Shown;

/// What one world shows of it.
pub(in crate::v026g::game) struct OwnFire {
    sums: Friendly,
    players: [Option<usize>; FRIENDLY_PLAYERS],
    friends: Vec<NeededFriend>,
}

impl People {
    /// What this world, which is not yet the newest, shows. None: its mission rule did not read.
    pub(in crate::v026g::game) fn own_fire(&self, shown: &[Shown], rules: &Rules) -> Option<OwnFire> {
        let rule = rules.own.mission()?;
        let mut players = [None; FRIENDLY_PLAYERS];
        for (rank, place) in players.iter_mut().zip(self.men.players()) {
            *rank = Some(place);
        }
        Some(OwnFire { sums: *rule.friendly(), players, friends: self.needed_friends(shown) })
    }

    /// Those whom the story needs and who have a body.
    fn needed_friends(&self, shown: &[Shown]) -> Vec<NeededFriend> {
        let cast = &self.mission.cast;
        let feet_in = |shown: &[Shown], place: usize| match shown.get(place) {
            Some(Shown::Alive(body)) => {
                let [x, y, z] = body.feet;
                Some(position(mapdata::Vec3::new(x, y, z)))
            }
            Some(Shown::Dead | Shown::Unseen) | None => None,
        };
        let enemies: Vec<Position> = (cast.men().into_iter().enumerate())
            .filter(|(_, man)| cast.relation(&cast.players, &cast.groups[man.group].side) == Relation::Hostile)
            .filter_map(|(man, _)| feet_in(shown, self.men.place_of(man)?))
            .collect();
        let needed = cast.men().into_iter().enumerate();
        let needed = needed.filter_map(|(man, own)| Some((man, own.character.filter(|own| own.needed.is_some())?)));
        needed
            .filter_map(|(man, character)| {
                let place = self.men.place_of(man)?;
                let stands = match shown.get(place)? {
                    Shown::Alive(body) => Stands::Lives { life: body.life, health: body.health },
                    Shown::Dead => Stands::Dead,
                    Shown::Unseen => return None,
                };
                // Where a dead man fell stands in the world before.
                let before = self.news.as_ref().and_then(|news| feet_in(&news.shown, place));
                let at = feet_in(shown, place).or(before);
                let enemy_near = at.is_some_and(|at| enemies.iter().any(|enemy| enemy.distance(at) <= ENEMY_NEAR_M));
                Some(NeededFriend { name: character.name.clone(), place, stands, enemy_near })
            })
            .collect()
    }
}

impl Game {
    pub(in crate::v026g::game) fn hear_own_fire(&mut self, own: &OwnFire) {
        let fire = Fire { sums: &own.sums, players: own.players, friends: &own.friends };
        self.with_story(|game, story| {
            story.hears_fire(&fire, |place| game.formed.places.get(place).map(|place| place.name.clone()).unwrap_or_default());
        });
    }

    /// The player at this place is out of the mission: removed as one who leaves, so he is not paid and his place is
    /// shut, and the lobby tells him why.
    pub(in crate::v026g::game) fn put_out(&mut self, place: usize, now: Instant) {
        let Some((account_id, name)) = self.send_away(place, now) else { return };
        log::info!("Match {:#x}: {name} fired on their own side a second time, and is out of the mission", self.id);
        self.put_out.push(PutOut { match_id: self.id, account_id });
    }
}
