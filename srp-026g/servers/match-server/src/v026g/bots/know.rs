//! What a bot and its team know (`docs/notes/player_bots_research.md` B1,
//! "Knowledge (Brewer)"): every enemy fact carries the sense it came by
//! ([`Source`]), so the fairness rules of `player_bots_behaviour.md` §2 are
//! rules on types:
//! - the motor aims only at a [`SeenTrack`], which only [`Memory`] makes,
//!   and only from a sight older than the noticing delay: "never aim at
//!   what no sense gave" and "never react faster than noticing" cannot be
//!   broken by a play;
//! - a teammate's word ([`Source::Told`]), what everyone's minimap shows
//!   of an enemy ([`Source::Hud`]) and the cheats ([`Source::Cheat`]) steer
//!   routes and where to look, never a shot;
//! - an enemy not sensed for a while becomes a last known position that
//!   fades, then is dropped.

mod lanes;
mod marked;
mod memory;
mod minimap;
pub(super) mod noticing;
mod reach;
mod region_field;
mod units;

use mapdata::Vec3;

use super::side::{Scope, Side};
use super::tuning::Tuning;
use super::view::{ArtefactOnMap, BatteryState, MatchView, Place};

pub(super) use lanes::{HumanLanes, LANE_CELL_M};
pub(super) use marked::{Stay, Trail, is_at, one_floor};
pub(super) use memory::{
    CheatKind, LookOutcome, Memory, Miss, Percept, SIGHT_GRACE_MS, SIGHT_UNTESTED_MS, SeenTrack, SightWindow, Source, Track, living,
};
#[cfg(test)]
pub(super) use memory::SIGHT_HOLD_MS;
pub(super) use reach::{Reach, Word};
pub(super) use units::{Advancer, Attack, Seen, UnitBelief};
use marked::Marked;
use reach::Telling;
use region_field::RegionField;

/// A teammate's death at a spot: danger there for a while (and a trade to
/// make).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DangerSpot {
    pub(super) at: Vec3,
    pub(super) time: u32,
    pub(super) victim: Place,
}

/// A teammate's callout "shot from there": hit with no shooter it sensed,
/// it gives the direction its HUD's hit marker showed (no distance, no
/// shooter), from where it stood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ShotFrom {
    pub(super) by: Place,
    pub(super) at: Vec3,
    /// The marker's direction (a yaw, radians, with the marker's error).
    pub(super) bearing: f32,
    /// When the team knows it (the callout's delay after the hit).
    pub(super) time: u32,
}

/// A battery of ours taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Theft {
    pub(super) battery: usize,
    /// Where it was last known.
    pub(super) at: Vec3,
    pub(super) time: u32,
    pub(super) thief: Option<Place>,
}

/// Where a team believes a battery lies (the fair battery knowledge,
/// `player_bots_behaviour.md` §2), used with the battery cheat off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KnownBattery {
    pub(super) at: Vec3,
    /// When it was last put right.
    pub(super) time: u32,
    /// Shown on the team's HUD: it follows the battery while it lies about
    /// and goes when the game takes it off the HUD. Else seen by a bot of
    /// the team, and left where it was seen until a bot sees that spot
    /// empty.
    pub(super) hud: bool,
}

/// A known battery's spot for a note: where, and whether the HUD shows it.
fn spot(known: KnownBattery) -> String {
    let at = known.at;
    let how = if known.hud { "on the HUD" } else { "seen" };
    format!("[{:.1}, {:.1}, {:.1}] {how}", at.x, at.y, at.z)
}

/// A teammate's death (the kill feed), kept longer than a danger spot for
/// the spawners' search: a spot where the team keeps dying is worth less.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Loss {
    pub(super) at: Vec3,
    pub(super) time: u32,
    /// The spawner the bot was going to look at, if it was.
    pub(super) spawner: Option<usize>,
}

/// [A297 `tdm.group`] A teammate bot in a fight: the enemy its reflex targets and since when. Its mates know of it as a
/// human hears his teammate fire and his callout; where the enemy is, each knows only from its own memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fighting {
    pub(super) mate: Place,
    pub(super) enemy: Place,
    pub(super) since: u32,
}

/// [A297, fix-team `threat.support_attackers`] A mate's fight given to a bot: the mate, the enemy it covers him from, the bot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Answer {
    pub(super) mate: Place,
    pub(super) enemy: Place,
    pub(super) bot: Place,
}

/// Fair hearing distance cap (metres) for opening a [`VulnerableCue`] (`Reload`/`Switch`/`PinPull`/`Use`).
pub(super) const VULN_HEARD_MAX_M: f32 = 10.0;
/// Fair visual distance cap (metres) for opening a [`VulnerableCue`] when directly seeing the enemy.
pub(super) const VULN_SEEN_MAX_M: f32 = 22.0;

/// Disarming or channeling action that opens a fair short rush window on an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum VulnerableKind {
    Reload,
    Use,
    PinPull,
    Switch,
}

impl VulnerableKind {
    /// Duration of the vulnerable window from observation, ms.
    pub(super) const fn window_ms(self) -> u32 {
        match self {
            Self::Reload | Self::Use => 2_500,
            Self::PinPull | Self::Switch => 1_500,
        }
    }
}

/// A fair team-shared vulnerability cue (`0` extra raycasts), unlocked at `ready_at = time + callout_ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct VulnerableCue {
    pub(super) who: Place,
    pub(super) at: Vec3,
    pub(super) kind: VulnerableKind,
    pub(super) ready_at: u32,
    pub(super) until: u32,
}

/// Losses are kept this long, ms.
pub(super) const LOSS_KEEP_MS: u32 = 120_000;

/// [A324, `TrapTuning::camper_job`] A held place's way-in point the team wants a trap on, and how far its job has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CamperTrap {
    /// The job's key: the held line's id (`threat::HeldLine::id`: a held spot's, or a battery hold's).
    pub(super) spot: u32,
    pub(super) shooter: Place,
    /// The place he holds (held), where his eye is for the "out of his sight" tests.
    pub(super) held: Vec3,
    /// The point on his way in.
    pub(super) at: Vec3,
    pub(super) kind: CamperTrapKind,
    pub(super) state: CamperTrapState,
    /// [bot traps T1] Whether its place is held still, or since when it is not: the point outlives the hold.
    pub(super) hold: CamperHold,
    /// The sent bot's "enemy seen" refusals at the point, this job.
    pub(super) seen: SeenRefusals,
}

/// [bot traps T1] A camper trap point's place: held (a K2 job runs on it, or the man is held off from at a loose battery), or no
/// longer, since `since`. A point whose hold is over is kept for the team's memory of a camp place
/// (`threat::CAMP_KILLS_KEPT_MS`): no bot is sent to it, a mate whose walk passes it lays the trap (`traps::think`), the human
/// record's way (every holder a human trap caught was caught by one laid before his hold, `docs/notes/bear_traps.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CamperHold {
    Held,
    Over { since: u32 },
}

/// Why the team wants the point, and so for how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CamperTrapKind {
    /// A held spot the team's K2 job runs on: while it runs.
    Job,
    /// A man the team holds off from at a loose battery (`take.clear_first`): while his hold lives.
    Battery,
}

/// Its job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CamperTrapState {
    /// No bot sent (none free with a trap within reach).
    Open,
    /// `placer` was sent at `since`; it had put `placed_before` traps down this life then (one more: trapped). It has been at the
    /// point since `there`; none on its way.
    Sent { placer: Place, since: u32, placed_before: u8, there: Option<u32> },
    /// A trap of the team stands on the point (its bot's, or one there already): nothing is sent and the place is not searched
    /// again while the trap stands and the place lasts; when the trap is gone the point is open again.
    Trapped,
}

/// [A324] What a sent bot's job gate saw when it refused for an enemy seen at the point: its camper (the point's holder) or
/// another enemy, with the bot crouched or standing, and the nearest enemy seen, metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct SeenRefusals {
    /// [crouched, standing]
    camper: [u16; 2],
    other: [u16; 2],
    nearest_m: Option<f32>,
}

impl SeenRefusals {
    /// One refusal: whether its camper was among the enemies seen, the bot's pose, the nearest enemy seen (metres).
    pub(super) fn add(&mut self, camper: bool, crouched: bool, nearest_m: f32) {
        let pose = usize::from(!crouched);
        let n = if camper { &mut self.camper[pose] } else { &mut self.other[pose] };
        *n = n.saturating_add(1);
        self.nearest_m = Some(self.nearest_m.map_or(nearest_m, |m| m.min(nearest_m)));
    }

    pub(super) fn total(&self) -> u32 {
        self.camper.iter().chain(&self.other).map(|&n| u32::from(n)).sum()
    }

    /// For a note: `its camper crouched N / standing N, another enemy crouched N / standing N, nearest N m`.
    pub(super) fn said(&self) -> String {
        format!(
            "its camper crouched {} / standing {}, another enemy crouched {} / standing {}{}",
            self.camper[0],
            self.camper[1],
            self.other[0],
            self.other[1],
            self.nearest_m.map_or(String::new(), |m| format!(", nearest {m:.1} m")),
        )
    }
}

/// An enemy a bot of the team saw carrying a battery (a carrier holds it in
/// his hands, in sight).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CarrierSeen {
    pub(super) who: Place,
    pub(super) battery: usize,
    pub(super) at: Vec3,
    pub(super) time: u32,
}

/// Seen carriers are kept this long, ms.
const CARRIER_SEEN_KEEP_MS: u32 = 60_000;

/// An enemy carrier's place as a bot of the team sensed it (seen, heard,
/// or the thief cheat), with its error: whether he stays put
/// ([`TeamKnowledge::stays`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct CarrierPlace {
    who: Place,
    at: Vec3,
    error_m: f32,
    time: u32,
}

/// Carriers' places are kept this long, ms.
const CARRIER_PLACES_KEEP_MS: u32 = 30_000;

/// A bot of the team fell near a battery it went for: it was far off its
/// reckoning there (a ledge by the battery; [`TeamKnowledge::fell_near`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fall {
    who: Place,
    at: Vec3,
    time: u32,
}

/// Falls are kept this long, ms; a bot's falls this near in time are one.
const FALLS_KEEP_MS: u32 = 120_000;
const FALL_SAME_MS: u32 = 5_000;
/// Falls this near a spot are at it, metres across and up or down.
const FALL_SPOT_M: f32 = 1.5;
const FALL_SPOT_UP_M: f32 = 2.0;

/// A battery an enemy carrier dropped where he died, unseen: the kill feed
/// says he died, the team knew he carried it (a theft of ours, or seen
/// carrying), and the game's HUD shows the dropped battery only to his
/// team. A human walks to where he last saw him; the bots look there.
///
/// Or a battery of ours a thief dropped alive (F2 of the analysis of the
/// owner's matches 0x652d/0x1a09 of 2026-10-16): the HUD told the theft and
/// the container's count, the carrier no longer has it, and the battery is
/// on his team's HUD only. The team looks round its container and where it
/// last sensed him (`theft`: one bot for all these spots).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LookSpot {
    pub(super) battery: usize,
    /// His last place the team itself sensed (the killer's sight, else
    /// its last own sight, hearing or callout of him); or a spot of the
    /// ring round our container.
    pub(super) at: Vec3,
    pub(super) time: u32,
    /// Dropped after this (match ms) if nobody has looked.
    pub(super) until: u32,
    /// A spot after a theft whose thief dropped the battery alive.
    pub(super) theft: bool,
}

/// [take.drop_impossible] A battery's HUD place against the grid's floors.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum FloorBelief {
    /// Not shown on the HUD on a floor yet.
    #[default]
    Unknown,
    /// Last shown lying on a floor, here.
    OnFloor(Vec3),
    /// Shown where no floor holds it: the belief was dropped, and stays dropped while the HUD shows it in such a place (the
    /// floor it last lay on, if any).
    Impossible { last_floor: Option<Vec3> },
}

/// A look spot nobody has looked at is dropped after this, ms.
pub(super) const LOOK_KEEP_MS: u32 = 120_000;

/// A bot's claim on a spot: where its play means it to be (its goal, or
/// its feet when it holds), stamped when it was made. A bot makes it again
/// at every think; one not renewed for [`CLAIM_KEEP_MS`] (the bot died or
/// left) is dropped.
///
/// Root cause (`push-record.md` S1): two teammates chose the same spot in
/// one pass, each seeing only the other's feet, and a standing body is not
/// steered off another. A shared list of goals lets every spot choice skip
/// a spot a teammate already means to take (Jack, GAP ch. 26.6.2, "Hidespot
/// Contention").
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Claim {
    pub(super) who: Place,
    pub(super) at: Vec3,
    time: u32,
}

/// [take.clear_first] A man one of the team's bots knows by his spot alone holding a loose battery (`Ctx::held_battery`): who,
/// his last spot and when the team's own senses gave it, the battery and where it lies, and what the team's looks at his
/// spot found. The commander makes it a held line for a Breach (`threat::HeldLine::at_battery`) while it is not cleared, and
/// keeps it while his track lives ([`keep_hold`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BatteryHold {
    pub(super) who: Place,
    pub(super) at: Vec3,
    pub(super) sensed: u32,
    pub(super) battery: usize,
    battery_at: Vec3,
    pub(super) look: HoldLook,
}

impl BatteryHold {
    /// A hold no look has tested yet.
    pub(super) fn new(who: Place, at: Vec3, sensed: u32, battery: usize, battery_at: Vec3) -> Self {
        Self { who, at, sensed, battery, battery_at, look: HoldLook::Open }
    }
}

/// What the team's looks at a held battery's man's spot found (the held spots' clearing rule, `threat::seen_empty_now`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HoldLook {
    /// Not seen empty (no teammate's line to it, or a man sensed on it).
    Open,
    /// Seen empty since then, for less than `threat::CLEAR_MS`.
    EmptySince(u32),
    /// Seen empty for `threat::CLEAR_MS`: he is not there; no Breach, no wait, until he is sensed again.
    Cleared,
}

/// [take.clear_first] A commander tick's verdict on `hold`, true to keep it: kept while his track lives (`drop_ms` from its
/// sensing: a player remembers where a man was until he sees otherwise), moved to a newer sensing of him (`newer`: his
/// spot and its time) within `exposed_m` of the battery (the look starts over), dropped when he is dead, sensed elsewhere
/// (a newer sensing farther than `exposed_m` from the battery) or his track is gone. `empty`: a teammate sees his spot empty
/// now (`threat::seen_empty_now`); empty for `threat::CLEAR_MS` it is cleared, and kept so (a bot's own spot of him no newer
/// is no threat, `TeamKnowledge::hold_cleared`).
pub(super) fn keep_hold(hold: &mut BatteryHold, alive: bool, newer: Option<(Vec3, u32)>, empty: bool, now: u32, drop_ms: u32, exposed_m: f32) -> bool {
    if !alive {
        return false;
    }
    if let Some((at, sensed)) = newer.filter(|&(_, t)| t > hold.sensed) {
        if at.distance_xz(hold.battery_at) > exposed_m {
            return false;
        }
        (hold.at, hold.sensed, hold.look) = (at, sensed, HoldLook::Open);
    }
    hold.look = match hold.look {
        HoldLook::Cleared => HoldLook::Cleared,
        _ if !empty => HoldLook::Open,
        HoldLook::EmptySince(since) if now >= since.saturating_add(super::threat::CLEAR_MS) => HoldLook::Cleared,
        HoldLook::EmptySince(since) => HoldLook::EmptySince(since),
        HoldLook::Open => HoldLook::EmptySince(now),
    };
    now <= hold.sensed.saturating_add(drop_ms)
}

/// A claim is dropped when not renewed for this long, ms.
pub(super) const CLAIM_KEEP_MS: u32 = 2_000;

/// The human route a bot's Roam run was drawn on (`plays::roam`, `fresh_claims`): the side's route
/// number and when it was drawn. Renewed at every think of the run, dropped with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RouteClaim {
    pub(super) who: Place,
    side: i32,
    route: usize,
    drawn: u32,
    seen: u32,
}

/// A bot's claim on a throw spot: the place it decided to throw a grenade
/// at, stamped when it decided. A teammate's roll skips places within
/// `CombatTuning::grenade_claim_m` of one for `grenade_claim_ms`.
///
/// Root cause (`grenades-record.md` 2.4): two bots of a team throwing at
/// one spot waste the second grenade (the blast is 10 m; humans' same-team
/// throws land within 8 m of a teammate's during the next 5 s in 1.7 % of
/// throws, twice the chance level, so they do not avoid it by design). The
/// owner: do not make several bots throw at the same spots. A spot claim
/// is a place where a bot stands, 1.5 m apart ([`Claim`]); a throw claim
/// a blast, metres apart, kept for the fuse and what follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ThrowClaim {
    who: Place,
    pub(super) at: Vec3,
    time: u32,
}

/// [smoke.spot_rules] A bot's claim on a smoke it planned: where it is to land and the shooter's eye it is against, stamped
/// when planned. A mate plans no smoke within `smoke.claim_m` of it or against the same shooter for `smoke.claim_ms` (the
/// owner: "several bots at a time should not plan to smoke near same spot"); once thrown, the cloud in the air counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SmokeClaim {
    pub(super) who: Place,
    pub(super) at: Vec3,
    pub(super) against: Vec3,
    pub(super) time: u32,
}

/// A throw claim is dropped after this, ms, whatever the roll's own window
/// asks (the fuse is 4 s; `grenade_claim_ms` is 6 s).
const THROW_CLAIM_KEEP_MS: u32 = 30_000;

/// The weapon kind a team knows of each enemy: the kind his hands showed when one of the team's bots last saw him, or the
/// kind of the weapon whose shot it last heard (a player sees the gun in another's hands and tells a sniper rifle's shot).
/// A footstep, a callout's place or the HUD's tells no weapon.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct KnownWeapons {
    by_place: Vec<Option<(super::reflex::WeaponKind, u32)>>,
}

impl KnownWeapons {
    /// A sight of `who` (or his shot heard) at `time` showed `kind` (the weapon in his hands then; `None`: not known).
    pub(super) fn learn(&mut self, who: Place, kind: Option<super::reflex::WeaponKind>, time: u32) {
        let Some(kind) = kind else {
            return;
        };
        if self.by_place.len() <= who {
            self.by_place.resize(who + 1, None);
        }
        if self.by_place[who].is_none_or(|(_, was)| was <= time) {
            self.by_place[who] = Some((kind, time));
        }
    }

    /// `who` died or left: what his hands showed is no longer his (a new life may bring another kit). Returns the kind
    /// forgotten, for the log.
    pub(super) fn forget(&mut self, who: Place) -> Option<super::reflex::WeaponKind> {
        self.by_place.get_mut(who).and_then(Option::take).map(|(kind, _)| kind)
    }

    /// The kind the team last saw or heard `who` with; `None`: never.
    pub(super) fn kind(&self, who: Place) -> Option<super::reflex::WeaponKind> {
        self.by_place.get(who).copied().flatten().map(|(kind, _)| kind)
    }
}

/// Timed batteries: the batteries announced so far (`placed`) and the match time (ms) the team first saw that count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Announced {
    pub(super) placed: u32,
    pub(super) at: u32,
}

/// One bot's sight or sound of an enemy, for its mates.
#[derive(Clone, Debug)]
struct Callout {
    /// When the others know it.
    at: u32,
    percept: Percept,
    reach: Reach,
    /// The places that took it already, as a bit mask.
    taken: u64,
}

/// What the team's bots call out to each other: sights and sounds, shots from out of sight, an enemy's weak moment.
#[derive(Clone, Debug, Default)]
pub(super) struct TeamCalls {
    callouts: Vec<Callout>,
    /// "Shot from there" callouts of the last 20 s, and who hears each.
    shots_from: Vec<(ShotFrom, Reach)>,
    /// Fair audio/visual enemy vulnerability cues shared at `ready_at = time + callout_ms`.
    vulnerable: Vec<VulnerableCue>,
}

/// What the team knows of each enemy: his wounds, his weapon, a human's ways.
#[derive(Clone, Debug, Default)]
pub(super) struct EnemyRecord {
    /// What the team saw land on its enemies, and who goes after a hurt one ([`super::worth`]).
    pub(super) wounds: super::worth::Wounds,
    /// [#1861] The weapon kind the team knows of each enemy ([`KnownWeapons`]).
    pub(super) weapons: KnownWeapons,
    /// Each enemy human's lanes, thefts and kills, for the match (CG-12).
    pub(super) humans: HumanLanes,
}

/// The batteries taken from our container.
#[derive(Clone, Debug, Default)]
pub(super) struct HomeThefts {
    pub(super) thefts: Vec<Theft>,
    /// Batteries of ours taken from home this match, by anyone (the
    /// container holder's need, `guard_lead`; [`Self::thefts`] keeps 60 s).
    pub(super) thefts_match: u32,
    /// Match time (ms) of the most recent theft from our container, for
    /// decaying `guard_lead` holder need after a quiet window.
    pub(super) last_theft_ms: Option<u32>,
}

/// Where the fighting was: deaths, losses, the danger of each region, the zones a frag just cleared.
#[derive(Clone, Debug, Default)]
pub(super) struct CombatGround {
    pub(super) danger: Vec<DangerSpot>,
    /// The team's deaths of the last [`LOSS_KEEP_MS`].
    pub(super) losses: Vec<Loss>,
    /// Compact per-region decayed combat danger & live presence field.
    pub(super) region_field: RegionField,
    /// Fixed 4-slot post-frag flush zones `(at, from_ms, until_ms)` (zero heap allocations).
    pub(super) flushed_zones: [(Vec3, u32, u32); 4],
}

/// The team's bear traps, and the points it wants a trap on.
#[derive(Clone, Debug, Default)]
pub(super) struct TrapSites {
    /// The bear traps the team's bots put down (`trap_know.rs`).
    pub(super) traps: super::trap_know::TrapList,
    /// [A324] The camper trap points the team wants a trap on, and their jobs (`traps::camper_tick`).
    pub(super) camper_traps: Vec<CamperTrap>,
    /// [A324] Held places (their line's id) not searched again while held: no way in out of his sight was found, or [bot traps
    /// T1] the way in found is another place's kept point (within `near_own_m`), or a bot that plays alone could lay no trap there.
    pub(super) camper_no_way: Vec<u32>,
}

/// Where the team believes the batteries lie, and where it looks for them.
#[derive(Clone, Debug, Default)]
pub(super) struct BatteryWhereabouts {
    /// By battery number.
    pub(super) batteries: Vec<Option<KnownBattery>>,
    /// By battery spawner: when a bot of the team last saw its spot.
    spawners_seen: Vec<Option<u32>>,
    /// Timed batteries: the batteries announced so far and when the team first saw that count (the commander's, from the
    /// HUD's clock, [`super::view::BatteryClock::placed`]).
    pub(super) announced: Option<Announced>,
    /// Where enemy carriers died with a battery the team cannot see.
    pub(super) looks: Vec<LookSpot>,
    /// [take.drop_impossible] What the HUD last showed of each battery against the floors (by battery).
    floor_beliefs: Vec<FloorBelief>,
    /// What changed in [`Self::batteries`] and why, for the log (taken by
    /// the bots' notes; [`TeamKnowledge::change_battery`]).
    pub(super) battery_notes: Vec<String>,
}

/// How the team's takes of lying batteries go: failed, kept off, fallen at, held by an enemy.
#[derive(Clone, Debug, Default)]
pub(super) struct BatteryTakes {
    /// The team's falls by batteries of the last [`FALLS_KEEP_MS`].
    falls: Vec<Fall>,
    /// [take.team_memory] The team's failed takes: stands given up and batteries set aside (`collect::TeamTakes`).
    pub(super) takes: super::plays::collect::TeamTakes,
    /// The known lying batteries of each bot of the team: why it may not
    /// take one now (`None`: it may), and since when (match ms), for the
    /// notes (`collect::take_blocks`): a note goes out when it changes.
    pub(super) take_blocked: Vec<(Place, usize, Option<&'static str>, u32)>,
    /// [take.clear_first] The men the team's bots hold off from at a loose battery ([`BatteryHold`]), one a man, the latest.
    pub(super) battery_holds: Vec<BatteryHold>,
}

/// The enemies who carry a battery, as the team sensed them.
#[derive(Clone, Debug, Default)]
pub(super) struct EnemyCarriers {
    /// Enemies seen carrying lately.
    pub(super) carriers_seen: Vec<CarrierSeen>,
    /// Enemy carriers' places of the last [`CARRIER_PLACES_KEEP_MS`].
    carrier_places: Vec<CarrierPlace>,
}

/// The team's bots by the play they run now (the commander's, from the plays it handed out).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct PlaysRunning {
    /// The team's bots checking spawners now and the spawner each looks
    /// at (the commander's, from the plays it handed out).
    pub(super) searching: Vec<(Place, usize)>,
    /// The team's bots in a Station play now (the commander's, from the plays it handed out): in timed batteries they look
    /// for a battery just announced first (`plays::collect`'s spawner search waits for them a moment).
    pub(super) stationed: Vec<Place>,
    /// [A192] The team's bots running Crossfire now and the choke each
    /// covers (the commander's, from the plays it handed out).
    pub(super) crossfiring: Vec<(Place, super::plays::TargetRef)>,
    /// [posts apart] The team's bots running a position play now (Crossfire, HoldExit, Cut: each takes its own spot round a
    /// point; the commander's, from the plays it handed out): their claimed spots are the bearings a new spot keeps apart from
    /// (`plays::goals::apart_from_posts`).
    pub(super) posts: Vec<(Place, super::plays::PlayKind)>,
    /// Teammates actively running `PlayKind::Raid` with their current goal/entry point.
    pub(super) raiders: Vec<(Place, Vec3)>,
    /// [Research] The team's bots running a Capture inside a unit, the unit and the stand each holds or goes to (the
    /// commander's): a stand of a new one keeps apart from them (`plays::capture::start`, one bot a stand).
    pub(super) capture_stands: Vec<(Place, u8, Vec3)>,
}

/// The team's fights now and who answers them (the commander's).
#[derive(Clone, Debug, Default)]
pub(super) struct TeamFights {
    /// [fix-team 3 `threat.support`] The team's bots in a fight now (the commander's, from each one's reflex target): the team hears
    /// their shots and their callouts.
    pub(super) fighting: Vec<Fighting>,
    /// [fix-team 3 `threat.support`] Who answers which fight now: the commander's (`group::answerers`, [fix-team `threat.support_attackers`]
    /// `group::answer_each`).
    pub(super) answers: Vec<Answer>,
}

/// The team's joint moves as the plays read them (the commander's): held spots, Breaches, the push, the strike.
#[derive(Clone, Debug, Default)]
pub(super) struct TeamOrders {
    /// The team's held threat spots and the jobs on them, as the plays read
    /// them (the commander's, `threat::Picture`).
    pub(super) threat: std::sync::Arc<super::threat::Picture>,
    /// [threat.breach] The team's Breaches on held spots, as the plays read them (the commander's, `breach.rs`).
    pub(super) breaches: std::sync::Arc<Vec<super::breach::Breach>>,
    /// [fix-team push `mods.push`] The team's push (`push::Push`), set by the commander at its tick.
    pub(super) push: super::push::Push,
    /// Coordinated TDM strike state (`tdm.strike`), set by the commander at its tick.
    pub(super) tdm_strike: super::tdm_strike::TdmStrike,
    /// [smoke: shot through] The enemies who kill the team's bots through its smoke (the commander's, `TeamThreat::sees_through`).
    pub(super) sees_through_smoke: Vec<Place>,
    /// Research: the team's plan over the units, read by its Captures (the commander's, `research_plan.rs`); none in
    /// another mode.
    pub(super) research: super::research_plan::ResearchPlan,
    /// Research: the team's answers to the attacks on its units, read by its Contests (the commander's, `unit_answers.rs`);
    /// none in another mode.
    pub(super) answers: super::unit_answers::Answers,
}

/// What the team's bots claim, so that no mate takes the same: spots, routes, throws, smokes.
#[derive(Clone, Debug, Default)]
struct TeamClaims {
    /// The team's bots' claims on spots, one a bot ([`TeamKnowledge::claim`]).
    claims: Vec<Claim>,
    /// The routes the team's Roam runs were drawn on, one a bot ([`TeamKnowledge::claim_route`]).
    route_claims: Vec<RouteClaim>,
    /// The places the team's bots decided to throw at, each throw a claim
    /// ([`TeamKnowledge::claim_throw`]).
    throws: Vec<ThrowClaim>,
    /// [smoke.spot_rules] The smokes the team's bots planned ([`SmokeClaim`]).
    smoke_claims: Vec<SmokeClaim>,
}

/// What a team's bots share: callouts (one bot's sense, the others' a
/// moment later), danger spots, thefts, and with the battery cheat off
/// what they know of the batteries and the spawners they have looked at.
#[derive(Clone, Debug, Default)]
pub struct TeamKnowledge {
    /// How far a word goes among them.
    telling: Telling,
    pub(super) calls: TeamCalls,
    pub(super) enemies: EnemyRecord,
    pub(super) stolen: HomeThefts,
    pub(super) combat: CombatGround,
    pub(super) trapping: TrapSites,
    pub(super) loose: BatteryWhereabouts,
    pub(super) taking: BatteryTakes,
    pub(super) carriers: EnemyCarriers,
    pub(super) running: PlaysRunning,
    pub(super) fights: TeamFights,
    pub(super) orders: TeamOrders,
    /// Research: the units as the team's HUD shows them ([`units::UnitBeliefs`]).
    pub(super) units: units::UnitBeliefs,
    /// Catch the Artifact: the man on every map ([`Marked`]).
    marked: Option<Marked>,
    claimed: TeamClaims,
}

/// Whether any slot in `zones` is inside its post-blast `[from, until)` swing window near `at`.
pub(super) fn zone_flushed_in(zones: &[(Vec3, u32, u32); 4], at: Vec3, now: u32, radius_m: f32) -> bool {
    zones.iter().any(|&(z, from, until)| {
        until > 0
            && from <= now
            && now < until
            && z.distance_xz(at) <= radius_m
            && (z.y - at.y).abs() <= super::threat::RELOCATE_DY_M
    })
}

impl TeamKnowledge {
    /// What the bots of `scope` know at the match's start.
    pub(super) fn of(scope: Scope, tuning: &Tuning) -> Self {
        Self { telling: Telling::of(scope, &tuning.alert), ..Self::default() }
    }

    /// Everyone was put at a spawn point for a new round ([`super::side_states::SideState::round_began`]): all the team knew goes, but the
    /// ways of the enemies' people, which are the players' own, and its traps, which stand in the world.
    pub(super) fn round_began(&mut self) {
        let Self { telling, enemies: EnemyRecord { humans, .. }, trapping: TrapSites { traps, .. }, .. } = std::mem::take(self);
        self.telling = telling;
        self.enemies.humans = humans;
        self.trapping.traps = traps;
    }

    /// Who of the team hears `word`, said at `from`.
    pub(super) fn reach(&self, word: Word, from: Vec3) -> Reach {
        self.telling.reach(word, from)
    }

    /// Whether all its bots know at once that a foe died, wherever it was.
    pub(super) fn reads_of_deaths(&self) -> bool {
        self.reach(Word::FoeDown, Vec3::ZERO) == Reach::Scope
    }

    /// A bot of the team at `from` sensed something: the teammates it
    /// reaches know it after `delay_ms`. Only first-hand senses are called
    /// out.
    pub(super) fn call_out(&mut self, by: Place, from: Vec3, percept: &Percept, delay_ms: u32) {
        if !matches!(percept.source, Source::Seen | Source::Heard) {
            return;
        }
        let reach = self.reach(Word::Callout, from);
        if reach == Reach::Nobody {
            return;
        }
        let percept = Percept { source: Source::Told { by }, ..*percept };
        self.calls.callouts.push(Callout { at: percept.time + delay_ms, percept, reach, taken: 0 });
    }

    /// A bot of the team was hit from out of its sight: the teammates it
    /// reaches look that way.
    pub(super) fn call_shot_from(&mut self, shot: ShotFrom) {
        let reach = self.reach(Word::ShotFrom, shot.at);
        self.calls.shots_from.push((shot, reach));
    }

    /// The "shot from there" callouts the bot at `me`, who stands at `ear`,
    /// has heard by `now` (not its own).
    pub(super) fn shots_told(&self, me: Place, ear: Vec3, now: u32) -> impl Iterator<Item = &ShotFrom> {
        let heard = move |(shot, reach): &&(ShotFrom, Reach)| shot.by != me && shot.time <= now && reach.reaches(ear);
        self.calls.shots_from.iter().filter(heard).map(|(shot, _)| shot)
    }

    /// The callouts the bot at `me`, who stands at `ear`, hears by `now`
    /// (not its own), each once (handed back at every think, a callout came
    /// again with its old time and place over what the bot sensed since),
    /// and the old ones dropped.
    pub(super) fn heard_by(&mut self, me: Place, ear: Vec3, now: u32) -> Vec<Percept> {
        self.calls.callouts.retain(|callout| callout.at + 3_000 >= now);
        // Places past the mask's 64 take a callout at every think, as
        // before (the memory takes none older than what it knows).
        let bit = (me < 64).then(|| 1u64 << me);
        let mut out = Vec::new();
        for Callout { at, percept, reach, taken } in &mut self.calls.callouts {
            if *at > now
                || percept.source == (Source::Told { by: me })
                || !reach.reaches(ear)
                || bit.is_some_and(|bit| *taken & bit != 0)
            {
                continue;
            }
            *taken |= bit.unwrap_or(0);
            out.push(*percept);
        }
        out
    }

    /// Danger spots of the last `ms`.
    pub(super) fn danger_within(&self, now: u32, ms: u32) -> impl Iterator<Item = &DangerSpot> {
        self.combat.danger.iter().filter(move |spot| spot.time + ms >= now)
    }

    /// [take.clear_first] A bot knows `hold`'s man by his spot at a loose battery: kept, one a man, the latest sensing (a
    /// newer one starts the look over; the same one keeps what the looks found).
    pub(super) fn hold_battery(&mut self, hold: BatteryHold) {
        match self.taking.battery_holds.iter_mut().find(|h| h.who == hold.who) {
            Some(h) if h.sensed < hold.sensed => *h = hold,
            Some(_) => {}
            None => self.taking.battery_holds.push(hold),
        }
    }

    /// [take.clear_first] Whether the team saw `who`'s spot sensed at `sensed` (or later) empty: that spot of him is no threat.
    pub(super) fn hold_cleared(&self, who: Place, sensed: u32) -> bool {
        self.taking.battery_holds.iter().any(|h| h.who == who && h.look == HoldLook::Cleared && h.sensed >= sensed)
    }

    /// `who` means to be at `at` (made again at every think).
    pub(super) fn claim(&mut self, who: Place, at: Vec3, now: u32) {
        match self.claimed.claims.iter_mut().find(|c| c.who == who) {
            Some(c) => (c.at, c.time) = (at, now),
            None => self.claimed.claims.push(Claim { who, at, time: now }),
        }
    }

    /// `who` runs along route `route` of `side`'s, drawn at `drawn`, and is on it at `now`.
    pub(super) fn claim_route(&mut self, who: Place, side: i32, route: usize, drawn: u32, now: u32) {
        let claim = RouteClaim { who, side, route, drawn, seen: now };
        match self.claimed.route_claims.iter_mut().find(|c| c.who == who) {
            Some(c) => *c = claim,
            None => self.claimed.route_claims.push(claim),
        }
    }

    /// `who` runs along no route any more.
    pub(super) fn release_route(&mut self, who: Place) {
        self.claimed.route_claims.retain(|c| c.who != who);
    }

    /// The runs of bots other than `except` on `side`'s route `route`, drawn within `fresh_ms` of `now`.
    pub(super) fn route_claims_of_others(
        &self,
        except: Place,
        side: i32,
        route: usize,
        now: u32,
        fresh_ms: u32,
    ) -> impl Iterator<Item = &RouteClaim> {
        self.claimed.route_claims.iter().filter(move |c| {
            c.who != except
                && c.side == side
                && c.route == route
                && c.seen + CLAIM_KEEP_MS >= now
                && c.drawn <= now
                && now - c.drawn <= fresh_ms
        })
    }

    /// The claims of bots other than `except` that are still kept at `now`.
    pub(super) fn claims_of_others(&self, except: Place, now: u32) -> impl Iterator<Item = &Claim> {
        self.claimed.claims
            .iter()
            .filter(move |c| c.who != except && c.time + CLAIM_KEEP_MS >= now)
    }

    /// `who` planned a smoke to land at `at` against the shooter whose eye is `against`.
    pub(super) fn claim_smoke(&mut self, claim: SmokeClaim) {
        self.claimed.smoke_claims.retain(|c| claim.time.saturating_sub(c.time) <= THROW_CLAIM_KEEP_MS);
        self.claimed.smoke_claims.push(claim);
    }

    /// Whether a smoke landing at `at` against `against` is a mate's (not `except`'s) within `m` of his landing or
    /// against his shooter (within 2 m), planned within `ms` of `now`.
    pub(super) fn smoke_claimed(&self, except: Place, at: Vec3, against: Vec3, now: u32, m: f32, ms: u32) -> bool {
        self.claimed.smoke_claims.iter().any(|c| {
            c.who != except
                && now.saturating_sub(c.time) <= ms
                && (c.at.distance_xz(at) <= m || (c.against.distance_xz(against) <= 2.0 && (c.against.y - against.y).abs() <= 2.0))
        })
    }

    /// `who` decided to throw a grenade at `at` (one claim a throw: a bot's
    /// own volley is not held against it, [`Self::throws_of_others`]).
    pub(super) fn claim_throw(&mut self, who: Place, at: Vec3, now: u32) {
        self.claimed.throws.push(ThrowClaim { who, at, time: now });
    }

    /// The throw claims of bots other than `except` made within `ms` of
    /// `now`.
    pub(super) fn throws_of_others(
        &self,
        except: Place,
        now: u32,
        ms: u32,
    ) -> impl Iterator<Item = &ThrowClaim> {
        self.claimed.throws
            .iter()
            .filter(move |c| c.who != except && c.time + ms >= now)
    }

    /// Record a theft of `battery` from our container at `at` at match time `time`.
    pub(super) fn record_theft(&mut self, battery: usize, at: Vec3, time: u32, thief: Option<Place>) {
        self.stolen.thefts_match += 1;
        self.stolen.last_theft_ms = Some(time);
        self.stolen.thefts.push(Theft { battery, at, time, thief });
    }

    /// The player at `who` left the match: no callout about it is heard,
    /// and no theft names it. The battery it took is still where it was
    /// last known.
    pub(super) fn forget(&mut self, who: Place) {
        self.forget_callouts(who);
        self.enemies.weapons.forget(who);
        self.claimed.claims.retain(|c| c.who != who);
        self.release_route(who);
        self.enemies.wounds.forget(who);
        for theft in &mut self.stolen.thefts {
            if theft.thief == Some(who) {
                theft.thief = None;
            }
        }
    }

    /// The enemy at `who` died: no callout about him is heard any more (he
    /// is not where he was; a callout of the moment before his death would
    /// bring him back to the memories that forgot him), and any battery hold
    /// attributed to him is pruned immediately.
    pub(super) fn forget_callouts(&mut self, who: Place) {
        self.calls.callouts.retain(|callout| callout.percept.who != who);
        self.taking.battery_holds.retain(|h| h.who != who);
        self.calls.vulnerable.retain(|c| c.who != who);
    }

    /// Records a fair vulnerability cue for `cue.who`, replacing any earlier expired/shorter cue on the same player.
    pub(super) fn note_vulnerable(&mut self, cue: VulnerableCue, now: u32) {
        self.calls.vulnerable.retain(|c| c.until > now);
        match self.calls.vulnerable.iter_mut().find(|c| c.who == cue.who) {
            Some(existing) => {
                existing.at = cue.at;
                existing.kind = cue.kind;
                existing.ready_at = existing.ready_at.min(cue.ready_at);
                existing.until = existing.until.max(cue.until);
            }
            None => self.calls.vulnerable.push(cue),
        }
    }

    /// Active vulnerability cue for `who` at `now` (`ready_at <= now < until`).
    pub(super) fn vulnerable_for(&self, who: Place, now: u32) -> Option<VulnerableCue> {
        self.calls.vulnerable
            .iter()
            .copied()
            .find(|c| c.who == who && c.ready_at <= now && now < c.until)
    }

    /// Nearest active vulnerability cue within `max_m` of `from` at `now`.
    pub(super) fn nearest_vulnerable(&self, from: Vec3, now: u32, max_m: f32) -> Option<VulnerableCue> {
        self.calls.vulnerable
            .iter()
            .copied()
            .filter(|c| c.ready_at <= now && now < c.until && c.at.distance_xz(from) <= max_m)
            .min_by(|a, b| a.at.distance_xz(from).total_cmp(&b.at.distance_xz(from)))
    }

    /// Stamps a post-detonation flush window `(at, blast_at + FLUSH_SAFETY_MS, blast_at + FLUSH_POST_BLAST_MS)`
    /// into the fixed 4-slot `flushed_zones` table (zero heap allocations).
    pub(super) fn note_flushed_zone(&mut self, at: Vec3, blast_at: u32) {
        let from = blast_at.saturating_add(super::threat::FLUSH_SAFETY_MS);
        let until = blast_at.saturating_add(super::threat::FLUSH_POST_BLAST_MS);
        if let Some(slot) = self.combat.flushed_zones.iter_mut().find(|(z, _, u)| {
            *u > 0
                && z.distance_xz(at) <= super::threat::AREA_M
                && (z.y - at.y).abs() <= super::threat::RELOCATE_DY_M
        }) {
            *slot = (at, slot.1.min(from), slot.2.max(until));
            return;
        }
        let target_idx = self
            .combat.flushed_zones
            .iter()
            .position(|&(_, _, u)| u == 0)
            .unwrap_or_else(|| {
                self.combat.flushed_zones
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (_, _, u))| *u)
                    .map_or(0, |(idx, _)| idx)
            });
        self.combat.flushed_zones[target_idx] = (at, from, until);
    }

    /// Whether any friendly frag blast within `radius_m` (same floor band) is in its safe post-blast
    /// swing window `[from, until)` at `now`.
    pub(super) fn zone_flushed(&self, at: Vec3, now: u32, radius_m: f32) -> bool {
        zone_flushed_in(&self.combat.flushed_zones, at, now, radius_m)
    }

    /// Where the team believes battery `battery` lies.
    pub(super) fn battery(&self, battery: usize) -> Option<&KnownBattery> {
        self.loose.batteries.get(battery)?.as_ref()
    }

    /// Battery `battery` lies at `at` as far as the team knows (`None`:
    /// it does not know).
    pub(super) fn set_battery(&mut self, battery: usize, known: Option<KnownBattery>) {
        if self.loose.batteries.len() <= battery {
            if known.is_none() {
                return;
            }
            self.loose.batteries.resize(battery + 1, None);
        }
        self.loose.batteries[battery] = known;
    }

    /// [`Self::set_battery`], with a note of the change and `why` when the
    /// team comes to know the battery, forgets it, sees it moved over 1 m,
    /// or it comes onto or goes off the HUD; a spot only put right again
    /// writes nothing.
    pub(super) fn change_battery(
        &mut self,
        battery: usize,
        known: Option<KnownBattery>,
        why: impl FnOnce() -> String,
    ) {
        let was = self.battery(battery).copied();
        let text = match (was, known) {
            (None, Some(now)) => Some(format!(
                "battery {battery} known at {} ({})",
                spot(now),
                why()
            )),
            (Some(then), None) => Some(format!(
                "battery {battery} no longer known at {} ({})",
                spot(then),
                why()
            )),
            (Some(then), Some(now)) if (then.at - now.at).length() > 1.0 || then.hud != now.hud => {
                Some(format!(
                    "battery {battery} known at {}, was {} ({})",
                    spot(now),
                    spot(then),
                    why()
                ))
            }
            _ => None,
        };
        self.loose.battery_notes.extend(text);
        self.set_battery(battery, known);
    }

    /// The batteries on `side`'s HUD, from two worlds' states
    /// (`player_bots_behaviour.md` §2). The client (PROVEN in 0.21d's
    /// `gather_victory_items_rule::fill_match_hud_state` 0x1FBDF4 and
    /// `victory_item_core::initialize`/`deactivate`, the same in 0.26g's
    /// 0x3140C0, 0x300BEA, 0x30104E, 0x3010A4) shows a lying battery to a
    /// team whose bit is set in the battery's mask; the mask is empty when
    /// the battery appears, set to the picker's team alone on a pickup, to
    /// the carrier's team alone on a drop (a death too), emptied when it is
    /// put in, and a player's spot adds his team. The world carries that
    /// mask (`m_spotted_mask`, `MatchView::marks`; `1 << team`: 1 is team
    /// 0's, 2 team 1's, as the matches of 2026-10-16 show: every drop gave
    /// the carrier's team's alone, never both), and a lying battery is on
    /// our HUD exactly when our bit is set. It stays set when the game puts back a
    /// battery that fell through the floor about 2 m away (level_01's hole
    /// at about (-43.5, 3.8), matches 0x1a09…/0x7298…: team 1 lost its
    /// battery for 125 s and 32 s when the HUD was reckoned from moves).
    /// So:
    /// - a battery dropped by our carrier is on our HUD where it lies,
    ///   wherever the game moves it while it lies;
    /// - one our HUD showed goes from it when anybody picks it up, or when
    ///   it is put in;
    /// - one our teammate carries is known by him (the HUD shows him);
    /// - one only seen by a bot stays where it was seen.
    ///
    /// A view without the masks (a tool or test that gives none) reckons
    /// the HUD from the states: our carrier's drop is ours, and a battery
    /// that moved more than 1 m between two worlds left the HUD.
    /// The commander's poll: what `side`'s bots know of each enemy
    /// human goes into [`EnemyRecord::humans`] (CG-12). His places from their
    /// own senses and callouts (`tracks`: the bots' memories; the latest of
    /// each human, within [`LANE_CELL_M`] of error), the thefts the HUD
    /// told, and his kills on the scoreboard placed at our latest death of
    /// the last 2 s (the kill feed).
    #[cfg(test)]
    fn learn_humans<'a>(
        &mut self,
        side: Side,
        view: &MatchView,
        tracks: impl Iterator<Item = &'a Track>,
        now: u32,
    ) {
        self.learn_humans_as(side, view, tracks, now, false);
    }

    /// [`Self::learn_humans`], with every body of the other team taken for a human if `enemy_all` (the bench's model of
    /// Player vs Bots, where every enemy of a bot is one: `SRP_BENCH_ENEMY_HUMAN_LANES`; only the lanes read it).
    pub(super) fn learn_humans_as<'a>(
        &mut self,
        side: Side,
        view: &MatchView,
        tracks: impl Iterator<Item = &'a Track>,
        now: u32,
        enemy_all: bool,
    ) {
        let human = |who: Place| {
            view.place(who)
                .is_some_and(|p| (enemy_all || !p.bot) && view.is_foe(side, p))
        };
        let mut latest: Vec<(Place, Vec3, u32, f32)> = Vec::new();
        for t in tracks {
            if !t.source.own() || t.error_m > LANE_CELL_M || !human(t.who) {
                continue;
            }
            match latest.iter_mut().find(|l| l.0 == t.who) {
                Some(l) if (t.time, -t.error_m) > (l.2, -l.3) => {
                    *l = (t.who, t.at, t.time, t.error_m)
                }
                Some(_) => {}
                None => latest.push((t.who, t.at, t.time, t.error_m)),
            }
        }
        latest.sort_by_key(|l| l.0);
        for (who, at, time, _) in latest {
            self.enemies.humans.knew(who, at, time);
        }
        for theft in &self.stolen.thefts {
            if let Some(thief) = theft.thief.filter(|&p| human(p)) {
                self.enemies.humans.stole(thief, theft.battery, theft.time);
            }
        }
        let death = self
            .combat.losses
            .iter()
            .filter(|l| l.time + 2_000 >= now)
            .max_by_key(|l| l.time)
            .map(|l| l.at);
        if self.reads_of_deaths() {
            for p in view.places.iter().filter(|p| p.present && human(p.place)) {
                self.enemies.humans.shown_kills(p.place, p.kills, death, now);
            }
        }
    }

    #[cfg(test)]
    fn hud_update(&mut self, side: Side, before: &MatchView, after: &MatchView, time: u32) {
        self.hud_update_on(side, before, after, time, None);
    }

    /// [`Self::hud_update`], with `on_floor` (`take.drop_impossible`): whether a floor can hold a battery lying at a spot. A HUD
    /// spot none can is no belief: the team forgets the battery there and looks where the HUD last showed it on a floor.
    pub(super) fn hud_update_on(
        &mut self,
        side: Side,
        before: &MatchView,
        after: &MatchView,
        time: u32,
        on_floor: Option<&dyn Fn(Vec3) -> bool>,
    ) {
        let side_of = |carrier: Option<Place>| carrier.and_then(|p| after.place(p)).map(|p| p.side);
        if on_floor.is_some() && self.loose.floor_beliefs.len() < after.batteries.len() {
            self.loose.floor_beliefs.resize(after.batteries.len(), FloorBelief::Unknown);
        }
        for (battery, now) in after.batteries.iter().enumerate() {
            let was = before.batteries.get(battery).copied();
            let known = self.battery(battery).copied();
            match *now {
                BatteryState::Free(at) => {
                    let hud = match (after.marks.get(battery), was) {
                        // The client's own HUD: a bit a team (a lone side's has no battery marks).
                        (Some(&mask), _) => side.team().is_some_and(|team| mask & (1 << team.index()) != 0),
                        // Lying still: as it was.
                        (None, Some(BatteryState::Free(then))) if then.distance_xz(at) <= 1.0 => {
                            known.is_some_and(|k| k.hud)
                        }
                        (None, Some(BatteryState::Carried(carrier))) => {
                            side_of(carrier) == Some(side)
                        }
                        // New, moved unseen, or out of a container.
                        _ => false,
                    };
                    if hud && let Some(on_floor) = on_floor {
                        let belief = self.loose.floor_beliefs[battery];
                        if on_floor(at) {
                            self.loose.floor_beliefs[battery] = FloorBelief::OnFloor(at);
                        } else {
                            let last_floor = match belief {
                                FloorBelief::OnFloor(p) => Some(p),
                                FloorBelief::Impossible { last_floor } => last_floor,
                                FloorBelief::Unknown => None,
                            };
                            self.loose.floor_beliefs[battery] = FloorBelief::Impossible { last_floor };
                            if !matches!(belief, FloorBelief::Impossible { .. }) {
                                self.drop_impossible(battery, at, last_floor, time);
                            }
                            continue;
                        }
                    }
                    if hud {
                        self.change_battery(battery, Some(KnownBattery { at, time, hud }), || {
                            "the HUD shows it".into()
                        });
                    } else if known.is_some_and(|k| k.hud) {
                        self.change_battery(battery, None, || "the HUD no longer shows it".into());
                    }
                }
                BatteryState::Carried(carrier) => {
                    if let Some(belief) = self.loose.floor_beliefs.get_mut(battery) {
                        *belief = FloorBelief::Unknown;
                    }
                    if known.is_some_and(|k| k.hud) || side_of(carrier) == Some(side) {
                        self.change_battery(battery, None, || match carrier {
                            Some(p) => format!("carried by player {p}"),
                            None => "carried".into(),
                        });
                    }
                }
                BatteryState::Home(id) => {
                    if let Some(belief) = self.loose.floor_beliefs.get_mut(battery) {
                        *belief = FloorBelief::Unknown;
                    }
                    if known.is_some_and(|k| k.hud) {
                        self.change_battery(battery, None, || format!("put in container {id}"));
                    }
                }
            }
        }
    }

    /// When a bot of the team last saw spawner `spawner`'s spot.
    pub(super) fn spawner_seen(&self, spawner: usize) -> Option<u32> {
        self.loose.spawners_seen.get(spawner).copied().flatten()
    }

    pub(super) fn saw_spawner(&mut self, spawner: usize, now: u32) {
        if self.loose.spawners_seen.len() <= spawner {
            self.loose.spawners_seen.resize(spawner + 1, None);
        }
        self.loose.spawners_seen[spawner] = Some(now);
    }

    pub(super) fn forget_old(&mut self, now: u32) {
        self.combat.danger.retain(|spot| spot.time + 30_000 >= now);
        self.calls.shots_from.retain(|(shot, _)| shot.time + 20_000 >= now);
        self.stolen.thefts.retain(|theft| theft.time + 60_000 >= now);
        self.enemies.wounds.forget_old(now);
        self.combat.losses.retain(|loss| loss.time + LOSS_KEEP_MS >= now);
        self.carriers.carriers_seen
            .retain(|seen| seen.time + CARRIER_SEEN_KEEP_MS >= now);
        self.loose.looks.retain(|look| look.until >= now);
        self.carriers.carrier_places
            .retain(|p| p.time + CARRIER_PLACES_KEEP_MS >= now);
        self.taking.falls.retain(|f| f.time + FALLS_KEEP_MS >= now);
        self.claimed.claims.retain(|c| c.time + CLAIM_KEEP_MS >= now);
        self.claimed.route_claims.retain(|c| c.seen + CLAIM_KEEP_MS >= now);
        self.claimed.throws.retain(|c| c.time + THROW_CLAIM_KEEP_MS >= now);
        self.calls.vulnerable.retain(|c| c.until > now);
        for slot in &mut self.combat.flushed_zones {
            if slot.2 > 0 && slot.2 <= now {
                *slot = (Vec3::ZERO, 0, 0);
            }
        }
    }

    /// `who`, going for a battery lying at `at`, fell near it (once in
    /// [`FALL_SAME_MS`] a bot).
    pub(super) fn fell_near(&mut self, who: Place, at: Vec3, time: u32) {
        if self
            .taking.falls
            .iter()
            .any(|f| f.who == who && f.time + FALL_SAME_MS > time)
        {
            return;
        }
        self.taking.falls.push(Fall { who, at, time });
    }

    /// Whether a battery lying at `at` is set aside for the team: `count`
    /// falls at it within `window_ms`, the last less than `aside_ms` ago
    /// (0x1b8ee975: battery 6 lay 455 s by a ledge, 166 Collect plays, 17
    /// falls, 7 of them deaths).
    pub(super) fn fallen_at(
        &self,
        at: Vec3,
        now: u32,
        count: usize,
        window_ms: u32,
        aside_ms: u32,
    ) -> bool {
        let falls: Vec<u32> = self
            .taking.falls
            .iter()
            .filter(|f| {
                f.at.distance_xz(at) <= FALL_SPOT_M
                    && (f.at.y - at.y).abs() <= FALL_SPOT_UP_M
                    && f.time + window_ms >= now
            })
            .map(|f| f.time)
            .collect();
        count > 0
            && falls.len() >= count
            && falls
                .iter()
                .max()
                .is_some_and(|&last| now < last + aside_ms)
    }

    /// A bot of the team sensed the enemy carrier at `who` at `at`, within
    /// `error_m`. `carrying(place)`: whether a place carries now; the
    /// places of one who no longer does are dropped (a new carry starts
    /// afresh).
    pub(super) fn carrier_at(
        &mut self,
        who: Place,
        at: Vec3,
        error_m: f32,
        time: u32,
        carrying: impl Fn(Place) -> bool,
    ) {
        self.carriers.carrier_places.retain(|p| carrying(p.who));
        self.carriers.carrier_places.push(CarrierPlace {
            who,
            at,
            error_m,
            time,
        });
    }

    /// The world of `now`, after one that showed the prize as `before`, to this side (`own`): the man on every map.
    pub(super) fn mark(&mut self, own: Side, before: Option<ArtefactOnMap>, view: &MatchView, now: u32) {
        self.marked = Marked::world(self.marked.take(), own, before, view, now);
    }

    /// What the man on every map has left of his way home at `now` ([`Marked::way_home`]).
    pub(super) fn mark_way_home(&mut self, now: u32, left_m: impl FnOnce(Place, Vec3) -> Option<f32>) {
        if let Some(marked) = &mut self.marked {
            marked.way_home(now, left_m);
        }
    }

    /// Whether every map shows `who` about `at`: a bot that sees him there expected him.
    pub(super) fn shown_at(&self, who: Place, at: Vec3) -> bool {
        self.marked.as_ref().is_some_and(|marked| marked.who == who && marked.is_near(at, noticing::KNOWN_M))
    }

    /// The stay of the man on every map, if he stays.
    pub(super) fn marked_stay(&self) -> Option<Stay> {
        self.marked.as_ref()?.stay()
    }

    /// Where the side goes for `who`, the man on every map: where he stays, or where he is now if he does not bring the prize home
    /// ([`Marked::gone_for`]).
    pub(super) fn stay_of(&self, who: Place) -> Option<Stay> {
        self.marked.as_ref().filter(|marked| marked.who == who)?.gone_for()
    }

    /// Where the enemy at `who` stays, as far as this side knows: a man on every map by his dot ([`Trail`]); a battery's carrier by the
    /// side's senses of the last `window_ms`, all within `still_m` ([`Self::carrier_still`]).
    pub(super) fn stays(&self, who: Place, now: u32, window_ms: u32, still_m: f32) -> Option<Vec3> {
        match &self.marked {
            Some(marked) if marked.who == who => marked.stay().map(|stay| stay.at),
            _ => self.carrier_still(who, now, window_ms, still_m),
        }
    }

    /// Where the enemy carrier at `who` has stayed: his places of the last
    /// `window_ms` and more (the first at least that old) all lie within
    /// their error and `still_m` of their middle, three of them at least;
    /// that middle. A thief cheat's place (10 m off) is drawn every 3 s,
    /// so a carrier who walks home on it is seen to move within seconds.
    fn carrier_still(&self, who: Place, now: u32, window_ms: u32, still_m: f32) -> Option<Vec3> {
        let places: Vec<&CarrierPlace> = self
            .carriers.carrier_places
            .iter()
            .filter(|p| p.who == who)
            .collect();
        let first = places.iter().map(|p| p.time).min()?;
        if places.len() < 3 || first + window_ms > now {
            return None;
        }
        let n = places.len() as f32;
        let sum = places.iter().fold(Vec3::ZERO, |sum, p| sum + p.at);
        let middle = sum * (1.0 / n);
        places
            .iter()
            .all(|p| p.at.distance_xz(middle) <= p.error_m + still_m)
            .then_some(middle)
    }

    /// A bot of the team saw the enemy at `who` carrying `battery`.
    pub(super) fn saw_carrying(&mut self, who: Place, battery: usize, at: Vec3, time: u32) {
        self.carriers.carriers_seen.retain(|seen| seen.who != who);
        self.carriers.carriers_seen.push(CarrierSeen {
            who,
            battery,
            at,
            time,
        });
    }

    /// Whether a bot of the team saw the enemy at `who` carrying a battery within `within_ms` of `now`.
    pub(super) fn seen_carrying(&self, who: Place, now: u32, within_ms: u32) -> bool {
        self.carriers.carriers_seen.iter().any(|s| s.who == who && now <= s.time.saturating_add(within_ms))
    }

    /// Whether the team knows the enemy at `who` carried `battery`: he
    /// stole it from us (the HUD's theft), or a bot saw him carrying it.
    pub(super) fn knew_carrying(&self, who: Place, battery: usize) -> bool {
        self.stolen.thefts
            .iter()
            .any(|t| t.battery == battery && t.thief == Some(who))
            || self
                .carriers.carriers_seen
                .iter()
                .any(|s| s.who == who && s.battery == battery)
    }

    /// Whether an enemy currently carries a battery stolen from OUR container (`self.thefts`).
    /// Ignores neutral spawner batteries carried by enemies so `Push` never deadlocks on neutral pickups.
    pub(super) fn has_stolen_carrier(&self, view: &MatchView, side: Side) -> bool {
        self.stolen.thefts.iter().any(|theft| {
            matches!(
                view.batteries.get(theft.battery),
                Some(BatteryState::Carried(carrier))
                    if carrier.is_none_or(|p| view.place(p).is_some_and(|v| v.alive && view.is_foe(side, v)))
            )
        })
    }

    /// Decayed enemy combat danger in `region_id` (O(1)).
    pub(super) fn region_danger(&self, region_id: u32) -> f32 {
        self.combat.region_field.region_danger(region_id)
    }

    /// Weak-side score (`enemy_danger - 0.5 * friendly_presence`) in `region_id` (O(1)).
    fn weak_side_score(&self, region_id: u32) -> f32 {
        self.combat.region_field.weak_side_score(region_id)
    }

    /// Weak-side score at `at` (0.0 if off the grid or uninitialized).
    pub(super) fn weak_side_at(&self, tactics: &super::tactics::Tactics, at: Vec3) -> f32 {
        if self.combat.region_field.enemy_danger.is_empty() && self.combat.region_field.friendly_presence.is_empty() {
            return 0.0;
        }
        tactics
            .world
            .grid
            .locate(at, 3.0)
            .map_or(0.0, |node| self.weak_side_score(tactics.regions().of(node)))
    }

    /// Step the team's decaying per-region danger & presence field.
    pub(super) fn update_region_field(
        &mut self,
        tactics: &super::tactics::Tactics,
        now: u32,
        friendlies: &[Vec3],
        tracks: &[(Place, Vec3, u32)],
        heavy_hits: &[(Vec3, u32)],
    ) {
        let CombatGround {
            losses,
            region_field,
            ..
        } = &mut self.combat;
        region_field.update(tactics, now, friendlies, tracks, losses, heavy_hits);
    }

    /// Where the team looks for `battery`, dropped by a carrier it lost.
    /// [take.drop_impossible] The HUD shows `battery` at `at`, where no floor holds it: the team forgets it there, and looks where
    /// it last lay on a floor (`last_floor`), if the HUD ever showed it on one.
    fn drop_impossible(&mut self, battery: usize, at: Vec3, last_floor: Option<Vec3>, time: u32) {
        use super::plays::collect::take_counts::{Count, count};
        count(Count::ImpossibleDropped);
        let why = format!("the HUD shows it at [{:.1}, {:.1}, {:.1}], where no floor holds it", at.x, at.y, at.z);
        if self.battery(battery).is_some() {
            self.change_battery(battery, None, || why);
        } else {
            self.loose.battery_notes.push(format!("battery {battery} not taken in: {why}"));
        }
        if let Some(floor) = last_floor {
            count(Count::ImpossibleLook);
            self.add_look(LookSpot { battery, at: floor, time, until: time + LOOK_KEEP_MS, theft: false });
            self.loose.battery_notes.push(format!(
                "looks for battery {battery} where it last lay on a floor, [{:.1}, {:.1}, {:.1}]",
                floor.x, floor.y, floor.z
            ));
        }
    }

    pub(super) fn add_look(&mut self, look: LookSpot) {
        self.loose.looks.retain(|l| l.battery != look.battery);
        self.loose.looks.push(look);
    }

    /// Where the team looks for `battery`, dropped by a thief alive: the
    /// spots `at`, until `until`.
    pub(super) fn add_theft_looks(&mut self, battery: usize, at: &[Vec3], time: u32, until: u32) {
        self.loose.looks.retain(|l| l.battery != battery);
        self.loose.looks.extend(at.iter().map(|&at| LookSpot {
            battery,
            at,
            time,
            until,
            theft: true,
        }));
    }

    /// The look spots still worth a look for `side`: not the ones
    /// whose battery the team knows of now (seen lying, on its HUD, home,
    /// or carried by a teammate).
    pub(super) fn settle_looks(&mut self, side: Side, view: &MatchView) {
        if self.loose.looks.is_empty() {
            return;
        }
        let known: Vec<bool> = (0..view.batteries.len())
            .map(|b| {
                self.battery(b).is_some()
                    || match view.batteries[b] {
                        BatteryState::Home(_) => true,
                        BatteryState::Carried(Some(p)) => {
                            view.place(p).is_some_and(|p| p.side == side)
                        }
                        _ => false,
                    }
            })
            .collect();
        self.loose.looks
            .retain(|look| !known.get(look.battery).copied().unwrap_or(true));
    }
}

#[cfg(test)]
mod tests;
