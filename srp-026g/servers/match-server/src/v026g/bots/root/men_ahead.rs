//! The men of a group run ahead by the code that will move them (`foresight::men`), with all that they go by.

use super::super::commander::bot_facts;
use super::super::body::PressMatch;
use super::super::drive::calm::turn_time_s;
use super::super::drive::on_foot::links_off_foot;
use super::super::foresight::men::{Body, Legs, Man, Stand, Turns, Walk, Ways, run_ahead};
use super::super::path::{self, Route};
use super::super::plays::Ctx;
use super::super::side::Scope;
use super::super::stuck::Shut;
use super::super::tactics::{Access, Tactics};
use super::super::unreachable::NoWays;
use super::super::view::{MatchView, Place};
use super::super::{Bot, Bots, RouteFilter};
use mapdata::Vec3;

/// So many floors a search for a man's way may ask, as one of his own (`ThinkTuning`).
const MOST_FLOORS: usize = 40_000;

impl Bots {
    /// Where the men of this group who are on their duty will stand, and which way each will look: now, and so many times after it
    /// (`foresight::men::STEP_MS`). Who does anything else is not among them.
    pub(in super::super) fn on_duty_ahead(&self, view: &MatchView, group: Scope, steps: usize, ways: &mut Ways) -> Vec<(Place, Vec<Stand>)> {
        let Some(tactics) = self.tactics.as_ref() else {
            return Vec::new();
        };
        let slot = self.sides.slot_of(group);
        let (state, crew, tuning) = (self.sides.state(slot), self.sides.crew_of(slot), self.tuning_of(group));
        let of_group = self.bots.iter().flatten().filter(|bot| bot.scope() == group && view.place(bot.place).is_some_and(|me| me.alive));
        let men: Vec<(&Bot, NoWays, Vec<Shut>)> = of_group
            .map(|bot| {
                let no_way = bot.routing.no_ways.no_ways_with_team(&crew.ground.no_ways, view.clock);
                (bot, no_way, bot.stuck.shut_landings(view.clock).collect())
            })
            .collect();
        let on_duty = men.iter().filter_map(|(bot, no_way, shut_landings)| {
            let me = view.place(bot.place)?;
            let running = bot.playing.running.as_ref().filter(|running| running.is_a_calm_duty())?;
            let cx = Ctx {
                now: view.clock,
                view,
                me,
                bot: bot_facts(bot, me, tactics, &tuning, &self.features.weapons, no_way, shut_landings),
                memory: &bot.memory,
                team: &state.knowledge,
                sig: &state.signals,
                mods: &state.mods,
                tactics,
                tuning: &tuning,
                memo: &self.memo,
                lines: Default::default(),
                offers: Default::default(),
                grab: Default::default(),
            };
            let (target, body) = (bot.playing.assignment.as_ref()?.target, self.body_of(bot, me.feet)?);
            Some(Man { cx, running: running.clone(), target, body })
        });
        let on_duty: Vec<Man> = on_duty.collect();
        let access = Access { time: view.clock, side: on_duty.first().and_then(|man| man.cx.bot.map_side), objective: false };
        let places: Vec<Place> = on_duty.iter().map(|man| man.cx.me.place).collect();
        let stands = run_ahead(on_duty, steps, &mut |from, to| finds_way(tactics, access, &self.features.press, (from, to), ways));
        places.into_iter().zip(stands).collect()
    }

    /// His body as the tracker reckons it, on the way that he goes now. None: it is not known yet.
    fn body_of(&self, bot: &Bot, feet: Vec3) -> Option<Body> {
        let track = self.tracker.body(bot.place)?;
        let now = track.estimate()?;
        let level = track.level();
        let legs = match now.calm_pace().zip(now.calm_gait()) {
            Some((pace, gait)) => Legs::Calm { pace, gait, level },
            None => Legs::Plain { mps: self.sides.match_wide().kin.walk[0] * level },
        };
        let walk = bot.routing.route.as_ref().map(|(route, to)| Walk::from(route.clone(), *to, feet));
        let calm_s = turn_time_s(bot.features.alert.kind().calm_turn_s.map(|turn| turn.get()));
        let turns = Turns { calm_s, usual_s: bot.motor.feel.turn_time_s };
        Some(Body { feet, yaw: now.yaw, speed_mps: now.velocity[0].hypot(now.velocity[1]), turns, legs, walk })
    }
}

/// The way on foot that a calm man's own search finds, from where he stands (`drive/route_search/plain.rs`): nothing else that he keeps off is
/// asked.
pub(super) fn finds_way(tactics: &Tactics, access: Access, press: &PressMatch, (from, to): (Vec3, Vec3), ways: &mut Ways) -> Option<Route> {
    let grid = &tactics.world.grid;
    let (from, to) = (path::goal_floor(grid, from)?, path::goal_floor(grid, to)?);
    ways.between(access.time, (from, to), || {
        let on_foot = RouteFilter::open().shutting_strenuous_links(Some(links_off_foot(press, grid)));
        let route = tactics.start_route(from, to, access, &on_foot, &mut { MOST_FLOORS }).ok()??;
        Some(route.wall_cleared(grid))
    })
}
