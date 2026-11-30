//! The plays (`player_bots_behaviour.md` §3) and how they are chosen and
//! run (`player_bots_research.md` B1 points 3-4, B3 rules against
//! spaghetti, B4 "plays as data and functions").
//!
//! - One file per play, each with the same parts: `NUMBERS` (its tunable
//!   numbers and their defaults), `tuning()` (its rank band and default
//!   considerations), `candidates()` (scoring each target it could take),
//!   `State`, `start()` and `step()` (a small state machine) and its tests.
//! - [`PlayKind`] keys the tuning, the logs and the tests; [`Running`]
//!   holds the running play's state; the `match`es below dispatch, and a
//!   play added and not dispatched is a compile error.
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

pub mod ambush;
pub mod answer;
pub mod breach;
pub mod buddy;
pub mod clear_first;
pub mod collect;
pub mod cover_human;
pub mod crossfire;
pub mod cut;
pub mod escort;
pub mod flank;
pub mod goals;
pub mod guard_lead;
pub mod heal;
pub mod hold_exit;
pub mod hunt;
pub mod intercept;
pub mod late_denial;
pub mod memo;
pub mod memory;
pub mod pair_up;
pub mod raid;
pub mod resupply;
pub mod retreat;
pub mod roam;
pub mod sneak;
pub mod station;
pub mod trade;
pub mod trap_spot;
pub mod watch;
pub mod zone_take;

use std::borrow::Cow;

use mapdata::Vec3;
use serde::{Deserialize, Serialize};

use super::curve::{self, Explain, Input, Score};
use super::fairness;
use super::know::{Memory, Source, TeamKnowledge, Track};
use super::reflex::WeaponKind;
use super::rng::Rng;
use super::pools::Pools;
use super::signals::{MatchSignals, Mods};
use super::stock::Pantry;
use super::tactics::Tactics;
use super::tuning::{Personality, PlayTuning, Tuning};
use super::view::{MatchView, Place, PlaceView, SoundKind};

/// The rank bands, highest first: a candidate of a higher band beats any
/// of a lower one (research B1 point 3); the commander counts an
/// objective its curves all but rule out as roam (`team::Bands`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rank {
    Roam,
    Fight,
    Objective,
    Alarm,
}

/// The plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayKind {
    /// Play 17: go forward by the ways humans go; the default.
    Roam,
    /// Pick up a battery lying about and bring it home (the battery
    /// modes' point; §4 "our carrier killed").
    Collect,
    /// Play 1.
    Ambush,
    /// Play 2, and the answer to a theft (§4).
    Intercept,
    /// Play 3.
    Escort,
    /// Play 4.
    Sneak,
    /// Play 8: an enemy holding an angle is flanked.
    Flank,
    /// Play 9.
    Crossfire,
    /// Play 10: a wounded bot falls back to resupply.
    Retreat,
    /// Play 12.
    CoverHuman,
    /// Play 13: never alone against the top player.
    PairUp,
    /// Play 15.
    HoldExit,
    /// Play 16.
    LateDenial,
    /// Play 18.
    GuardLead,
    /// Play 21: a partner's death is traded on the spot.
    Trade,
    /// Play 22.
    Heal,
    /// Team Deathmatch's endgame: the enemy cannot respawn; hunt the last
    /// of them.
    Hunt,
    /// Timed batteries: by a station when its battery comes.
    Station,
    /// Play 24: take a battery out of the enemy's container and bring it
    /// home, while their container is weakly held.
    Raid,
    /// Play 25: the follower of a bot pair keeps with its leader.
    Buddy,
    /// Play 26: hold a side angle on the enemy's best way where it comes
    /// into our half.
    Cut,
    /// Play 27: hold USE on the team's resupply box when short of rounds.
    Resupply,
    /// Play 28: a teammate whose weapon reaches him answers a sniper the team sensed.
    Answer,
    /// A crosser of a Breach on a held spot (`threat.breach`, design-p1c §1): gather out of his lanes, go on one tick, hold.
    Breach,
    /// [A324] The camper trap job's bot (`traps.camper_job`): to the way in of a place an enemy holds, crouched where that hides
    /// it, and stays there crouched while it puts a trap down.
    TrapSpot,
}

impl PlayKind {
    pub const ALL: [Self; 25] = [
        Self::Roam,
        Self::Collect,
        Self::Ambush,
        Self::Intercept,
        Self::Escort,
        Self::Sneak,
        Self::Flank,
        Self::Crossfire,
        Self::Retreat,
        Self::CoverHuman,
        Self::PairUp,
        Self::HoldExit,
        Self::LateDenial,
        Self::GuardLead,
        Self::Trade,
        Self::Heal,
        Self::Hunt,
        Self::Station,
        Self::Raid,
        Self::Buddy,
        Self::Cut,
        Self::Resupply,
        Self::Answer,
        Self::Breach,
        Self::TrapSpot,
    ];

    /// The personality family whose weight the play's `Personality`
    /// consideration reads.
    pub fn family(self) -> Family {
        match self {
            Self::Ambush | Self::HoldExit | Self::GuardLead | Self::Crossfire | Self::Cut | Self::Answer => {
                Family::Hold
            }
            Self::Intercept | Self::Trade | Self::LateDenial | Self::Hunt | Self::Breach => Family::Push,
            Self::Sneak | Self::Flank | Self::Raid => Family::Sneak,
            Self::Escort | Self::CoverHuman | Self::PairUp | Self::Buddy => Family::Support,
            Self::Roam
            | Self::Collect
            | Self::Retreat
            | Self::Heal
            | Self::Station
            | Self::Resupply
            | Self::TrapSpot => Family::None,
        }
    }
}

impl PlayKind {
    /// A play whose point is a fight: to wait for an enemy, go at one or
    /// stand by a teammate against one. A dry bot (nothing to fire) takes
    /// none of them; it still collects, carries, escorts, raids, stations
    /// and roams (match 0x5402a730: 4 of the human's 19 kills were of dry
    /// bots).
    pub fn seeks_fight(self) -> bool {
        matches!(
            self,
            Self::Ambush
                | Self::Intercept
                | Self::Flank
                | Self::Crossfire
                | Self::PairUp
                | Self::HoldExit
                | Self::GuardLead
                | Self::Trade
                | Self::Hunt
                | Self::Cut
                | Self::Answer
                | Self::Breach
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Hold,
    Push,
    Sneak,
    Support,
    None,
}

/// What a play is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TargetRef {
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
}

/// A play's claim that only one bot of a team may hold (research B1
/// "smart objects": "never two bots on one ambush" is slot ownership).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotKey {
    pub kind: PlayKind,
    pub key: u32,
}

/// A play a bot could take, scored.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub kind: PlayKind,
    pub target: TargetRef,
    pub rank: Rank,
    pub score: Score,
    pub why: Explain,
    pub slot: Option<SlotKey>,
}

/// How fast a body goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Walk,
    /// Sprint where the way allows.
    Run,
    /// Sprint where the way allows and no known danger lies ahead on the path: the bot's own gate (`pace.rs`, `pace.calm_sprint`)
    /// walks it for one, as `Ctx::pace_toward` did for the play. The plays that run on purpose (a chase, a retreat) hand `Run`.
    Cruise,
    /// `Cruise`, to a destination: with `pace.goal_clause` the gate also walks the last `pace.goal_walk_m` metres to it when a known danger is within the ring of
    /// the destination, as the plays' own rule did (a battery's stand, a cut point, a hold spot). A play that goes by a waypoint hands `Cruise`.
    Arrive,
    /// Crouched.
    Sneak,
    /// Out of somewhere first (a grenade's blast, a damage zone's floor): the sprint wherever the way allows, on a short route and with
    /// no wait to face it (`motor::Gait::Escape`), and what of the reflex's wish slows the legs is let go by the reason
    /// ([`super::drive`], `escape_legs`).
    Escape(EscapeWhy),
}

/// Why a body is escaping ([`Pace::Escape`]): the reason decides what the reflex keeps while the legs run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeWhy {
    /// Out of a grenade's blast.
    Grenade,
    /// Off a floor a damage zone hurts.
    Zone,
}

/// Where a body looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// The way it goes.
    Path,
    /// At a point (a pickup point held, a door watched), moving or not:
    /// the view goes a metre above it, at a body's height.
    At(Vec3),
    /// At the point itself: an object to use, which the use's ray from the
    /// eye must hit (`base_player::detect_usable_object`, 2 m, PROVEN), as
    /// a battery lying on the floor.
    Use(Vec3),
    /// About, as a body standing guard.
    Around,
}

impl Look {
    /// At a container's use box, from its use point (`Container::use_point`,
    /// the box's middle less a metre): a put-in or a steal.
    pub fn use_box(at: Vec3) -> Self {
        Self::Use(at + Vec3::new(0.0, 1.0, 0.0))
    }
}

/// Where a body goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    Stay,
    To { at: Vec3, within_m: f32 },
}

/// What a play wants of the body until its next step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Intent {
    pub go: Go,
    pub pace: Pace,
    pub crouch: bool,
    pub look: Look,
    /// Keys pressed for one tick, then let go (use, drop, spot, quick use).
    pub press: u32,
    /// Keys held while the intent lasts (a grenade until it is thrown).
    pub hold: u32,
    /// Whether the reflex may fire (a carrier cannot; a sneak holds fire
    /// till seen).
    pub fire: bool,
    /// The play let go of its battery (`collect`'s `LetGo`): the reflex
    /// may fire though the view, up to 2 s late, still shows it carried.
    pub let_go: bool,
    /// The goal is in the enemy base (their container): their spawn area
    /// is open to the route (`Tactics::allowed`).
    pub objective: bool,
    /// The goal is a step or two off in a line the play vouches for (a
    /// take's stand round a battery, a step back out of a nook): walked to
    /// by keys each tick, no route (`Motor::step_to`).
    pub straight: bool,
    /// Standing or stepping on a zone's floor is the play's own choice (a
    /// battery's crossing, `collect`, which weighs the damage): no way out
    /// of the zone is walked for it while it has no goal.
    pub zone_ok: bool,
    /// A take's stand this step gave up at (`collect`): the bot keeps it,
    /// so its next take of that battery stands elsewhere.
    pub failed_stand: Option<collect::FailedStand>,
    /// The resupply zone at this index of `MapData::zones` finished its
    /// top-up this step (`resupply`): the bot's kit gives the rounds to its
    /// stack.
    pub resupplied: Option<usize>,
    /// How near an exact spot (a goal within 0) the walk goes on to, metres: `None` ends it where every walk ends
    /// ([`Feel::arrive_m`]). The jump test's walk to a start asks for a body within 0.3 m of it.
    pub exact_arrive_m: Option<f32>,
    /// [take.on_the_move] The position of a lying battery to press USE at on the first tick the view ray meets its box
    /// (`drive::press_on_meet`, tested each tick only while this is set): the client starts a use on the key's down edge when
    /// its one view ray meets the object (`apply_new_input` 0x2D86E0, `detect_usable_object` 0x2D84C0, PROVEN), so the press is
    /// the tick's, not the play step's.
    pub use_on_meet: Option<Vec3>,
}

impl Intent {
    pub fn stay() -> Self {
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
            zone_ok: false,
            failed_stand: None,
            resupplied: None,
            exact_arrive_m: None,
            use_on_meet: None,
        }
    }

    /// Bound for the enemy base (their container).
    pub fn into_base(self) -> Self {
        Self {
            objective: true,
            ..self
        }
    }

    pub fn to(at: Vec3, pace: Pace) -> Self {
        Self {
            go: Go::To { at, within_m: 1.0 },
            pace,
            crouch: pace == Pace::Sneak,
            look: Look::Path,
            ..Self::stay()
        }
    }

    pub fn looking(self, look: Look) -> Self {
        Self { look, ..self }
    }

    pub fn crouched(self) -> Self {
        Self {
            crouch: true,
            ..self
        }
    }

    pub fn pressing(self, keys: u32) -> Self {
        Self {
            press: self.press | keys,
            ..self
        }
    }

    /// [take.on_the_move] USE pressed on the first tick the view ray meets the battery lying at `at` ([`Self::use_on_meet`]).
    pub fn pressing_use_on_meet(self, at: Vec3) -> Self {
        Self {
            use_on_meet: Some(at),
            ..self
        }
    }

    pub fn within(self, within_m: f32) -> Self {
        match self.go {
            Go::To { at, .. } => Self {
                go: Go::To { at, within_m },
                ..self
            },
            Go::Stay => self,
        }
    }

    /// Walked to straight by keys ([`Intent::straight`]).
    pub fn straight(self) -> Self {
        Self {
            straight: true,
            ..self
        }
    }

    pub fn hold_fire(self) -> Self {
        Self {
            fire: false,
            ..self
        }
    }

    /// On a zone's floor by choice ([`Intent::zone_ok`]).
    pub fn zone_ok(self) -> Self {
        Self {
            zone_ok: true,
            ..self
        }
    }

    /// The battery let go of ([`Intent::let_go`]).
    pub fn let_go(self) -> Self {
        Self {
            let_go: true,
            ..self
        }
    }
}

/// What a step says.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Continue(Intent),
    /// Finished as it should.
    Done(&'static str),
    /// Given up.
    Failed(&'static str),
}

/// A bot's facts the plays read besides the match.
#[derive(Clone, Debug)]
pub struct BotFacts<'a> {
    pub personality: &'a Personality,
    /// [fix-team 5] The skill it took at its last spawn (`Bot::skill`): what the advanced tactics' shares read
    /// ([`advanced`], `SkillTactics`).
    pub skill: f32,
    /// The kind of its weapon 1 (`Bot::weapon`), where known.
    pub weapon: Option<WeaponKind>,
    /// The kind of every place's weapon 1 as the match knows it (`Bots::set_weapons`): the sniper the team sensed is
    /// known for one by his weapon (play 28).
    pub weapons: &'a [Option<WeaponKind>],
    /// Its map side (spawn team), if known.
    pub side: Option<i32>,
    /// Its present play, target and when it started.
    pub current: Option<(PlayKind, TargetRef, u32)>,
    /// When it last ran each play.
    pub last_ran: &'a [(PlayKind, u32)],
    /// Its partner (play 21), if it has one.
    pub partner: Option<Place>,
    /// Whether the partner has it for partner too (a pair, play 25); a
    /// team's odd bot partners one way, for its trades only.
    pub paired: bool,
    /// Medkits it used this life (quick use 1 pressed): the tip's count, which the Heal play and Retreat go by
    /// while `HealTuning::on` is off.
    pub medkits_used: u8,
    /// The drugs of its kits (`stock.rs`), which they go by with it on.
    pub pantry: &'a Pantry,
    /// Its health pools as the last world showed them (`pools.rs`); none
    /// before the first.
    pub pools: Option<Pools>,
    /// What it wears against a zone's hits (F2, `zone_cost.rs`).
    pub zone_armour: &'a std::sync::Arc<super::zone_cost::ZoneArmour>,
    /// Goals its searches proved no way to lately, and until when.
    pub no_way_to: &'a [(Vec3, u32)],
    /// Plays that failed at once at a target, and until when they are
    /// not taken there again ([`SET_ASIDE_MS`]).
    pub set_aside: &'a [(PlayKind, TargetRef, u32)],
    /// Stands its takes of batteries gave up at lately (`collect`).
    pub failed_stands: &'a [collect::FailedStand],
    /// [take.world_stand] The feet the latest world put the body at, and its time (`Bot::world_feet`).
    pub world_feet: Option<(Vec3, u32)>,
    /// [take.on_the_move] The battery position and tick of the USE the drive pressed for [`Intent::use_on_meet`]
    /// (`Bot::use_pressed`); none once the play asks for no such press.
    pub use_pressed: Option<(Vec3, u32)>,
    /// Nothing left to fire ([`super::reflex::Reflex::dry`]): it takes no
    /// play that seeks a fight ([`PlayKind::seeks_fight`]).
    pub dry: bool,
    /// Its weapon 1's ammo and what a resupply could bring it to
    /// ([`Input::Ammo`], `resupply`).
    pub ammo: super::guns::Ammo,
    /// The goal its motor walks a crossing or a ring's walk out to, across
    /// zones on all match (`crossing.rs`), while it has a route there.
    pub crossing: Option<Vec3>,
    /// Where its Crossfire's enemy was when the play began, and when
    /// (`commit.crossfire_point`).
    pub held_choke: Option<(Place, Vec3, u32)>,
    /// [A320 `threat.camp_flank`] Its flank route's metres left to its firing floor (`Running::route_left_m`), if it walks one.
    pub route_left_m: Option<f32>,
    /// [A320] Its flank route's whole length, m (`Running::route_total_m`), if it walks one.
    pub route_total_m: Option<f32>,
    /// [threat.concede, item 15] Its last hit from a shooter it sensed (`Reflex::last_hit`).
    pub hit: Option<super::concede::Hit>,
}

/// A play that fails this soon after it starts ...
pub const QUICK_FAIL_MS: u32 = 2_000;
/// ... is not taken at that target again for this long: no play taken and
/// dropped every poll ("ends GuardLead: no spot with a sight line" four
/// times a second in the owner's match of 2026-10-16).
pub const SET_ASIDE_MS: u32 = 8_000;

/// Whether each threat has a teammate of his own to cover him: `sees[t][m]`
/// is whether teammate `m` may cover threat `t`. The first threat left
/// free by the largest one-to-one match (augmenting paths; a few of each),
/// if any.
pub fn cover_each(sees: &[Vec<bool>]) -> Option<usize> {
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
pub const SEEN_NOW_MS: u32 = 700;

/// The known enemies a target's [`Input::EnemiesNearTarget`] counts are within this of it, metres.
pub const ENEMIES_NEAR_M: f32 = 25.0;

/// [take.known_threats] An enemy a take waits for ([`Ctx::take_threat`]): who, and how the bot has him.
///
/// A struct with `who` outside the enum, not an enum whose two variants each carry him: the project's nightly (rustc
/// 1.98.0-nightly 2026-05-29, LLVM 22.1.6) has rust-lang/rust#159035 (LLVM #208611), where `None` of an `Option` of such
/// an enum is tagged -1 and a pass turns the read of the variant's field into a load at the tag times the field's stride:
/// `Option<TakeThreat>::map` read 2^32-1 strides past the stack and the wooden-crate test died (SIGSEGV, the load at
/// `rsp+0xc0+rax*8` with `rax` 0xffffffff, before the `None` test).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TakeThreat {
    pub who: Place,
    pub by: ThreatBy,
}

/// [take.clear_first] A loose battery an enemy holds ([`Ctx::held_battery`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeldBattery {
    pub battery: usize,
    pub at: Vec3,
    pub threat: TakeThreat,
}

/// How a take's threat is had ([`TakeThreat`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ThreatBy {
    /// Seen now ([`SEEN_NOW_MS`]) within `exposed_m` of the bot with his shot reaching it: the fight first (the reflex aims).
    Sight,
    /// Known by the battery: his last spot from the team's own senses, `at`, and when it was sensed, `sensed`, while it lives
    /// ([`Ctx::spot_lives`]), within `exposed_m` of the battery.
    Spot { at: Vec3, sensed: u32 },
}

/// What a play sees: the match, the bot, its knowledge, the team's, the
/// signals and modifiers, the map's tactics and the tuning.
pub struct Ctx<'a> {
    pub now: u32,
    pub view: &'a MatchView,
    pub me: &'a PlaceView,
    pub bot: BotFacts<'a>,
    pub memory: &'a Memory,
    pub team: &'a TeamKnowledge,
    pub sig: &'a MatchSignals,
    pub mods: &'a Mods,
    pub tactics: &'a Tactics,
    pub tuning: &'a Tuning,
    /// The match's kept answers to costly questions of the map (`memo`).
    pub memo: &'a memo::Memo,
    /// [owner-5] The log's lines the plays write while asked (why an offer or a battery was refused): for the bot's
    /// `NavLog` once the poll lets go of it. Written, never read back by a decision.
    pub lines: super::nav_log::Lines,
    /// [A391] The job role offers the commander's poll made (`job_offer`, from the plays' candidates), for the bot's
    /// [`super::threat::LastOffers`] once the poll lets go of the bots. Written, never read back by a decision.
    pub offers: std::cell::RefCell<Vec<(super::threat::Role, super::threat::Offer)>>,
}

/// [bot traps] The nav lines' key of [`Ctx::never_a_way`]'s refusals, with the goal's region in the low bits.
const REACH_LINE_KEY: u64 = 0x7265_6163_0000_0000;

impl Ctx<'_> {
    /// This bot in a pocket with its goal out of it, escaping or given up
    /// (`escape.rs`).
    pub fn trapped(&self) -> Option<super::escape::Trapped> {
        self.tactics.escapes.trapped(self.me.place)
    }

    /// The bot of `place` (a teammate) trapped in a pocket, if it is.
    pub fn teammate_trapped(&self, place: Place) -> Option<super::escape::Trapped> {
        self.tactics.escapes.trapped(place)
    }

    /// Whether the floor at `at` is in a pocket: no walk leads back out
    /// (`WalkGrid::pocket_of`).
    pub fn in_pocket(&self, at: Vec3) -> bool {
        let grid = &self.tactics.world.grid;
        grid.locate(at, 1.5)
            .is_some_and(|node| grid.in_pocket(node))
    }

    /// Whether the pocket at `at` has a way out this bot's team takes now
    /// (`escape::way_out`): a standing jump, or one a teammate got out by;
    /// `carrying`: for a bot that will carry a battery out (never a sprint
    /// jump). Out of any pocket: true.
    pub fn escape_known(&self, at: Vec3, carrying: bool) -> bool {
        let grid = &self.tactics.world.grid;
        grid.locate(at, 1.5)
            .and_then(|node| grid.pocket_of(node))
            .is_none_or(|pocket| {
                super::escape::way_out(grid, &self.tactics.escapes, self.me.team, pocket, carrying)
            })
    }

    /// [Gap 4] Its own health for a decision: the lethal pool nearest its end with `heal.lethal_health` and its pools
    /// known, else the body pool ([`super::pools::own_health`]).
    pub fn health(&self) -> f32 {
        super::pools::own_health(self.bot.pools, self.me.health, self.tuning.heal.lethal_health)
    }

    /// The play's tuning.
    pub fn play(&self, kind: PlayKind) -> Cow<'_, PlayTuning> {
        self.tuning
            .plays
            .get(&kind)
            .map(Cow::Borrowed)
            .unwrap_or_else(|| Cow::Owned(default_tuning(kind)))
    }

    /// A play's number (its tuning's, else its default).
    pub fn num(&self, kind: PlayKind, name: &str) -> f32 {
        self.tuning.number(kind, name)
    }

    /// What a decision weighs a zone's cost against (F2): the body pool and the raw hit as they always
    /// were, or, with `HazardTuning::zone_pools` routed, the pools the bot has and the armour it wears.
    pub fn budget(&self) -> super::zone_cost::Budget {
        // The body pool is the world's latest (enemy fire counts); the others the pools' last.
        super::zone_cost::Budget::of_bot(self.tuning.hazard.zone_pools, self.me.health, self.bot.pools, self.bot.zone_armour)
    }

    /// The point a target stands for, if it has one.
    pub fn point_of(&self, target: TargetRef) -> Option<Vec3> {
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
                .side
                .and_then(|side| self.enemy_side(side))
                .and_then(|enemy| self.tactics.exits(enemy).get(index).copied()),
            TargetRef::ThreatSpot(id) => self.team.threat.line(id).map(|l| l.at),
            TargetRef::Spawner(index) => self
                .tactics
                .world
                .map
                .battery_spawners
                .get(index)
                .map(|s| s.item),
        }
    }

    /// The other map side.
    pub fn enemy_side(&self, side: i32) -> Option<i32> {
        self.tactics
            .world
            .map
            .spawns
            .iter()
            .map(|spawn| spawn.team)
            .find(|team| *team != side)
    }

    /// Where a place is as far as this bot may know: a teammate's place is
    /// known (the HUD shows it); an enemy's only through the memory.
    pub fn known_place(&self, place: Place) -> Option<Vec3> {
        let p = self.view.place(place)?;
        if p.team == self.me.team {
            return p.alive.then_some(p.feet);
        }
        // With `spacing.callouts` SeenOnly a place older than its steering age steers nothing.
        let steer_age = self.tuning.spacing.callouts.steer_age_ms();
        self.memory
            .tracks()
            .iter()
            .find(|t| t.who == place)
            .filter(|t| steer_age.is_none_or(|age| self.now.saturating_sub(t.time) <= age))
            .inspect(|t| fairness::read(self.me.team, fairness::Site::Place, t, self.now))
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
    pub fn battery_lying(&self, battery: usize) -> Option<Vec3> {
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
    pub fn battery_at(&self, battery: usize) -> Option<Vec3> {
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
    pub fn batteries_unaccounted(&self) -> usize {
        batteries_unaccounted(self.view, self.me.team, self.team)
    }

    /// With the battery cheat off: whether battery spawner `index`'s spot
    /// is worth a look ([`spawner_worth_checking`]).
    pub fn spawner_worth_checking(&self, index: usize) -> bool {
        spawner_worth_checking(self.view, self.team, self.tactics, self.tuning, index)
    }

    /// Whether a way to `at` may be open now: the floor there (as the
    /// motor finds it) is one a walk from a spawn gets to, and it is
    /// entered from a floor this bot may walk on, or from where it stands.
    /// Else the route search would answer no way, and the bot would stand
    /// still (a battery inside a zone the bots keep out of: level_02's
    /// fruit cloud and stalactites; one on a shelf's top past the jump),
    /// or a floor that zones on all match close round (a pocket of toxic
    /// ground: the search's answer, made here for the whole match,
    /// `Tactics::past_fixed_zones`).
    ///
    /// [bot traps] And a way may ever lead there: a goal with no way from this bot's floor for its side even with every zone
    /// off ([`Tactics::reach`], `WayTo::Never`) is refused (a spot past the other side's spawn area, a shut pocket's floor).
    pub fn reachable(&self, at: Vec3, objective: bool) -> bool {
        self.reachable_walking(at, objective, objective)
    }

    /// [`Self::reachable`], its zone and spawn tests for `objective`, for a goal the bot then walks to bound for their base
    /// when `walk_objective` (`Intent::into_base`: the spawn rule off for the way).
    pub fn reachable_walking(&self, at: Vec3, objective: bool, walk_objective: bool) -> bool {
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
        // (`drive`'s search would end at once, `shut_in_gate`).
        if self.tuning.think.shut_in_gate
            && self.trapped().is_some_and(|t| t.gave_up)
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
                    || self.tactics.allowed(b, self.now, self.bot.side, objective)
                    || way_in.as_ref().is_some_and(|way| way.contains(&b))
            })
    }

    /// [bot traps] Whether no way leads from `start` (with no floor under the feet, the side's own spawn) to `goal` for this bot's
    /// side, even with every zone off ([`Tactics::reach`]): a nav line once a goal region says so.
    fn never_a_way(&self, start: Option<mapdata::NodeId>, goal: mapdata::NodeId, objective: bool) -> bool {
        let tactics = self.tactics;
        let grid = &tactics.world.grid;
        let from = start.or_else(|| {
            tactics.world.map.spawns.iter().filter(|s| Some(s.team) == self.bot.side).find_map(|s| grid.locate(s.position, 1.5))
        });
        let Some(from) = from else {
            return false;
        };
        let never = tactics.reach(from, self.bot.side, objective).way(goal) == crate::v026g::bots::tactics::WayTo::Never;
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
    pub fn shut_all_match(&self, at: Vec3) -> bool {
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
        let held = &self.team.threat.held;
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
    pub(crate) fn lane_goal_weight(&self, kind: PlayKind, target: TargetRef) -> f32 {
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
                .filter(|&o| o != b)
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
    pub(crate) fn lone_into_cued(&self, kind: PlayKind, target: TargetRef) -> bool {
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
            .team(self.me.team)
            .any(|p| p.place != self.me.place && p.alive && p.feet.distance_xz(to) <= mine + extra)
    }

    /// Whether this bot's search to a goal at `at` (the motor's, within
    /// its replan distance) proved no way lately (`Bot::no_way_to`).
    pub fn no_way_lately(&self, at: Vec3) -> bool {
        goals::no_way_near(self.bot.no_way_to, at, self.now)
    }

    /// Whether a search to a goal at `at` failed within [`goals::NO_WAY_FRESH_MS`]: its proof is renewed by every failing
    /// search, while [`Self::no_way_lately`] keeps it [`NO_WAY_KEEP_MS`] after the last whether or not a way was found since.
    pub fn no_way_failing(&self, at: Vec3) -> bool {
        goals::no_way_failing(self.bot.no_way_to, at, self.now)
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
    pub fn exposed_to(&self, exposed_m: f32, reload_ms: u32, cover_m: f32) -> Option<Place> {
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
    pub fn take_threat(&self, battery: Option<Vec3>, exposed_m: f32, reload_ms: u32, cover_m: f32) -> Option<TakeThreat> {
        let eye = self.me.eye();
        let enemy_of = |who: Place| {
            self.view.place(who).filter(|enemy| {
                enemy.alive
                    && enemy.present
                    && enemy.team != self.me.team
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
                (at - eye).length() <= exposed_m && self.tactics.shot_reaches(self.tuning.cover.rule(), at, eye)
            })
            .map(|enemy| (TakeThreat { who: enemy.place, by: ThreatBy::Sight }, enemy.eye()));
        let mut threats: Vec<(TakeThreat, Vec3)> = seen.collect();
        if let Some(battery) = battery {
            for track in self.memory.tracks() {
                let Some((at, time)) = track.own else { continue };
                if threats.iter().any(|(threat, _)| threat.who == track.who)
                    || !self.spot_lives(track.who, time)
                    || at.distance_xz(battery) > exposed_m
                    || enemy_of(track.who).is_none()
                {
                    continue;
                }
                fairness::read(self.me.team, fairness::Site::Near, track, self.now);
                threats.push((TakeThreat { who: track.who, by: ThreatBy::Spot { at, sensed: time } }, Self::standing_eye(at)));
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
    pub fn held_battery(&self) -> Option<HeldBattery> {
        if !self.tuning.take.known_threats {
            return None;
        }
        let num = |name| self.num(PlayKind::Collect, name);
        let (exposed_m, reload_ms, cover_m) = (num("exposed_m"), (num("reload_cover_s") * 1000.0) as u32, num("cover_m"));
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
    pub fn spot_lives(&self, who: Place, sensed: u32) -> bool {
        self.now <= sensed.saturating_add(self.tuning.sense.drop_ms) && !self.team.hold_cleared(who, sensed)
    }

    /// Whether the enemy at `who` was heard reloading within `reload_ms` (a take goes while he does: [`Self::take_threat`]).
    pub fn reloading(&self, who: Place, reload_ms: u32) -> bool {
        self.view.sounds.iter().any(|s| s.from == who && s.kind == SoundKind::Reload && self.now <= s.time + reload_ms)
    }

    /// The teammates who may keep an enemy busy for a take ([`Self::take_threat`]): all but the bot and a carrier.
    pub fn coverers(&self) -> Vec<&PlaceView> {
        self.view
            .team(self.me.team)
            .filter(|mate| mate.place != self.me.place && !self.view.objective().is_actor(mate))
            .collect()
    }

    /// Whether `mate` keeps an enemy whose eye is at `at` busy: within `cover_m` of him with a clear line, and with `veil`
    /// (`take.known_threats`) no cloud hiding the line.
    pub fn covers(&self, mate: &PlaceView, at: Vec3, cover_m: f32, veil: Option<super::smoke::Veil<'_>>) -> bool {
        let from = mate.eye();
        (from - at).length() <= cover_m && self.tactics.sees(from, at) && !veil.is_some_and(|veil| veil.hides(from, at))
    }

    /// [take.known_threats] A standing body's eye over the feet `at`: where a man last placed there is looked for.
    pub fn standing_eye(at: Vec3) -> Vec3 {
        at + Vec3::new(0.0, super::view::eye_height(false, 0.0, 0.0), 0.0)
    }

    /// Known enemies within `m` of `at` (by the memory, whatever the
    /// source).
    pub fn enemies_near(&self, at: Vec3, m: f32) -> usize {
        self.memory
            .tracks()
            .iter()
            .filter(|t| t.at.distance_xz(at) < m)
            .inspect(|t| fairness::read(self.me.team, fairness::Site::Near, t, self.now))
            .count()
    }

    /// [fix-team push `mods.push`] For a member of the team's push (`push::Push`, the commander's) on its target `at`, the known
    /// enemies within 25 m of it net of the push's live members within `group_m` of the bot, never below 0: the count its
    /// attack gates read. None for any other bot or target: the defenders alone, as before.
    pub fn push_net(&self, target: TargetRef, at: Vec3) -> Option<f32> {
        let mates = self.push_mates(target)?;
        Some(self.enemies_near(at, ENEMIES_NEAR_M).saturating_sub(mates) as f32)
    }

    /// [fix-team push `mods.push`] For a member of the team's push on its target `target` (the container a Raid or a Late
    /// Denial goes for, the battery a Collect takes), the push's live members within `group_m` of the bot; None for any
    /// other bot or target.
    pub fn push_mates(&self, target: TargetRef) -> Option<usize> {
        let rule = self.tuning.mods.push?;
        let push = &self.team.push;
        push.role(self.me.place)?;
        // [second taker] Either taker's target: the first's, a second taker's.
        push.takers().iter().find(|(_, t)| t.play().1 == target)?;
        let members = push.members();
        let mates = self
            .view
            .team(self.me.team)
            .filter(|p| {
                p.place != self.me.place && p.alive && members.contains(&p.place) && p.feet.distance_xz(self.me.feet) < rule.group_m
            })
            .count();
        Some(mates)
    }

    /// [fix-team push, second taker] The push's takers on `target` when the bot is one of them (two: the first and a second
    /// taker on their container, each its own raid slot); 0 otherwise.
    pub fn push_takers(&self, target: TargetRef) -> usize {
        if self.tuning.mods.push.is_none() {
            return 0;
        }
        let takers = self.team.push.takers();
        if !takers.iter().any(|&(place, t)| place == self.me.place && t.play().1 == target) {
            return 0;
        }
        takers.iter().filter(|(_, t)| t.play().1 == target).count()
    }

    /// Teammates (alive) within `m` of `at`, the bot itself not counted.
    pub fn friends_near(&self, at: Vec3, m: f32) -> usize {
        self.view
            .team(self.me.team)
            .filter(|p| p.place != self.me.place && p.feet.distance_xz(at) < m)
            .count()
    }

    /// Known enemy tracks, nearest first.
    pub fn threats(&self) -> Vec<&Track> {
        let mut tracks: Vec<&Track> = self.memory.tracks().iter().collect();
        #[cfg(test)]
        for track in &tracks {
            fairness::read(self.me.team, fairness::Site::Threats, track, self.now);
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
    pub fn path_dist(&self, at: Vec3) -> f32 {
        if !self.tuning.grid.floor_paths {
            return self.straight_dist(at);
        }
        self.storey_walk_dist(at)
            .unwrap_or_else(|| self.straight_dist(at))
    }

    /// The ground distance to `at` with a detour factor, whatever the floor.
    pub fn straight_dist(&self, at: Vec3) -> f32 {
        self.me.feet.distance_xz(at) * 1.25
    }

    /// A consideration's input for a candidate of `kind` at `target`.
    pub fn input(&self, input: Input, kind: PlayKind, target: TargetRef) -> f32 {
        // In Team Deathmatch there are no home objectives to push for: `not_behind_late`
        // (designed for Batteries) must not zero out hold plays before `tdm.behind_holds`
        // runs, and with `tdm.behind_holds` active it owns behind-on-tickets hold scaling
        // without `holding()`'s aggression penalty.
        if !self.view.objective().has_homes() {
            if input == Input::BehindLate {
                return 0.0;
            }
            if input == Input::Aggression
                && self.tuning.tdm.behind_holds.is_some()
                && super::group::holds(kind)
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
    pub fn drop_reason(&self, kind: PlayKind, target: TargetRef) -> String {
        if self.set_aside(kind, target) {
            return "set aside".to_string();
        }
        if self.bot.dry && kind.seeks_fight() {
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
            if self.view.team(self.me.team).all(|p| p.place == self.me.place) {
                return "crossfire: no teammate alive".to_string();
            }
        }
        "its candidates() left it out".to_string()
    }

    /// Whether `kind` can possibly produce a non-zero candidate for this bot (independent of target):
    /// checks `dry && seeks_fight()` and every target-independent consideration in `self.play(kind).considerations`
    /// (`Health`, `SinceLast` cooldown, `BehindLate`, `Personality`, `Aggression`, etc.) before running
    /// expensive fine-spot or raycast scans. Pure and bit-exact with [`Self::candidate_with_rank`].
    pub fn bot_can_offer(&self, kind: PlayKind) -> bool {
        if self.bot.dry && kind.seeks_fight() {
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

    pub fn candidate(
        &self,
        kind: PlayKind,
        target: TargetRef,
        slot: Option<u32>,
    ) -> Option<Candidate> {
        self.candidate_given(kind, target, slot, &[])
    }

    /// [`Ctx::candidate`] with the inputs `given` taken as these values
    /// (a running play's commitment leaves out what only its start needs).
    pub fn candidate_given(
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
            || self.me.carrying.is_some()
            || self.team.threat.sniper_regions.is_empty()
        {
            return 1.0;
        }
        let Some(to) = self.point_of(target) else {
            return 1.0;
        };
        let exposed_m = self.sniper_way_m(to);
        super::threat::sniper_way_tally::weighed(self.me.team, exposed_m);
        memory.way_weight(exposed_m)
    }

    /// [threat.concede] A play's share of its score for aiming into a conceded area (design-p1c §3: its target within the
    /// shooter's area or in his lanes, `Picture::conceded_at`): a fight or roam play is refused (0), so the bot plays
    /// elsewhere (with `Concede::refuse_fights` on; off, it is not weighed); an objective or alarm play is weighed by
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
        let offers = &self.team.threat.concede;
        let lone_hit = concede.lone_peek.zip(self.bot.hit).is_some_and(|(lone, hit)| self.now < hit.at.saturating_add(lone.wait_ms()));
        if (offers.conceded.is_empty() && offers.tried.is_empty() && !lone_hit)
            || self.team.threat.held.is_empty()
            || matches!(kind, PlayKind::Retreat | PlayKind::Heal | PlayKind::Resupply)
        {
            return 1.0;
        }
        let Some(to) = self.point_of(target) else {
            return 1.0;
        };
        let try_kind = if kind == PlayKind::Answer { TryKind::Answer } else { TryKind::Peek };
        let rules = concede.rules();
        let (refused, weighed) = if self.team.threat.conceded_at(to).is_some() {
            (Tally::PlayRefused, Tally::ObjectiveWeighed)
        } else if !matches!(target, TargetRef::ThreatSpot(_))
            && like_last(&self.team.threat, to, self.me.feet, try_kind, self.now, &rules)
        {
            (Tally::PlayRefusedLike, Tally::ObjectiveWeighedLike)
        } else if let Some(lone) = concede.lone_peek
            && let Some(hit) = self.bot.hit
            && self.now < hit.at.saturating_add(lone.wait_ms())
            && !matches!(target, TargetRef::ThreatSpot(_))
            && super::concede::into_hit_lane(&self.team.threat, &hit, to, self.me.feet, &rules)
        {
            // Item 15: back into the lane it was hit from; with a mate near it goes (two together).
            let mate_near = self
                .view
                .team(self.me.team)
                .any(|p| p.place != self.me.place && p.alive && p.feet.distance_xz(self.me.feet) <= lone.mate_m);
            if mate_near {
                tally(self.me.team, Tally::LonePeekWithMate);
                return 1.0;
            }
            (Tally::LonePeekRefused, Tally::LonePeekRefused)
        } else {
            return 1.0;
        };
        match rank {
            Rank::Objective | Rank::Alarm => {
                tally(self.me.team, weighed);
                concede.objective_weight()
            }
            // The fight side off (A256 P1): the objective's plays only are weighed.
            Rank::Fight | Rank::Roam if concede.refuse_fights.is_none() => 1.0,
            Rank::Fight | Rank::Roam => {
                tally(self.me.team, refused);
                0.0
            }
        }
    }

    /// [threat.sniper_memory] The metres of the straight way from the bot to `to` that lie in the held sensed snipers'
    /// lanes (`Picture::sniper_regions`, the regions their casts see), sampled every `threat::STEP_M` (as `way_home`
    /// weighs its ways: straight, the floors under them).
    pub fn sniper_way_m(&self, to: Vec3) -> f32 {
        let regions = &self.team.threat.sniper_regions;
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
    /// health gate `health` (a play's own gate), in the objective band with `job_objective`.
    pub fn job_candidate(&self, kind: PlayKind, target: TargetRef, slot: u32, health: f32) -> Option<Candidate> {
        let gate = [considerations::health_above(health)];
        let rank_override = self.tuning.threat.job_objective.then_some(Rank::Objective);
        let mut c = self.candidate_with_rank(kind, target, Some(slot), &gate, &[], rank_override)?;
        c.score = Score::new(c.score.get() * self.tuning.threat.job_score);
        (!c.score.is_zero()).then_some(c)
    }

    /// [`Self::job_candidate`] for a job role whose spot has a spot for it (`has_spot`; none: no candidate), the
    /// offer counted for the bench (`super::threat::offered`, the classes of a role let go unplayed).
    ///
    /// [owner-5] The offer's outcome also goes to the log ([`super::nav_log::Kind::Role`]): one line per role, spot,
    /// holding and outcome, so a role let go unplayed shows why it was not offered (or that it was, and lost).
    pub fn job_offer(&self, role: super::threat::Role, kind: PlayKind, target: TargetRef, slot: u32, health: f32, has_spot: bool) -> Option<Candidate> {
        use super::threat::{self, Offer};
        let c = if has_spot { self.job_candidate(kind, target, slot, health) } else { None };
        let offer = if !has_spot {
            Offer::NoSpot
        } else if c.is_some() {
            Offer::Offered
        } else if self.set_aside(kind, target) {
            Offer::SetAside
        } else if self.bot.dry && kind.seeks_fight() {
            Offer::Dry
        } else {
            Offer::LowHealth
        };
        threat::offered(self.me.place, role, offer);
        self.offers.borrow_mut().push((role, offer));
        // The holding the offer belongs to: a role given again is a new decision (Flank/Crossfire jobs and Breaches).
        let since = self
            .team
            .threat
            .job_of(self.me.place)
            .and_then(|(job, r, _)| (r == role).then(|| job.holder(role)).flatten())
            .map(|h| h.since)
            .or_else(|| {
                super::breach::role_in(&self.team.breaches, self.me.place).and_then(|(b, br)| match (role, br) {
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

    /// Whether `kind` on `target` is set aside for this bot now: by its own failures (`BotFacts::set_aside`), and with
    /// [take.team_memory] a battery its team set aside (`collect::TeamTakes`).
    pub fn set_aside(&self, kind: PlayKind, target: TargetRef) -> bool {
        self.bot.set_aside.iter().any(|&(k, t, until)| k == kind && t == target && self.now < until)
            || (kind == PlayKind::Collect
                && self.tuning.take.team_memory.is_some()
                && matches!(target, TargetRef::Battery(b) if self.team.battery(b).is_some_and(|known| self.team.takes.aside(b, known.at, self.now))))
    }

    /// [`Self::candidate_given`] scored by `considerations` instead of the play's own (the Heal play's
    /// graded rule has its curve in `HealTuning`).
    pub fn candidate_with(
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
        if self.set_aside(kind, target) || (self.bot.dry && kind.seeks_fight()) {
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

/// With the battery cheat off: the batteries team `team` cannot place, of
/// the mode's count (on the HUD): neither in a container (the HUD's
/// counts), nor carried by a teammate, nor believed lying somewhere.
pub fn batteries_unaccounted(view: &MatchView, team: u8, known: &TeamKnowledge) -> usize {
    use super::view::BatteryState;
    let home: usize = view.containers.iter().map(|c| c.batteries).sum();
    let mut placed = 0;
    for (battery, state) in view.batteries.iter().enumerate() {
        match *state {
            // Counted by its container already.
            BatteryState::Home(_) => {}
            BatteryState::Carried(Some(carrier))
                if view.place(carrier).is_some_and(|p| p.team == team) =>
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
pub fn spawner_worth_checking(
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
            .batteries
            .iter()
            .flatten()
            .any(|k| k.at.distance_xz(spawner.item) <= 2.0)
}

/// The running play's state.
#[derive(Clone, Debug, PartialEq)]
pub enum Running {
    Roam(roam::State),
    Collect(collect::State),
    Ambush(ambush::State),
    Intercept(intercept::State),
    Escort(escort::State),
    Sneak(sneak::State),
    Flank(flank::State),
    Crossfire(crossfire::State),
    Retreat(retreat::State),
    CoverHuman(cover_human::State),
    PairUp(pair_up::State),
    HoldExit(hold_exit::State),
    LateDenial(late_denial::State),
    GuardLead(guard_lead::State),
    Trade(trade::State),
    Heal(heal::State),
    Hunt(hunt::State),
    Station(station::State),
    Raid(raid::State),
    Buddy(buddy::State),
    Cut(cut::State),
    Resupply(resupply::State),
    Answer(answer::State),
    Breach(breach::State),
    TrapSpot(trap_spot::State),
}

impl Running {
    /// Whether the play is a hold still walking to the spot it holds from
    /// (`commit.hold_to_arrival`). Play 28's walk to the spot it answers a
    /// sniper from is one (A210: 198 of 826 runs were taken on the way by a
    /// play of its own band, the runs 5 s long on average).
    /// [A320] A flank route's metres left to its firing floor (`flank::route_left_m`), if this is one.
    pub fn route_left_m(&self, tactics: &crate::v026g::bots::tactics::Tactics, feet: Vec3) -> Option<f32> {
        match self {
            Self::Flank(state) => flank::route_left_m(state, tactics, feet),
            _ => None,
        }
    }

    /// [A320] A flank route's length to its firing floor (`flank::route_total_m`), if this is one.
    pub fn route_total_m(&self, tactics: &crate::v026g::bots::tactics::Tactics) -> Option<f32> {
        match self {
            Self::Flank(state) => flank::route_total_m(state, tactics),
            _ => None,
        }
    }

    /// [anomaly batteries] Whether this is a Collect take inside an energy core's zones (`team::Commit::ZoneWalk`).
    pub fn in_zone_take(&self) -> bool {
        matches!(self, Self::Collect(collect::State::ZoneTake(_)))
    }

    /// [A394 (b)] Whether this is a Collect take to finish before another play ([`collect::finishing`]).
    pub fn finishing_take(&self, target: TargetRef, cx: &Ctx) -> bool {
        matches!(self, Self::Collect(state) if collect::finishing(state, target, cx))
    }

    /// [A320] Whether this is a flank route's walk or hold (`threat.camp_flank`).
    pub fn camp_flank_walk(&self) -> bool {
        matches!(self, Self::Flank(flank::State::Route { .. } | flank::State::Hold { .. }))
    }

    pub fn travelling(&self) -> bool {
        matches!(
            self,
            Self::Crossfire(crossfire::State::Going { .. } | crossfire::State::PeekGoing { .. })
                | Self::HoldExit(hold_exit::State::Going { .. })
                | Self::Cut(cut::State::Going { .. })
                | Self::Answer(answer::State::Via { .. } | answer::State::Approach { .. })
                // [A320 `threat.camp_flank`] A flank route to its firing floor (B3g6: 18 of 42 walks were taken mid-way by a
                // play of the same band: Collect, Escort, Trade, PairUp).
                | Self::Flank(flank::State::Route { .. })
        )
    }

    /// The human route a Roam run is on: the side's route number and when it was drawn.
    pub fn route_claim(&self) -> Option<(usize, u32)> {
        match self {
            Self::Roam(roam::State::Route { route, drawn, .. }) => Some((*route, *drawn)),
            _ => None,
        }
    }

    pub fn kind(&self) -> PlayKind {
        match self {
            Self::Roam(_) => PlayKind::Roam,
            Self::Collect(_) => PlayKind::Collect,
            Self::Ambush(_) => PlayKind::Ambush,
            Self::Intercept(_) => PlayKind::Intercept,
            Self::Escort(_) => PlayKind::Escort,
            Self::Sneak(_) => PlayKind::Sneak,
            Self::Flank(_) => PlayKind::Flank,
            Self::Crossfire(_) => PlayKind::Crossfire,
            Self::Retreat(_) => PlayKind::Retreat,
            Self::CoverHuman(_) => PlayKind::CoverHuman,
            Self::PairUp(_) => PlayKind::PairUp,
            Self::HoldExit(_) => PlayKind::HoldExit,
            Self::LateDenial(_) => PlayKind::LateDenial,
            Self::GuardLead(_) => PlayKind::GuardLead,
            Self::Trade(_) => PlayKind::Trade,
            Self::Heal(_) => PlayKind::Heal,
            Self::Hunt(_) => PlayKind::Hunt,
            Self::Station(_) => PlayKind::Station,
            Self::Raid(_) => PlayKind::Raid,
            Self::Buddy(_) => PlayKind::Buddy,
            Self::Cut(_) => PlayKind::Cut,
            Self::Resupply(_) => PlayKind::Resupply,
            Self::Answer(_) => PlayKind::Answer,
            Self::Breach(_) => PlayKind::Breach,
            Self::TrapSpot(_) => PlayKind::TrapSpot,
        }
    }

    /// The state's step name, for the trace.
    pub fn step_name(&self) -> String {
        let text = format!("{self:?}");
        text.split(['(', '{', ' '])
            .nth(1)
            .unwrap_or("")
            .trim()
            .to_owned()
    }
}

/// Every play's candidates for the bot.
pub fn candidates(cx: &Ctx, out: &mut Vec<Candidate>) {
    #[cfg(test)]
    let scored_before = out.len();
    roam::candidates(cx, out);
    collect::candidates(cx, out);
    ambush::candidates(cx, out);
    intercept::candidates(cx, out);
    escort::candidates(cx, out);
    sneak::candidates(cx, out);
    flank::candidates(cx, out);
    crossfire::candidates(cx, out);
    retreat::candidates(cx, out);
    cover_human::candidates(cx, out);
    pair_up::candidates(cx, out);
    hold_exit::candidates(cx, out);
    late_denial::candidates(cx, out);
    guard_lead::candidates(cx, out);
    trade::candidates(cx, out);
    heal::candidates(cx, out);
    hunt::candidates(cx, out);
    station::candidates(cx, out);
    raid::candidates(cx, out);
    buddy::candidates(cx, out);
    cut::candidates(cx, out);
    resupply::candidates(cx, out);
    answer::candidates(cx, out);
    breach::candidates(cx, out);
    trap_spot::candidates(cx, out);
    behind_holds(cx, out);
    squad_holds(cx, out);
    skill_shares(cx, out);
    #[cfg(test)]
    super::bench_work::add(super::bench_work::Work::Plays, (out.len() - scored_before) as u64);
}

/// [fix-team 5] The advanced tactic a candidate of `kind` on `target` is (`LOSING-TEAM-ROOT-CAUSE.md` §6.4 T1-T5), if it is
/// one: a flank or a crossfire of the bot's own (a job's flanker or pinner and a Breach's pin are on a held spot: team play,
/// not scaled), a cut or an ambush, a sneak, the answer to a sniper.
pub fn advanced(kind: PlayKind, target: TargetRef) -> Option<crate::v026g::bots::tuning::Tactic> {
    use crate::v026g::bots::tuning::Tactic;
    match (kind, target) {
        (PlayKind::Flank | PlayKind::Crossfire, TargetRef::ThreatSpot(_)) => None,
        (PlayKind::Flank, _) => Some(Tactic::Flank),
        (PlayKind::Crossfire, _) => Some(Tactic::Crossfire),
        (PlayKind::Cut | PlayKind::Ambush, _) => Some(Tactic::Cut),
        (PlayKind::Sneak, _) => Some(Tactic::Sneak),
        (PlayKind::Answer, _) => Some(Tactic::Answer),
        _ => None,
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

/// [A310 `tdm.squad` S2] A squad member's holds: within the radius of its living leader `with_anchor` times, farther `away`
/// times (the leader's own are left as they are).
fn squad_holds(cx: &Ctx, out: &mut [Candidate]) {
    let Some(rule) = cx.tuning.tdm.squad else {
        return;
    };
    let Some(leader) = cx
        .team
        .squad_leaders
        .iter()
        .find(|(member, _)| *member == cx.me.place)
        .and_then(|&(_, leader)| cx.view.place(leader).filter(|p| p.alive))
    else {
        return;
    };
    for c in out.iter_mut().filter(|c| super::group::holds(c.kind)) {
        if let Some(at) = hold_point(cx, c.target) {
            let factor = if at.distance_xz(leader.feet) <= rule.radius_m.get() { rule.with_anchor } else { rule.away };
            c.score = Score::new(c.score.get() * factor);
        }
    }
}

/// Where a hold candidate's target lies: its point, or the enemy base's exit.
fn hold_point(cx: &Ctx, target: TargetRef) -> Option<Vec3> {
    match target {
        TargetRef::Point(at) => Some(at),
        TargetRef::Exit(i) => cx.bot.side.and_then(|side| cx.enemy_side(side)).and_then(|enemy| cx.tactics.exits(enemy).get(i).copied()),
        _ => None,
    }
}

/// [A297 item 2 `tdm.behind_holds`] In TDM, a team behind on points weighs Crossfire and HoldExit up and Cut down.
fn behind_holds(cx: &Ctx, out: &mut [Candidate]) {
    let Some(rule) = cx.tuning.tdm.behind_holds else {
        return;
    };
    if cx.view.objective().has_homes() {
        return;
    }
    let team = usize::from(cx.me.team & 1);
    let behind = rule.behind(cx.view.points[team], cx.view.points[1 - team]);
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

/// A play's start. `slot` is the assignment's: a play whose rules depend on
/// the role it was given (the container holder against an end-game guard)
/// reads it, not the state of the match at the start.
pub fn start(
    kind: PlayKind,
    target: TargetRef,
    slot: Option<SlotKey>,
    cx: &Ctx,
    rng: &mut Rng,
) -> Running {
    match kind {
        PlayKind::Roam => Running::Roam(roam::start(target, cx, rng)),
        PlayKind::Collect => Running::Collect(collect::start(target, cx, rng)),
        PlayKind::Ambush => Running::Ambush(ambush::start(target, cx, rng)),
        PlayKind::Intercept => Running::Intercept(intercept::start(target, cx, rng)),
        PlayKind::Escort => Running::Escort(escort::start(target, cx, rng)),
        PlayKind::Sneak => Running::Sneak(sneak::start(target, cx, rng)),
        PlayKind::Flank => Running::Flank(flank::start(target, cx, rng)),
        PlayKind::Crossfire => Running::Crossfire(crossfire::start(target, cx, rng)),
        PlayKind::Retreat => Running::Retreat(retreat::start(target, cx, rng)),
        PlayKind::CoverHuman => Running::CoverHuman(cover_human::start(target, cx, rng)),
        PlayKind::PairUp => Running::PairUp(pair_up::start(target, cx, rng)),
        PlayKind::HoldExit => Running::HoldExit(hold_exit::start(target, cx, rng)),
        PlayKind::LateDenial => Running::LateDenial(late_denial::start(target, cx, rng)),
        PlayKind::GuardLead => Running::GuardLead(guard_lead::start(target, slot, cx, rng)),
        PlayKind::Trade => Running::Trade(trade::start(target, cx, rng)),
        PlayKind::Heal => Running::Heal(heal::start(target, cx, rng)),
        PlayKind::Hunt => Running::Hunt(hunt::start(target, cx, rng)),
        PlayKind::Station => Running::Station(station::start(target, cx, rng)),
        PlayKind::Raid => Running::Raid(raid::start(target, cx, rng)),
        PlayKind::Buddy => Running::Buddy(buddy::start(target, cx, rng)),
        PlayKind::Cut => Running::Cut(cut::start(target, cx, rng)),
        PlayKind::Resupply => Running::Resupply(resupply::start(target, cx, rng)),
        PlayKind::Answer => Running::Answer(answer::start(target, cx, rng)),
        PlayKind::Breach => Running::Breach(breach::start(target, cx, rng)),
        PlayKind::TrapSpot => Running::TrapSpot(trap_spot::start(target, cx, rng)),
    }
}

/// A step of the running play. [A297 v4 `tdm.group.approach`] A mover the commander has holding short (it approaches a known
/// enemy alone, its answerer not yet by it) stays, its view on his place, instead of its play's walk (`group::moves`).
pub fn step(running: &mut Running, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    let step = step_play(running, target, cx, rng);
    let moves = super::group::moves(Some(running.kind()));
    match (step, cx.team.holding.iter().find(|(bot, _)| *bot == cx.me.place)) {
        (Step::Continue(_), Some(&(_, enemy))) if moves => Step::Continue(Intent::stay().looking(Look::At(enemy))),
        (Step::Continue(intent), None) if moves => Step::Continue(squad_return(cx).map_or(intent, |at| Intent::to(at, Pace::Cruise))),
        (step, _) => step,
    }
}

/// [A310 `tdm.squad`] Where a moving squad member farther than the radius from its living leader walks back to: beside him
/// (`squad::beside`); `None` when the switch is off, it leads, its leader is dead, or it is within the radius.
fn squad_return(cx: &Ctx) -> Option<Vec3> {
    let rule = cx.tuning.tdm.squad?;
    let &(_, leader) = cx.team.squad_leaders.iter().find(|(member, _)| *member == cx.me.place)?;
    let leader = cx.view.place(leader).filter(|p| p.alive)?;
    if leader.feet.distance_xz(cx.me.feet) <= rule.radius_m.get() {
        return None;
    }
    // Not into the leader's fight, nor onto a fresh death by him: the squad's cover answers a fight with its spacing (S3).
    let fresh_ms = (rule.dead_s.get() * 1000.0) as u32;
    if cx.team.fighting.iter().any(|f| f.mate == leader.place)
        || cx.team.losses.iter().any(|l| l.time <= cx.now && cx.now - l.time <= fresh_ms && l.at.distance_xz(leader.feet) <= rule.dead_m.get())
    {
        return None;
    }
    super::group::count(super::group::Count::SquadReturn);
    Some(super::squad::beside(leader.feet, cx.me.feet, rule.close_m.get()))
}

fn step_play(running: &mut Running, target: TargetRef, cx: &Ctx, rng: &mut Rng) -> Step {
    match running {
        Running::Roam(s) => roam::step(s, target, cx, rng),
        Running::Collect(s) => collect::step(s, target, cx, rng),
        Running::Ambush(s) => ambush::step(s, target, cx, rng),
        Running::Intercept(s) => intercept::step(s, target, cx, rng),
        Running::Escort(s) => escort::step(s, target, cx, rng),
        Running::Sneak(s) => sneak::step(s, target, cx, rng),
        Running::Flank(s) => flank::step(s, target, cx, rng),
        Running::Crossfire(s) => crossfire::step(s, target, cx, rng),
        Running::Retreat(s) => retreat::step(s, target, cx, rng),
        Running::CoverHuman(s) => cover_human::step(s, target, cx, rng),
        Running::PairUp(s) => pair_up::step(s, target, cx, rng),
        Running::HoldExit(s) => hold_exit::step(s, target, cx, rng),
        Running::LateDenial(s) => late_denial::step(s, target, cx, rng),
        Running::GuardLead(s) => guard_lead::step(s, target, cx, rng),
        Running::Trade(s) => trade::step(s, target, cx, rng),
        Running::Heal(s) => heal::step(s, target, cx, rng),
        Running::Hunt(s) => hunt::step(s, target, cx, rng),
        Running::Station(s) => station::step(s, target, cx, rng),
        Running::Raid(s) => raid::step(s, target, cx, rng),
        Running::Buddy(s) => buddy::step(s, target, cx, rng),
        Running::Cut(s) => cut::step(s, target, cx, rng),
        Running::Resupply(s) => resupply::step(s, target, cx, rng),
        Running::Answer(s) => answer::step(s, target, cx, rng),
        Running::Breach(s) => breach::step(s, target, cx, rng),
        Running::TrapSpot(s) => trap_spot::step(s, target, cx, rng),
    }
}

/// The numbers a play's default tuning names, each at its [`numbers`] value: the switches that ship on. A number a
/// tuning does not name is read at that value too ([`Tuning::number`]); naming it makes the default tuning's JSON, and so
/// its hash, the same as that of a file that switches it on.
fn named(kind: PlayKind, names: &[&str]) -> std::collections::BTreeMap<String, f32> {
    numbers(kind)
        .iter()
        .filter(|(known, _)| names.contains(known))
        .map(|&(name, value)| (name.to_owned(), value))
        .collect()
}

/// A play's default tuning.
pub fn default_tuning(kind: PlayKind) -> PlayTuning {
    match kind {
        PlayKind::Roam => roam::tuning(),
        PlayKind::Collect => collect::tuning(),
        PlayKind::Ambush => ambush::tuning(),
        PlayKind::Intercept => intercept::tuning(),
        PlayKind::Escort => escort::tuning(),
        PlayKind::Sneak => sneak::tuning(),
        PlayKind::Flank => flank::tuning(),
        PlayKind::Crossfire => crossfire::tuning(),
        PlayKind::Retreat => retreat::tuning(),
        PlayKind::CoverHuman => cover_human::tuning(),
        PlayKind::PairUp => pair_up::tuning(),
        PlayKind::HoldExit => hold_exit::tuning(),
        PlayKind::LateDenial => late_denial::tuning(),
        PlayKind::GuardLead => guard_lead::tuning(),
        PlayKind::Trade => trade::tuning(),
        PlayKind::Heal => heal::tuning(),
        PlayKind::Hunt => hunt::tuning(),
        PlayKind::Station => station::tuning(),
        PlayKind::Raid => raid::tuning(),
        PlayKind::Buddy => buddy::tuning(),
        PlayKind::Cut => cut::tuning(),
        PlayKind::Resupply => resupply::tuning(),
        PlayKind::Answer => answer::tuning(),
        PlayKind::Breach => breach::tuning(),
        PlayKind::TrapSpot => trap_spot::tuning(),
    }
}

/// A play's numbers and their defaults.
pub fn numbers(kind: PlayKind) -> &'static [(&'static str, f32)] {
    match kind {
        PlayKind::Roam => roam::NUMBERS,
        PlayKind::Collect => collect::NUMBERS,
        PlayKind::Ambush => ambush::NUMBERS,
        PlayKind::Intercept => intercept::NUMBERS,
        PlayKind::Escort => escort::NUMBERS,
        PlayKind::Sneak => sneak::NUMBERS,
        PlayKind::Flank => flank::NUMBERS,
        PlayKind::Crossfire => crossfire::NUMBERS,
        PlayKind::Retreat => retreat::NUMBERS,
        PlayKind::CoverHuman => cover_human::NUMBERS,
        PlayKind::PairUp => pair_up::NUMBERS,
        PlayKind::HoldExit => hold_exit::NUMBERS,
        PlayKind::LateDenial => late_denial::NUMBERS,
        PlayKind::GuardLead => guard_lead::NUMBERS,
        PlayKind::Trade => trade::NUMBERS,
        PlayKind::Heal => heal::NUMBERS,
        PlayKind::Hunt => hunt::NUMBERS,
        PlayKind::Station => station::NUMBERS,
        PlayKind::Raid => raid::NUMBERS,
        PlayKind::Buddy => buddy::NUMBERS,
        PlayKind::Cut => cut::NUMBERS,
        PlayKind::Resupply => resupply::NUMBERS,
        PlayKind::Answer => answer::NUMBERS,
        PlayKind::Breach => breach::NUMBERS,
        PlayKind::TrapSpot => trap_spot::NUMBERS,
    }
}

/// Shared considerations (research B3 rule 3): the catalogue every play's
/// tuning draws from.
pub mod considerations {
    use crate::v026g::bots::curve::{Consideration, Curve, Input};


    /// Nearer is better, out to `far` metres.
    pub fn near(far: f32) -> Consideration {
        Consideration::new(Input::PathDist, 0.0, far, Curve::Poly { k: 0.7 }).inverted()
    }

    /// Healthy enough: 0 under `low`.
    pub fn health_above(low: f32) -> Consideration {
        Consideration::new(Input::Health, low, low + 0.01, Curve::Step { at: 0.5 })
    }

    /// The personality's weight for the play's family (0.5 to 2 → 0.25 to 1).
    pub fn personality() -> Consideration {
        Consideration::new(Input::Personality, 0.0, 2.0, Curve::Linear)
    }

    /// Not again within `s` seconds of the last run.
    pub fn cooldown(s: f32) -> Consideration {
        Consideration::new(Input::SinceLast, 0.0, s, Curve::Step { at: 1.0 })
    }

    /// Kept a while once taken (commitment), up to `s` seconds of runtime,
    /// then less and less.
    pub fn runtime(s: f32) -> Consideration {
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
    pub fn pushing() -> Consideration {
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
    pub fn holding() -> Consideration {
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
    pub fn not_behind_late() -> Consideration {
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
    pub fn modifier(input: Input, lo: f32) -> Consideration {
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
pub mod tests;
