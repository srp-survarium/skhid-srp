//! The players' fire on their own side as a trusted world shows it (`mission_run::blame` decides what it means), and
//! the player who is put out of the mission for it.

use std::time::Instant;

use ::mission::map::Position;
use ::mission::words::Relation;
use mission_rule::{Friendly, RANKED_PLAYERS, State};
use ::mission::Name;
use mission_run::blame::{ENEMY_NEAR_M, Fire, NeededFriend, SquadThing, Stands};
use survarium::v026g::match_msgs::snapshot::Rules;

use super::{Game, People};
use crate::v026g::missions::unseen::position;
use crate::v026g::registry::PutOut;
use crate::v026g::shown::Shown;

/// What one world shows of it.
pub(in crate::v026g::game) struct OwnFire {
    sums: Friendly,
    players: [Option<usize>; RANKED_PLAYERS],
    friends: Vec<NeededFriend>,
    things: Vec<SquadThing>,
    restarts: u8,
    /// The story's characters, each with his body's place.
    bodies: Vec<(Name, usize)>,
}

impl People {
    /// What this world, which is not yet the newest, shows. None: its mission rule did not read.
    pub(in crate::v026g::game) fn own_fire(&self, shown: &[Shown], rules: &Rules) -> Option<OwnFire> {
        let rule = rules.own.mission()?;
        let mut players = [None; RANKED_PLAYERS];
        for (rank, place) in players.iter_mut().zip(self.men.players()) {
            *rank = Some(place);
        }
        let enemies = self.enemies(shown);
        Some(OwnFire {
            sums: *rule.friendly(),
            players,
            friends: self.needed_friends(shown, &enemies),
            things: self.squad_things(&rule, &enemies),
            restarts: rule.restarts(),
            bodies: self.bodies(),
        })
    }

    fn bodies(&self) -> Vec<(Name, usize)> {
        (self.mission.cast.men().into_iter().enumerate())
            .filter_map(|(man, own)| Some((own.character?.name.clone(), self.men.place_of(man)?)))
            .collect()
    }

    /// Where the living enemies stand.
    fn enemies(&self, shown: &[Shown]) -> Vec<Position> {
        let cast = &self.mission.cast;
        (cast.men().into_iter().enumerate())
            .filter(|(_, man)| cast.relation(&cast.players, &cast.groups[man.group].side) == Relation::Hostile)
            .filter_map(|(man, _)| feet_in(shown, self.men.place_of(man)?))
            .collect()
    }

    fn squad_things(&self, rule: &State, enemies: &[Position]) -> Vec<SquadThing> {
        let things = self.shown.squad_things(rule);
        things
            .map(|thing| SquadThing {
                name: thing.name.clone(),
                points: thing.points,
                life: thing.life,
                enemy_near: is_near(thing.at, enemies),
            })
            .collect()
    }

    /// Those whom the story needs and who have a body.
    fn needed_friends(&self, shown: &[Shown], enemies: &[Position]) -> Vec<NeededFriend> {
        let cast = &self.mission.cast;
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
                let enemy_near = at.is_some_and(|at| is_near(at, enemies));
                Some(NeededFriend { name: character.name.clone(), place, stands, enemy_near })
            })
            .collect()
    }
}

fn feet_in(shown: &[Shown], place: usize) -> Option<Position> {
    match shown.get(place) {
        Some(Shown::Alive(body)) => {
            let [x, y, z] = body.feet;
            Some(position(mapdata::Vec3::new(x, y, z)))
        }
        Some(Shown::Dead | Shown::Unseen) | None => None,
    }
}

fn is_near(at: Position, enemies: &[Position]) -> bool {
    enemies.iter().any(|enemy| enemy.distance(at) <= ENEMY_NEAR_M)
}

impl Game {
    pub(in crate::v026g::game) fn hear_own_fire(&mut self, own: &OwnFire) {
        let fire = Fire {
            sums: &own.sums,
            players: own.players,
            friends: &own.friends,
            things: &own.things,
            restarts: own.restarts,
        };
        self.with_story(|game, story| {
            story.hears_hurt(&own.sums, &own.bodies);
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
