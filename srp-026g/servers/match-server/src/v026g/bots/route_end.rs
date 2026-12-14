//! Why a bot's route ended, and how old it was.
//!
//! Every place that drops or replaces a bot's route goes through
//! [`Bot::end_route`] / [`Bot::set_route`], so the bench (`cfg(test)`, and the jump test's build) can tell,
//! per ending, what ended the route and after how many ms: a route that ends
//! at age 0 ms is one that never walked a step (a first leg the body cannot
//! make), one that ends at 30 s was walked. Nothing here decides anything.

use mapdata::Vec3;

use super::Bot;
use super::path::Route;

/// What ended a route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteEnd {
    /// The walk got to the route's end (`Walked::Arrived`).
    Arrived,
    /// The body fell off it or was too far from it (`Walked::Off`).
    Off,
    /// The motor gave up a jump of it (`Walked::JumpFailed`).
    JumpFailed,
    /// The play went straight, by keys (`Intent::straight`).
    Straight,
    /// A crossing's zone was no longer borne (`crossing::still_borne`).
    CrossingAborted,
    /// A zone shut ahead of it (`Tactics::route_shut_ahead`).
    ZoneShut,
    /// A replan found no way, and the goal's no-way is kept.
    NoWay,
    /// The play has no goal.
    NoGoal,
    /// A new play was assigned (`commander`).
    NewAssignment,
    /// The play ended (`Bot::end_play`).
    EndPlay,
    /// The body died and came back (`Bot::new_life`).
    NewLife,
    /// The world put the body far from its reckoning (`REPLAN_ERROR_M`).
    ReckoningError,
    /// A pocket's way out took the route (`escape::tick`).
    EscapeStep,
    /// A search put another route in its place (or none).
    Replanned,
    /// It ran over a bear trap's disc (`traps::keep_off`).
    TrapAhead,
    /// Its body walked for the tuned time without getting further along the route (`Stuck::no_progress`).
    NoProgress,
    /// [A386] The client refuses its sprint link now and the link has no walking press (`Walked::JumpRefused`).
    JumpRefused,
    /// [pull unknown] A leg kept straight with no walk test fails its test (`Route::verify_ahead`): planned again from the body.
    LegUnwalked,
}

impl RouteEnd {
    /// Every ending, in the order of the bench's counts.
    pub const ALL: [RouteEnd; 18] = [
        RouteEnd::Arrived,
        RouteEnd::Off,
        RouteEnd::JumpFailed,
        RouteEnd::Straight,
        RouteEnd::CrossingAborted,
        RouteEnd::ZoneShut,
        RouteEnd::NoWay,
        RouteEnd::NoGoal,
        RouteEnd::NewAssignment,
        RouteEnd::EndPlay,
        RouteEnd::NewLife,
        RouteEnd::ReckoningError,
        RouteEnd::EscapeStep,
        RouteEnd::Replanned,
        RouteEnd::TrapAhead,
        RouteEnd::NoProgress,
        RouteEnd::JumpRefused,
        RouteEnd::LegUnwalked,
    ];

    /// The name the bench prints.
    pub fn name(self) -> &'static str {
        match self {
            RouteEnd::Arrived => "arrived",
            RouteEnd::Off => "off",
            RouteEnd::JumpFailed => "jump_failed",
            RouteEnd::Straight => "straight",
            RouteEnd::CrossingAborted => "crossing_aborted",
            RouteEnd::ZoneShut => "zone_shut",
            RouteEnd::NoWay => "no_way",
            RouteEnd::NoGoal => "no_goal",
            RouteEnd::NewAssignment => "new_assignment",
            RouteEnd::EndPlay => "end_play",
            RouteEnd::NewLife => "new_life",
            RouteEnd::ReckoningError => "reckoning_error",
            RouteEnd::EscapeStep => "escape_step",
            RouteEnd::Replanned => "replanned",
            RouteEnd::TrapAhead => "trap_ahead",
            RouteEnd::NoProgress => "no_progress",
            RouteEnd::JumpRefused => "jump_refused",
            RouteEnd::LegUnwalked => "leg_unwalked",
        }
    }
}

impl Bot {
    /// Drops its route, if it has one, because of `why`.
    pub(super) fn end_route(&mut self, why: RouteEnd, now: u32) {
        if why != RouteEnd::Off {
            self.routing.off_spin.clear();
        }
        // [pull unknown] A cut route's plan is no longer due once the route ends.
        self.routing.leg_cut = None;
        // [lane draw] The walk's lane ends with the walk (`lane_draw::ends_walk`), with a route or before one was found.
        self.features.lane.route_ended(why);
        if self.routing.route.take().is_some() {
            self.motor.link_route_ended(why as usize);
            self.route_ended(why, now);
        }
    }

    /// Puts `route` in place of its route (the old one, if any, ends as
    /// [`RouteEnd::Replanned`]).
    pub(super) fn set_route(&mut self, route: Option<(Route, Vec3)>, now: u32) {
        // [pull unknown] The plan a cut route was waiting for came (or none did): no longer due.
        self.routing.leg_cut = None;
        #[cfg(test)]
        if route.is_some() && super::intent_counts::stale() {
            super::intent_counts::count(super::intent_counts::ROUTES);
        }
        if self.routing.route.is_some() {
            self.routing.off_spin.clear();
            self.motor.link_route_ended(RouteEnd::Replanned as usize);
            self.route_ended(RouteEnd::Replanned, now);
        }
        // The bench's: a new route is no search's way so far (the drive marks one that is).
        #[cfg(test)]
        {
            self.bench.bench_on_partial = false;
        }
        if route.is_some() {
            self.routing.route_set_ms = now;
        }
        #[cfg(any(test, feature = "jump-test"))]
        if route.is_some() {
            self.routing.route_born = now;
        }
        #[cfg(test)]
        if route.is_some()
            && let Some(life) = self.bench.bench_life.as_mut()
        {
            life.route.get_or_insert(now);
        }
        // [A395a] A route planned on a walk out of a zone's floors is its search's way out (`Tactics::route_shut_ahead`).
        if route.is_some()
            && let Some(walk) = self.routing.zone_walk.as_mut()
        {
            walk.route = super::tactics::WalkRoute::Planned;
        }
        self.routing.route = route;
        // [bot traps] A route the own-trap check took at the guard's contact is held there, as the fallback search's
        // (`traps::own_trap_route_within`).
        if self.features.traps.taken_at_contact.take().is_some() && self.routing.route.is_some() {
            super::traps::mark_fallback(self, now);
        }
    }

    #[cfg(any(test, feature = "jump-test"))]
    pub(super) fn route_ended(&mut self, why: RouteEnd, now: u32) {
        let age = now.saturating_sub(self.routing.route_born);
        self.routing.route_end = Some((why, age));
        #[cfg(test)]
        counts::ended(why, age);
    }

    #[cfg(not(any(test, feature = "jump-test")))]
    pub(super) fn route_ended(&mut self, _: RouteEnd, _: u32) {}

    /// How its last route ended, and its age in ms then.
    #[cfg(any(test, feature = "jump-test"))]
    pub fn last_route_end(&self) -> Option<(RouteEnd, u32)> {
        self.routing.route_end
    }
}

/// The bench's counts of endings (all matches of the run): how many of each
/// [`RouteEnd`], and the sum of their ages in ms.
#[cfg(test)]
pub mod counts {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::RouteEnd;

    static ENDED: [AtomicU64; RouteEnd::ALL.len()] =
        [const { AtomicU64::new(0) }; RouteEnd::ALL.len()];
    static AGE_MS: [AtomicU64; RouteEnd::ALL.len()] =
        [const { AtomicU64::new(0) }; RouteEnd::ALL.len()];
    /// [jump loop] Routes ended by a failed jump within [`AT_ONCE_MS`] of being given: a link the motor is out of tries at,
    /// handed to it again by a search that did not keep off its shut landing.
    static JUMP_FAILED_AT_ONCE: AtomicU64 = AtomicU64::new(0);

    /// [jump loop] A route ended by a failed jump this young is ended "at once" ([`jump_failed_at_once`]): no try was made on it
    /// (a try is a press and a back-off to the run-up, or a press wait of `motor::PRESS_WAIT_S`, 4 s; a link fails after
    /// `motor::JUMP_TRIES` of them), so the motor was out of tries at the link when the route was given. Counted only.
    pub const AT_ONCE_MS: u32 = 500;

    pub fn ended(why: RouteEnd, age_ms: u32) {
        let k = why as usize;
        ENDED[k].fetch_add(1, Ordering::Relaxed);
        AGE_MS[k].fetch_add(u64::from(age_ms), Ordering::Relaxed);
        if why == RouteEnd::JumpFailed && age_ms < AT_ONCE_MS {
            JUMP_FAILED_AT_ONCE.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// The routes ended by a failed jump within [`AT_ONCE_MS`] of being given.
    pub fn jump_failed_at_once() -> u64 {
        JUMP_FAILED_AT_ONCE.load(Ordering::Relaxed)
    }

    /// (endings, summed ages in ms), by [`RouteEnd::ALL`].
    pub fn counts() -> [(u64, u64); RouteEnd::ALL.len()] {
        std::array::from_fn(|k| {
            (
                ENDED[k].load(Ordering::Relaxed),
                AGE_MS[k].load(Ordering::Relaxed),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ending_has_its_place_and_name() {
        for (k, why) in RouteEnd::ALL.into_iter().enumerate() {
            assert_eq!(why as usize, k);
            assert!(!why.name().is_empty());
        }
    }
}
