//! The plays (`player_bots_behaviour.md` §3) and how they are chosen and
//! run (`player_bots_research.md` B1 points 3-4, B3 rules against
//! spaghetti, B4 "plays as data and functions").
//!
//! - One file per play, each with the same parts: its numbers ([`num`]:
//!   the tunable ones with their defaults), `tuning()` (its rank band and default
//!   considerations), `candidates()` (scoring each target it could take),
//!   `State`, `start()` and `step()` (a small state machine) and its tests.
//! - [`PlayKind`] keys the tuning, the logs and the tests; [`Running`]
//!   holds the running play's state. The list of the plays (`plays!`) writes
//!   both and the dispatch, and a row with a part missing is a compile error.
//! - [`Play`] holds the facts that depend on the kind alone; each play
//!   writes its own (`PLAY`).
//! - A play reads the match only through [`Ctx`] and never another play's
//!   state; what plays share goes through the team's knowledge or the
//!   commander. A step returns a [`Step`] with a reason; it never sets the
//!   bot's play itself.
//! - What a play wants of the body is an [`Intent`]: where to go, how
//!   fast, crouched or not, where to look, which keys to press. The combat
//!   reflex (`reflex.rs`) may override the look and the trigger.
//!
//! What is not a play: punishing a reload (5), turning to a sound (6),
//! breaking sight (7), the weapon matchup (11), spotting (19) and the
//! grenade before a peek (20) are the reflex's; personalities (14) are
//! tuning presets; self-balancing (23) is `signals::Skill`; answering a
//! theft and the event reactions (§4) raise the rank of the matching play
//! through the considerations and the commander.

mod along_the_way;
mod ambush;
mod approach;
mod at_stay;
mod breach;
mod bring;
mod buddy;
pub(super) mod capture;
pub(super) mod carry;
pub(super) mod clear_first;
pub(super) mod collect;
pub(super) mod contest;
pub(super) mod cover_human;
mod cover_spot;
pub(super) mod crossfire;
pub(super) mod cut;
pub(super) mod duty;
mod escort;
mod evade;
pub(super) mod flank;
pub(super) mod follow;
pub(super) mod goals;
pub(super) mod grab;
mod ground;
pub(super) mod guard_lead;
pub(super) mod heal;
pub(super) mod hold_exit;
mod hunt;
pub(super) mod intercept;
mod late_denial;
pub(super) mod lead;
mod left_behind;
pub(super) mod look_into;
pub(super) mod memo;
pub(super) mod memory;
pub(super) mod num;
pub(super) mod objective_way;
pub(super) mod pair_up;
pub(super) mod press;
pub(super) mod prowl;
pub(super) mod raid;
pub(super) mod resupply;
pub(super) mod retreat;
pub(super) mod roam;
pub(super) mod round;
mod search_area;
pub(super) mod sentry;
mod shelter;
mod sneak;
mod station;
pub(super) mod strike;
mod trade;
mod trap_spot;
pub(super) mod ways_home;
pub(super) mod zone_take;

use std::borrow::Cow;

use mapdata::Vec3;
pub(super) use num::Num;
use serde::{Deserialize, Serialize};

use super::curve::{self, Explain, Input, Score};
use super::fairness;
use super::know::{Memory, Source, TeamKnowledge, Track};
use super::reflex::WeaponKind;
use super::rng::Rng;
use super::pools::Pools;
use super::side::{Has, Side};
use super::signals::{MatchSignals, Mods, TacticsSkill};
use super::stock::Pantry;
use super::tactics::Tactics;
use super::tuning::{Personality, PlayTuning, Tuning};
use super::view::{ContainerView, MatchView, Place, PlaceView, SoundKind};

/// The rank bands, highest first: a candidate of a higher band beats any
/// of a lower one (research B1 point 3); the commander counts an
/// objective its curves all but rule out as roam (`team::Bands`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Rank {
    Roam,
    Fight,
    Objective,
    Alarm,
    /// Who cannot answer a fight gets out of it, whatever else calls him.
    Protect,
}

/// Writes what has one part for each play from the list of the plays below: [`PlayKind`] and `PlayKind::ALL`, [`Running`] and its
/// kind, [`PLAYS`], and the calls of each play's `candidates`, `start` and `step`.
///
/// A row is the kind's doc, the kind and the play's module. `slot` after the module: its `start` takes the assignment's slot too.
macro_rules! plays {
    ($($(#[$doc:meta])* $Kind:ident($module:ident $(, $slot:ident)?),)+) => {
        /// The plays.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub(crate) enum PlayKind {
            $($(#[$doc])* $Kind,)+
        }

        impl PlayKind {
            /// Every kind, in the enum's order.
            pub(super) const ALL: [Self; [$(stringify!($Kind)),+].len()] = [$(Self::$Kind),+];
        }

        /// The plays' facts, by kind (`PlayKind::play`).
        static PLAYS: [Play; PlayKind::ALL.len()] = [$($module::PLAY),+];

        // A row whose module is another play's does not compile.
        $(const _: () = assert!(matches!($module::PLAY.kind, PlayKind::$Kind));)+

        /// The running play's state.
        #[derive(Clone, Debug, PartialEq)]
        pub(super) enum Running {
            $($Kind($module::State),)+
        }

        impl Running {
            pub(super) fn kind(&self) -> PlayKind {
                match self {
                    $(Self::$Kind(_) => PlayKind::$Kind,)+
                }
            }
        }

        /// Each play's own candidates, in the list's order: of the plays whose needs the bot's side has ([`Play::needs`]).
        fn own_candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
            let has = cx.me.side.has();
            $(if $module::PLAY.needs <= has {
                $module::candidates(cx, out);
            })+
        }

        /// A play's start. `slot` is the assignment's: a play whose rules depend on
        /// the role it was given (the container holder against an end-game guard)
        /// reads it, not the state of the match at the start.
        pub(super) fn start(
            kind: PlayKind,
            target: TargetRef,
            slot: Option<SlotKey>,
            cx: &Ctx,
            rng: &mut Rng,
        ) -> Running {
            match kind {
                $(PlayKind::$Kind => Running::$Kind(plays!(@start $module $($slot)? (target, slot, cx, rng))),)+
            }
        }

        /// A step of the running play.
        pub(super) fn step(running: &mut Running, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
            match running {
                $(Running::$Kind(s) => $module::step(s, target, cx, rng),)+
            }
        }
    };
    (@start $module:ident ($target:expr, $slot:expr, $cx:expr, $rng:expr)) => {
        $module::start($target, $cx, $rng)
    };
    (@start $module:ident slot ($target:expr, $slot:expr, $cx:expr, $rng:expr)) => {
        $module::start($target, $slot, $cx, $rng)
    };
}

// The order is behaviour: the kind is a `BTreeMap` key, and the candidates are scored in it. A new play goes at the end.
plays! {
    /// Play 17: go forward by the ways humans go; the default.
    Roam(roam),
    /// Pick up a battery lying about and bring it home (the battery
    /// modes' point; §4 "our carrier killed").
    Collect(collect),
    /// Play 1.
    Ambush(ambush),
    /// Play 2, and the answer to a theft (§4).
    Intercept(intercept),
    /// Play 3.
    Escort(escort),
    /// Play 4.
    Sneak(sneak),
    /// Play 8: an enemy holding an angle is flanked.
    Flank(flank),
    /// Play 9.
    Crossfire(crossfire),
    /// Play 10: a wounded bot falls back to resupply.
    Retreat(retreat),
    /// Play 12.
    CoverHuman(cover_human),
    /// Play 13: never alone against the top player.
    PairUp(pair_up),
    /// Play 15.
    HoldExit(hold_exit),
    /// Play 16.
    LateDenial(late_denial),
    /// Play 18.
    GuardLead(guard_lead, slot),
    /// Play 21: a partner's death is traded on the spot.
    Trade(trade),
    /// Play 22.
    Heal(heal),
    /// Team Deathmatch's endgame: the enemy cannot respawn; hunt the last
    /// of them.
    Hunt(hunt),
    /// Timed batteries: by a station when its battery comes.
    Station(station),
    /// Play 24: take a battery out of the enemy's container and bring it
    /// home, while their container is weakly held.
    Raid(raid),
    /// Play 25: the follower of a bot pair keeps with its leader.
    Buddy(buddy),
    /// Play 26: hold a side angle on the enemy's best way where it comes
    /// into our half.
    Cut(cut),
    /// Play 27: hold USE on the team's resupply box when short of rounds.
    Resupply(resupply),
    /// A crosser of a Breach on a held spot (`threat.breach`, design-p1c §1): gather out of his lanes, go on one tick, hold.
    Breach(breach),
    /// [A324] The camper trap job's bot (`traps.camper_job`): to the way in of a place an enemy holds, crouched where that hides
    /// it, and stays there crouched while it puts a trap down.
    TrapSpot(trap_spot),
    /// Research: capture a unit, neutralise an enemy's or restore one of ours, from a stand inside it or covering from a
    /// watch spot (by its slot).
    Capture(capture, slot),
    /// Research: answer an attack on one of our units, from a watch spot over it, stepping inside as its timer runs out.
    Contest(contest),
    /// Take the mode's artefact where it lies (Catch the Artifact, Artifact Hunt).
    Grab(grab),
    /// Catch the Artifact: carry the artefact and stay alive.
    Evade(evade),
    /// Arms Race's last rung: close on an enemy unseen and strike him with the battery.
    Strike(strike),
    /// Every player alone: look for a fight, all match long (Hunt is Team Deathmatch's endgame).
    Prowl(prowl),
    /// Artifact Hunt: carry the artefact home and put it into the base.
    Bring(bring),
    /// Stand at the post it was given and look about from it.
    Sentry(sentry),
    /// Stop for something he has noticed: face it, go there, look round, search the ground.
    LookInto(look_into),
    /// Go the round it was given at a calm pace, with a while at each stop.
    Round(round),
    /// Go with the players, in the steps of the nearest.
    Follow(follow),
    /// Go the way it was given before the players.
    Lead(lead),
    /// Go to a thing of the mission, take it up and bring it where it is to be.
    Carry(carry),
    /// With full hands, get out of the fire and stay until it is quiet.
    Shelter(shelter),
}

/// A play's row: what depends on its kind alone. Each play writes its own (`PLAY`, after its `tuning()`) and answers every field.
struct Play {
    kind: PlayKind,
    /// The personality family whose weight the play's `Personality`
    /// consideration reads.
    family: Family,
    /// A play whose point is a fight: to wait for an enemy, go at one or
    /// stand by a teammate against one. A dry bot (nothing to fire) takes
    /// none of them; it still collects, carries, escorts, raids, stations
    /// and roams (match 0x5402a730: 4 of the human's 19 kills were of dry
    /// bots).
    seeks_fight: bool,
    /// A play that holds an angle (a lane, an exit, a cut, an ambush, a container), which it keeps when a mate
    /// fights with `answer = nearest_mover`: the v2 bench's covers took ~28 % of the ON team's bot-time and its Crossfire and HoldExit
    /// kills of the hunter fell 69 -> 39 and 34 -> 27 (trace 72149578, 64 pairs). A Trade on a mate (a cover running) is no hold.
    holds_angle: bool,
    /// [posts apart] A position play: each of its walkers takes its own spot round a point (Crossfire's choke, HoldExit's exit,
    /// Cut's cut point) and waits there. Fable task D §3.4 (bench v73 A): their pairs are 38 % of the co-arrivals and come in 45 deg
    /// or more apart 24 % of the time; Crossfire's own `apart_deg` read only Crossfire's halves on the same choke, HoldExit and Cut
    /// none. One that is quiet may leave its post for a mate's fight (`group::idle_hold_can_pivot`).
    takes_post: bool,
    /// A play that keeps the bot alive (no `team::Commit` holds it back): healing,
    /// and a retreat.
    keeps_alive: bool,
    /// An attack on the enemy's container: what a team behind on points
    /// needs to win points back (the batteries home are taken only so).
    attacks_container: bool,
    /// What a side must have for its bots to be offered it ([`own_candidates`]).
    needs: Has,
    /// Its default tuning: the rank band and the considerations.
    tuning: fn() -> PlayTuning,
    /// Its numbers and their defaults.
    numbers: &'static [Num],
}

impl PlayKind {
    /// The play's row.
    fn play(self) -> &'static Play {
        &PLAYS[self as usize]
    }

    /// [`Play::family`].
    fn family(self) -> Family {
        self.play().family
    }

    /// [`Play::seeks_fight`].
    fn seeks_fight(self) -> bool {
        self.play().seeks_fight
    }

    /// [`Play::holds_angle`].
    pub(super) fn holds_angle(self) -> bool {
        self.play().holds_angle
    }

    /// [`Play::takes_post`].
    pub(super) fn takes_post(self) -> bool {
        self.play().takes_post
    }

    /// [`Play::keeps_alive`].
    pub(super) fn keeps_alive(self) -> bool {
        self.play().keeps_alive
    }

    /// [`Play::attacks_container`].
    pub(super) fn attacks_container(self) -> bool {
        self.play().attacks_container
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Family {
    Hold,
    Push,
    Sneak,
    Support,
    None,
}

/// What a play is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TargetRef {
    None,
    Point(Vec3),
    Place(Place),
    Battery(usize),
    Container(u8),
    /// An exit of the enemy base, by index (`Tactics::exits`).
    Exit(usize),
    /// A battery spawner's spot, by index (`MapData::battery_spawners`):
    /// looked at for a battery, with the battery cheat off.
    Spawner(usize),
    /// A held threat spot of the team, by its number (`threat::Spot::id`):
    /// the job's plays (K2) follow the spot as its place moves with his
    /// kills.
    ThreatSpot(u32),
    /// Research: a unit, by its index in the config (`MapMode::research`, the HUD's order).
    Unit(u8),
}

/// A play's claim that only one bot of a team may hold (research B1
/// "smart objects": "never two bots on one ambush" is slot ownership).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct SlotKey {
    pub(super) kind: PlayKind,
    pub(super) key: u32,
}

/// A play a bot could take, scored.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Candidate {
    pub(super) kind: PlayKind,
    pub(super) target: TargetRef,
    pub(super) rank: Rank,
    pub(super) score: Score,
    pub(super) why: Explain,
    pub(super) slot: Option<SlotKey>,
}

/// How fast a body goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pace {
    Walk,
    /// Sprint where the way allows.
    Run,
    /// Sprint where the way allows and no known danger lies ahead on the path: the bot's own gate (`pace.rs`, `pace.calm_sprint`)
    /// walks it for one, as `Ctx::pace_toward` did for the play. The plays that run on purpose (a chase, a retreat) hand `Run`.
    Cruise,
    /// `Cruise`, to a destination: with `pace.goal_clause` the gate also walks the last `pace.goal_walk_m` metres to it when a known danger is within the ring of
    /// the destination, as the plays' own rule did (a battery's stand, a cut point, a hold spot). A play that goes by a waypoint hands `Cruise`.
    Arrive,
    /// As a man who expects nothing: straight ahead alone, with slow turns (`drive/calm.rs`). Whom the match does not call calm
    /// ([`super::body::BodyTrack::tell_calm`]) walks.
    Calm(Then),
    /// Crouched.
    Sneak,
    /// Out of somewhere first (a grenade's blast, a damage zone's floor): the sprint wherever the way allows, on a short route and with
    /// no wait to face it (`motor::Gait::Escape`), and what of the reflex's wish slows the legs is let go by the reason
    /// ([`super::drive`], `escape_legs`).
    Escape(EscapeWhy),
}

/// What a man who walks calmly does once he is where he goes: he has to know it some steps before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Then {
    Stands,
    GoesOn,
}

/// Why a body is escaping ([`Pace::Escape`]): the reason decides what the reflex keeps while the legs run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EscapeWhy {
    /// Out of a grenade's blast.
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests make it now: its switch is gone"))]
    Grenade,
    /// Off a floor a damage zone hurts.
    Zone,
}

/// How far above the point of a [`Look::At`] or a [`Look::Watch`] the view goes, metres.
pub(super) const LOOK_OVER_M: f32 = 1.0;

/// Where a body looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Look {
    /// The way it goes.
    Path,
    /// At a point (a pickup point held, a door watched), moving or not:
    /// the view goes [`LOOK_OVER_M`] above it, at a body's height. On a walk it is a glance off the course ([`super::view_schedule`]).
    At(Vec3),
    /// The same at a place where it expects a man: the view stays on it on a walk too, as a person comes at a corner where he knows
    /// somebody sits.
    Watch(Vec3),
    /// At the point itself: an object to use, which the use's ray from the
    /// eye must hit (`base_player::detect_usable_object`, 2 m, PROVEN), as
    /// a battery lying on the floor.
    Use(Vec3),
    /// About, as a body standing guard.
    Around,
}

/// A play's use look ([`Look::Use`]) this near the eye wins over the
/// reflex's aim (`drive::Gates::using`): the client's use reaches 2 m from the eye
/// (`base_player::detect_usable_object`, PROVEN), and the half metre more
/// turns the view while the bot walks in.
pub(super) const USE_LOOK_M: f32 = 2.5;

impl Look {
    /// At a container's use box, from its use point (`Container::use_point`,
    /// the box's middle less a metre): a put-in or a steal.
    fn use_box(at: Vec3) -> Self {
        Self::Use(at + Vec3::new(0.0, 1.0, 0.0))
    }
}

/// Where a body goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Go {
    Stay,
    To { at: Vec3, within_m: f32 },
}

/// [Research, design 5.2] The unit a capturer is leashed to while its ring runs: its reflex's cover and legs keep it on the
/// unit's stands (`reflex::Leashed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Leash {
    /// The unit's index in the config (`TargetRef::Unit`'s).
    pub(super) unit: u8,
}

/// What lies there to be used by a view that meets it ([`Intent::use_on_meet`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum UseOn {
    /// A battery at this position: its box, by the use ray (`collect::view_ray_meets_at`).
    Battery(Vec3),
    /// What the mode's artefact is taken or brought home by: by the mode's own rule, from `margin_m` beside the eye too
    /// ([`press::PressFor::done_within`]). The press does it, and one more could pick up a gun that lies there: the drive presses again only
    /// after a while (`drive::PRESS_AGAIN_MS`), for a press may be lost.
    Press { press: press::PressFor, margin_m: f32 },
}

/// What a play wants of the body until its next step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Intent {
    pub(super) go: Go,
    pub(super) pace: Pace,
    pub(super) crouch: bool,
    pub(super) look: Look,
    /// Keys pressed for one tick, then let go (use, drop, spot, quick use).
    pub(super) press: u32,
    /// Keys held while the intent lasts (a grenade until it is thrown).
    pub(super) hold: u32,
    /// Whether the reflex may fire (a carrier cannot; a sneak holds fire
    /// till seen).
    pub(super) fire: bool,
    /// The play let go of its battery (`collect`'s `LetGo`): the reflex
    /// may fire though the view, up to 2 s late, still shows it carried.
    pub(super) let_go: bool,
    /// The goal is in the enemy base (their container): their spawn area
    /// is open to the route (`Tactics::allowed`).
    pub(super) objective: bool,
    /// The goal is a step or two off in a line the play vouches for (a
    /// take's stand round a battery, a step back out of a nook): walked to
    /// by keys each tick, no route (`Motor::step_to`).
    pub(super) straight: bool,
    /// With `straight`: the way goes down off the edge the bot stands at, which the play vouches for (`Tactics::drop_free_step`): the
    /// lip guard lets its keys be.
    pub(super) off_edge: bool,
    /// Standing or stepping on a zone's floor is the play's own choice (a
    /// battery's crossing, `collect`, which weighs the damage): no way out
    /// of the zone is walked for it while it has no goal.
    pub(super) zone_ok: bool,
    /// [objective way] The goal is a waypoint of a way drawn already, from the humans' routes (`objective_way::Via`) or for a calm man
    /// (`round`): the leg is walked by the plain search, with no second lane drawn on top of it (`lane_room`), as Roam's are.
    pub(super) way_drawn: bool,
    /// How far he has to go in all, metres, for a play whose `go` names only the next step of a longer way.
    pub(super) whole_way_m: Option<f32>,
    /// A take's stand this step gave up at (`collect`): the bot keeps it,
    /// so its next take of that battery stands elsewhere.
    pub(super) failed_stand: Option<collect::FailedStand>,
    /// The resupply zone at this index of `MapData::zones` finished its
    /// top-up this step (`resupply`): the bot's kit gives the rounds to its
    /// stack.
    pub(super) resupplied: Option<usize>,
    /// How near an exact spot (a goal within 0) the walk goes on to, metres: `None` ends it where every walk ends
    /// ([`Feel::arrive_m`]). The jump test's walk to a start asks for a body within 0.3 m of it.
    pub(super) exact_arrive_m: Option<f32>,
    /// [take.on_the_move, take.press_on_meet] What to press USE at on every tick the view ray meets it, the key let go on the tick
    /// after each press (`drive::press_on_meet`, tested each tick only while this is set): the client starts a use on the key's
    /// down edge when its one view ray meets the object (`apply_new_input` 0x2D86E0, `detect_usable_object` 0x2D84C0, PROVEN), so
    /// the press is the tick's, not the play step's.
    pub(super) use_on_meet: Option<UseOn>,
    /// [Research] The unit the reflex keeps the bot inside ([`Leash`]); none for every play but a Capture with its ring
    /// running.
    pub(super) leash: Option<Leash>,
    /// What it says as it begins to do this.
    pub(super) says: Option<mission::words::Bark>,
    /// What it signals with its arm as it begins to do this.
    pub(super) signals: Option<super::alert::ArmSignal>,
}

impl Intent {
    pub(super) fn stay() -> Self {
        Self {
            go: Go::Stay,
            pace: Pace::Walk,
            crouch: false,
            look: Look::Around,
            press: 0,
            hold: 0,
            fire: true,
            let_go: false,
            objective: false,
            straight: false,
            off_edge: false,
            zone_ok: false,
            way_drawn: false,
            whole_way_m: None,
            failed_stand: None,
            resupplied: None,
            exact_arrive_m: None,
            use_on_meet: None,
            leash: None,
            says: None,
            signals: None,
        }
    }

    /// Leashed to `unit` ([`Leash`]).
    pub(super) fn leashed(self, unit: u8) -> Self {
        Self { leash: Some(Leash { unit }), ..self }
    }

    /// Bound for the enemy base (their container).
    pub(super) fn into_base(self) -> Self {
        Self {
            objective: true,
            ..self
        }
    }

    pub(super) fn to(at: Vec3, pace: Pace) -> Self {
        Self {
            go: Go::To { at, within_m: 1.0 },
            pace,
            crouch: pace == Pace::Sneak,
            look: Look::Path,
            ..Self::stay()
        }
    }

    pub(super) fn of_a_way(self, whole_way_m: f32) -> Self {
        Self { whole_way_m: Some(whole_way_m), ..self }
    }

    pub(super) fn looking(self, look: Look) -> Self {
        Self { look, ..self }
    }

    pub(super) fn crouched(self) -> Self {
        Self {
            crouch: true,
            ..self
        }
    }

    fn pressing(self, keys: u32) -> Self {
        Self {
            press: self.press | keys,
            ..self
        }
    }

    /// [take.on_the_move, take.press_on_meet] USE pressed on every tick the view ray meets the battery lying at `at`, let go on
    /// the tick after each press ([`Self::use_on_meet`], `drive::press_on_meet`).
    pub(super) fn pressing_use_on_meet(self, at: Vec3) -> Self {
        self.using_on_meet(UseOn::Battery(at))
    }

    /// USE pressed at `on` as the view meets it ([`Self::use_on_meet`]).
    pub(super) fn using_on_meet(self, on: UseOn) -> Self {
        Self { use_on_meet: Some(on), ..self }
    }

    pub(super) fn within(self, within_m: f32) -> Self {
        match self.go {
            Go::To { at, .. } => Self {
                go: Go::To { at, within_m },
                ..self
            },
            Go::Stay => self,
        }
    }

    /// Walked to straight by keys ([`Intent::straight`]).
    fn straight(self) -> Self {
        Self {
            straight: true,
            ..self
        }
    }

    /// Down off the edge it stands at ([`Intent::off_edge`]).
    fn off_edge(self) -> Self {
        Self { off_edge: true, ..self }
    }

    pub(super) fn hold_fire(self) -> Self {
        Self {
            fire: false,
            ..self
        }
    }

    /// On a zone's floor by choice ([`Intent::zone_ok`]).
    pub(super) fn zone_ok(self) -> Self {
        Self {
            zone_ok: true,
            ..self
        }
    }

    pub(super) fn saying(self, says: Option<mission::words::Bark>) -> Self {
        Self { says, ..self }
    }

    pub(super) fn signalling(self, signals: Option<super::alert::ArmSignal>) -> Self {
        Self { signals, ..self }
    }

    /// Along a way that is drawn already ([`Intent::way_drawn`]).
    pub(super) fn way_drawn(self) -> Self {
        Self {
            way_drawn: true,
            ..self
        }
    }

    /// The battery let go of ([`Intent::let_go`]).
    fn let_go(self) -> Self {
        Self {
            let_go: true,
            ..self
        }
    }
}

/// What a step says.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    Continue(Intent),
    /// Finished as it should.
    Done(&'static str),
    /// Given up.
    Failed(&'static str),
}

/// A bot's facts the plays read besides the match.
#[derive(Clone, Debug)]
pub(super) struct BotFacts<'a> {
    pub(super) personality: &'a Personality,
    /// [fix-team 5] The skill it took at its last spawn, as its tactics read it (`Bot::tactics_skill`): what the advanced tactics'
    /// shares read ([`advanced`], `SkillTactics`).
    pub(super) skill: TacticsSkill,
    /// The kind of its weapon 1 (`Bot::weapon`), where known.
    pub(super) weapon: Option<WeaponKind>,
    /// Its map side (spawn team), if known.
    pub(super) map_side: Option<i32>,
    /// Its present play, target and when it started.
    pub(super) current: Option<(PlayKind, TargetRef, u32)>,
    /// The slot it has at it, if the play has any: another play's start or a mate's fall may give it another at the same target.
    pub(super) slot: Option<SlotKey>,
    /// When it last ran each play.
    pub(super) last_ran: &'a [(PlayKind, u32)],
    /// The duty it was given, if it keeps it now.
    pub(super) duty: Option<&'a duty::Duty>,
    /// Nothing worries him: a man whose post has a pose takes it.
    pub(super) at_peace: bool,
    /// A short scene holds him: no random sentry looks, no combat aim/fire, no step-apart.
    pub(super) in_scene: bool,
    /// Where it was on its round when its man last left the match.
    pub(super) resumes: Option<&'a round::Resume>,
    /// When it was last hit, by the worlds.
    /// His group gives ground and he is to get to safety.
    pub(super) withdrawal: Option<&'a super::think::alert::Withdrawal>,
    pub(super) hit_ms: Option<u32>,
    /// What it has stopped its duty for, if anything.
    pub(super) errand: Option<super::alert::Errand>,
    /// The ground that it holds, and leaves for its own life alone.
    pub(super) ground: Option<&'a super::alert::Ground>,
    /// Where the enemies are who search or fight, if it goes with the players.
    pub(super) hunters: &'a [Vec3],
    /// Whether it is a man who goes with the players and is at ease: he keeps their pace calmly.
    pub(super) at_ease: bool,
    /// Whether no gun is seen on him, so that he cannot answer a fire.
    pub(super) is_unarmed: bool,
    /// Whether he never leaves his post.
    pub(super) keeps_to_post: bool,
    /// Whether he gets down when a bullet strikes by him, although he can answer.
    pub(super) ducks: bool,
    /// What is known of the stops to which it wants to lead the players past calm enemies.
    pub(super) gaps: &'a [(Vec3, super::alert::Gap)],
    /// Its partner (play 21), if it has one.
    pub(super) partner: Option<Place>,
    /// Whether the partner has it for partner too (a pair, play 25); a
    /// team's odd bot partners one way, for its trades only.
    pub(super) paired: bool,
    /// The drugs of its kits (`stock.rs`), which they go by with it on.
    pub(super) pantry: &'a Pantry,
    /// Its health pools as the last world showed them (`pools.rs`); none
    /// before the first.
    pub(super) pools: Option<Pools>,
    /// What it wears against a zone's hits (F2, `zone_cost.rs`).
    pub(super) zone_armour: &'a std::sync::Arc<super::zone_cost::ZoneArmour>,
    /// Goals its searches proved no way to lately, and until when.
    pub(super) no_way_to: &'a [(Vec3, u32)],
    /// Those of them its own searches proved, its crew's left out: for the log alone (`approach::ShutStands`).
    pub(super) own_no_way_to: &'a [(Vec3, u32)],
    /// Goal the motor is currently backing off after a failed or own-trap-refused search (`NoWayMemory::held`).
    pub(super) no_way: Option<(Vec3, u32)>,
    /// Plays that failed at once at a target, and until when they are
    /// not taken there again ([`SET_ASIDE_MS`]).
    pub(super) set_aside: &'a [(PlayKind, TargetRef, u32)],
    /// Stands its takes of batteries gave up at lately (`collect`).
    pub(super) failed_stands: &'a [collect::FailedStand],
    /// The ground it has seen and the shooters it has heard, for its Prowl; empty for a bot of a team.
    pub(super) prowling: &'a prowl::Prowling,
    /// What it did at the stay of the last man it went for where he stayed (`memory::BotState::at_stay`).
    pub(super) at_stay: Option<&'a at_stay::AtStay>,
    /// [take.on_the_move, take.press_on_meet] The USE presses the drive made for [`Intent::use_on_meet`]
    /// (`Bot::use_pressed`); none once the play asks for no such press.
    pub(super) use_pressed: Option<collect::UsePresses>,
    /// Nothing left to fire ([`super::reflex::Reflex::dry`]): it takes no
    /// play that seeks a fight ([`PlayKind::seeks_fight`]).
    pub(super) dry: bool,
    /// Its weapon 1's ammo and what a resupply could bring it to
    /// ([`Input::Ammo`], `resupply`).
    pub(super) ammo: super::guns::Ammo,
    /// [faster hands] What its hands take where a play holds them ([`super::guns::HandTimes`]).
    pub(super) hands: super::guns::HandTimes,
    /// The goal its motor walks a crossing or a ring's walk out to, across
    /// zones on all match (`crossing.rs`), while it has a route there.
    pub(super) crossing: Option<Vec3>,
    /// Where its Crossfire's enemy was when the play began, and when
    /// (`commit.crossfire_point`).
    pub(super) held_choke: Option<(Place, Vec3, u32)>,
    /// [threat.concede, item 15] Its last hit from a shooter it sensed (`Reflex::last_hit`).
    pub(super) hit: Option<super::concede::Hit>,
    /// Target of a `Collect` play already committed inside `State::Take`, if any.
    pub(super) in_take: Option<TargetRef>,
    /// [Research] The unit of its running Capture while it still walks to its stand or watch spot
    /// (`Running::capture_arriving`): it keeps that unit (`plays::capture::candidates`).
    pub(super) capture_arriving: Option<TargetRef>,
    /// Active shut landings for this bot (its own failed jumps/drops plus match dead links).
    pub(super) shut_landings: &'a [super::stuck::Shut],
}

/// A play that fails this soon after it starts ...
pub(super) const QUICK_FAIL_MS: u32 = 2_000;
/// ... is not taken at that target again for this long: no play taken and
/// dropped every poll ("ends GuardLead: no spot with a sight line" four
/// times a second in the owner's match of 2026-10-16).
pub(super) const SET_ASIDE_MS: u32 = 8_000;

/// How long what a play that failed for `why` was about is left, ms, however long the play had run: it proved that out of the bot's reach for now.
/// None for any other failure.
pub(super) fn left_ms(why: &str) -> Option<u32> {
    if why == bring::NO_WAY_HOME {
        // His mates leave a goal so long to which one of them proved no way.
        Some(super::search::TEAM_NO_WAY_KEEP_MS)
    } else {
        collect::fails_aside(why).then_some(super::search::NO_WAY_KEEP_MS)
    }
}

/// Whether each threat has a teammate of his own to cover him: `sees[t][m]`
/// is whether teammate `m` may cover threat `t`. The first threat left
/// free by the largest one-to-one match (augmenting paths; a few of each),
/// if any.
fn cover_each(sees: &[Vec<bool>]) -> Option<usize> {
    let mates = sees.first().map_or(0, Vec::len);
    let mut held: Vec<Option<usize>> = vec![None; mates];
    fn find(t: usize, sees: &[Vec<bool>], seen: &mut [bool], held: &mut [Option<usize>]) -> bool {
        for m in 0..held.len() {
            if sees[t][m] && !seen[m] {
                seen[m] = true;
                if held[m].is_none_or(|other| find(other, sees, seen, held)) {
                    held[m] = Some(t);
                    return true;
                }
            }
        }
        false
    }
    (0..sees.len()).find(|&t| !find(t, sees, &mut vec![false; mates], &mut held))
}

/// An enemy last seen this recently is in sight now ([`Ctx::exposed_to`]):
/// a few of the bot's senses (each think).
const SEEN_NOW_MS: u32 = 700;

/// The known enemies a target's [`Input::EnemiesNearTarget`] counts are within this of it, metres.
pub(super) const ENEMIES_NEAR_M: f32 = 25.0;

/// [take.known_threats] An enemy a take waits for ([`Ctx::take_threat`]): who, and how the bot has him.
///
/// A struct with `who` outside the enum, not an enum whose two variants each carry him: the project's nightly (rustc
/// 1.98.0-nightly 2026-05-29, LLVM 22.1.6) has rust-lang/rust#159035 (LLVM #208611), where `None` of an `Option` of such
/// an enum is tagged -1 and a pass turns the read of the variant's field into a load at the tag times the field's stride:
/// `Option<TakeThreat>::map` read 2^32-1 strides past the stack and the wooden-crate test died (SIGSEGV, the load at
/// `rsp+0xc0+rax*8` with `rax` 0xffffffff, before the `None` test).
#[derive(Clone, Copy, Debug, PartialEq)]
struct TakeThreat {
    who: Place,
    by: ThreatBy,
}

/// [take.clear_first] A loose battery an enemy holds ([`Ctx::held_battery`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct HeldBattery {
    battery: usize,
    at: Vec3,
    threat: TakeThreat,
}

/// How a take's threat is had ([`TakeThreat`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum ThreatBy {
    /// Seen now ([`SEEN_NOW_MS`]) within `exposed_m` of the bot with his shot reaching it: the fight first (the reflex aims).
    Sight,
    /// Known by the battery: his last spot from the team's own senses, `at`, and when it was sensed, `sensed`, while it lives
    /// ([`Ctx::spot_lives`]), within `exposed_m` of the battery.
    Spot { at: Vec3, sensed: u32 },
}

/// What a play sees: the match, the bot, its knowledge, the team's, the
/// signals and modifiers, the map's tactics and the tuning.
pub(super) struct Ctx<'a> {
    pub(super) now: u32,
    pub(super) view: &'a MatchView,
    pub(super) me: &'a PlaceView,
    pub(super) bot: BotFacts<'a>,
    pub(super) memory: &'a Memory,
    pub(super) team: &'a TeamKnowledge,
    pub(super) sig: &'a MatchSignals,
    pub(super) mods: &'a Mods,
    pub(super) tactics: &'a Tactics,
    pub(super) tuning: &'a Tuning,
    /// The match's kept answers to costly questions of the map (`memo`).
    pub(super) memo: &'a memo::Memo,
    /// [owner-5] The log's lines the plays write while asked (why an offer or a battery was refused): for the bot's
    /// `NavLog` once the poll lets go of it. Written, never read back by a decision.
    pub(super) lines: super::nav_log::Lines,
    /// [A391] The job role offers the commander's poll made (`job_offer`, from the plays' candidates), for the bot's
    /// [`super::threat::LastOffers`] once the poll lets go of the bots. Written, never read back by a decision.
    pub(super) offers: std::cell::RefCell<Vec<(super::threat::Role, super::threat::Offer)>>,
    /// What the bot was told of the lying artefact (`grab`), for the match's word on one that nobody is offered (`holds`) once
    /// the poll lets go of the bots. Written, never read back by a decision.
    pub(super) grab: std::cell::Cell<Option<grab::Answer>>,
}

/// [bot traps] The nav lines' key of [`Ctx::never_a_way`]'s refusals, with the goal's region in the low bits.
const REACH_LINE_KEY: u64 = 0x7265_6163_0000_0000;

/// [goal check] The nav lines' key of [`Ctx::search_refuses`]' refusals, with the goal's region in the low bits.
const SEARCH_LINE_KEY: u64 = 0x7365_6172_0000_0000;

/// [goal check] A body's feet more than this over the floor under them are off the ground ([`Ctx::search_refuses`]), metres: the
/// drive's own test of a body over its floor (`path::OFF_ROUTE_HEIGHT_M`'s order) is for a route; a stand is within a step's
/// rounding of its floor.
const FEET_OVER_FLOOR_M: f32 = 0.3;

/// A walk's length over the ground between its ends, where nothing better is asked ([`Ctx::path_dist`]).
const DETOUR: f32 = 1.25;

impl Ctx<'_> {
    /// This bot in a pocket with its goal out of it, escaping or given up
    /// (`escape.rs`).
    fn trapped(&self) -> Option<super::escape::Trapped> {
        self.tactics.escapes.trapped(self.me.place)
    }

    /// The bot of `place` (a teammate) trapped in a pocket, if it is.
    fn teammate_trapped(&self, place: Place) -> Option<super::escape::Trapped> {
        self.tactics.escapes.trapped(place)
    }

    /// Whether the floor at `at` is in a pocket: no walk leads back out
    /// (`WalkGrid::pocket_of`).
    fn in_pocket(&self, at: Vec3) -> bool {
        let grid = &self.tactics.world.grid;
        grid.locate(at, 1.5)
            .is_some_and(|node| grid.in_pocket(node))
    }

    /// Whether the pocket at `at` has a way out this bot's team takes now
    /// (`escape::way_out`): a standing jump, or one a teammate got out by;
    /// `carrying`: for a bot that will carry a battery out (never a sprint
    /// jump). Out of any pocket: true.
    fn escape_known(&self, at: Vec3, carrying: bool) -> bool {
        let grid = &self.tactics.world.grid;
        grid.locate(at, 1.5)
            .and_then(|node| grid.pocket_of(node))
            .is_none_or(|pocket| {
                super::escape::way_out(grid, &self.tactics.escapes, self.me.side, pocket, carrying)
            })
    }

    /// [Gap 4] Its own health for a decision: the lethal pool nearest its end with `heal.lethal_health` and its pools
    /// known, else the body pool ([`super::pools::own_health`]).
    fn health(&self) -> f32 {
        super::pools::own_health(self.bot.pools, self.me.health)
    }

    /// The play's tuning.
    fn play(&self, kind: PlayKind) -> Cow<'_, PlayTuning> {
        self.tuning
            .plays
            .get(&kind)
            .map(Cow::Borrowed)
            .unwrap_or_else(|| Cow::Owned(default_tuning(kind)))
    }

    /// A play's number (its tuning's, else its default).
    fn num(&self, number: Num) -> f32 {
        self.tuning.number(number)
    }

    /// What a decision weighs a zone's cost against (F2): the body pool and the raw hit as they always
    /// were, or, with `HazardTuning::zone_pools` routed, the pools the bot has and the armour it wears.
    fn budget(&self) -> super::zone_cost::Budget {
        // The body pool is the world's latest (enemy fire counts); the others the pools' last.
        super::zone_cost::Budget::of_bot(self.me.health, self.bot.pools, self.bot.zone_armour)
    }

    /// The point a target stands for, if it has one.
    pub(super) fn point_of(&self, target: TargetRef) -> Option<Vec3> {
        match target {
            TargetRef::None => None,
            TargetRef::Point(at) => Some(at),
            TargetRef::Place(place) => self.known_place(place),
            TargetRef::Battery(battery) => self.battery_at(battery),
            TargetRef::Container(id) => self
                .view
                .containers
                .iter()
                .find(|c| c.id == id)
                .map(|c| c.at),
            TargetRef::Exit(index) => self
                .bot
                .map_side
                .and_then(|side| self.enemy_side(side))
                .and_then(|enemy| self.tactics.exits(enemy).get(index).copied()),
            TargetRef::ThreatSpot(id) => self.team.orders.threat.line(id).map(|l| l.at),
            TargetRef::Unit(index) => self.memo.unit_spots()?.units().get(usize::from(index)).map(|unit| unit.station),
            TargetRef::Spawner(index) => self
                .tactics
                .world
                .map
                .battery_spawners
                .get(index)
                .map(|s| s.item),
        }
    }

    /// The container of the bot's team; a player alone has none.
    fn own_container(&self) -> Option<&ContainerView> {
        self.view.container_of(self.me.side.team()?)
    }

    /// Where `side` brings the mode's item ([`Memo::home_of`](memo::Memo::home_of)).
    pub(super) fn home_of(&self, side: Side) -> Option<Vec3> {
        self.memo.home_of(self.tactics, self.view, side)
    }

    /// The share of everyone's walk that one who brings the mode's item home has: Artifact Hunt's artefact slows him.
    pub(super) fn carrier_pace(&self) -> f32 {
        self.view.hunt.map_or(1.0, |hunt| hunt.map.carrier_pace())
    }

    /// How fast he walks, m/s.
    pub(super) fn carrier_mps(&self) -> f32 {
        self.tuning.kin.walk[0] * self.carrier_pace()
    }

    /// The other map side.
    fn enemy_side(&self, side: i32) -> Option<i32> {
        self.tactics.spawns.other_side(side)
    }

    /// Where a place is as far as this bot may know: a teammate's place is
    /// known (the HUD shows it); an enemy's only through the memory.
    fn known_place(&self, place: Place) -> Option<Vec3> {
        let p = self.view.place(place)?;
        if p.scope() == self.me.scope() {
            return p.alive.then_some(p.feet);
        }
        self.memory
            .tracks()
            .iter()
            .find(|t| t.who == place)
            .inspect(|t| fairness::read(self.me.side, fairness::Site::Place, t, self.now))
            .map(|t| t.at)
            .or_else(|| {
                // The memory forgot him; a Crossfire on his place goes on
                // for `crossfire_point_s`.
                let keep = (self.tuning.commit.crossfire_point_s * 1000.0) as u32;
                self.bot
                    .held_choke
                    .filter(|&(who, _, since)| who == place && self.now < since.saturating_add(keep))
                    .map(|(_, at, _)| at)
            })
    }

    /// Where a battery lies as far as the bot may know: with the battery
    /// cheat on (`CheatTuning::batteries`) where every lying battery is;
    /// with it off where its team believes it lies (its HUD, or seen by a
    /// bot of the team: maybe taken since, until a bot sees the spot).
    fn battery_lying(&self, battery: usize) -> Option<Vec3> {
        use super::view::BatteryState;
        if self.tuning.cheats.batteries {
            match self.view.batteries.get(battery)? {
                BatteryState::Free(at) => Some(*at),
                _ => None,
            }
        } else {
            self.team.battery(battery).map(|known| known.at)
        }
    }

    /// Where a battery is as far as the bot may know: lying
    /// ([`Self::battery_lying`]), carried (where the carrier is known: a
    /// teammate, or an enemy sensed) or home (in its container; the HUD
    /// shows the counts).
    fn battery_at(&self, battery: usize) -> Option<Vec3> {
        use super::view::BatteryState;
        let cheat = self.tuning.cheats.batteries;
        if !cheat && let Some(at) = self.battery_lying(battery) {
            return Some(at);
        }
        match self.view.batteries.get(battery)? {
            BatteryState::Free(at) => cheat.then_some(*at),
            BatteryState::Carried(Some(carrier)) => self.known_place(*carrier),
            BatteryState::Carried(None) => None,
            BatteryState::Home(id) => self.point_of(TargetRef::Container(*id)),
        }
    }

    /// With the battery cheat off: the batteries the team cannot place
    /// ([`batteries_unaccounted`]).
    fn batteries_unaccounted(&self) -> usize {
        batteries_unaccounted(self.view, self.me.side, self.team)
    }

    /// With the battery cheat off: whether battery spawner `index`'s spot
    /// is worth a look ([`spawner_worth_checking`]).
    fn spawner_worth_checking(&self, index: usize) -> bool {
        spawner_worth_checking(self.view, self.team, self.tactics, self.tuning, index)
    }

    /// Whether a way to `at` may be open: the floor there (as the
    /// motor finds it) is one a walk from a spawn gets to, and it is
    /// entered from a floor this bot may walk on when it gets there
    /// ([`Tactics::allowed_on_arrival`]), or from where it stands.
    /// Else the route search would answer no way, and the bot would stand
    /// still (a battery inside a zone the bots keep out of: level_02's
    /// fruit cloud and stalactites; one on a shelf's top past the jump),
    /// or a floor that zones on all match close round (a pocket of toxic
    /// ground: the search's answer, made here for the whole match,
    /// `Tactics::past_fixed_zones`).
    ///
    /// [bot traps] And a way may ever lead there: a goal with no way from this bot's floor for its side even with every zone
    /// off ([`Tactics::reach`], `WayTo::Never`) is refused (a spot past the other side's spawn area, a shut pocket's floor).
    fn reachable(&self, at: Vec3, objective: bool) -> bool {
        self.reachable_walking(at, objective, objective)
    }

    /// [`Self::reachable`], its zone and spawn tests for `objective`, for a goal the bot then walks to bound for their base
    /// when `walk_objective` (`Intent::into_base`: the spawn rule off for the way).
    fn reachable_walking(&self, at: Vec3, objective: bool, walk_objective: bool) -> bool {
        let grid = &self.tactics.world.grid;
        let Some(goal) = grid.locate(at, 3.0) else {
            return false;
        };
        if !self.tactics.walkable(goal) {
            return false;
        }
        let start = grid.locate(self.me.feet, 1.5);
        if start == Some(goal) {
            return true;
        }
        // Given up in its pocket (every exit tried): nothing outside it is
        // reachable, whatever the grid's links say of the floors round it
        // (`drive`'s search would end at once).
        if self.trapped().is_some_and(|t| t.gave_up)
            && start.and_then(|s| grid.pocket_of(s)) != grid.pocket_of(goal)
        {
            return false;
        }
        if self.never_a_way(start, goal, walk_objective) {
            return false;
        }
        let past = |b| self.tactics.past_fixed_zones(b);
        // [A395a] A goal on the margin's band is entered by the band's shortest walk in (`Tactics::band_way`).
        let way_in = self.tactics.band_way(goal, crate::v026g::bots::tactics::BandEnd::In);
        (past(goal) || grid.entered_from(goal, past) || self.tactics.band_way_from(goal, past))
            && grid.entered_from(goal, |b| {
                Some(b) == start
                    || self.tactics.allowed_on_arrival(b, self.me.feet, self.now, self.bot.map_side, objective)
                    || way_in.as_ref().is_some_and(|way| way.contains(&b))
            })
            && !self.search_refuses(at, walk_objective)
    }

    /// [goal check] Whether the drive's plain route search from where this bot stands to a goal at `at` (bound for their base if
    /// `objective`) would end at once with "the regions rule it out" ([`Tactics::search_rules_out`]: the same floor and region
    /// tests, at this clock) and no crossing of zones would be asked for it (`crossing::wanted`): a goal the plays then pick is
    /// stood at with no way, searched every 0.5 s (the bench's "no way" ticks: an island inside a zone's ring, a goal no floor the
    /// search lets through leads into). Not asked:
    /// - of a bot on a floor it may not stay on (in a zone, on a dry island): the drive walks it out first and plans the goal
    ///   from there (`Tactics::escape`);
    /// - of a bot on a pocket's floor with the goal out of the pocket: no link of the grid leads out of a pocket, so the regions
    ///   refuse every such goal, and the drive takes the pocket's ways out for it (`escape::tick`);
    /// - of a body not on the ground ([`FEET_OVER_FLOOR_M`] over the floor under it: a jump, a drop, a prop's top): the floor
    ///   under it is not where its search will start.
    pub(super) fn search_refuses(&self, at: Vec3, objective: bool) -> bool {
        use super::path;
        let tactics = self.tactics;
        let grid = &tactics.world.grid;
        let Some(start) = grid.locate(self.me.feet, 1.5).or_else(|| path::stranded_floor(grid, self.me.feet)) else {
            return false;
        };
        let Some(goal) = path::goal_floor(grid, at) else {
            return false;
        };
        let side = self.bot.map_side;
        if start == goal
            || self.me.feet.y - grid.position(start).y > FEET_OVER_FLOOR_M
            || !tactics.allowed(start, self.now, side, objective)
            || tactics.on_island(start)
            || grid.pocket_of(start).is_some_and(|pocket| grid.pocket_of(goal) != Some(pocket))
        {
            return false;
        }
        let Some(why) = tactics.search_rules_out(start, goal, self.now, side, objective) else {
            return false;
        };
        #[cfg(test)]
        super::tactics::goal_check_counts::count(why);
        // A crossing of zones on all match may get there where the plain search does not: the drive asks one for such a goal.
        // Kept for the goal's region at this clock (`Tactics::refusal_kept`).
        let (refused, fresh) = tactics.refusal_kept((start, goal, self.me.place), (self.now, side, objective), || {
            let body = super::crossing::CrossBody::of(self.tuning, self.view, self.me, self.bot.pools, self.bot.zone_armour);
            let hurt = super::hazards::HurtTest::of(&self.tuning.hazard, grid.body().radius);
            !(super::crossing::wanted(tactics, None, start, goal, side, objective, &body)
                || super::crossing::wanted(tactics, None, start, goal, side, objective, &body.clone().with_battery_hurt(hurt)))
        });
        if !refused {
            #[cfg(test)]
            super::tactics::goal_check_counts::crossing();
            return false;
        }
        if !fresh {
            return true;
        }
        use super::nav_log;
        self.lines.push(
            nav_log::Kind::Route,
            Some(SEARCH_LINE_KEY | u64::from(tactics.regions().of(goal))),
            format!(
                "{}goal refused: the drive's search would end at once, the regions rule it out ({}; goal at {})",
                nav_log::PREFIX,
                why.word(),
                nav_log::at(grid.position(goal))
            ),
        );
        true
    }

    /// Whether `at` has a floor node reachable from this bot's current floor (or side spawn when
    /// off-grid) even with every zone open (`WayTo::Never` excluded), without pushing a `goal refused`
    /// line to `nav_log` on every candidate spot.
    fn reachable_spot(&self, at: Vec3) -> bool {
        let tactics = self.tactics;
        let grid = &tactics.world.grid;
        let Some(goal) = grid.locate(at, 3.0) else {
            return false;
        };
        let from = grid.locate(self.me.feet, 1.5).or_else(|| {
            tactics.spawns.of_side(self.bot.map_side).find_map(|s| grid.locate(s.position, 1.5))
        });
        let Some(from) = from else {
            return true;
        };
        tactics.reach(from, self.bot.map_side, false).way(goal)
            != crate::v026g::bots::tactics::WayTo::Never
    }

    /// [bot traps] Whether no way leads from `start` (with no floor under the feet, the side's own spawn) to `goal` for this bot's
    /// side, even with every zone off ([`Tactics::reach`]): a nav line once a goal region says so.
    fn never_a_way(&self, start: Option<mapdata::NodeId>, goal: mapdata::NodeId, objective: bool) -> bool {
        let tactics = self.tactics;
        let grid = &tactics.world.grid;
        let from = start.or_else(|| {
            tactics.spawns.of_side(self.bot.map_side).find_map(|s| grid.locate(s.position, 1.5))
        });
        let Some(from) = from else {
            return false;
        };
        let never = tactics.reach(from, self.bot.map_side, objective).way(goal) == crate::v026g::bots::tactics::WayTo::Never;
        if never {
            #[cfg(test)]
            crate::v026g::bots::tactics::reach_counts::count(crate::v026g::bots::tactics::reach_counts::REFUSED_NEVER);
            use crate::v026g::bots::nav_log;
            let region = tactics.regions().of(goal);
            self.lines.push(
                nav_log::Kind::Route,
                Some(REACH_LINE_KEY | u64::from(region)),
                format!(
                    "{}goal refused: no way for this side from here even with every zone open (goal at {})",
                    nav_log::PREFIX,
                    nav_log::at(grid.position(goal))
                ),
            );
        }
        never
    }

    /// Whether no way leads to a battery lying at `at` all match, for any
    /// side: no floor to take it from, or that floor is past zones on all
    /// match ([`Tactics::past_fixed_zones`]: level_01's swamp). Whatever
    /// lies there stays there.
    fn shut_all_match(&self, at: Vec3) -> bool {
        self.memo.shut_all_match(self.tactics, at, || {
            let Some(stand) = self.tactics.stand_to_take(at) else {
                return true;
            };
            let grid = &self.tactics.world.grid;
            let Some(goal) = grid.locate(stand, 3.0) else {
                return true;
            };
            let past = |b| self.tactics.past_fixed_zones(b);
            !self.tactics.walkable(goal) || !(past(goal) || grid.entered_from(goal, past))
        })
    }

    /// The held spots cued for the team's jobs: `job_kills` kills or more (the owner's 2-kill cue).
    fn cued(&self) -> impl Iterator<Item = &super::threat::HeldLine> {
        let min = self.tuning.threat.job_kills as usize;
        let held = &self.team.orders.threat.held;
        // [A342d] Counted over the shooter's held spots within `cue_merge_m`, as the jobs count them.
        let merge = self.tuning.threat.cue_merge_m;
        held.iter().filter(move |l| {
            let kills = match merge {
                Some(m) => held.iter().filter(|o| o.shooter == l.shooter && o.at.distance_xz(l.at) <= m).map(|o| o.kills).sum(),
                None => l.kills,
            };
            kills >= min
        })
    }

    /// [A342a `threat.lane_goal_weight`] The weight of a play whose goal lies in a cued spot's lanes (1 otherwise).
    fn lane_goal_weight(&self, kind: PlayKind, target: TargetRef) -> f32 {
        let Some(weight) = self.tuning.threat.lane_goal_weight else {
            return 1.0;
        };
        if !matches!(
            kind,
            PlayKind::Collect | PlayKind::Raid | PlayKind::LateDenial | PlayKind::HoldExit | PlayKind::Cut | PlayKind::Crossfire
        ) {
            return 1.0;
        }
        let Some(to) = self.point_of(target) else {
            return 1.0;
        };
        let in_lanes = |p: Vec3| self.cued().any(|l| l.covers(p) && target != TargetRef::Place(l.shooter));
        if !in_lanes(to) {
            return 1.0;
        }
        // The owner's rule: objectives are needed to win; an objective in his lanes is weighed down only while another of
        // similar value (as near, within 1.5 times and 10 m) is out of them. With none, the bot keeps its goal (two campers
        // could otherwise block two objectives and win).
        let similar = |p: Vec3| p.distance_xz(self.me.feet) <= to.distance_xz(self.me.feet) * 1.5 + 10.0 && !in_lanes(p);
        let alternative = match target {
            TargetRef::Battery(b) => (0..self.view.batteries.len())
                .filter(|&o| o != b && !self.set_aside(PlayKind::Collect, TargetRef::Battery(o)))
                .filter_map(|o| self.battery_lying(o).filter(|&at| self.can_take(at)))
                .any(similar),
            TargetRef::Container(id) => {
                let team = self.view.containers.iter().find(|c| c.id == id).map(|c| c.team);
                self.view.containers.iter().filter(|c| c.id != id && Some(c.team) == team).any(|c| similar(c.at))
            }
            // Fight places and posts (Cut, Crossfire, HoldExit): no objective of their own; weighed.
            _ => !matches!(kind, PlayKind::Collect | PlayKind::Raid | PlayKind::LateDenial),
        };
        if alternative { weight } else { 1.0 }
    }

    /// [A342b `threat.no_lone_m`] Whether a new counter-play goes alone at a cued camper or into his lanes: aimed at him
    /// (his place) or its goal in his lanes, and no other living teammate within `no_lone_m` more of the goal. K2 threat
    /// jobs (`TargetRef::ThreatSpot`) are team-coordinated plays and are exempt.
    fn lone_into_cued(&self, kind: PlayKind, target: TargetRef) -> bool {
        let Some(extra) = self.tuning.threat.no_lone_m else {
            return false;
        };
        if matches!(target, TargetRef::ThreatSpot(_))
            || !matches!(kind, PlayKind::PairUp | PlayKind::Crossfire | PlayKind::Trade | PlayKind::Flank)
            || matches!(self.bot.current, Some((k, t, _)) if k == kind && t == target)
        {
            return false;
        }
        let Some(to) = self.point_of(target) else {
            return false;
        };
        let at_him = self.cued().any(|l| match target {
            TargetRef::Place(p) => p == l.shooter,
            _ => l.covers(to),
        });
        if !at_him {
            return false;
        }
        let mine = self.me.feet.distance_xz(to);
        !self
            .view
            .mates_of(self.me.scope())
            .any(|p| p.place != self.me.place && p.alive && p.feet.distance_xz(to) <= mine + extra)
    }

    /// Whether this bot's search to a goal at `at` (the motor's, within
    /// its replan distance) proved no way lately (`Bot::no_way_to`).
    pub(super) fn no_way_lately(&self, at: Vec3) -> bool {
        goals::no_way_near(self.bot.no_way_to, at, self.now)
    }

    /// Whether a search to a goal at `at` failed within [`goals::NO_WAY_FRESH_MS`]: its proof is renewed by every failing
    /// search, while [`Self::no_way_lately`] keeps it [`NO_WAY_KEEP_MS`] after the last whether or not a way was found since.
    fn no_way_failing(&self, at: Vec3) -> bool {
        goals::no_way_failing(self.bot.no_way_to, at, self.now)
    }

    /// Whether the drive found no way lately to the very spot `at` (where it takes it: off a lip), for spots nearer each other than
    /// the replan distance [`Self::no_way_lately`] judges by: a container's stands, one of them up a jump the body does not make.
    fn no_way_to_spot(&self, at: Vec3) -> bool {
        let searched = crate::v026g::bots::path::off_lip(&self.tactics.world.grid, at).unwrap_or(at);
        self.bot.no_way_to.iter().any(|&(goal, until)| self.now < until && goal == searched)
    }

    /// Whether the motor is currently backing off a failed or own-trap-refused search to `at` (`BotFacts::no_way`).
    fn no_way_backing_off(&self, at: Vec3) -> bool {
        self.bot.no_way.is_some_and(|(goal, until)| {
            self.now < until
                && goal.distance_xz(at) <= crate::v026g::bots::drive::REPLAN_MOVED_M
                && (goal.y - at.y).abs() <= goals::NO_WAY_UP_M
        })
    }

    /// The enemy a use here would be made under the eyes of, if any (a
    /// take of a battery waits for the fight: `collect::take`). The
    /// threats are the enemies the bot sees now ([`SEEN_NOW_MS`]) within
    /// `exposed_m` with a clear line eye to eye, less those reloading (a
    /// reload pressed within `reload_ms`). Each needs a teammate of his own
    /// to cover him (alive, not carrying, with a clear line to him from
    /// within `cover_m`): one teammate keeps one enemy busy, so two threats
    /// seen by one teammate leave one free ([`cover_each`]). A use turns the
    /// view from the fight and a carrier cannot shoot, so a take in a free
    /// enemy's sight gave him free shots; players clear a battery's
    /// surroundings first, or grab it while the enemy reloads or a teammate
    /// keeps him busy (the owner, 2026-10-23).
    #[cfg(test)]
    fn exposed_to(&self, exposed_m: f32, reload_ms: u32, cover_m: f32) -> Option<Place> {
        self.take_threat(None, exposed_m, reload_ms, cover_m).map(|threat| threat.who)
    }

    /// [take.known_threats] The enemy a take of the battery lying at `battery` waits for, if any: [`Self::exposed_to`]'s
    /// threats, and with `battery` (the switch on) also each enemy whose last spot the bot's or its team's own senses gave
    /// (`Track::own`: seen, heard or told, never a cheat's) that still lives ([`Self::spot_lives`]: his track's life, unless
    /// the team saw that spot empty) and lies within `exposed_m` of the battery
    /// ([`ThreatBy::Spot`]): a man heard or told of by the battery, or one lost from sight a moment ago (in a cloud, round
    /// a corner), is no less there than one in sight. A player hears steps and shots and gets his team's calls, and does
    /// not walk to a battery a man he knows of stands by. A man seen needs a teammate of his own to cover him, as in
    /// [`Self::exposed_to`], and with `battery` a teammate's line to him that a cloud hides (`Clouds::veil`) covers
    /// nothing; a man known only by his spot is covered by nobody (no one sees him to keep him busy).
    /// Without `battery`, [`Self::exposed_to`] as it was.
    fn take_threat(&self, battery: Option<Vec3>, exposed_m: f32, reload_ms: u32, cover_m: f32) -> Option<TakeThreat> {
        let eye = self.me.eye();
        let enemy_of = |who: Place| {
            self.view.place(who).filter(|enemy| {
                enemy.alive
                    && enemy.present
                    && self.view.is_foe(self.me.side, enemy)
                    && !self.reloading(who, reload_ms)
            })
        };
        let seen = self
            .memory
            .tracks()
            .iter()
            .filter(|t| t.source == Source::Seen && self.now <= t.time + SEEN_NOW_MS)
            .filter_map(|t| enemy_of(t.who))
            .filter(|enemy| {
                let at = enemy.eye();
                (at - eye).length() <= exposed_m && self.tactics.shot_reaches(Some(self.tuning.cover.rule()), at, eye)
            })
            .map(|enemy| (TakeThreat { who: enemy.place, by: ThreatBy::Sight }, enemy.eye()));
        let mut threats: Vec<(TakeThreat, Vec3)> = seen.collect();
        if let Some(battery) = battery {
            const SPOT_CLOSE_M: f32 = 10.0;
            const SPOT_SAME_STOREY_M: f32 = 3.0;
            let battery_eye = Self::standing_eye(battery);
            for track in self.memory.tracks() {
                let Some((at, time)) = track.own else { continue };
                if threats.iter().any(|(threat, _)| threat.who == track.who)
                    || !self.spot_lives(track.who, time)
                    || at.distance_xz(battery) > exposed_m
                    || enemy_of(track.who).is_none()
                {
                    continue;
                }
                let close_same_storey =
                    at.distance_xz(battery) <= SPOT_CLOSE_M && (at.y - battery.y).abs() < SPOT_SAME_STOREY_M;
                let spot_eye = Self::standing_eye(at);
                let has_sightline =
                    self.tactics.shot_reaches(Some(self.tuning.cover.rule()), spot_eye, battery_eye);
                if !close_same_storey && !has_sightline {
                    continue;
                }
                fairness::read(self.me.side, fairness::Site::Near, track, self.now);
                threats.push((TakeThreat { who: track.who, by: ThreatBy::Spot { at, sensed: time } }, spot_eye));
            }
        }
        if threats.is_empty() {
            return None;
        }
        let veil = battery.map(|_| self.view.smoke.veil(self.view.clock, &self.tuning.smoke));
        let mates = self.coverers();
        let sees: Vec<Vec<bool>> = threats
            .iter()
            .map(|&(threat, at)| match threat.by {
                ThreatBy::Sight => mates.iter().map(|mate| self.covers(mate, at, cover_m, veil)).collect(),
                // A man nobody sees: a line to his remembered spot keeps nobody busy. In the live recordings such
                // "covering" mates were other bots walking in, killed with the bot.
                ThreatBy::Spot { .. } => vec![false; mates.len()],
            })
            .collect();
        cover_each(&sees).map(|free| threats[free].0)
    }

    /// [take.clear_first] The loose battery nearest the bot within the take's `exposed_m` that an enemy holds: the take's
    /// own threat by it ([`Self::take_threat`] with Collect's numbers: seen and not kept busy, or known by his spot), the
    /// one place every play reads it from ([`clear_first::clear_first`]). None with `take.known_threats` off.
    fn held_battery(&self) -> Option<HeldBattery> {
        let num = |number| self.num(number);
        let (exposed_m, reload_ms, cover_m) = (num(collect::n::EXPOSED_M), (num(collect::n::RELOAD_COVER_S) * 1000.0) as u32, num(collect::n::COVER_M));
        (0..self.view.batteries.len())
            .filter_map(|battery| self.battery_lying(battery).map(|at| (battery, at)))
            .filter(|&(_, at)| self.me.feet.distance_xz(at) <= exposed_m)
            .filter_map(|(battery, at)| {
                self.take_threat(Some(at), exposed_m, reload_ms, cover_m).map(|threat| HeldBattery { battery, at, threat })
            })
            .min_by(|a, b| self.me.feet.distance_xz(a.at).total_cmp(&self.me.feet.distance_xz(b.at)))
    }

    /// [take.known_threats] Whether a man's spot the team's own senses gave at `sensed` still counts: while his track lives
    /// (`sense.drop_ms` from it: a player remembers where a man was until he sees otherwise), unless the team saw that spot
    /// empty since (`TeamKnowledge::hold_cleared`).
    fn spot_lives(&self, who: Place, sensed: u32) -> bool {
        self.now <= sensed.saturating_add(self.tuning.sense.drop_ms) && !self.team.hold_cleared(who, sensed)
    }

    /// Whether the enemy at `who` was heard reloading within `reload_ms` (a take goes while he does: [`Self::take_threat`]).
    fn reloading(&self, who: Place, reload_ms: u32) -> bool {
        self.view.sounds.iter().any(|s| s.from == who && s.kind == SoundKind::Reload && self.now <= s.time + reload_ms)
    }

    /// The teammates who may keep an enemy busy for a take ([`Self::take_threat`]): all but the bot and a carrier.
    fn coverers(&self) -> Vec<&PlaceView> {
        self.view
            .mates_of(self.me.scope())
            .filter(|mate| mate.place != self.me.place && !self.view.objective().carries(mate))
            .collect()
    }

    /// Whether `mate` keeps an enemy whose eye is at `at` busy: within `cover_m` of him with a clear line, and with `veil`
    /// (`take.known_threats`) no cloud hiding the line.
    fn covers(&self, mate: &PlaceView, at: Vec3, cover_m: f32, veil: Option<super::smoke::Veil<'_>>) -> bool {
        let from = mate.eye();
        (from - at).length() <= cover_m && self.tactics.sees(from, at) && !veil.is_some_and(|veil| veil.hides(from, at))
    }

    /// [take.known_threats] A standing body's eye over the feet `at`: where a man last placed there is looked for.
    fn standing_eye(at: Vec3) -> Vec3 {
        at + Vec3::new(0.0, super::view::eye_height(false, 0.0, 0.0), 0.0)
    }

    /// Known enemies within `m` of `at` (by the memory, whatever the
    /// source).
    fn enemies_near(&self, at: Vec3, m: f32) -> usize {
        self.memory
            .tracks()
            .iter()
            .filter(|t| t.at.distance_xz(at) < m)
            .inspect(|t| fairness::read(self.me.side, fairness::Site::Near, t, self.now))
            .count()
    }

    /// [fix-team push `mods.push`] For a member of the team's push (`push::Push`, the commander's) on its target `at`, the known
    /// enemies within 25 m of it net of the push's live members within `group_m` of the bot, never below 0: the count its
    /// attack gates read. None for any other bot or target: the defenders alone, as before.
    fn push_net(&self, target: TargetRef, at: Vec3) -> Option<f32> {
        let mates = self.push_mates(target)?;
        Some(self.enemies_near(at, ENEMIES_NEAR_M).saturating_sub(mates) as f32)
    }

    /// [fix-team push `mods.push`] For a member of the team's push on its target `target` (the container a Raid or a Late
    /// Denial goes for, the battery a Collect takes), the push's live members within `group_m` of the bot; None for any
    /// other bot or target.
    fn push_mates(&self, target: TargetRef) -> Option<usize> {
        let rule = self.tuning.mods.push?;
        let push = &self.team.orders.push;
        push.role(self.me.place)?;
        // [second taker] Either taker's target: the first's, a second taker's.
        push.takers().iter().find(|(_, t)| t.play().1 == target)?;
        let members = push.members();
        let mates = self
            .view
            .mates_of(self.me.scope())
            .filter(|p| {
                p.place != self.me.place && p.alive && members.contains(&p.place) && p.feet.distance_xz(self.me.feet) < rule.group_m
            })
            .count();
        Some(mates)
    }

    /// [fix-team push, second taker] The push's takers on `target` when the bot is one of them (two: the first and a second
    /// taker on their container, each its own raid slot); 0 otherwise.
    fn push_takers(&self, target: TargetRef) -> usize {
        if self.tuning.mods.push.is_none() {
            return 0;
        }
        let takers = self.team.orders.push.takers();
        if !takers.iter().any(|&(place, t)| place == self.me.place && t.play().1 == target) {
            return 0;
        }
        takers.iter().filter(|(_, t)| t.play().1 == target).count()
    }

    /// Teammates (alive) within `m` of `at`, the bot itself not counted.
    fn friends_near(&self, at: Vec3, m: f32) -> usize {
        self.view
            .mates_of(self.me.scope())
            .filter(|p| p.place != self.me.place && p.feet.distance_xz(at) < m)
            .count()
    }

    /// Known enemy tracks, nearest first.
    fn threats(&self) -> Vec<&Track> {
        let mut tracks: Vec<&Track> = self.memory.tracks().iter().collect();
        #[cfg(test)]
        for track in &tracks {
            fairness::read(self.me.side, fairness::Site::Threats, track, self.now);
        }
        tracks.sort_by(|a, b| {
            a.at.distance_xz(self.me.feet)
                .total_cmp(&b.at.distance_xz(self.me.feet))
        });
        tracks
    }

    /// The walk to `at`, metres: on one level the ground distance with a
    /// detour factor (cheap; a route is planned only for the play taken),
    /// and over a storey or more the regions' way between the floors
    /// ([`Ctx::storey_walk_dist`]): a target a floor up or down is as far
    /// as its stairs, not as the ground between.
    fn path_dist(&self, at: Vec3) -> f32 {
        self.walk_of(self.me.feet, at)
    }

    /// [`Self::path_dist`] of whoever stands at `from`.
    fn walk_of(&self, from: Vec3, at: Vec3) -> f32 {
        self.storey_walk(from, at).unwrap_or_else(|| from.distance_xz(at) * DETOUR)
    }

    /// A consideration's input for a candidate of `kind` at `target`.
    fn input(&self, input: Input, kind: PlayKind, target: TargetRef) -> f32 {
        // In Team Deathmatch there are no home objectives to push for: `not_behind_late`
        // (designed for Batteries) must not zero out hold plays before `tdm.behind_holds`
        // runs, and with `tdm.behind_holds` active it owns behind-on-tickets hold scaling
        // without `holding()`'s aggression penalty.
        if self.view.objective().score() == Some(crate::v026g::bots::objective::ScoreKind::Tickets) {
            if input == Input::BehindLate {
                return 0.0;
            }
            if input == Input::Aggression
                && self.tuning.tdm.behind_holds.is_some()
                && kind.holds_angle()
            {
                return self.mods.aggression.min(0.5);
            }
        }
        if let Some(value) = self.sig.input(input).or_else(|| self.mods.input(input)) {
            return value;
        }
        let point = self.point_of(target);
        let since =
            |at: Option<u32>| at.map_or(1e6, |at| self.now.saturating_sub(at) as f32 / 1000.0);
        match input {
            // A target with no place (roam ahead) is near.
            Input::PathDist => point.map_or(0.0, |at| self.path_dist(at)),
            Input::Health => self.health(),
            Input::Ammo => self.bot.ammo.share(),
            Input::EnemiesNearTarget => point.map_or(0.0, |at| self.enemies_near(at, ENEMIES_NEAR_M) as f32),
            Input::FriendsNearTarget => point.map_or(0.0, |at| self.friends_near(at, 25.0) as f32),
            Input::Personality => {
                let p = self.bot.personality;
                match kind.family() {
                    Family::Hold => p.hold,
                    Family::Push => p.push,
                    Family::Sneak => p.sneak,
                    Family::Support => p.support,
                    Family::None => 1.0,
                }
            }
            Input::SinceLast => since(
                self.bot
                    .last_ran
                    .iter()
                    .find(|(k, _)| *k == kind)
                    .map(|(_, at)| *at),
            ),
            Input::SinceStarted => match self.bot.current {
                Some((k, _, started)) if k == kind => since(Some(started)),
                _ => 0.0,
            },
            Input::Current => match self.bot.current {
                Some((k, t, _)) if k == kind && t == target => 1.0,
                _ => 0.0,
            },
            _ => 0.0,
        }
    }

    /// A candidate of `kind` at `target`, scored by its tuning's
    /// considerations; `None` at 0.
    /// Why `kind` on `target` is not offered by [`Ctx::candidate`] now (the
    /// bench's trace of holds that stop being candidates).
    #[cfg(test)]
    pub(super) fn drop_reason(&self, kind: PlayKind, target: TargetRef) -> String {
        if self.set_aside(kind, target) {
            return "set aside".to_string();
        }
        if self.too_dry_for(kind) {
            return "dry".to_string();
        }
        let play = self.play(kind);
        let (score, why) = curve::score(&play.considerations, |input| self.input(input, kind, target));
        if score.is_zero() {
            let zero = why.parts.iter().find(|(_, _, s)| *s <= 0.0);
            return zero.map_or("zero score".to_string(), |(i, v, _)| format!("zero {i:?} ({v:.2})"));
        }
        if kind == PlayKind::Crossfire {
            // [fix-team D4] What took the choke's point: a held spot's line no longer held (its shooter died, it was seen
            // empty, it faded; a Breach's spot unheld), or a man's place forgotten and its `commit.crossfire_point_s` over.
            if self.point_of(target).is_none() {
                return match target {
                    TargetRef::ThreatSpot(_) => "crossfire: the held spot ended (its line is no longer held)",
                    TargetRef::Place(_) => "crossfire: the man's place is forgotten (crossfire_point_s over)",
                    _ => "crossfire: the choke has no point",
                }
                .to_string();
            }
            if self.view.mates_of(self.me.scope()).all(|p| p.place == self.me.place) {
                return "crossfire: no teammate alive".to_string();
            }
        }
        "its candidates() left it out".to_string()
    }

    /// Whether `kind` can possibly produce a non-zero candidate for this bot (independent of target):
    /// checks `dry && seeks_fight()` and every target-independent consideration in `self.play(kind).considerations`
    /// (`Health`, `SinceLast` cooldown, `BehindLate`, `Personality`, `Aggression`, etc.) before running
    /// expensive fine-spot or raycast scans. Pure and bit-exact with [`Self::candidate_with_rank`].
    fn bot_can_offer(&self, kind: PlayKind) -> bool {
        if self.too_dry_for(kind) {
            return false;
        }
        let play = self.play(kind);
        for c in &play.considerations {
            if matches!(
                c.input,
                Input::PathDist | Input::EnemiesNearTarget | Input::FriendsNearTarget | Input::Current
            ) {
                continue;
            }
            if c.eval(self.input(c.input, kind, TargetRef::None)).is_zero() {
                return false;
            }
        }
        true
    }

    fn candidate(
        &self,
        kind: PlayKind,
        target: TargetRef,
        slot: Option<u32>,
    ) -> Option<Candidate> {
        self.candidate_given(kind, target, slot, &[])
    }

    /// [`Ctx::candidate`] with the inputs `given` taken as these values
    /// (a running play's commitment leaves out what only its start needs).
    fn candidate_given(
        &self,
        kind: PlayKind,
        target: TargetRef,
        slot: Option<u32>,
        given: &[(Input, f32)],
    ) -> Option<Candidate> {
        self.candidate_with(kind, target, slot, &self.play(kind).considerations, given)
    }

    /// [threat.sniper_memory, #25b] An objective play's share of its score for its way through a remembered sniper's
    /// lanes (`SniperMemory::way_weight`): Collect, Escort and Intercept, the bot not carrying (its way home is its own,
    /// `collect::way_home`); 1 with no sniper spot held, the switch off, or no place for the target.
    fn sniper_way_weight(&self, kind: PlayKind, target: TargetRef) -> f32 {
        let Some(memory) = self.tuning.threat.sniper_memory else {
            return 1.0;
        };
        if !matches!(kind, PlayKind::Collect | PlayKind::Escort | PlayKind::Intercept)
            || self.view.objective().walk_is_objective(self.me)
            || self.team.orders.threat.sniper_regions.is_empty()
        {
            return 1.0;
        }
        let Some(to) = self.point_of(target) else {
            return 1.0;
        };
        let exposed_m = self.sniper_way_m(to);
        super::threat::sniper_way_tally::weighed(self.me.side, exposed_m);
        memory.way_weight(exposed_m)
    }

    /// [threat.concede] A play's share of its score for aiming into a conceded area (design-p1c §3: its target within the
    /// shooter's area or in his lanes, `Picture::conceded_at`): an objective or alarm play is weighed by
    /// `Concede::objective_weight`, never refused, so another objective
    /// goes first and the only one is not stalled (item 13). 1 with the switch off, nothing conceded, no place for the
    /// target, or a play for the bot itself (Retreat, Heal, Resupply).
    ///
    /// The same holds on a tried area for a try like the last (`concede::like_last`, design-p1c §3 "each retry must differ
    /// from the last"): the same lane within `retry_s` of a death there. A K2 job's play (its target the spot) is not a
    /// lone try: its job was checked against the last try when it opened.
    fn concede_weight(&self, kind: PlayKind, target: TargetRef, rank: Rank) -> f32 {
        use super::concede::{Tally, TryKind, like_last, tally};
        let Some(concede) = self.tuning.threat.concede else {
            return 1.0;
        };
        if !matches!(rank, Rank::Objective | Rank::Alarm) {
            return 1.0;
        }
        let offers = &self.team.orders.threat.concede;
        if (offers.conceded.is_empty() && offers.tried.is_empty())
            || self.team.orders.threat.held.is_empty()
            || matches!(kind, PlayKind::Retreat | PlayKind::Heal | PlayKind::Resupply)
        {
            return 1.0;
        }
        let Some(to) = self.point_of(target) else {
            return 1.0;
        };
        let rules = concede.rules();
        let weighed = if self.team.orders.threat.conceded_at(to).is_some() {
            Tally::ObjectiveWeighed
        } else if !matches!(target, TargetRef::ThreatSpot(_))
            && like_last(&self.team.orders.threat, to, self.me.feet, TryKind::Peek, self.now, &rules)
        {
            Tally::ObjectiveWeighedLike
        } else {
            return 1.0;
        };
        tally(self.me.side, weighed);
        concede.objective_weight()
    }

    /// [threat.sniper_memory] The metres of the straight way from the bot to `to` that lie in the held sensed snipers'
    /// lanes (`Picture::sniper_regions`, the regions their casts see), sampled every `threat::STEP_M` (as `way_home`
    /// weighs its ways: straight, the floors under them).
    fn sniper_way_m(&self, to: Vec3) -> f32 {
        let regions = &self.team.orders.threat.sniper_regions;
        if regions.is_empty() {
            return 0.0;
        }
        let (grid, map) = (&self.tactics.world.grid, self.tactics.regions());
        let from = self.me.feet;
        let step = super::threat::STEP_M;
        let steps = (from.distance_xz(to) / step).ceil().max(1.0) as usize;
        let inside = (1..=steps)
            .filter(|&k| {
                let p = from + (to - from) * (k as f32 / steps as f32);
                grid.locate(p, 1.5).is_some_and(|n| regions.binary_search(&map.of(n)).is_ok())
            })
            .count();
        inside as f32 * from.distance_xz(to) / steps as f32
    }

    /// A team job's candidate (K2, `threat::Job`): scored by the role, `ThreatTuning::job_score` times the
    /// health gate `health` (a play's own gate), in the objective band.
    fn job_candidate(&self, kind: PlayKind, target: TargetRef, slot: u32, health: f32) -> Option<Candidate> {
        let gate = [considerations::health_above(health)];
        let mut c = self.candidate_with_rank(kind, target, Some(slot), &gate, &[], Some(Rank::Objective))?;
        c.score = Score::new(c.score.get() * self.tuning.threat.job_score);
        (!c.score.is_zero()).then_some(c)
    }

    /// [`Self::job_candidate`] for a job role whose spot has a spot for it (`has_spot`; none: no candidate), the
    /// offer counted for the bench (`super::threat::offered`, the classes of a role let go unplayed).
    ///
    /// [owner-5] The offer's outcome also goes to the log ([`super::nav_log::Kind::Role`]): one line per role, spot,
    /// holding and outcome, so a role let go unplayed shows why it was not offered (or that it was, and lost).
    fn job_offer(&self, role: super::threat::Role, kind: PlayKind, target: TargetRef, slot: u32, health: f32, has_spot: bool) -> Option<Candidate> {
        use super::threat::{self, Offer};
        let c = if has_spot { self.job_candidate(kind, target, slot, health) } else { None };
        let offer = if !has_spot {
            Offer::NoSpot
        } else if c.is_some() {
            Offer::Offered
        } else if self.set_aside(kind, target) {
            Offer::SetAside
        } else if self.too_dry_for(kind) {
            Offer::Dry
        } else {
            Offer::LowHealth
        };
        threat::offered(self.me.place, role, offer);
        self.offers.borrow_mut().push((role, offer));
        // The holding the offer belongs to: a role given again is a new decision (Flank/Crossfire jobs and Breaches).
        let since = self
            .team
            .orders.threat
            .job_of(self.me.place)
            .and_then(|(job, r, _)| (r == role).then(|| job.holder(role)).flatten())
            .map(|h| h.since)
            .or_else(|| {
                super::breach::role_in(&self.team.orders.breaches, self.me.place).and_then(|(b, br)| match (role, br) {
                    (threat::Role::Crosser, super::breach::BreachRole::Crosser(k)) => Some(b.crossers[k].holder.since),
                    (threat::Role::Pinner, super::breach::BreachRole::Pinner) => b.pinner.map(|p| p.since),
                    _ => None,
                })
            });
        self.lines.push(
            super::nav_log::Kind::Role,
            Some(super::nav_log::key((threat::role_name(role), format!("{target:?}"), since, offer.name()))),
            super::nav_log::role_line(threat::role_name(role), target, kind, offer.name(), c.as_ref().map(|c| c.score.get())),
        );
        c
    }

    /// Whether a known enemy near `at` or `me.feet` (<= 14 m) has an active fair [`VulnerableCue`]
    /// and this bot is armed and healthy enough to press (`!dry && health >= 0.45`).
    fn vulnerable_near(&self, at: Vec3) -> bool {
        const RUSH_M: f32 = 14.0;
        !self.bot.dry
            && self.me.health >= 0.45
            && (self.team.nearest_vulnerable(at, self.now, RUSH_M).is_some()
                || self.team.nearest_vulnerable(self.me.feet, self.now, RUSH_M).is_some())
    }

    /// Whether a friendly frag blast near `at` (<= 15 m) is in its safe post-detonation swing window.
    fn flushed_near(&self, at: Vec3) -> bool {
        self.team.zone_flushed(at, self.now, 15.0)
            || self
                .team
                .orders.threat
                .held
                .iter()
                .any(|l| l.at.distance_xz(at) <= 15.0 && l.is_flushed(self.now))
    }

    /// Whether `kind` seeks a fight the bot has nothing left to fire in ([`BotFacts::dry`]). One that wins by its strike needs no round.
    fn too_dry_for(&self, kind: PlayKind) -> bool {
        self.bot.dry && kind.seeks_fight() && !self.view.objective().wins_by_strike(self.me)
    }

    /// Whether `kind` on `target` is set aside for this bot now: by its own failures (`BotFacts::set_aside`), and with
    /// [take.team_memory] a battery its team set aside (`collect::TeamTakes`).
    ///
    /// Never the roam of a bot whose side has no base: it draws its goal anew each time, none that no way led to lately, and with no round
    /// left the bot has no other play, as those that a team's falls back on need a base (it stood for up to 20 s with none).
    fn set_aside(&self, kind: PlayKind, target: TargetRef) -> bool {
        if kind == PlayKind::Roam && !self.me.side.has_base() {
            return false;
        }
        self.bot.set_aside.iter().any(|&(k, t, until)| k == kind && t == target && self.now < until)
            || (kind == PlayKind::Collect
                && matches!(target, TargetRef::Battery(b) if self.team.battery(b).is_some_and(|known| self.team.taking.takes.aside(b, known.at, self.now))))
    }

    /// [`Self::candidate_given`] scored by `considerations` instead of the play's own (the Heal play's
    /// graded rule has its curve in `HealTuning`).
    fn candidate_with(
        &self,
        kind: PlayKind,
        target: TargetRef,
        slot: Option<u32>,
        considerations: &[curve::Consideration],
        given: &[(Input, f32)],
    ) -> Option<Candidate> {
        self.candidate_with_rank(kind, target, slot, considerations, given, None)
    }

    fn candidate_with_rank(
        &self,
        kind: PlayKind,
        target: TargetRef,
        slot: Option<u32>,
        considerations: &[curve::Consideration],
        given: &[(Input, f32)],
        rank_override: Option<Rank>,
    ) -> Option<Candidate> {
        if self.set_aside(kind, target) || self.too_dry_for(kind) {
            return None;
        }
        if self.lone_into_cued(kind, target) {
            return None;
        }
        let play = self.play(kind);
        let rank = rank_override.unwrap_or(play.rank);
        #[cfg(test)]
        fairness::scoring(Some(kind));
        let (mut score, why) = curve::score(considerations, |input| {
            given
                .iter()
                .find(|(i, _)| *i == input)
                .map_or_else(|| self.input(input, kind, target), |&(_, value)| value)
        });
        if !score.is_zero() {
            score = Score::new(
                score.get() * self.sniper_way_weight(kind, target) * self.concede_weight(kind, target, rank) * self.lane_goal_weight(kind, target),
            );
        }
        #[cfg(test)]
        fairness::scoring(None);
        (!score.is_zero()).then(|| Candidate {
            kind,
            target,
            rank,
            score,
            why,
            slot: slot.map(|key| SlotKey { kind, key }),
        })
    }
}

/// With the battery cheat off: the batteries `side` cannot place, of
/// the mode's count (on the HUD): neither in a container (the HUD's
/// counts), nor carried by a teammate, nor believed lying somewhere.
pub(super) fn batteries_unaccounted(view: &MatchView, side: Side, known: &TeamKnowledge) -> usize {
    use super::view::BatteryState;
    let home: usize = view.containers.iter().map(|c| c.batteries).sum();
    let mut placed = 0;
    for (battery, state) in view.batteries.iter().enumerate() {
        match *state {
            // Counted by its container already.
            BatteryState::Home(_) => {}
            BatteryState::Carried(Some(carrier))
                if view.place(carrier).is_some_and(|p| p.side == side) =>
            {
                placed += 1;
            }
            _ if known.battery(battery).is_some() => placed += 1,
            _ => {}
        }
    }
    view.batteries
        .len()
        .saturating_sub(home)
        .saturating_sub(placed)
}

/// With the battery cheat off: whether battery spawner `index`'s spot is
/// worth a look for a team that knows `known`. In the battery mode the
/// batteries lie at spawners from the start and never come again, so a
/// spot once seen is done; in timed batteries one comes now and then by a
/// station, so a spot is looked at again after `spawner_recheck_ms`. A
/// spot where the team believes a battery lies needs no look.
pub(super) fn spawner_worth_checking(
    view: &MatchView,
    known: &TeamKnowledge,
    tactics: &Tactics,
    tuning: &Tuning,
    index: usize,
) -> bool {
    let Some(spawner) = tactics.world.map.battery_spawners.get(index) else {
        return false;
    };
    let fresh = match known.spawner_seen(index) {
        None => true,
        Some(seen) if view.objective().refills_on_a_clock() => {
            view.clock >= seen + tuning.sense.spawner_recheck_ms
        }
        Some(_) => false,
    };
    fresh
        && !known
            .loose.batteries
            .iter()
            .flatten()
            .any(|k| k.at.distance_xz(spawner.item) <= 2.0)
}

/// [Research] A capturer on its unit's stand is at the objective (`ObjectiveMap::busy_with_objective`).
impl super::objective::AtObjective for Running {
    fn at_objective(&self) -> bool {
        self.on_stand()
    }
}

impl Running {
    /// [anomaly batteries] Whether this is a Collect take inside an energy core's zones (`team::Commit::ZoneWalk`).
    pub(super) fn in_zone_take(&self) -> bool {
        matches!(self, Self::Collect(collect::State::ZoneTake(_)))
    }

    /// Whether this is a Collect play already committed inside `State::Take`.
    pub(super) fn in_take(&self) -> bool {
        matches!(self, Self::Collect(collect::State::Take { .. }))
    }

    /// [A394 (b)] Whether this, on `target` by `slot`, is to finish before another play: a Collect's take ([`collect::finishing`]), the
    /// artefact's by a bot its team sends ([`grab::finishing`]; a player alone has no slot), or its delivery ([`bring::finishing`]).
    pub(super) fn finishing(&self, target: TargetRef, slot: Option<SlotKey>, cx: &Ctx) -> bool {
        match self {
            Self::Collect(state) => collect::finishing(state, target, cx),
            Self::Grab(state) => slot.is_some() && grab::finishing(state, target, cx),
            Self::Bring(state) => bring::finishing(state, cx),
            _ => false,
        }
    }

    /// [Research] Whether this is a capturer inside its unit with its team's ring running (`capture::capturing`): held as a
    /// finishing take is (`team::Commit::Finish`).
    pub(super) fn capturing(&self, target: TargetRef, cx: &Ctx) -> bool {
        matches!(self, Self::Capture(state) if capture::capturing(state, target, cx))
    }

    /// [Research] The stand of a Capture inside its unit, going to it or on it (`capture::stand_of`).
    pub(super) fn capture_stand(&self) -> Option<Vec3> {
        match self {
            Self::Capture(state) => capture::stand_of(state),
            _ => None,
        }
    }

    /// The stops to which a guide who has this duty would lead the players if nobody noticed them on the way, or to
    /// which a man who carries a thing would go by himself.
    pub(super) fn wants_a_gap_to(&self, duty: Option<&duty::Duty>) -> Vec<Vec3> {
        match (self, duty.and_then(duty::Duty::lead)) {
            (Self::Lead(state), Some(lead)) => state.wants_a_gap_to(lead),
            (Self::Carry(state), _) => state.wants_a_gap_to(),
            _ => Vec::new(),
        }
    }

    /// The stop of his round at which a calm man stands.
    pub(super) fn stop_of_a_round(&self) -> Option<&round::Stop> {
        match self {
            Self::Round(state) => state.stands_at(),
            _ => None,
        }
    }

    /// Whether he stands at a stop of a route that has him keep his gun at the ready.
    pub(super) fn stands_with_gun_ready(&self) -> bool {
        let stop = match self {
            Self::Lead(state) => state.stands_at(),
            _ => self.stop_of_a_round(),
        };
        stop.is_some_and(|stop| stop.gun_ready)
    }

    /// Whether a man does this while nothing is wrong, and draws all of it from the play's own numbers.
    pub(super) fn is_a_calm_duty(&self) -> bool {
        matches!(self, Self::Sentry(_) | Self::Round(_))
    }

    /// Whether a man does this on his feet: his duty, which he has only while nothing is wrong (`drive/on_foot.rs`).
    pub(super) fn goes_on_foot(&self) -> bool {
        matches!(self, Self::Sentry(_) | Self::Round(_) | Self::Follow(_) | Self::Lead(_) | Self::Carry(_) | Self::Shelter(_))
    }

    /// Whether he goes with the players or before them: they need him where they are.
    pub(super) fn goes_with_the_players(&self) -> bool {
        matches!(self, Self::Follow(_) | Self::Lead(_))
    }

    /// [Research] Whether this is a Capture still walking to its stand or watch spot, the bot at `feet`
    /// (`capture::arriving`).
    pub(super) fn capture_arriving(&self, feet: Vec3) -> bool {
        matches!(self, Self::Capture(state) if capture::arriving(state, feet))
    }

    /// [Research] Whether this is a Capture on its stand: busy for the team's jobs (`capture::on_stand`).
    pub(super) fn on_stand(&self) -> bool {
        matches!(self, Self::Capture(state) if capture::on_stand(state))
    }

    /// [Research] Whether the bot `me` waits at the post this play on `target` sent it to: a unit's cover on its spot with a mate
    /// inside (`capture::at_post`). A waiting bot has the time for its trap habit (`traps::habit::gate`).
    pub(super) fn at_post(&self, target: TargetRef, me: &PlaceView, view: &MatchView) -> bool {
        matches!(self, Self::Capture(state) if capture::at_post(state, target, me, view))
    }

    /// Whether the play is a hold still walking to the spot it holds from
    /// (`commit.hold_to_arrival`).
    pub(super) fn travelling(&self) -> bool {
        matches!(
            self,
            Self::Crossfire(crossfire::State::Going { .. })
                | Self::HoldExit(hold_exit::State::Going { .. })
                | Self::Cut(cut::State::Going { .. })
        )
    }

    /// The human route a Roam or Raid::Via run, or a Capture's way to its unit (`objective_way`), is on: the side's
    /// route number and when it was drawn/priced.
    pub(super) fn route_claim(&self) -> Option<(usize, u32)> {
        match self {
            Self::Roam(roam::State::Route { route, drawn, .. }) => Some((*route, *drawn)),
            Self::Raid(raid::State::Via { route: Some(route), priced, .. }) => Some((*route, *priced)),
            Self::Capture(capture::State::ByRoute { via, .. }) => Some(via.claim()),
            _ => None,
        }
    }

    /// What the step set aside for the play itself, each until when ([`BotFacts::set_aside`]), handed over once.
    pub(super) fn take_set_aside(&mut self) -> Vec<(PlayKind, TargetRef, u32)> {
        match self {
            Self::Strike(state) => state.take_set_aside(),
            _ => Vec::new(),
        }
    }

    /// What the play did at the stay of the man it goes for, if it goes for one who stays: kept over its runs (`memory::BotState::at_stay`).
    pub(super) fn at_stay(&self) -> Option<&at_stay::AtStay> {
        match self {
            Self::Prowl(state) => state.at_stay(),
            Self::Intercept(state) => state.at_stay(),
            _ => None,
        }
    }

    /// The state's step name, for the trace.
    pub(super) fn step_name(&self) -> String {
        let text = format!("{self:?}");
        // Intercept's is a state of its own inside the play's, by what its man's hands can do.
        let inside = if matches!(self, Self::Intercept(_)) { 2 } else { 1 };
        text.split(['(', '{', ' ', ','])
            .nth(inside)
            .unwrap_or("")
            .trim()
            .to_owned()
    }
}

/// Every play's candidates for the bot.
pub(super) fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    #[cfg(test)]
    let scored_before = out.len();
    own_candidates(cx, out);
    behind_holds(cx, out);
    skill_shares(cx, out);
    #[cfg(test)]
    super::bench_work::add(super::bench_work::Work::Plays, (out.len() - scored_before) as u64);
}

/// [fix-team 5] The advanced tactic a candidate of `kind` on `target` is (`LOSING-TEAM-ROOT-CAUSE.md` §6.4 T1-T4), if it is
/// one: a flank or a crossfire of the bot's own (a job's flanker or pinner and a Breach's pin are on a held spot: team play,
/// not scaled), a cut or an ambush, a sneak.
fn advanced(kind: PlayKind, target: TargetRef) -> Option<crate::v026g::bots::tuning::Tactic> {
    use crate::v026g::bots::tuning::Tactic;
    match (kind, target) {
        (PlayKind::Flank | PlayKind::Crossfire, TargetRef::ThreatSpot(_)) => None,
        (PlayKind::Flank, _) => Some(Tactic::Flank),
        (PlayKind::Crossfire, _) => Some(Tactic::Crossfire),
        (PlayKind::Cut | PlayKind::Ambush, _) => Some(Tactic::Cut),
        (PlayKind::Sneak, _) => Some(Tactic::Sneak),
        (PlayKind::Roam | PlayKind::Collect | PlayKind::Intercept | PlayKind::Escort | PlayKind::Retreat
        | PlayKind::CoverHuman | PlayKind::PairUp | PlayKind::HoldExit | PlayKind::LateDenial | PlayKind::GuardLead
        | PlayKind::Trade | PlayKind::Heal | PlayKind::Hunt | PlayKind::Station | PlayKind::Raid | PlayKind::Buddy
        | PlayKind::Resupply | PlayKind::Breach | PlayKind::TrapSpot | PlayKind::Capture | PlayKind::Contest
        | PlayKind::Grab | PlayKind::Evade | PlayKind::Strike | PlayKind::Prowl | PlayKind::Bring | PlayKind::Sentry | PlayKind::LookInto | PlayKind::Round
        | PlayKind::Follow | PlayKind::Lead | PlayKind::Carry | PlayKind::Shelter, _) => None,
    }
}

/// [fix-team 5 `skill.tactics`] The advanced tactics' candidates scored times their share at the bot's skill (dual utility:
/// one more weight on the play's own considerations, so a scaled tactic stays in its band; over 1 the miss `1 - score`
/// is divided by the share instead, so a score stays under 1 and keeps its order). At the design's
/// `today` (0.6) every share is exactly 1 and nothing changes; the team play is never scaled.
fn skill_shares(cx: &Ctx, out: &mut [Candidate]) {
    let Some(tactics) = cx.tuning.skill.tactics else {
        return;
    };
    for c in out.iter_mut() {
        let Some(tactic) = advanced(c.kind, c.target) else {
            continue;
        };
        let share = tactics.share(tactic, cx.bot.skill);
        if share < 1.0 {
            c.score = Score::new(c.score.get() * share);
        } else if share > 1.0 {
            // [review of #2189] Over 1 the miss shrinks instead: monotone, at most 1, no ties at the cap, the score itself at 1.
            c.score = Score::new(1.0 - (1.0 - c.score.get()) / share);
        }
    }
}

/// [A297 item 2 `tdm.behind_holds`] In TDM, a team behind on points weighs Crossfire and HoldExit up and Cut down.
fn behind_holds(cx: &Ctx, out: &mut [Candidate]) {
    let Some(rule) = cx.tuning.tdm.behind_holds else {
        return;
    };
    if cx.view.objective().score() != Some(crate::v026g::bots::objective::ScoreKind::Tickets) {
        return;
    }
    let Some(points) = cx.view.standing.points(cx.me.side) else {
        return;
    };
    let behind = rule.behind(points.ours, points.theirs);
    if behind <= 0.0 {
        return;
    }
    for c in out.iter_mut() {
        if let Some(factor) = rule.factor(c.kind, behind) {
            let before = c.score.get();
            c.score = Score::new(before * factor);
            log::trace!(
                "tdm.behind_holds: bot {} {:?} score {:.3} -> {:.3} (behind {:.2}, factor {:.2})",
                cx.me.place,
                c.kind,
                before,
                c.score.get(),
                behind,
                factor
            );
        }
    }
}

/// A play's default tuning.
pub(super) fn default_tuning(kind: PlayKind) -> PlayTuning {
    (kind.play().tuning)()
}

/// A play's numbers and their defaults.
pub(super) fn numbers(kind: PlayKind) -> &'static [Num] {
    kind.play().numbers
}

/// Shared considerations (research B3 rule 3): the catalogue every play's
/// tuning draws from.
pub(super) mod considerations {
    use crate::v026g::bots::curve::{Consideration, Curve, Input};


    /// Nearer is better, out to `far` metres.
    pub(crate) fn near(far: f32) -> Consideration {
        Consideration::new(Input::PathDist, 0.0, far, Curve::Poly { k: 0.7 }).inverted()
    }

    /// Healthy enough: 0 under `low`.
    pub(super) fn health_above(low: f32) -> Consideration {
        Consideration::new(Input::Health, low, low + 0.01, Curve::Step { at: 0.5 })
    }

    /// The personality's weight for the play's family (0.5 to 2 → 0.25 to 1).
    pub(crate) fn personality() -> Consideration {
        Consideration::new(Input::Personality, 0.0, 2.0, Curve::Linear)
    }

    /// Not again within `s` seconds of the last run.
    pub(super) fn cooldown(s: f32) -> Consideration {
        Consideration::new(Input::SinceLast, 0.0, s, Curve::Step { at: 1.0 })
    }

    /// Kept a while once taken (commitment), up to `s` seconds of runtime,
    /// then less and less.
    pub(super) fn runtime(s: f32) -> Consideration {
        Consideration::new(
            Input::SinceStarted,
            0.0,
            s,
            Curve::Piecewise {
                points: vec![(0.0, 1.0), (0.8, 1.0), (1.0, 0.05)],
            },
        )
    }

    /// A play that pushes into the enemy (a raid, a sneak, a flank): more
    /// as the team's aggression rises ([`Input::Aggression`]: behind on
    /// points, and the more so the less time is left), 0.7 at an even
    /// match. The owner's word after the first matches against the real
    /// game (2026-10-16): the team that loses should be more aggressive.
    pub(super) fn pushing() -> Consideration {
        Consideration::new(
            Input::Aggression,
            0.0,
            1.0,
            Curve::Piecewise {
                points: vec![(0.0, 0.4), (0.5, 0.7), (1.0, 1.0)],
            },
        )
    }

    /// A play that holds a spot and waits (a crossfire, an exit, a cut, an
    /// ambush): less as the team's aggression rises, 0.85 at an even
    /// match.
    pub(super) fn holding() -> Consideration {
        Consideration::new(
            Input::Aggression,
            0.0,
            1.0,
            Curve::Piecewise {
                points: vec![(0.0, 1.0), (0.5, 0.85), (1.0, 0.45)],
            },
        )
    }

    /// A play that holds a spot and waits, for a team behind late in the
    /// match ([`Input::BehindLate`]): less and less, and none when far
    /// behind with little time left, so its bots push for points (a raid,
    /// late denial, a fetch, else forward: the hold plays are of the fight
    /// band, which beats any play of the roam band whatever its score).
    pub(super) fn not_behind_late() -> Consideration {
        Consideration::new(
            Input::BehindLate,
            0.0,
            1.0,
            Curve::Piecewise {
                points: vec![(0.0, 1.0), (0.5, 0.6), (0.8, 0.0), (1.0, 0.0)],
            },
        )
    }

    /// A team modifier, from `lo` (at 0) to 1.
    pub(super) fn modifier(input: Input, lo: f32) -> Consideration {
        Consideration::new(
            input,
            0.0,
            1.0,
            Curve::Piecewise {
                points: vec![(0.0, lo), (1.0, 1.0)],
            },
        )
    }
}

#[cfg(test)]
pub(super) mod tests;
