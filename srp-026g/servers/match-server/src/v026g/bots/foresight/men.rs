//! Where men on their duty will be in the next seconds, and which way they will look, as long as nothing disturbs them ([`run_ahead`]).
//!
//! A copy of each goes on from now: his play decides for the copy by its own code, and draws from its own numbers what the man himself
//! will draw (`plays/round.rs`, `plays/sentry.rs`). His legs are reckoned: he goes the bots' own way to his next stop by his own calm
//! walk, and turns as slowly as he does. He never goes quite so, a step sooner or later: whoever asks has to allow for that.

use std::collections::HashMap;

use calm_walk::{Doing, Gait};

use mapdata::{NodeId, Vec3};
use mission_rule::CalmPace;
use survarium::v026g::match_msgs::TICK_MS;

use super::super::drive::{REPLAN_MOVED_M, STANDS_MPS};
use super::super::kin::{forward, wrap, yaw_of};
use super::super::know::TeamKnowledge;
use super::super::path::Route;
use super::super::plays::{self, Ctx, Go, Intent, Look, Pace, Running, Step, TargetRef, Then};
use super::super::rng::Rng;
use super::super::view::{MatchView, PlaceView};

/// The time from one stand of a man to the next, ms: about as long as a bot takes from one thought to the next.
pub(in super::super) const STEP_MS: u32 = 250;

const TICK_S: f32 = TICK_MS as f32 / 1000.0;

/// Where a man stands at some moment, and which way he looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Stand {
    pub(in super::super) feet: Vec3,
    pub(in super::super) yaw: f32,
}

/// A man as he is now.
pub(in super::super) struct Man<'a> {
    pub(in super::super) cx: Ctx<'a>,
    pub(in super::super) running: Running,
    pub(in super::super) target: TargetRef,
    pub(in super::super) body: Body,
}

impl Man<'_> {
    /// What his play has him do in this match, which is as it will be then.
    fn means_to_do(&mut self, view: &MatchView, team: &TeamKnowledge) -> Intent {
        let Self { cx, running, target, .. } = self;
        let then = Ctx {
            now: view.clock,
            view,
            me: &view.places[cx.me.place],
            bot: cx.bot.clone(),
            memory: cx.memory,
            team,
            sig: cx.sig,
            mods: cx.mods,
            tactics: cx.tactics,
            tuning: cx.tuning,
            memo: cx.memo,
            lines: Default::default(),
            offers: Default::default(),
            grab: Default::default(),
        };
        // Whoever is on his duty draws from the play's own numbers.
        match plays::step(running, *target, &then, &mut Rng::new(0)) {
            Step::Continue(intent) => intent,
            Step::Done(_) | Step::Failed(_) => Intent::stay(),
        }
    }
}

/// The ways of the bots' own search from one place to another. None: there is none.
pub(in super::super) type FindsWay<'a> = dyn FnMut(Vec3, Vec3) -> Option<Route> + 'a;

/// The ways that were found lately, by the floors at their two ends: men on their duty go the same few again and again.
#[derive(Clone, Debug, Default)]
pub(in super::super) struct Ways {
    found: HashMap<(NodeId, NodeId), Option<Route>>,
    since: u32,
}

impl Ways {
    /// The way between these floors as it was found before, or as `find` finds it now.
    pub(in super::super) fn between(&mut self, now: u32, ends: (NodeId, NodeId), find: impl FnOnce() -> Option<Route>) -> Option<Route> {
        /// A zone may have come on or gone off since, ms.
        const HOLDS_MS: u32 = 60_000;
        if now >= self.since + HOLDS_MS {
            *self = Self { found: HashMap::new(), since: now };
        }
        self.found.entry(ends).or_insert_with(find).clone()
    }
}

/// Where each of these men stands now and after every [`STEP_MS`], so many times. They are of one group: one goes by what another means
/// to do.
pub(in super::super) fn run_ahead(mut men: Vec<Man>, steps: usize, finds_way: &mut FindsWay) -> Vec<Vec<Stand>> {
    let Some(first) = men.first() else {
        return Vec::new();
    };
    let (mut view, mut team) = (first.cx.view.clone(), first.cx.team.clone());
    let mut stands = vec![Vec::with_capacity(steps); men.len()];
    for _ in 0..steps {
        for (man, stands) in men.iter_mut().zip(&mut stands) {
            stands.push(Stand { feet: man.body.feet, yaw: man.body.yaw });
            let me = man.cx.me.place;
            let intent = man.means_to_do(&view, &team);
            let means_to_be = match intent.go {
                Go::To { at, .. } => at,
                Go::Stay => man.body.feet,
            };
            team.claim(me, means_to_be, view.clock);
            for _ in 0..STEP_MS / TICK_MS {
                man.body.tick(&intent, finds_way);
            }
            man.body.shows_in(&mut view.places[me]);
        }
        view.clock += STEP_MS;
    }
    stands
}

/// The body of a man who goes about his duty.
pub(in super::super) struct Body {
    pub(in super::super) feet: Vec3,
    pub(in super::super) yaw: f32,
    pub(in super::super) speed_mps: f32,
    pub(in super::super) turns: Turns,
    pub(in super::super) legs: Legs,
    pub(in super::super) walk: Option<Walk>,
}

/// The time constants of his turns, seconds.
#[derive(Clone, Copy, Debug)]
pub(in super::super) struct Turns {
    /// At a calm pace (`drive::calm::turn_time_s`).
    pub(in super::super) calm_s: f32,
    /// At any other, as at a post.
    pub(in super::super) usual_s: f32,
}

/// How his legs carry him.
#[derive(Clone, Copy, Debug)]
pub(in super::super) enum Legs {
    /// The match calls him calm and has him go at this pace. `level`: his own share of its speed.
    Calm { pace: CalmPace, gait: Gait, level: f32 },
    /// He walks as every man, at this speed.
    Plain { mps: f32 },
}

/// The way that he goes, and how far he is on it.
pub(in super::super) struct Walk {
    route: Route,
    to: Vec3,
    gone_m: f32,
}

impl Walk {
    pub(in super::super) fn from(route: Route, to: Vec3, feet: Vec3) -> Self {
        let gone_m = route.progress_peek(feet).0;
        Self { route, to, gone_m }
    }

    fn left_m(&self) -> f32 {
        self.route.length() - self.gone_m
    }

    /// Which way it goes from here.
    fn yaw(&self) -> Option<f32> {
        /// He looks so far ahead on it, metres.
        const AHEAD_M: f32 = 1.5;
        let [from, to] = [self.gone_m, self.gone_m + AHEAD_M].map(|gone_m| self.route.point_at(gone_m));
        (from.distance_xz(to) > 0.1).then(|| yaw_of([to.x - from.x, to.z - from.z]))
    }
}

impl Body {
    /// He does what he means to for one tick.
    fn tick(&mut self, intent: &Intent, finds_way: &mut FindsWay) {
        let (looks, doing) = match intent.go {
            Go::Stay => (self.looks_at(intent.look), Doing::Stands),
            Go::To { at, within_m } => {
                if self.walk.as_ref().is_none_or(|walk| walk.to.distance_xz(at) > REPLAN_MOVED_M) {
                    self.walk = finds_way(self.feet, at).map(|route| Walk::from(route, at, self.feet));
                }
                self.goes(intent.pace, within_m)
            }
        };
        self.speed_mps = match &mut self.legs {
            Legs::Calm { pace, gait, level } => gait.tick(doing.at(Some(*pace)), *level).speed,
            Legs::Plain { mps } if doing == Doing::Walks => *mps,
            Legs::Plain { .. } => 0.0,
        };
        if let Some(walk) = &mut self.walk {
            walk.gone_m = (walk.gone_m + self.speed_mps * TICK_S).min(walk.route.length());
            self.feet = walk.route.point_at(walk.gone_m);
        }
        let takes_s = if matches!(intent.pace, Pace::Calm(_)) { self.turns.calm_s } else { self.turns.usual_s };
        self.yaw = wrap(self.yaw + wrap(looks - self.yaw) * (TICK_S / takes_s).min(1.0));
    }

    /// Which way he looks on his way, and whether he holds the key. One who stands turns to his way before he sets off.
    fn goes(&self, pace: Pace, within_m: f32) -> (f32, Doing) {
        /// So much of a turn is left when he sets off: his forward key is the nearest to his way then.
        const SETS_OFF: f32 = std::f32::consts::FRAC_PI_8;
        let Some(walk) = &self.walk else {
            return (self.yaw, Doing::Stands);
        };
        let looks = walk.yaw().unwrap_or(self.yaw);
        let is_there = match self.legs {
            Legs::Calm { gait, .. } => pace == Pace::Calm(Then::Stands) && gait.lets_go(walk.left_m()),
            Legs::Plain { .. } => walk.left_m() <= within_m,
        };
        let sets_off = self.speed_mps > STANDS_MPS || wrap(looks - self.yaw).abs() < SETS_OFF;
        (looks, if sets_off && !is_there { Doing::Walks } else { Doing::Stands })
    }

    fn looks_at(&self, look: Look) -> f32 {
        match look {
            Look::At(place) | Look::Watch(place) | Look::Use(place) => yaw_of([place.x - self.feet.x, place.z - self.feet.z]),
            Look::Path | Look::Around => self.yaw,
        }
    }

    fn shows_in(&self, place: &mut PlaceView) {
        (place.feet, place.yaw) = (self.feet, self.yaw);
        let [x, z] = forward(self.yaw);
        place.velocity = [x * self.speed_mps, z * self.speed_mps];
    }
}
