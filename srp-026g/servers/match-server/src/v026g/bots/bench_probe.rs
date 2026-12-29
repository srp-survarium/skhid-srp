//! The bench's probe of a bot ([`Probe`], `Bot::bench`): what its tallies want to know of a tick and the decision does not keep.
//!
//! Test builds only. The bot's code calls a method of it through `bench!` (`mod.rs`), and no decision reads it, save
//! [`Probe::pin`], the spot suite's own goal.

use std::collections::VecDeque;

use mapdata::Vec3;

use crate::v026g::drive::key;

use super::apart::{LaneUse, QueueUse};
use super::plays::Go;
use super::search::{asks, queue};
use super::side::Crew;
use super::view::PlaceView;
use super::{crossing, life_start, path, threat};

/// What moved a bot into a zone or kept it there, a mask ([`Probe::why`], the bench's zone stretches).
pub(super) mod why {
    /// Its route: a plain one, a zone's way out (`Tactics::escape`), a
    /// crossing, a ring's walk out (`crossing.rs`); none.
    pub(crate) const PLAIN: u16 = 1;
    pub(crate) const ESCAPE: u16 = 2;
    pub(crate) const CROSS: u16 = 4;
    pub(crate) const RING: u16 = 8;
    pub(crate) const NONE: u16 = 16;
    /// A crossing walked on with its goal moved.
    pub(crate) const WALK_ON: u16 = 32;
    /// The reflex's legs (a fight).
    pub(crate) const LEGS: u16 = 64;
    /// No goal, out of a zone (`zone_way_out`).
    pub(crate) const ZONE_OUT: u16 = 128;
    /// The play's own leave to be in zones (`Intent::zone_ok`).
    pub(crate) const ZONE_OK: u16 = 256;
    /// Keys in a line, no route (`Intent::straight`).
    pub(crate) const STRAIGHT: u16 = 512;
    /// A pocket's way out (`escape.rs`).
    pub(crate) const POCKET: u16 = 1024;
}

/// What the bench and the tests read of a bot beside its state. Each is of the last motor tick, or a count over ticks: a new
/// life resets none.
pub(super) struct Probe {
    /// The bench's stood line (`real_bot_cost`): whether the reflex had the
    /// legs at its last motor tick (a fight, not a route missing), and the
    /// poll clock of that tick (a play taken after it has had no motor
    /// tick yet to plan its route).
    pub(super) legs: bool,
    pub(super) driven: u32,
    /// The goal the last motor tick walked to, after every override of the play's (the reflex's legs, the grenade
    /// avoid, the rest point); `None` when the tick walked to none (the stood count reads this, not the play's goal).
    pub(super) go: Option<Go>,
    /// The spot suite's goal (`tests/spot_suite.rs`), for all the test: the bot plays nothing and walks there.
    pub(super) pin: Option<Vec3>,
    /// The side step of the last motor tick: 0 none, 1 standing and taken, 2 woven into a walk and taken, 3 refused.
    pub(super) stepped: u8,
    /// The step apart from a teammate of the last drive tick (`spacing.apart`): 0 no teammate inside, 1 taken, 2 refused (no clear
    /// ground that side), 3 held off (the reflex strafes or fires, a use is held, a side key is down), 5 refused with the other side
    /// clear (the bot is against a wall on the side away from him, not in a corridor).
    pub(super) apart: u8,
    /// What gave the last drive tick its side keys before the lip guard (A269c): 0 the walk, 1 the reflex's side step (its own
    /// side or slid), 2 the step apart from a teammate.
    pub(super) keys_from: u8,
    /// What the lane did to the steering point in the last walk tick.
    pub(super) lane: LaneUse,
    /// What the queue (`spacing.queue`, A212) did on the last drive tick.
    pub(super) queue: QueueUse,
    /// The lip guard of the last motor tick: 0 not near a lip, 1 keys safe, 2 changed, 3 none safe (braked), 5 left alone (a jump, a
    /// planned drop).
    pub(super) guard: u8,
    /// Why that verdict said the keys fall (`drive::GUARD_WHY`): 0 not, 1 the walk, 2 only a side's, plus 2 seen only about the feet.
    pub(super) guard_why: u8,
    /// The lines `SRP_GUARD_DEBUG` had of this bot.
    pub(super) guard_dbg: u8,
    /// The velocity and feet the last guard check was made from.
    pub(super) guard_at: ([f32; 2], Vec3),
    /// How the route was walked at the last motor tick: 0 not, 1 facing the way, 2 aiming (the eight keys).
    pub(super) walk: u8,
    /// The keys the motor gave at the last drive tick, before the side step, the step apart and the lip guard (A198).
    pub(super) motor_keys: u32,
    /// The feet the bot reckoned for a tick (known_at ms), the last ten (the falls probe's reckoning error).
    pub(super) est: VecDeque<(u32, Vec3)>,
    /// The reflex's mirror of the kick at each of its last ticks (`time`, `Reflex::seen`): what the stand-in's own kick is read against.
    pub(super) mirror: VecDeque<(u32, (f32, u8))>,
    /// The time of its last route search, for the bench's counts of asks (`search::asks`).
    pub(super) asked: asks::Asked,
    /// Whether the last drive tick had it shut in its pocket (`search::asks::Ask::Episodes`).
    pub(super) shut_in: bool,
    /// Why the drive last asked for a new route while it had a goal (the smoke topic's throw classes).
    pub(super) replan: &'static str,
    /// The way ahead as the drive last measured it against the team's cover: exposed, and left (m).
    way_ahead: Option<(f32, f32)>,
    /// The polls in a row it wanted a search and got none (`search::queue`).
    starved_polls: u32,
    /// [A362] The bench's times of this life's start: the world that started it, its first think, its first route, its first move
    /// key (`life_start`).
    life: Option<life_start::Life>,
    /// Whether its route is a search's way so far (a partial route), and when it last walked one (`search::queue`).
    on_partial: bool,
    partial_at: Option<u32>,
    /// The bench's zone stretches: this tick's motives ([`why`]), what its
    /// route is, and whether the search that went on over polls ended in a
    /// ring's walk out.
    pub(super) why: u16,
    route: u16,
    found_ring: bool,
    /// The lives it gave up, stuck beyond doubt (`stuck::Nowhere`), of the match.
    pub(super) gave_up: u32,
}

impl Probe {
    pub(super) fn new() -> Self {
        Self {
            legs: false,
            driven: 0,
            go: None,
            pin: None,
            stepped: 0,
            apart: 0,
            keys_from: 0,
            lane: LaneUse::Idle,
            queue: QueueUse::Idle,
            guard: 0,
            guard_why: 0,
            guard_dbg: 0,
            guard_at: ([0.0; 2], Vec3::ZERO),
            walk: 0,
            motor_keys: 0,
            est: VecDeque::new(),
            mirror: VecDeque::new(),
            asked: asks::Asked::default(),
            gave_up: 0,
            shut_in: false,
            replan: "none",
            way_ahead: None,
            starved_polls: 0,
            life: None,
            on_partial: false,
            partial_at: None,
            why: 0,
            route: 0,
            found_ring: false,
        }
    }
}

/// The drive tick, in the order of its stages.
impl Probe {
    /// A poll at `clock` drives the bot.
    pub(super) fn driven_at(&mut self, clock: u32) {
        self.driven = clock;
    }

    /// The goal of the tick: none before its drive, then the play's or what took its place.
    pub(super) fn goes(&mut self, go: Option<Go>) {
        self.go = go;
    }

    /// A drive tick begins with the bot as it reckons itself.
    pub(super) fn tick_begun(&mut self, me: &PlaceView) {
        self.walk = 0;
        if self.est.len() == 10 {
            self.est.pop_front();
        }
        self.est.push_back((me.known_at, me.feet));
    }

    /// Whether the reflex has the legs.
    pub(super) fn legs_taken(&mut self, taken: bool) {
        self.legs = taken;
    }

    /// The tick's motives begin: the reflex's legs, the way out of a zone, the play's own leave.
    pub(super) fn zone_seen(&mut self, zone_out: bool, zone_ok: bool, straight: bool) {
        self.why = 0;
        for (on, bit) in [(self.legs, why::LEGS), (zone_out, why::ZONE_OUT), (zone_ok, why::ZONE_OK), (straight, why::STRAIGHT)] {
            if on {
                self.why |= bit;
            }
        }
    }

    /// A pocket's escape gave the goal, or not.
    pub(super) fn in_pocket(&mut self, escapes: bool) {
        if escapes {
            self.why |= why::POCKET;
        }
    }

    /// A crossing is walked on though the goal moved, or not.
    pub(super) fn walks_on(&mut self, on: bool) {
        if on {
            self.why |= why::WALK_ON;
        }
    }

    /// The walk's route as the pace is settled: whether it has one (`routed`), and a tick walked on a search's way so far.
    pub(super) fn on_route(&mut self, crew: Crew, routed: bool, time: u32) {
        if self.on_partial && routed {
            queue::add(crew, queue::PARTIAL_TICKS, 1);
            self.partial_at = Some(time);
        }
        self.why |= if routed { self.route } else { why::NONE };
    }

    /// The route is walked aiming (the eight keys) or facing the way.
    pub(super) fn walked(&mut self, aiming: bool) {
        self.walk = if aiming { 2 } else { 1 };
    }

    /// What the lane did to the steering point.
    pub(super) fn lane_used(&mut self, lane: LaneUse) {
        self.lane = lane;
    }

    /// The keys as the motor gave them.
    pub(super) fn motor_gave(&mut self, keys: u32) {
        self.motor_keys = keys;
    }

    /// The fight's side step is asked for: none so far, the keys the walk's.
    pub(super) fn steps_begun(&mut self) {
        self.stepped = 0;
        self.keys_from = 0;
    }

    /// The side keys are the side step's.
    pub(super) fn keys_of_side_step(&mut self) {
        self.keys_from = 1;
    }

    /// The step apart is asked for: no teammate inside so far.
    pub(super) fn apart_begun(&mut self) {
        self.apart = 0;
    }

    /// A step apart from a teammate: not asked for (`held_off`), taken (`clear`), or refused with the other side clear or not.
    pub(super) fn step_apart(&mut self, held_off: bool, clear: bool, other_clear: bool) {
        if clear {
            self.keys_from = 2;
        }
        self.apart = if held_off { 3 } else if clear { 1 } else if other_clear { 5 } else { 2 };
    }

    /// What the queue made of the tick's keys.
    pub(super) fn queued(&mut self, used: QueueUse) {
        self.queue = used;
    }

    /// The lip guard looks at the tick's keys: nothing so far.
    pub(super) fn guard_begun(&mut self) {
        self.guard = 0;
    }

    /// The lip guard left the keys alone: a jump, a planned drop.
    pub(super) fn guard_left(&mut self) {
        self.guard = 5;
    }

    /// The tick's kick as the reflex sees it.
    pub(super) fn mirrored(&mut self, time: u32, seen: (f32, u8)) {
        if self.mirror.len() == 8 {
            self.mirror.pop_front();
        }
        self.mirror.push_back((time, seen));
    }
}

/// The route: asked for, searched, set and left.
impl Probe {
    /// The way ahead was measured against the team's cover: `exposed_m` of it in the lanes, `left_m` to walk.
    pub(super) fn way_exposed(&mut self, exposed_m: f32, left_m: f32) {
        self.way_ahead = Some((exposed_m, left_m));
    }

    /// The walk is planned again, if it is, and why: the first that holds.
    pub(super) fn replanned(&mut self, replan: bool, threat_ahead: bool, shut: bool, aborted: bool, no_route: bool) {
        if replan || threat_ahead {
            self.replan = if threat_ahead {
                "threat_ahead"
            } else if shut {
                "zone_shut"
            } else if aborted {
                "crossing_aborted"
            } else if no_route {
                "no_route"
            } else {
                "goal_moved"
            };
        }
    }

    /// Whether it is given up in its pocket: the bench's count of the episodes, the tick a bot becomes shut in.
    pub(super) fn shut_in(&mut self, shut_in: bool) {
        if shut_in && !self.shut_in {
            asks::count(asks::Ask::Episodes);
        }
        self.shut_in = shut_in;
    }

    /// No search this poll: its own goes on (`waiting`), or none was left to it.
    pub(super) fn starved(&mut self, waiting: bool, crew: Crew) {
        if !waiting {
            queue::add(crew, queue::STARVED, 1);
            self.starved_polls += 1;
        }
    }

    /// A search granted, and how long it waited for it.
    pub(super) fn granted(&mut self, crew: Crew) {
        queue::add(crew, queue::GRANTED, 1);
        if self.starved_polls > 0 {
            queue::add(crew, queue::WAITED_POLLS, u64::from(self.starved_polls));
            queue::add(crew, queue::WAITED, 1);
            self.starved_polls = 0;
        }
    }

    /// The search is for the team's cover over its way: what the bench judges the next route against
    /// (`threat::judged`).
    pub(super) fn replan_asked(&self, asked: &mut Option<threat::Asked>, born: u32, time: u32) {
        if let Some((exposed_m, left_m)) = self.way_ahead {
            *asked = Some(threat::Asked { exposed_m, left_m, born, time });
        }
    }

    /// A search at `time`, from a pocket's floor or not.
    pub(super) fn search_asked(&mut self, time: u32, in_pocket: bool) {
        asks::searched(&mut self.asked, time, in_pocket);
    }

    /// A search that went on over polls ended: whether in a ring's walk out.
    pub(super) fn ring_found(&mut self, crossed: bool) {
        self.found_ring = crossed && crossing::last_ring();
    }

    /// Its route is the answer of the search that went on over polls ([`Self::ring_found`]).
    pub(super) fn answered(&mut self, crossed: bool) {
        self.route = match (crossed, self.found_ring) {
            (true, true) => why::RING,
            (true, false) => why::CROSS,
            _ => why::PLAIN,
        };
    }

    /// Its route is a search's that ended in this poll.
    pub(super) fn searched_out(&mut self, escaping: bool, crossed: bool) {
        self.route = if escaping {
            why::ESCAPE
        } else if crossed && crossing::last_ring() {
            why::RING
        } else if crossed {
            why::CROSS
        } else {
            why::PLAIN
        };
    }

    /// Its route is the plain way while a search goes on.
    pub(super) fn plain_meanwhile(&mut self) {
        self.route = why::PLAIN;
    }

    /// The route set is a search's way so far.
    pub(super) fn partial_route(&mut self) {
        self.on_partial = true;
    }

    /// A route is set or let go: no search's way so far (the drive marks one that is).
    pub(super) fn route_left(&mut self) {
        self.on_partial = false;
    }

    /// An unstick jump, and whether it walked a search's way so far lately.
    pub(super) fn unstuck(&self, crew: Crew, time: u32) {
        queue::add(crew, queue::UNSTICKS, 1);
        if self.partial_at.is_some_and(|at| time.saturating_sub(at) <= queue::PARTIAL_RECENT_MS) {
            queue::add(crew, queue::UNSTICKS_PARTIAL, 1);
        }
    }
}

/// The life's start ([`life_start`]).
impl Probe {
    pub(super) fn life_began(&mut self, time: u32) {
        self.life = Some(life_start::Life::new(time));
    }

    /// A think at `now`, with a play or without.
    pub(super) fn life_thought(&mut self, now: u32, plays: bool) {
        if let Some(life) = self.life.as_mut() {
            life.think.get_or_insert(now);
            if plays {
                life.play.get_or_insert(now);
            }
        }
    }

    /// A route set at `now`, or let go (`routed` false).
    pub(super) fn life_routed(&mut self, now: u32, routed: bool) {
        if routed
            && let Some(life) = self.life.as_mut()
        {
            life.route.get_or_insert(now);
        }
    }

    /// A drive tick done: why it had no route, if it asked for one.
    pub(super) fn life_drove(&mut self, time: u32) {
        if let Some(life) = self.life.as_mut() {
            life.drove(time, path::take_last_no_route());
        }
    }

    /// The tick's keys as sent: the first move key ends the life's measure.
    pub(super) fn life_moved(&mut self, time: u32, keys: u32) {
        if keys & (key::FORWARD | key::BACK | key::LEFT | key::RIGHT) != 0
            && let Some(life) = self.life.take()
        {
            life_start::moved(life, time);
        }
    }
}
