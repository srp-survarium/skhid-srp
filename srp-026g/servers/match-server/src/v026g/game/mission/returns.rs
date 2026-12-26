//! Who comes to a camp of a mission after it has begun: the men who gave ground to it join its group, and more men
//! return to it for the dead of another ([`::mission::cast::Returns`]). Each takes a free post there.

use std::sync::Arc;
use std::time::Instant;

use ::mission::cast::{Returns, Routine};
use ::mission::map::PostPlace;
use ::mission::words::Alarm;
use ::mission::{Company, Name, Who};
use mission_run::returns::{Seat, draw, due, sets_out_after};

use super::super::Game;
use super::{Orders, People, Presence, millis};
use crate::v026g::bots::Bots;
use crate::v026g::missions::bots::{at, scope_of};
use crate::v026g::missions::story_clock::StoryTime;
use crate::v026g::missions::{Stand, Wave, post_of};

/// In metres: so near the middle of a camp's safe ground its site's centre is when the ground is that camp.
const SAME_CAMP_M: f32 = 1.0;

impl People {
    /// Whom another camp of his side has taken in by what the bots say: each with its group.
    fn who_has_got_there(&self, bots: &Bots) -> Vec<(usize, Name)> {
        let men = (0..self.mission.cast.men().len()).filter(|&man| self.presence(man) == Presence::Alive);
        let host_of = |man: usize| {
            let ground = bots.has_given_ground_to(self.men.place_of(man)?)?;
            let sites = self.mission.map.sites.iter();
            let mut there = sites.filter(|(_, site)| at(&self.mission.map, &site.center).distance_xz(ground) <= SAME_CAMP_M);
            there.find_map(|(site, _)| self.mission.cast.host_at(site, man)).cloned()
        };
        men.filter_map(|man| Some((man, host_of(man)?))).collect()
    }

    /// The man is of the group `host` from now on: he leaves his post and his orders, and takes a post of the camp.
    /// Gives whose duty is another one for it.
    fn takes_in(&mut self, man: usize, host: Name, match_id: u32) -> Vec<usize> {
        let mut changed = match &self.mission.cast.groups[self.mission.cast.men()[man].group].life {
            Some(Routine::Site(site)) => self.standing.holders.get_mut(site).map(|table| table.leave(man)).unwrap_or_default(),
            Some(Routine::Patrol(_)) | None => Vec::new(),
        };
        self.standing.joined.insert(man, host);
        Arc::make_mut(&mut self.mission).set_joined(self.standing.joined.clone());
        self.standing.orders[man] = Orders::default();
        self.standing.bodies.sends_to(man, None);
        self.standing.stands_at[man] = None;
        self.in_steps.forget(man);
        self.takes_a_post(man, match_id);
        if !changed.contains(&man) {
            changed.push(man);
        }
        changed
    }

    /// Whether he came to his camp after the mission began, and so was given no post by its start.
    fn has_come_since(&self, man: usize) -> bool {
        let someone = self.mission.cast.men()[man];
        let returns = &self.mission.cast.groups[someone.group].returns;
        self.standing.joined.contains_key(&man) || someone.wave.is_some_and(|wave| returns.iter().any(|returns| returns.wave == wave))
    }

    /// Gives a man who has come to his camp one of its free posts, drawn for him. With none free he goes to the middle
    /// of the camp. Nothing changes for anybody else.
    pub(super) fn takes_a_post(&mut self, man: usize, match_id: u32) {
        if !self.has_come_since(man) || !self.is_free(man) || post_of(&self.mission, &self.standing.holders, man).is_some() {
            return;
        }
        let Some(Routine::Site(name)) = &self.mission.cast.groups[self.mission.cast.men()[man].group].life else {
            return;
        };
        let site = &self.mission.map.sites[name];
        let Some(table) = self.standing.holders.get_mut(name) else {
            return;
        };
        let is_outside = |post: &&Name| site.posts.iter().any(|own| own.name == **post && own.place != PostPlace::Inside);
        let free: Vec<Name> = table.free().filter(is_outside).cloned().collect();
        let Some(post) = free.get((draw(match_id, man) % free.len().max(1) as u64) as usize) else {
            self.standing.bodies.sends_to(man, Some(site.center.clone()));
            return;
        };
        // The post is free, so nobody else's place changes.
        let _ = table.take(&[(man, Stand::At(post.clone()))]);
    }

    /// Sends out who returns for the dead by now, and gives up those for whom it is too late.
    fn send_returners(&mut self, bots: &Bots, now: StoryTime, match_id: u32) {
        let mission = self.mission.clone();
        let cast = &mission.cast;
        let men = cast.men();
        for (name, group) in cast.groups.iter().filter(|(_, group)| !group.returns.is_empty()) {
            let is_fighting = |man: usize| {
                let place = self.men.place_of(man);
                place.and_then(|place| bots.was_alarmed(place)).is_some_and(|alarm| alarm >= Alarm::Fighting)
            };
            let has_fought = self.standing.fight_over || cast.of(&Who::Company(Company::Group(name.clone()))).into_iter().any(is_fighting);
            for returns in &group.returns {
                let of = cast.of(&Who::Company(Company::Group(returns.of.clone())));
                let dead = of.into_iter().filter(|&man| self.presence(man) == Presence::Dead).count();
                let its = (0..men.len()).filter(|&man| men[man].wave == Some(returns.wave));
                let seats: Vec<(usize, Seat)> = its.map(|man| (man, seat(self.presence(man)))).collect();
                let due = due(dead, has_fought, &seats);
                for man in due.given_up {
                    self.standing.bodies.give_up(man);
                }
                for man in due.sets_out {
                    self.sends_returner(man, returns, group.life.as_ref(), now, match_id);
                }
            }
        }
    }

    fn sends_returner(&mut self, man: usize, returns: &Returns, life: Option<&Routine>, now: StoryTime, match_id: u32) {
        let from = match life {
            Some(Routine::Site(site)) if returns.from.is_empty() => self.mission.map.sites[site].entries.clone(),
            _ => returns.from.clone(),
        };
        let way = Wave { from, entry_wait: 0, body_wait: u32::MAX, patient: true };
        let after = sets_out_after(returns.after, draw(match_id, man));
        let due = now.saturating_add(millis(::mission::Seconds(after.as_secs_f64())));
        if self.standing.bodies.send(man, &way, Some(due)) {
            log::info!("The mission's man {man} returns for a dead one: he sets out at {due}");
        }
    }
}

/// How it stands with one who can return.
fn seat(presence: Presence) -> Seat {
    match presence {
        Presence::Awaited => Seat::Unused,
        Presence::Coming => Seat::Coming,
        Presence::Alive | Presence::Dead | Presence::NeverCame | Presence::Dismissed => Seat::Done,
    }
}

impl Game {
    /// Has each camp take in the men who have got there by giving ground, and sends out those who return for the dead.
    pub(in super::super) fn take_in_and_bring_back(&mut self, now: Instant) {
        let Some(story_clock) = self.own.story().map(|story| story.clock()) else {
            return;
        };
        let now = self.clock(now);
        let moved = self.with_people(|game, people| {
            let Some(walkers) = game.walkers.as_mut() else {
                return false;
            };
            let got_there = people.who_has_got_there(&walkers.bots);
            let is_anybody_moved = !got_there.is_empty();
            let mut changed = Vec::new();
            for (man, host) in got_there {
                log::info!("Match {:#x}: the mission's man {man} is of the group {host} from now on", game.id);
                changed.extend(people.takes_in(man, host.clone(), game.id));
                if let Some(place) = people.men.place_of(man) {
                    walkers.bots.moves_to_group(place, scope_of(&people.mission.cast, &host));
                }
            }
            people.send_returners(&walkers.bots, story_clock.at(now), game.id);
            if is_anybody_moved {
                game.has_new_duties(people, &changed);
            }
            is_anybody_moved
        });
        if moved == Some(true)
            && let Some(mission) = self.own.people_mut().map(|people| people.mission().clone())
            && let Some(story) = self.own.story_mut()
        {
            story.knows_the_cast_of(&mission);
        }
    }
}
