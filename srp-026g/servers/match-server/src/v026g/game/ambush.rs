//! The ambushes of the mission that is played: what springs them, and what their men do before and after.

use std::time::Instant;

use ::mission::Name;
use ::mission::ambush::{Ambush, Post};
use ::mission::map::{Map, Position};
use ::mission::story::Order;
use mapdata::Vec3;

use super::Game;
use super::mission::People;
use super::story::Story;
use crate::v026g::bots::view::MatchView;
use crate::v026g::bots::{Bots, Ground};
use crate::v026g::missions::{Presence, bots};
use crate::v026g::missions::ambush::Stage;

/// The ground round the place that a rear man watched, and the one round the point where they fall back to, metres: chosen.
const ROUND_A_PLACE_M: f32 = 6.0;

/// Where a man of an ambush is to be, by what he does now.
pub(super) enum InAmbush<'a> {
    /// At this post, lying in wait.
    Lies { post: &'a Post },
    /// In this ground, fighting.
    Fights { ground: Ground, goes_at_them: bool },
}

impl People {
    /// The men whom the story has lie in this ambush, as the cast orders them: each has the post of his rank.
    fn lie_in(&self, name: &Name) -> Vec<usize> {
        let is_in_it = |man: &usize| matches!(self.order_of(*man), Some(Order::Ambush(of)) if of == name);
        (0..self.mission().cast.men().len()).filter(is_in_it).collect()
    }

    /// What this man does in the ambush that he is ordered into. None: he is in none.
    pub(super) fn in_ambush(&self, man: usize) -> Option<InAmbush<'_>> {
        let Some(Order::Ambush(name)) = self.order_of(man) else {
            return None;
        };
        let (map, ambush) = (&self.mission().map, &self.mission().ambushes[name]);
        let rank = self.lie_in(name).iter().position(|&of| of == man)?;
        let post = &ambush.posts[rank % ambush.posts.len()];
        let round = |point: &Name| Ground::round(bots::at(map, point), ROUND_A_PLACE_M);
        Some(match self.ambushes().doing(man) {
            Stage::Lies => InAmbush::Lies { post },
            Stage::Attacks => InAmbush::Fights { ground: killing_ground(map, ambush), goes_at_them: true },
            Stage::ClosesTheWay => InAmbush::Fights { ground: round(&post.face), goes_at_them: true },
            Stage::FallsBack => {
                let to = &ambush.withdraw.as_ref().expect("only who has a point to fall back to does").to;
                InAmbush::Fights { ground: round(to), goes_at_them: false }
            }
        })
    }

    /// The names of the ambushes that somebody is ordered into.
    fn laid(&self) -> Vec<Name> {
        let ambushes = self.mission().ambushes.keys();
        ambushes.filter(|name| !self.lie_in(name).is_empty()).cloned().collect()
    }

    /// Whether something in the match springs the ambush: one of its men who lie is noticed or hurt or dead, a foe
    /// stands too near one of them, or the thing's carrier is in the killing area.
    fn is_set_off(&mut self, name: &Name, view: &MatchView, bots: &mut Bots, now: u32) -> bool {
        let mut is_set_off = false;
        let mission = self.mission().clone();
        let ambush = &mission.ambushes[name];
        for man in self.lie_in(name) {
            let presence = self.presence(man);
            is_set_off |= presence == Presence::Dead;
            let Some(place) = self.men().place_of(man).filter(|_| presence == Presence::Alive) else {
                continue;
            };
            let Some(him) = view.place(place).filter(|him| him.alive) else {
                continue;
            };
            is_set_off |= self.ambushes_mut().is_hurt(man, him.health);
            let near_m = ambush.spring.near.0 as f32;
            is_set_off |= view.enemies_of(him.side).any(|foe| foe.alive && (foe.feet - him.feet).length() <= near_m);
            // Every man is looked at, so that the players' gauges fill for each.
            is_set_off |= bots.is_noticed(place, view, now);
        }
        is_set_off || self.is_carrier_in(ambush, view)
    }

    fn is_carrier_in(&self, ambush: &Ambush, view: &MatchView) -> bool {
        let Some(thing) = &ambush.spring.carrier_of else {
            return false;
        };
        let carrier = self.things().get(thing).and_then(|at| at.carrier());
        let carrier = carrier.and_then(|place| view.place(place)).filter(|carrier| carrier.alive);
        carrier.is_some_and(|carrier| is_inside(&self.mission().map, &ambush.kill, carrier.feet))
    }
}

fn is_inside(map: &Map, area: &Name, Vec3 { x, y, z }: Vec3) -> bool {
    map.is_inside(area, Position { x: x.into(), y: y.into(), z: z.into() })
}

/// The killing area as a ground to fight in; one that holds no point of the map is the ground round its middle post.
fn killing_ground(map: &Map, ambush: &Ambush) -> Ground {
    Ground::of(map, &ambush.kill).unwrap_or_else(|| Ground::round(bots::at(map, &ambush.posts[0].face), ROUND_A_PLACE_M))
}

impl Game {
    /// Springs what the match has set off, has each man of a sprung ambush do what is his now, and tells the story.
    pub(super) fn run_ambushes(&mut self, story: &mut Story, now: Instant) {
        let time = self.clock(now);
        let clock = self.bots_clock(time);
        if !clock.match_runs || !story.is_due(time) {
            return;
        }
        let at = story.clock().at(time).duration();
        let match_id = self.id;
        self.with_people(|game, people| {
            let Some(walkers) = game.walkers.as_mut() else {
                return;
            };
            let view = walkers.bots.view(&clock);
            let mut changed = Vec::new();
            for name in people.laid() {
                let ambushes = people.ambushes();
                if !ambushes.is_sprung(&name) && people.is_set_off(&name, &view, &mut walkers.bots, time) {
                    people.ambushes_mut().spring(&name, at);
                }
                if people.ambushes().is_sprung(&name) {
                    story.ambush_sprung(&name);
                }
                let men = people.lie_in(&name);
                let dead = men.iter().filter(|&&man| people.presence(man) == Presence::Dead).count();
                let mission = people.mission().clone();
                changed.extend(people.ambushes_mut().look(&name, &mission.ambushes[&name], &men, dead, match_id, at));
            }
            game.has_new_duties(people, &changed);
        });
    }

    /// The story springs the ambush; one that nobody lies in is left as it is.
    pub(super) fn spring_ambush(&mut self, name: &Name, at: std::time::Duration) {
        if let Some(people) = self.own.people_mut()
            && !people.lie_in(name).is_empty()
        {
            people.ambushes_mut().spring(name, at);
        }
    }
}
