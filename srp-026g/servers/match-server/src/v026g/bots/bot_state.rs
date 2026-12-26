//! A [`Bot`]'s state, by what it is about: each struct is one field of `Bot`. A new feature's own state goes to
//! [`super::features`]; here stands what several parts of the bot read together.
//!
//! Each struct has its start (`new`, which `Bot::new` lists) and its word on a new life (`new_life`, which `Bot::new_life`
//! calls) beside it. `new_life` takes the struct apart by name, without `..`: a new field does not compile until it is named
//! there, to be reset or as one kept over the life (`field: _`, with the reason where it is not plain).

use std::sync::Arc;

use mapdata::regions::ShutWalks;
use mapdata::Vec3;
use mission_rule::DoorRow;
use survarium::v026g::arms_race::{GUNS, Gun as RungGun, Ladder};
use survarium::v026g::match_msgs::static_info::{MAX_KITS, MatchProfile};

#[cfg(any(test, feature = "jump-test"))]
use super::RouteEnd;
use super::view::Heard;
use super::doors::{DoorWork, Tolls};
use super::{
    apart, body, carrier_strike, contact, drive, guns, hit_kind, jump_carry, key_sources, live_grenades, motor,
    nav_drift, nav_log, pace, path, plays, polls, protection, recoil, reflex, rest, sense, smoke, stamina, stuck,
    threat, unreachable, view_schedule, Assignment, FallSave, Hurt, Intent, JumpWatch, Place, PlayKind, Reflex,
    Route, Running, Unstick, ZoneWalk,
};

/// The smoke clouds it knows of, and the plans it refused.
pub(super) struct BotSmokes {
    /// The smoke clouds it knows of, and its watches of their edges (`smoke.rs`).
    pub(super) clouds: smoke::KnownClouds,
    /// [own base] The smoke plans it refused for holding the team's own container or a battery of ours lying loose (the
    /// match's, never reset; [`Bots::smoke_report`]).
    pub(super) own_base_smokes: smoke::OwnBaseRefusals,
}

impl BotSmokes {
    pub(super) fn new() -> Self {
        Self {
            clouds: smoke::KnownClouds::default(),
            own_base_smokes: smoke::OwnBaseRefusals::default(),
        }
    }

    /// A new life. Its clouds are told by the clock, not by its life.
    pub(super) fn new_life(&mut self) {
        let Self { clouds: _, own_base_smokes: _ } = self;
    }
}

/// What it looked at, heard and was shot at by lately.
pub(super) struct BotSensing {
    /// By place, when a ray test of that enemy last came to an answer
    /// (seen or no part showing; one the rays ran out on did not): the
    /// longest unchecked is looked at first (`sense::look_order`).
    pub(super) tested: Vec<u32>,
    /// The sounds it has listened to.
    pub(super) heard: Heard,
    /// [patch 179] Its enemies' gun shots it heard or saw, and the lives whose protection they ended.
    pub(super) shots_known: protection::ShotsKnown,
}

impl BotSensing {
    pub(super) fn new() -> Self {
        Self {
            tested: Vec::new(),
            heard: Heard::default(),
            shots_known: protection::ShotsKnown::default(),
        }
    }

    /// A new life. What it heard and looked at goes by the match, and the shots by their shooters' lives.
    pub(super) fn new_life(&mut self) {
        let Self { tested: _, heard: _, shots_known: _ } = self;
    }
}

/// Its stamina bar as it reckons it, and the sprint gate.
pub(super) struct BotEffort {
    /// Its stamina bar as the bot reckons it from the keys it sent ([`stamina`]), and those keys.
    pub(super) stamina: stamina::Reckoning,
    /// The sprint gate (`pace.rs`): its walk from the ring, and its last answer for the counts.
    pub(super) pace: pace::PaceState,
}

impl BotEffort {
    pub(super) fn new() -> Self {
        Self {
            stamina: stamina::Reckoning::default(),
            pace: pace::PaceState::default(),
        }
    }

    /// A new life. Nothing here: `Bots::fix_life_began` starts both, the bar with the life's time and its kit's rates.
    pub(super) fn new_life(&mut self) {
        let Self { stamina: _, pace: _ } = self;
    }
}

/// The keys it sent and where they came from, and the keys it is to press.
pub(super) struct BotKeys {
    pub(super) sent_keys: u32,
    /// [keys] Where its sent keys came from: this tick's stages and the ticks before (`key_sources`, a debug trace).
    pub(super) key_tick: key_sources::Tick,
    pub(super) key_trail: key_sources::Trail,
    /// Keys to press for one tick.
    pub(super) press: u32,
    pub(super) fired_at: Option<u32>,
}

impl BotKeys {
    pub(super) fn new() -> Self {
        Self {
            sent_keys: 0,
            key_tick: key_sources::Tick::default(),
            key_trail: key_sources::Trail::default(),
            press: 0,
            fired_at: None,
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self {
            // `Bots::fix_life_began` clears it.
            sent_keys: _,
            // The debug trace runs on over lives.
            key_tick: _,
            key_trail: _,
            press,
            fired_at,
        } = self;
        *press = 0;
        *fired_at = None;
    }
}

/// The lip guard: its hold, its watch and its last forecast.
pub(super) struct BotLips {
    /// [keys] The lip guard's last swap, held its ticks (`drive::LipHold`).
    pub(super) lip_hold: drive::LipHold,
    /// The lip guard's watch over its own hold on this bot's keys (`drive::LipWatch`).
    pub(super) lip_watch: drive::LipWatch,
    /// [A388 step 2b] The lip guard's last forecast and what it was asked ([`drive::LipMemo`]).
    pub(super) lip_memo: drive::LipMemo,
}

impl BotLips {
    pub(super) fn new() -> Self {
        Self {
            lip_hold: drive::LipHold::default(),
            lip_watch: drive::LipWatch::default(),
            lip_memo: drive::LipMemo::default(),
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self { lip_hold, lip_watch, lip_memo } = self;
        *lip_hold = drive::LipHold::default();
        *lip_watch = drive::LipWatch::default();
        *lip_memo = drive::LipMemo::default();
    }
}

/// How it walks: its rest, what it presses against, its lane and queue, its view, a hold or a creep under way.
pub(super) struct BotWalking {
    /// Its rest, kept off a lip ([`rest`]).
    pub(super) rest: rest::RestWatch,
    /// Whether it presses against something as it walks ([`contact`]), counted only.
    pub(super) contact: contact::ContactWatch,
    /// The line the bot walks (`spacing.lane`, A175): the route's own, or one beside it.
    pub(super) lane: apart::Lane,
    /// Hysteresis hold state for the teammate queue (`spacing.queue`, `apart::queue_step`).
    pub(super) queue_hold: apart::QueueHold,
    /// [A416] Where its walking view is: on the course, in a glance, or free ([`view_schedule::View`]).
    pub(super) view: view_schedule::View,
    /// [held watch] A hold of its walk under way ([`drive::held_watch`]).
    pub(super) held: drive::Held,
    /// [F42] A creep under way (both legs broken, the crouch key with move keys): where and when it began
    /// ([`drive::creep_watch`]).
    pub(super) creep: Option<(Vec3, u32)>,
    pub(super) carrier_keeping: bool,
    /// Since when it has had the battery to win by in this life, by its own ticks (`drive/strike.rs`).
    pub(super) strikes_since: Option<u32>,
    /// The steps through doors that are shut to it ([`doors`](super::doors)).
    pub(super) shut_doors: Option<Arc<ShutWalks>>,
    /// The shut door on its way that it stands at, to be opened.
    pub(super) door_ask: Option<DoorRow>,
    /// Its hands are at a door's handle.
    pub(super) door_work: Option<DoorWork>,
    /// When its last press toward its place of a motion of two went down.
    pub(super) meet_pressed: Option<u32>,
    /// The floors beyond the shut doors that it may open, which its routes pay the opening for ([`doors`](super::doors)).
    pub(super) door_tolls: Option<Arc<Tolls>>,
}

impl BotWalking {
    pub(super) fn new() -> Self {
        Self {
            rest: rest::RestWatch::default(),
            contact: contact::ContactWatch::default(),
            lane: apart::Lane::Centre,
            queue_hold: apart::QueueHold::Free,
            view: view_schedule::View::default(),
            held: drive::Held::Free,
            creep: None,
            shut_doors: None,
            door_ask: None,
            door_work: None,
            meet_pressed: None,
            door_tolls: None,
            carrier_keeping: false,
            strikes_since: None,
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self {
            rest,
            // Counted only.
            contact: _,
            lane,
            queue_hold,
            view,
            held,
            creep,
            // Whether the last drive tick kept off a carrier: the next one sets it.
            carrier_keeping: _,
            strikes_since,
            // The next drive tick sets it.
            shut_doors: _,
            door_ask,
            door_work,
            meet_pressed,
            // The next drive tick sets it.
            door_tolls: _,
        } = self;
        *rest = rest::RestWatch::default();
        *lane = apart::Lane::Centre;
        *queue_hold = apart::QueueHold::Free;
        *view = view_schedule::View::default();
        *held = drive::Held::Free;
        *creep = None;
        *strikes_since = None;
        *door_ask = None;
        *door_work = None;
        *meet_pressed = None;
    }
}

/// What gets it unstuck: the replay under way, and its last resort.
pub(super) struct BotFreeing {
    /// Keys held for a few ticks to get unstuck.
    pub(super) unstick: Option<Unstick>,
    /// Its last resort when nothing is left to try (`stuck::SelfKill`), and
    /// when it last used it (any life).
    pub(super) self_kill: stuck::SelfKill,
    pub(super) self_killed_at: Option<u32>,
    /// A player alone: its clock of getting nowhere.
    pub(super) nowhere: stuck::Nowhere,
}

impl BotFreeing {
    pub(super) fn new() -> Self {
        Self {
            unstick: None,
            self_kill: stuck::SelfKill::default(),
            self_killed_at: None,
            nowhere: stuck::Nowhere::default(),
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self {
            unstick,
            self_kill,
            // Of any life.
            self_killed_at: _,
            nowhere,
        } = self;
        *unstick = None;
        *self_kill = stuck::SelfKill::default();
        *nowhere = stuck::Nowhere::default();
    }
}

/// What the team told it of the held threat spots, and the jobs it was offered on them.
pub(super) struct BotDangers {
    /// The regions the team's held threat spots see ([`threat`]), told at
    /// the commander's ticks; its routes keep out of them where they can.
    pub(super) threat: Arc<threat::Covered>,
    /// The regions K1's sprint and the lane smoke read: [`Self::threat`]'s, or (a `SniperMemory` switch apart from the
    /// routes') those of the other held spots.
    pub(super) sprint_threat: Arc<threat::Covered>,
    pub(super) smoke_threat: Arc<threat::Covered>,
    /// [smoke] The team's held lanes, told at the commander's ticks while `smoke.cross_lane` is on.
    pub(super) lanes: Arc<[threat::HeldLane]>,
    /// [A391] Its last offer of each job role since it was given ([`threat::LastOffers`]): the class of a role let go.
    pub(super) offers: threat::LastOffers,
}

impl BotDangers {
    pub(super) fn new() -> Self {
        Self {
            threat: Arc::default(),
            sprint_threat: Arc::default(),
            smoke_threat: Arc::default(),
            lanes: Arc::from(Vec::new()),
            offers: threat::LastOffers::default(),
        }
    }

    /// A new life. The team tells them at the commander's ticks, whoever lives.
    pub(super) fn new_life(&mut self) {
        let Self { threat: _, sprint_threat: _, smoke_threat: _, lanes: _, offers: _ } = self;
    }
}

/// This life: its key, where the first one began, when it came in.
pub(super) struct BotLife {
    /// [fix-team 5] Its life's key for the advanced tactics split by lives (`signals::life_key`).
    pub(super) life_key: u64,
    /// Where its first life began: the side is read from it when the map comes after that spawn (a map built
    /// cold, after the countdown's spawns: without a side its first life had no Cut, HoldExit or Crossfire).
    pub(super) first_feet: Option<Vec3>,
    pub(super) entered: Option<u32>,
}

impl BotLife {
    pub(super) fn new() -> Self {
        Self {
            life_key: 0,
            first_feet: None,
            entered: None,
        }
    }

    /// A new life, begun at `feet`.
    pub(super) fn new_life(&mut self, feet: Vec3) {
        let Self {
            // `Bots::fix_life_began` sets it.
            life_key: _,
            first_feet,
            // When it came into the match, not into this life.
            entered: _,
        } = self;
        first_feet.get_or_insert(feet);
    }
}

/// Its hurts and hits as the worlds showed them, and what a fall does to it.
pub(super) struct BotHits {
    /// Its hurts as the last trusted world showed them ([`Bots::hurt`]).
    pub(super) hurt: Hurt,
    /// [Gap 14] Whether its last hits were an enemy's ([`hit_kind::HitKind`]), and the last hit its fight decisions go by
    /// ([`Bots::hit_kind`]): an enemy's with `combat.hit_kind`, else any.
    pub(super) hit_kind: hit_kind::HitKind,
    pub(super) fight_hit_ms: Option<u32>,
    pub(super) fight_hit_source: reflex::HitSource,
    /// [S6] Its fall-damage scale, `max(0, 1 + modifier 30)` of its kit's modifier block (`bot_skills::bot_modifiers`: the
    /// `fall_damage` modifier, `apply_modifier` 0x2D5AE0 at 0x2D82C8, PROVEN `docs/notes/fall_damage.md`); `None` for a bot of
    /// no role (its block not known).
    pub(super) fall_scale: Option<f32>,
    /// [S6] What may stop a lethal fall's hit, as its latest world shows ([`FallSave`]).
    pub(super) fall_save: FallSave,
}

impl BotHits {
    pub(super) fn new() -> Self {
        Self {
            hurt: Hurt::default(),
            hit_kind: hit_kind::HitKind::default(),
            fight_hit_ms: None,
            fight_hit_source: reflex::HitSource::HealthFallback,
            fall_scale: None,
            fall_save: FallSave::Unread,
        }
    }

    /// A new life. The hits are the worlds' word, told by their times; the fall's scale is its gear's.
    pub(super) fn new_life(&mut self) {
        let Self { hurt: _, hit_kind: _, fight_hit_ms: _, fight_hit_source: _, fall_scale: _, fall_save: _ } = self;
    }
}

/// The play it runs, what it means to do for it, and whom it runs it with.
pub(super) struct BotPlaying {
    pub(super) running: Option<Running>,
    pub(super) assignment: Option<Assignment>,
    pub(super) last_ran: Vec<(PlayKind, u32)>,
    /// What it means to do now, for its play (`Bot::set_intent`).
    pub(super) intent: Intent,
    /// The plays the commander has given it, counted (a new assignment, `commander.rs`).
    pub(super) plays_given: u32,
    /// The count of plays given when `intent` was made: the intent is for the play it has now when they agree
    /// (`Bot::intent_is_current`).
    pub(super) intent_for: u32,
    /// [take.on_the_move, take.press_on_meet] The USE presses the drive made for the play's [`Intent::use_on_meet`]
    /// (`drive::press_on_meet`); cleared once the play's intent asks for no such press (`think`).
    pub(super) use_pressed: Option<plays::collect::UsePresses>,
    /// The enemy and the place its Crossfire began on, and when
    /// (`commit.crossfire_point`): the choke after the memory forgot him.
    pub(super) held_choke: Option<(Place, Vec3, u32)>,
    /// The duty it was given ([`Bots::give_duty`](super::Bots::give_duty)).
    pub(super) duty: Option<plays::duty::Duty>,
    /// The mates it walks or sits with on its duty ([`Bots::put_beside`](super::Bots::put_beside)).
    pub(super) beside: Vec<Place>,
    /// Where it was on its round when its man last left the match ([`Bots::recalls`](super::Bots::recalls)).
    pub(super) resumes: Option<plays::round::Resume>,
    /// From when on, by the match's clock, it takes part in a change of guard ([`Bots::expect_relief`](super::Bots::expect_relief)).
    pub(super) relieved_from: Option<u32>,
    pub(super) partner: Option<Place>,
    /// Whether its partner has it for partner too (a pair); a team's odd
    /// bot has a partner one way, for its trades only.
    pub(super) paired: bool,
}

impl BotPlaying {
    pub(super) fn new() -> Self {
        Self {
            running: None,
            assignment: None,
            last_ran: Vec::new(),
            intent: Intent::stay(),
            plays_given: 0,
            intent_for: 0,
            use_pressed: None,
            held_choke: None,
            duty: None,
            beside: Vec::new(),
            resumes: None,
            relieved_from: None,
            partner: None,
            paired: false,
        }
    }

    /// Puts an intent in place, for the play it has now.
    pub(super) fn set_intent(&mut self, intent: Intent) {
        self.intent = intent;
        self.intent_for = self.plays_given;
    }

    /// A new life: no play, and no intent but to stay.
    pub(super) fn new_life(&mut self) {
        let Self {
            running,
            assignment,
            // The plays it ran, by the match's clock.
            last_ran: _,
            // The intent is put in place below, with the count it is for.
            intent: _,
            plays_given: _,
            intent_for: _,
            use_pressed,
            held_choke,
            // Its duty, with whom it has it and the change of guard are his to take who gave them.
            duty: _,
            beside: _,
            // Its man's, who had it before this life.
            resumes: _,
            relieved_from: _,
            // Its partner is the commander's to change.
            partner: _,
            paired: _,
        } = self;
        *running = None;
        *assignment = None;
        *use_pressed = None;
        *held_choke = None;
        self.set_intent(Intent::stay());
    }
}

/// Its route and what ended the last one, the goals with no way, and the zone floors it walks over.
pub(super) struct BotRouting {
    /// The route and the goal it was planned to.
    pub(super) route: Option<(Route, Vec3)>,
    /// When the current route was installed (ms, always tracked for off-route spin backoff).
    pub(super) route_set_ms: u32,
    /// Consecutive immediate `RouteEnd::Off` tracker at a single spot (`drive::OffSpin`).
    pub(super) off_spin: drive::OffSpin,
    /// When the route was put in place, and how the last one ended with its
    /// age in ms (the bench's counts and the jump test's log, `route_end.rs`).
    #[cfg(any(test, feature = "jump-test"))]
    pub(super) route_born: u32,
    #[cfg(any(test, feature = "jump-test"))]
    pub(super) route_end: Option<(RouteEnd, u32)>,
    /// The goal no way was found to, not tried again for a moment, and those its own searches proved no way to or failed to
    /// reach, and until when the plays leave them (`unreachable.rs`).
    pub(super) no_ways: unreachable::NoWayMemory,
    /// [N1] Since when its reckoned body has been in the air on its own (the kept controller's verdict) while a search was due:
    /// none is started then ([`drive::IN_FLIGHT_HOLD_MS`]).
    pub(super) in_flight_since: Option<u32>,
    /// [pull unknown] When its route was cut back before a leg that failed its walk test ahead of the body
    /// ([`path::LegCheck::FailsAhead`]): a plan from the body is due at once, the cut route walked meanwhile; none once a
    /// route is set or ends.
    pub(super) leg_cut: Option<u32>,
    /// Last in-place relayed route leg `(from, to, time)` in `drive/route_rules.rs`: repeated relays on the same leg within
    /// `5_000 ms` are refused so the route cuts/ends and replans around unwalkable geometry.
    pub(super) last_relaid: Option<(Vec3, Vec3, u32)>,
    /// Its route searches dropped since it last noted them.
    pub(super) dropped: path::Dropped,
    /// Its walk over a zone's floors, because it stands on floors the zone refuses (`Tactics::zone_exit`); none off
    /// them. The note of each change is `zone_note`, said once.
    pub(super) zone_walk: Option<ZoneWalk>,
    pub(super) zone_note: Option<String>,
    /// It has gone by any way since it last found one on foot, so it may stand where none leads from (`drive/on_foot.rs`).
    pub(super) strayed: bool,
}

impl BotRouting {
    pub(super) fn new() -> Self {
        Self {
            route: None,
            route_set_ms: 0,
            off_spin: drive::OffSpin::default(),
            #[cfg(any(test, feature = "jump-test"))]
            route_born: 0,
            #[cfg(any(test, feature = "jump-test"))]
            route_end: None,
            no_ways: Default::default(),
            in_flight_since: None,
            leg_cut: None,
            last_relaid: None,
            dropped: path::Dropped::default(),
            zone_walk: None,
            zone_note: None,
            strayed: false,
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self {
            route,
            route_set_ms,
            off_spin,
            // The last route's birth and end, for the bench and the jump test: `Bot::end_route` has ended it.
            #[cfg(any(test, feature = "jump-test"))]
            route_born: _,
            #[cfg(any(test, feature = "jump-test"))]
            route_end: _,
            no_ways,
            in_flight_since,
            leg_cut,
            last_relaid,
            // Counted until they are noted.
            dropped: _,
            zone_walk,
            zone_note,
            strayed,
        } = self;
        *route = None;
        *route_set_ms = 0;
        off_spin.clear();
        // [bot traps] A new life stands elsewhere: its goals are tried again.
        no_ways.forget_no_ways();
        *in_flight_since = None;
        *leg_cut = None;
        *last_relaid = None;
        // A death on zone floors ends the walk over them without a note of a way out.
        *zone_walk = None;
        *zone_note = None;
        *strayed = false;
    }
}

/// Its own reckoned body, set before each drive.
pub(super) struct BotReckoning {
    /// [take.world_stand] The feet the latest world put its body at, and that world's time (alive; `body::Fix`), set before
    /// each think: a take presses at a stand only where the world, not only the reckoning, has the body.
    pub(super) world_feet: Option<(Vec3, u32)>,
    /// [A318] The body track's [`body::BodyTrack::held_short_since_fix`] this tick (set before the drive), for the hop.
    pub(super) held_short_m: f32,
    /// [A386] The body's own walk cap this tick (set before the drive, from the reckoning's speed level), for the sprint jump's
    /// speed test ([`motor::WalkCap`]).
    pub(super) walk_cap: motor::WalkCap,
    /// [A386] Whether the reckoned body is on the ground or in a jump or a fall this tick (set before the drive), for the let-go
    /// after a reckoned landing ([`motor::Footing`]).
    pub(super) footing: motor::Footing,
    /// [jump start] The bot's reckoned feet at its last ticks (time, feet), newest first: a route press's start speed for the log.
    pub(super) reckoned_recent: [Option<(u32, Vec3)>; 3],
    /// [held watch] Its reckoning's held ticks in a row up to the last decided one (`body::BodyTrack::held_run`), as think read
    /// them for this tick.
    pub(super) held_run: body::HeldRun,
    /// [A388 step 2b] Its own reckoned body's kept controller at its last decided tick ([`body::Estimate::kept`]), which the lip
    /// guard's forecast starts from; set before each drive.
    pub(super) reckoned_kept: Option<body::KeptBody>,
    /// [press forecast] Its own reckoned body before this tick's decision and its speed level ([`body::BodyTrack::level`]): what
    /// the motor's forecast presses fly from (`motor::PressFlyer`).
    pub(super) reckoned: Option<(body::Estimate, f32)>,
    /// [F42] Its own reckoned body's crouch selector state at its last decided tick ([`body::Creep`]), for the steady creep
    /// ([`drive::steady_creep`]); set before each drive.
    pub(super) reckoned_creep: body::Creep,
    /// [fix-lip] The reckoning's error measured at its last worlds: the lip guard's margin ([`body::MeasuredError`]).
    pub(super) reckon_error: body::MeasuredError,
}

impl BotReckoning {
    pub(super) fn new() -> Self {
        Self {
            world_feet: None,
            held_short_m: 0.0,
            walk_cap: motor::WalkCap::default(),
            footing: motor::Footing::default(),
            reckoned_recent: [None; 3],
            held_run: body::HeldRun::default(),
            reckoned_kept: None,
            reckoned: None,
            reckoned_creep: body::Creep::Unknown,
            reckon_error: body::MeasuredError::default(),
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self {
            // Set before each think.
            world_feet: _,
            // Set before each drive.
            held_short_m: _,
            walk_cap: _,
            footing: _,
            reckoned_recent,
            held_run,
            // Set before each drive.
            reckoned_kept: _,
            reckoned: _,
            reckoned_creep: _,
            // `Bots::fix_drift_seen` starts it again.
            reckon_error: _,
        } = self;
        *reckoned_recent = [None; 3];
        *held_run = body::HeldRun::default();
    }
}

/// The jump under way: the key held, the riser, the carry, the flight and its watch.
pub(super) struct BotJumping {
    /// [fix-lip] A route jump's flight, which the lip guard leaves until the body is on the ground ([`drive::JumpAir`]).
    pub(super) jump_air: drive::JumpAir,
    /// Ticks left of a jump held with the trigger let go ([`JUMP_HOLD_MS`]),
    /// and the last tick the trigger was down.
    pub(super) jump_hold: u32,
    /// [F3] The jump held is a press from a crouch: the crouch key stays up while it is held.
    pub(super) jump_crouch: bool,
    /// [fix-move S284] The riser it sprints into at the face, and since when ([`drive::RiserFace`]); none away from one.
    pub(super) riser_face: Option<drive::RiserFace>,
    /// [2d] The route jump carried through its clip ([`jump_carry`], `feel.carry_jumps`).
    pub(super) carry: jump_carry::JumpCarry,
    /// The last jump, until what followed it is traced.
    pub(super) jump_watch: Option<JumpWatch>,
    /// [S7] The crouched climb under way, for its log line ([`drive::crouch_climb_watch`]): (take-off, top, crouched at).
    pub(super) crouch_climb: Option<(Vec3, Vec3, u32)>,
}

impl BotJumping {
    pub(super) fn new() -> Self {
        Self {
            jump_air: drive::JumpAir::default(),
            jump_hold: 0,
            jump_crouch: false,
            riser_face: None,
            carry: jump_carry::JumpCarry::Free,
            jump_watch: None,
            crouch_climb: None,
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self {
            jump_air,
            jump_hold,
            jump_crouch,
            riser_face,
            carry,
            // `Bot::jump_followed` has traced it and taken it.
            jump_watch: _,
            crouch_climb,
        } = self;
        *jump_air = drive::JumpAir::default();
        *jump_hold = 0;
        *jump_crouch = false;
        *riser_face = None;
        *carry = jump_carry::JumpCarry::Free;
        *crouch_climb = None;
    }
}

/// One of its kits: what it fires and pays in stamina while it wears it, and what the kit has left.
#[derive(Clone, Copy)]
pub(super) struct KitArms {
    pub(super) arms: &'static guns::Arms,
    /// The rounds of weapon 1's ammo it has left for the match (its storage, `guns::Arms::reserve`): a spawn fills a life's
    /// rounds from it, and only the rounds fired are gone.
    pub(super) left: u32,
    /// The profile's stacks those rounds are (`guns::Arms::ammo_stacks`): kits of the same stacks spend one reserve. `None`: it
    /// is this kit's alone, whatever the others fire.
    pub(super) stacks: Option<[Option<u16>; 2]>,
    /// The stamina rates of a life in it.
    pub(super) rates: stamina::Rates,
}

impl KitArms {
    /// Kit `number` of a profile as the match issued it, whole.
    pub(super) fn issued(profile: &MatchProfile, number: usize) -> Result<Self, guns::ArmError> {
        let arms = guns::Arms::issued(profile, number)?;
        Ok(Self {
            arms,
            left: arms.reserve,
            stacks: Some(guns::Arms::ammo_stacks(profile, number)),
            rates: stamina::Rates::issued(&profile.items, &profile.kits[number]),
        })
    }

    /// Whether the rounds fired in one of the two are gone from the other too.
    pub(super) fn shares_rounds(&self, other: &Self) -> bool {
        self.stacks.is_some() && self.stacks == other.stacks
    }
}

/// Arms Race: its kit with the gun of each rung of the match's ladder, and the rung whose gun it has.
pub(super) struct LadderArms {
    /// By [`RungGun::index`]; the first is its kit as issued.
    guns: [KitArms; GUNS],
    held: RungGun,
}

impl LadderArms {
    /// Kit `kit` of `profile`, armed by a match of `ladder`, on each rung. The first gun is the one a life begins with.
    pub(super) fn issued(profile: &MatchProfile, kit: usize, ladder: &Ladder) -> Result<Self, guns::ArmError> {
        let on = |gun| {
            let held = guns::on_rung(profile, kit, &ladder.gun(gun)).ok_or(guns::ArmError::NoKit)?;
            KitArms::issued(&held, kit)
        };
        let mut guns = [on(RungGun::FIRST)?; GUNS];
        for (gun, _) in ladder.guns().skip(1) {
            guns[gun.index()] = on(gun)?;
        }
        Ok(Self { guns, held: RungGun::FIRST })
    }

    /// The rung whose gun it has.
    pub(super) fn held(&self) -> RungGun {
        self.held
    }

    /// It has the gun of rung `gun` now: its kit with that gun.
    pub(super) fn hold(&mut self, gun: RungGun) -> KitArms {
        self.held = gun;
        self.guns[gun.index()]
    }
}

/// How a bot comes to another kit for its next life ([`Bot::pick_kit`](super::Bot::pick_kit)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum NextKit {
    /// When the one it has is spent: the fullest of the others.
    WhenSpent,
    /// By a draw in every life, kit `n` with `shares[n]`: the match deals everyone the same kits ([`Bots::with_twist`](super::Bots::with_twist)).
    /// `drawn`: this life's draw is made.
    Drawn { shares: [f32; MAX_KITS], drawn: bool },
}

/// Its kits, the one in hand and the next.
pub(super) struct BotGear {
    /// Its kits by the world's number, the profile's (a world's `current_index`, a kit choice's value). `None`: the match does
    /// not load it; every one for a bot of no role.
    pub(super) kits: [Option<KitArms>; MAX_KITS],
    /// Arms Race's rungs ([`Bot::hold_rung`]); `None` in a match with no ladder.
    pub(super) ladder: Option<LadderArms>,
    /// [faster hands] Its kits' technical skills (modifier 47 of its tier's skills, the same in every kit; none for a bot
    /// of no role).
    pub(super) technical: technical_skills::Skills,
    /// The rounds this life started with (what its kit's storage gave).
    pub(super) life_carried: u32,
    /// [Gap 15] [measure] Lives put in the world's kit in use, not the one it counted on ([`Bot::wear`]).
    pub(super) worn_kit_moves: u32,
    /// [A241] Whether the client sways its aimed automatic shots ([`Bots::with_client_sway`]); told to the reflex each tick.
    pub(super) client_sway: recoil::ClientSway,
    /// The kit of this life, and the one it picked for its next (a kit
    /// choice, 0xF3, takes effect at the spawn).
    pub(super) kit: usize,
    pub(super) kit_chosen: usize,
    pub(super) next_kit: NextKit,
    /// The resupply holds it finished this match (`Intent::resupplied`).
    pub(super) resupplies: u32,
}

impl BotGear {
    pub(super) fn new(kits: [Option<KitArms>; MAX_KITS], life_carried: u32) -> Self {
        Self {
            kits,
            ladder: None,
            technical: technical_skills::Skills::default(),
            life_carried,
            worn_kit_moves: 0,
            client_sway: recoil::ClientSway::Absent,
            kit: 0,
            kit_chosen: 0,
            next_kit: NextKit::WhenSpent,
            resupplies: 0,
        }
    }

    /// The kit in hand; `None` for a bot of no role.
    pub(super) fn worn(&self) -> Option<&KitArms> {
        self.kits.get(self.kit)?.as_ref()
    }

    /// The stamina rates of the life in the kit in hand; the light kit's for a bot with no kit (one of no role).
    pub(super) fn rates(&self) -> stamina::Rates {
        self.worn().map_or(stamina::Rates::LIGHT, |kit| kit.rates)
    }

    /// A new life, after one that left `left` rounds of the kit in hand for the match ([`Bot::kit_left`]).
    ///
    /// The kit it spawned in keeps its storage less what it fired; the kit it picked fills this life from its own (0x2FCB70:
    /// the slot's rounds, at most what the storage has).
    pub(super) fn new_life(&mut self, left: u32) {
        let Self {
            kits,
            // A life begins with the gun of the rung it is on.
            ladder: _,
            // Its tier's skills.
            technical: _,
            life_carried,
            worn_kit_moves: _,
            // The match's setting.
            client_sway: _,
            kit,
            // The kit it picked stays picked until it picks another.
            kit_chosen,
            next_kit,
            resupplies: _,
        } = self;
        if let NextKit::Drawn { drawn, .. } = next_kit {
            *drawn = false;
        }
        // A bot of no role keeps the rounds it was made with.
        let Some(over) = kits[*kit] else { return };
        for (number, each) in kits.iter_mut().enumerate() {
            if let Some(each) = each
                && (number == *kit || each.shares_rounds(&over))
            {
                each.left = left;
            }
        }
        if let Some(next) = kits[*kit_chosen] {
            *kit = *kit_chosen;
            *life_carried = next.left.min(next.arms.primary.1);
        }
    }
}

/// What it counts over the match, for the report.
pub(super) struct BotMeasured {
    /// Its target sights that ended, for the match-end log line.
    pub(super) sight_counts: polls::SightCounts,
    /// [measure] What its hearing did over the match (A122).
    pub(super) heard: sense::HeardCounts,
    /// Its drift over the match for the match-end table (A294, `nav_drift.rs`): written, never read back.
    pub(super) drift: nav_drift::Tally,
    /// [patch 143] [measure] Its keep-off from enemy carriers' strikes this match, and whether the last tick kept off.
    pub(super) carrier_keep: carrier_strike::KeepCounts,
    /// [measure] The strikes it pressed the key for (`drive/strike.rs`).
    pub(super) swings: carrier_strike::Swings,
    /// Rolls for a grenade refused because its kit held no frag (`CombatTuning::grenade_kit_cap`), the lives before this one's
    /// reflex (which counts its own).
    pub(super) frag_rolls_refused: u32,
    /// [A277] [measure] Reloads at an emptying shot's clip end (`CombatTuning::empty_reload`), the lives before this one's
    /// reflex (which counts its own).
    pub(super) empty_reloads: reflex::EmptyReloads,
    /// [Gap 3] [measure] What the worlds did to its gun ledger, the lives before this one's ([`Bot::gun_reads`]).
    pub(super) gun_reads: guns::GunReads,
    /// [G624] [measure] Its grenade logic's counts, the lives before this one's ([`Bot::grenade_stats`]).
    pub(super) grenade_stats: reflex::GrenadeStats,
    /// [measure] [A241] Its trigger ticks with the aim sway taken back and the degrees taken back, the lives before this one's
    /// reflex (which counts its own).
    pub(super) sway_taken: (u32, f32),
    /// [measure] [range-fire] Its bursts begun, the lives before this one's ([`Bot::burst_stats`]).
    pub(super) burst_stats: reflex::BurstStats,
    /// The frags its lives carried and threw (the lives over; the present life's throws are the reflex's).
    pub(super) frag_lives: live_grenades::FragLives,
}

impl BotMeasured {
    pub(super) fn new() -> Self {
        Self {
            sight_counts: Default::default(),
            heard: sense::HeardCounts::default(),
            drift: nav_drift::Tally::default(),
            carrier_keep: carrier_strike::KeepCounts::default(),
            swings: carrier_strike::Swings::default(),
            frag_rolls_refused: 0,
            empty_reloads: reflex::EmptyReloads::default(),
            gun_reads: guns::GunReads::default(),
            grenade_stats: reflex::GrenadeStats::default(),
            sway_taken: (0, 0.0),
            burst_stats: reflex::BurstStats::default(),
            frag_lives: live_grenades::FragLives::default(),
        }
    }

    /// The counts of a life's reflex go to the match's, before another reflex takes its place (a new life's, or its first
    /// gear's: `Bot::arm_issued`).
    pub(super) fn new_life(&mut self, over: &Reflex) {
        let Self {
            sight_counts: _,
            heard: _,
            // `Bots::fix_drift_seen` tells it of the new life.
            drift: _,
            carrier_keep: _,
            swings: _,
            frag_rolls_refused,
            empty_reloads,
            gun_reads,
            grenade_stats,
            sway_taken,
            burst_stats,
            // The frags the new life carries: `Bots::fix_life_began`.
            frag_lives,
        } = self;
        *frag_rolls_refused += over.refused_no_frag();
        *empty_reloads += over.empty_reloads();
        *gun_reads += over.gun_reads();
        grenade_stats.add(&over.grenade_stats());
        sway_taken.0 += over.sway_taken().0;
        sway_taken.1 += over.sway_taken().1;
        burst_stats.add(&over.burst_stats());
        frag_lives.thrown += u32::from(over.grenades_thrown());
    }
}

/// Its log and trace lines.
pub(super) struct BotLogs {
    /// Its falls and route jumps for the log (A285, `nav_log.rs`): written, never read back.
    pub(super) nav_log: nav_log::NavLog,
    /// Whether the match traces, and the trace lines made while driving
    /// (written at the bot's ticks).
    pub(super) tracing: bool,
    pub(super) traced: Vec<serde_json::Value>,
    pub(super) last_trace: u32,
}

impl BotLogs {
    pub(super) fn new() -> Self {
        Self {
            nav_log: nav_log::NavLog::default(),
            tracing: false,
            traced: Vec::new(),
            last_trace: 0,
        }
    }

    /// A new life. The log is the match's.
    pub(super) fn new_life(&mut self) {
        let Self { nav_log: _, tracing: _, traced: _, last_trace: _ } = self;
    }
}

/// When it thinks next, and what it waits for.
pub(super) struct BotClocks {
    /// Since when it stands for want of a world (`UnstickTuning::blind_stop_ms`); none: it walks as it will.
    pub(super) blind_since: Option<u32>,
    /// Standing still until, after giving a spot up.
    pub(super) pause_until: u32,
    pub(super) next_think: u32,
}

impl BotClocks {
    pub(super) fn new() -> Self {
        Self {
            blind_since: None,
            pause_until: 0,
            next_think: 0,
        }
    }

    /// A new life.
    pub(super) fn new_life(&mut self) {
        let Self {
            blind_since,
            pause_until,
            // It thinks at its turn, whatever its lives.
            next_think: _,
        } = self;
        *blind_since = None;
        *pause_until = 0;
    }
}
