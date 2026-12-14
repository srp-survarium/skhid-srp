//! The team's jobs on held spots (K2): a held spot as a line the commander reads ([`HeldLine`]), who flanks and who pins it
//! ([`Job`]), when a job is given, passed on and ended ([`jobs_tick`]), and the picture of both that a bot's think gets
//! ([`Picture`]).

use mapdata::Vec3;

#[cfg(test)]
use super::super::geom::angle_xz;
use super::super::view::Place;
use super::counts::{Count, Offer, count};
use super::spots::{AREA_M, FLUSH_POST_BLAST_MS, FLUSH_SAFETY_MS, HeldLane, in_lane};

/// How far round a job's held spot its flank and pin rings look under and over his height for floors, m
/// (`ThreatTuning::job_spot_levels`): a storey or two, as Crossfire's `up_m`.
pub(crate) const JOB_LEVELS_M: f32 = 8.0;

/// A held spot as the plays read it: its place, shooter, lanes and reach.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HeldLine {
    pub(crate) id: u32,
    pub(crate) at: Vec3,
    pub(crate) shooter: Place,
    /// Each lane: the point it is seen from and the victim's bearing.
    pub(super) lanes: Vec<(Vec3, f32)>,
    /// The way he faces (the mean of his victims' bearings), yaw.
    pub(super) facing: f32,
    pub(crate) reach_m: f32,
    /// The kills it counts (at most [`BEARINGS_KEPT`]).
    pub(crate) kills: usize,
    /// When the team last sensed him on it, if since his last death.
    pub(crate) seen: Option<u32>,
    /// [take.clear_first] The loose battery a man holds whom the team knows by his spot alone: a line of no lanes (no kills
    /// there to give them), made for a Breach (`breach.rs`) whose gather and cover points go by his sight alone
    /// ([`HeldLine::at_battery`]); none for a spot made of his kills.
    pub(crate) battery: Option<usize>,
    /// Match ms when the post-detonation swing window opens (`blast_at + FLUSH_SAFETY_MS`, `0` when none).
    pub(crate) flushed_from: u32,
    /// Match ms until which a teammate's frag aimed at this held line is expected to flush/displace
    /// its shooter (`0` when none). Set to `blast_at + FLUSH_POST_BLAST_MS`.
    pub(crate) flushed_until: u32,
}

/// [take.clear_first] A Breach refused on a battery's held line `spot`: where his spot was, how many of the team's bots were
/// free for crossers (free and out of a fight), and until when the refusal stands at most (`breach::DUE_MS`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BatteryRefused {
    pub(crate) spot: u32,
    pub(crate) at: Vec3,
    pub(crate) free: usize,
    pub(crate) until: u32,
}

impl BatteryRefused {
    /// Whether the refusal still stands at `now` for the line at `at` with `free` bots free for crossers: within its time,
    /// his spot not moved off it (within `on_m`, the held spots' own "on the spot"), and no more bots free than then.
    pub(crate) fn stands(&self, at: Vec3, free: usize, now: u32, on_m: f32) -> bool {
        now < self.until && at.distance_xz(self.at) <= on_m && free <= self.free
    }
}

/// [take.clear_first] The ids of the held lines at a loose battery ([`HeldLine::at_battery`]) start here, one a shooter: above
/// every spot's id (`ThreatSpots` counts its spots from 0).
pub(crate) const BATTERY_LINE_ID: u32 = 0x4000_0000;

impl HeldLine {
    /// [take.clear_first] The held line of a man holding a loose battery whom the team knows by his spot alone
    /// (`know::BatteryHold`): no lanes and no reach (it covers no ground), his spot, his last sensing.
    pub(crate) fn at_battery(hold: &super::super::know::BatteryHold) -> Self {
        Self {
            id: BATTERY_LINE_ID + hold.who as u32,
            at: hold.at,
            shooter: hold.who,
            lanes: Vec::new(),
            facing: 0.0,
            reach_m: 0.0,
            kills: 0,
            seen: Some(hold.sensed),
            battery: Some(hold.battery),
            flushed_from: 0,
            flushed_until: 0,
        }
    }

    /// A line for the tests of those who read one: a shooter at `at` who killed `victims`, sensed on it at `seen`.
    #[cfg(test)]
    pub(crate) fn for_test(id: u32, shooter: Place, at: Vec3, victims: &[Vec3], seen: Option<u32>) -> Self {
        let lanes: Vec<(Vec3, f32)> = victims.iter().map(|&v| (at, angle_xz(at, v))).collect();
        Self {
            id,
            at,
            shooter,
            facing: lanes.first().map_or(0.0, |l| l.1),
            lanes,
            reach_m: 50.0,
            kills: victims.len(),
            seen,
            battery: None,
            flushed_from: 0,
            flushed_until: 0,
        }
    }

    /// Whether a teammate's frag aimed at this line is currently in the post-blast flush window
    /// (`flushed_from <= now < flushed_until`): safe to swing while the camper is displaced.
    pub(crate) fn is_flushed(&self, now: u32) -> bool {
        self.flushed_until > 0 && now >= self.flushed_from && now < self.flushed_until
    }

    /// Whether a teammate's frag is currently incoming or in its post-blast flush window (`now < flushed_until`).
    pub(crate) fn flush_active(&self, now: u32) -> bool {
        self.flushed_until > 0 && now < self.flushed_until
    }

    /// The ground direction he faces, as `kin::forward` gives one.
    pub(crate) fn facing_dir(&self) -> [f32; 2] {
        [self.facing.sin(), self.facing.cos()]
    }

    /// Whether `p` is in one of his lanes, within his reach: the ground he
    /// killed in. Geometry only: what of it he sees is the cast's
    /// ([`Covered`]); the plays ask this one, which needs no cast finished.
    pub(crate) fn covers(&self, p: Vec3) -> bool {
        p.distance_xz(self.at) <= self.reach_m && self.lanes.iter().any(|&(from, b)| in_lane(&[b], from, p))
    }

    /// design-p1c §6: whether a point of his lanes, walked from where each is seen in `step_m` steps to his reach, is ground
    /// `other` covers too ([`Self::covers`]): two holders who see one lane.
    fn shares_ground(&self, other: &HeldLine, step_m: f32) -> bool {
        let step = step_m.max(1.0);
        let steps = (self.reach_m / step).ceil() as usize;
        self.lanes.iter().any(|&(from, b)| {
            (1..=steps).any(|i| {
                let d = i as f32 * step;
                let p = Vec3::new(from.x + b.sin() * d, from.y, from.z + b.cos() * d);
                p.distance_xz(self.at) <= self.reach_m && other.covers(p)
            })
        })
    }
}

/// A role of the team job on a held spot (K2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Goes round to his side (Flank, facing from his death lanes).
    Flanker,
    /// Holds him from the edge of his reach, out of his lanes (Crossfire).
    Pinner,
    /// One of a Breach's two crossers (`breach.rs`): gathers out of his lanes, goes on one tick to a cover point that sees his
    /// spot. A Flank job has none.
    Crosser,
}

/// A role's bot and when it was given the role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Holder {
    pub(crate) place: Place,
    pub(crate) since: u32,
}

/// The team job on one held spot: the bots given each role, and those
/// that let a role of it go (not offered it again in this job).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Job {
    /// The spot's number ([`Spot::id`]).
    pub(crate) spot: u32,
    /// Its lanes cover an objective area when it opened: objective work,
    /// its holders outside the [`JOB_SHARE`] cap.
    pub(crate) objective: bool,
    /// Its shooter: one job a shooter (a camper who moved has two spots).
    pub(crate) shooter: Place,
    pub(crate) since: u32,
    pub(crate) flanker: Option<Holder>,
    pub(crate) pinner: Option<Holder>,
    pub(super) passed: Vec<Place>,
}

impl Job {
    /// A job for the tests of those who read one.
    #[cfg(test)]
    pub(crate) fn for_test(spot: u32, shooter: Place, since: u32, flanker: Option<Holder>, pinner: Option<Holder>) -> Self {
        Self { spot, objective: false, shooter, since, flanker, pinner, passed: Vec::new() }
    }

    /// How many bots let a role of this job go (a flanker who died among them): the next flanker's route (A320).
    fn passed_count(&self) -> usize {
        self.passed.len()
    }

    pub(crate) fn role_of(&self, place: Place) -> Option<Role> {
        if self.flanker.is_some_and(|h| h.place == place) {
            Some(Role::Flanker)
        } else if self.pinner.is_some_and(|h| h.place == place) {
            Some(Role::Pinner)
        } else {
            None
        }
    }

    /// A job as the plays' tests read it (no bot let a role of it go).
    #[cfg(test)]
    pub(crate) fn of(spot: u32, shooter: Place, flanker: Option<Holder>, pinner: Option<Holder>) -> Self {
        Self { spot, objective: false, shooter, since: 0, flanker, pinner, passed: Vec::new() }
    }

    pub(crate) fn holder(&self, role: Role) -> Option<Holder> {
        match role {
            Role::Flanker => self.flanker,
            Role::Pinner => self.pinner,
            Role::Crosser => None,
        }
    }

    /// The slot of `role`; a Flank job has no crosser's.
    fn holder_mut(&mut self, role: Role) -> Option<&mut Option<Holder>> {
        match role {
            Role::Flanker => Some(&mut self.flanker),
            Role::Pinner => Some(&mut self.pinner),
            Role::Crosser => None,
        }
    }
}

/// A job runs this long at most, ms, then its spot rests [`JOB_REST_MS`]
/// before another: a flank takes 15-35 s (Flank's `give_up_s` is 35). GUESS.
pub(super) const JOB_MS: u32 = 45_000;
pub(crate) const JOB_REST_MS: u32 = 20_000;

/// Effective expiry timestamp for a `nominal_ms`-long cooldown ending at `until`: halves the
/// nominal cooldown duration while `enemies_dead_share >= PushRule::WIPE_DEAD_SHARE`.
pub(crate) fn wipe_effective_until(until: u32, nominal_ms: u32, enemies_dead_share: f32) -> u32 {
    if enemies_dead_share >= super::super::tuning::PushRule::WIPE_DEAD_SHARE {
        let half = ((nominal_ms as f32) * super::super::tuning::PushRule::WIPE_REST_FACTOR) as u32;
        until.saturating_sub(nominal_ms).saturating_add(half).min(until)
    } else {
        until
    }
}

/// Prunes expired `threat.rested` entries, halving the nominal [`JOB_REST_MS`] cooldown while
/// `enemies_dead_share >= PushRule::WIPE_DEAD_SHARE`.
pub(crate) fn retain_rested(rested: &mut Vec<(u32, u32)>, now: u32, enemies_dead_share: f32) {
    rested.retain(|&(_, until)| now < wipe_effective_until(until, JOB_REST_MS, enemies_dead_share));
}
/// A role's bot that has not taken its play this long after the role was
/// given lets it go (a cooldown, its health, a higher play), ms: the
/// commander polls each second, so a few polls. GUESS.
pub(crate) const JOB_START_MS: u32 = 5_000;
/// A bot this far from a spot or more is given no role, m: Flank's `near`
/// consideration (100 m) less a margin.
pub(crate) const JOB_NEAR_M: f32 = 90.0;
/// Jobs a team runs at once, at most: two bots each.
const JOBS_MAX: usize = 2;
/// The team's bots in jobs, at most one in this many of its players
/// (rounded up): two jobs took 4 of a 6-bot team. GUESS (a third: the
/// flank-and-pin pair of a fire team, the rest on the objective).
pub(crate) const JOB_SHARE: usize = 3;

/// Why a living teammate may take no job or Breach role now ([`Mate::busy`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Busy {
    /// An objective actor ([`super::super::objective::ObjectiveMap::is_actor`]): it carries a battery.
    Carrier,
    /// Nothing left to fire.
    Dry,
    /// Walking out of a damage zone, or on a take inside one.
    ZoneWalk,
    /// Not on a job play and on another held play (`team::held`: Collect, Raid, LateDenial, CoverHuman, a pincer under way).
    HeldPlay,
    /// Not on a job play and at the job health gate (0.40) or below.
    LowHealth,
    /// Not on a job play and on Retreat (PL3: crosser 1 of 7ddf8190's one Breach, on Retreat since 440,281 ms, was picked at
    /// 455,258 ms and `Gone` 5 s later).
    Retreat,
    /// Not on a job play and holding a role of the team's TDM strike (`tdm_strike::TdmStrike::role`): the strike's
    /// preemption takes it to the strike's play (PL3: crosser 6 of that Breach was on the strike's Flank; 12 of 21 roles let
    /// go `outscored_by_Trade` in 7ddf8190 went to the strike's gather Trade).
    Strike,
}

impl Busy {
    /// Every kind, in declaration order (the order of [`super::super::breach::Refused::busy`]).
    pub(crate) const ALL: [Busy; 7] = [Busy::Carrier, Busy::Dry, Busy::ZoneWalk, Busy::HeldPlay, Busy::LowHealth, Busy::Retreat, Busy::Strike];

    /// Its word in the log lines.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Busy::Carrier => "carrying",
            Busy::Dry => "dry",
            Busy::ZoneWalk => "zone walk",
            Busy::HeldPlay => "held play",
            Busy::LowHealth => "low health",
            Busy::Retreat => "retreat",
            Busy::Strike => "strike",
        }
    }
}

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.word())
    }
}

/// A teammate as the job's choice reads it: its place, feet, why it may take no role now if so ([`Busy`]), and the job play
/// it runs now (the role and the spot), if any.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mate {
    pub(crate) place: Place,
    pub(crate) feet: Vec3,
    /// Why it may take no role now; `None`: free.
    pub(crate) busy: Option<Busy>,
    pub(crate) playing: Option<(Role, u32)>,
    /// [A391] The last offer of the role it holds, since it was given (`LastOffers`): a role whose play its bot was asked
    /// for and not offered (no spot, set aside, dry, low health) is let go at once ([`jobs_tick`]). `None`: not asked yet.
    pub(crate) offer: Option<(Role, Offer)>,
}

impl Mate {
    /// Whether it may take a role now.
    pub(crate) fn free(&self) -> bool {
        self.busy.is_none()
    }
}

/// The team as the jobs read it: its living bots that may take a role, its
/// players (bots and humans, the [`JOB_SHARE`] cap's count), and the
/// objective areas ([`super::super::objective::ObjectiveMap::home_spots`]): a job on a spot whose lanes
/// cover one is objective work, outside the cap.
pub(crate) struct JobTeam<'a> {
    pub(crate) mates: &'a [Mate],
    pub(crate) size: usize,
    pub(crate) objective_areas: &'a [Vec3],
    /// [threat.breach] The team's bots holding a Breach's roles off the objective (`breach.rs`): the cap counts them too.
    pub(crate) breach_roles: usize,
    /// [A320 F8 `threat.camp_flank.spare_flanker`] The route starts of the known camp spot at a held spot's place (none: not
    /// one): its flanker role goes to the mate nearest one of them, the one nearest the spot left out.
    pub(crate) flank_from: Option<&'a dyn Fn(Vec3) -> Vec<Vec3>>,
    /// [A391 `threat.job_role_offer`] A role asked for and not offered is let go at once ([`Mate::offer`]).
    pub(crate) role_offer: bool,
    /// [A391 `threat.job_strongest_first`] New jobs try the shooters' spots with the most kills first ([`opening_order`]).
    pub(crate) strongest_first: bool,
    /// [fix-team 1 `threat.job_role_needs_spot`] Whether the mate at a place has a spot for a role on a held line now: the
    /// role play's own offer test (`flank::job_spot`, `crossfire::job_spot`, the test that otherwise fails as "no spot"
    /// once the role is given). A role goes only to a mate with one; [`any_spot`] (the switch off) gives it to the nearest.
    pub(crate) spot: &'a dyn Fn(Place, Role, &HeldLine) -> bool,
}

/// [`JobTeam::spot`] with `threat.job_role_needs_spot` off: every mate is taken to have a spot (the nearest gets the role).
pub(crate) fn any_spot(_: Place, _: Role, _: &HeldLine) -> bool {
    true
}

/// Why a role went ([`JobEvent::Passed`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PassedWhy {
    /// Its bot is no longer free, and why.
    NotFree(Busy),
    /// Its bot did not take the play within [`JOB_START_MS`].
    NoPlay,
}

impl std::fmt::Display for PassedWhy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PassedWhy::NotFree(busy) => write!(f, "not free: {busy}"),
            PassedWhy::NoPlay => f.write_str("did not take the play"),
        }
    }
}

/// Why a job ended ([`JobEvent::Ended`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum JobEnd {
    /// Its spot is no longer held: his death took his sense and half its
    /// strength (a success when a holder killed him).
    ShooterDied,
    /// No longer held: the window of his last sense on it is over.
    Unseen,
    /// No longer held, or gone: its strength ran out.
    Faded,
    /// Gone: a teammate saw it empty.
    Cleared,
    /// A holder went down: the job ends and its spot rests (no feeding one
    /// by one).
    HolderDown { role: Role, place: Place },
    /// It ran [`JOB_MS`].
    Time,
    /// No bot holds a role of it.
    Nobody,
    /// [threat.concede] Its spot's area was conceded: the team's tries on it failed (`concede.rs`, design-p1c §3).
    Conceded,
    /// [threat.breach] A Breach opened on its spot (its flank failed or found no flank spot): the Breach is the try now.
    Breached,
}

impl std::fmt::Display for JobEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JobEnd::ShooterDied => write!(f, "unheld: its shooter died"),
            JobEnd::Unseen => write!(f, "unheld: not sensed on it lately"),
            JobEnd::Faded => write!(f, "unheld: faded"),
            JobEnd::Cleared => write!(f, "unheld: cleared"),
            JobEnd::HolderDown { role, place } => write!(f, "its {role:?} bot {place} went down"),
            JobEnd::Time => write!(f, "ran its time"),
            JobEnd::Nobody => write!(f, "no bot free to hold it"),
            JobEnd::Conceded => write!(f, "its area is conceded"),
            JobEnd::Breached => write!(f, "a Breach took it over"),
        }
    }
}

/// What a job tick did, for the notes and the bench's counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum JobEvent {
    /// A role given to a bot.
    Given { spot: u32, role: Role, place: Place },
    /// A role let go, and why.
    Passed { spot: u32, role: Role, place: Place, why: PassedWhy },
    /// A job ended: why, its shooter, after how long (ms).
    Ended { spot: u32, shooter: Place, end: JobEnd, life_ms: u32 },
    /// [fix-team 1] A held spot not opened: `asked` free mates in reach, none with a spot for its `role` (the flanker's
    /// first): the failure reported up (Killzone 3's squads report a failing objective, S3), the spot rests [`JOB_REST_MS`].
    NoSpot { spot: u32, shooter: Place, role: Role, asked: usize },
}

impl std::fmt::Display for JobEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {
            JobEvent::Given { spot, role, place } => write!(f, "job on threat spot {spot}: {role:?} is bot {place}"),
            JobEvent::Passed { spot, role, place, why } => {
                write!(f, "job on threat spot {spot}: bot {place} lets the {role:?} role go ({why})")
            }
            JobEvent::Ended { spot, end, life_ms, .. } => {
                write!(f, "job on threat spot {spot} ends ({end}) after {:.1} s", life_ms as f32 / 1000.0)
            }
            JobEvent::NoSpot { spot, role, asked, .. } => write!(
                f,
                "job on threat spot {spot} not opened: none of {asked} free bots within {JOB_NEAR_M} m has a {role:?} spot (rests {} s)",
                JOB_REST_MS / 1000
            ),
        }
    }
}

/// What the team's plays read of its threat spots (`TeamKnowledge::threat`):
/// the held lines and the jobs on them, and (`threat.sniper_memory`) the regions the held sensed snipers see, sorted.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Picture {
    pub(crate) held: Vec<HeldLine>,
    pub(crate) jobs: Vec<Job>,
    pub(crate) sniper_regions: Vec<u32>,
    /// [threat.answer_sniper, A210] The held sensed snipers' spots ([`ThreatSpots::sniper_spots`]), for play 28 once the
    /// bot's own sense of him is old; empty with the play off.
    pub(crate) snipers: Vec<HeldLane>,
    /// [threat.concede] The held lines whose shooter's area the team has conceded or tried (`concede.rs`): the plays aimed
    /// into a conceded one are refused, or weighed down for the objective; a try on a tried one differs from its last.
    pub(crate) concede: super::super::concede::Offers,
}

impl Picture {
    /// The held sensed sniper spot of `shooter`, if any.
    fn sniper(&self, shooter: Place) -> Option<&HeldLane> {
        self.snipers.iter().find(|s| s.shooter == shooter)
    }

    /// The held line covering `p`, if any.
    pub(crate) fn line_at(&self, p: Vec3) -> Option<&HeldLine> {
        self.held.iter().find(|l| l.covers(p))
    }

    /// [threat.concede] The conceded held line whose shooter's area `p` lies in (within [`AREA_M`] of its spot) or whose
    /// lanes cover `p`, if any.
    pub(crate) fn conceded_at(&self, p: Vec3) -> Option<&HeldLine> {
        if self.concede.conceded.is_empty() {
            return None;
        }
        self.held
            .iter()
            .filter(|l| self.concede.is_conceded(l.id))
            .find(|l| l.at.distance_xz(p) <= AREA_M || l.covers(p))
    }

    /// The held line of spot `id`, if it is held.
    pub(crate) fn line(&self, id: u32) -> Option<&HeldLine> {
        self.held.iter().find(|l| l.id == id)
    }

    /// Marks `line_id` as flushed in this picture snapshot (immediately on throw, before the next
    /// commander rebuild from [`ThreatSpots`]), keyed to the frag's exact `blast_at`.
    pub(crate) fn note_flushed(&mut self, line_id: u32, blast_at: u32) -> bool {
        let from = blast_at.saturating_add(FLUSH_SAFETY_MS);
        let until = blast_at.saturating_add(FLUSH_POST_BLAST_MS);
        if let Some(line) = self.held.iter_mut().find(|l| l.id == line_id) {
            line.flushed_from = line.flushed_from.max(from);
            line.flushed_until = line.flushed_until.max(until);
            return true;
        }
        false
    }

    /// Whether any active held line of `shooter` is currently in its post-blast flush window (O(1)).
    pub(crate) fn is_shooter_flushed(&self, shooter: Place, now: u32) -> bool {
        self.held.iter().any(|l| l.shooter == shooter && l.is_flushed(now))
    }

    /// The held line whose spot is at `at` now (the by-point lookup, the
    /// `job_line_by_id` switch off).
    pub(crate) fn line_by_spot(&self, at: Vec3) -> Option<&HeldLine> {
        self.held.iter().find(|l| l.at.distance_xz(at) < 0.01)
    }

    /// This bot's job, its role and the held line the job is on.
    pub(crate) fn job_of(&self, place: Place) -> Option<(&Job, Role, &HeldLine)> {
        self.jobs.iter().find_map(|j| {
            let role = j.role_of(place)?;
            Some((j, role, self.line(j.spot)?))
        })
    }
}

/// The held lines a job may open on (K2): the holds, with `min_kills`
/// kills or more ([`ThreatTuning::job_kills`]).
///
/// [`ThreatTuning::job_kills`]: crate::v026g::bots::tuning::ThreatTuning::job_kills
pub(crate) fn holds(held: &[HeldLine], min_kills: u32) -> Vec<HeldLine> {
    held.iter().filter(|l| l.kills >= min_kills as usize).cloned().collect()
}

/// [A342d `threat.cue_merge_m`] [`holds`] with a spot's kills counted over every held spot of its shooter within `merge_m`
/// of it: his small moves (fx-review A342 §5: 5 of 47 after-cue kills had no cue, his kills split into spots 4 m apart).
pub(crate) fn holds_merged(held: &[HeldLine], min_kills: u32, merge_m: f32) -> Vec<HeldLine> {
    let kills = |l: &HeldLine| -> usize {
        held.iter().filter(|o| o.shooter == l.shooter && o.at.distance_xz(l.at) <= merge_m).map(|o| o.kills).sum()
    };
    held.iter().filter(|l| kills(l) >= min_kills as usize).cloned().collect()
}

/// The team's jobs at `now` (K2), and what changed:
/// - a job ends when its spot is no longer held (`unheld` says why), when a
///   holder goes down (missing from `mates`: no refill of a dead holder in
///   the same tick, no feeding one by one), or after [`JOB_MS`]; its spot
///   then rests [`JOB_REST_MS`]; and when no bot holds a role of it;
/// - a role's bot that is not free ([`Busy`]), or has not taken its
///   play [`JOB_START_MS`] after it was given the role, lets it go (and is
///   not offered a role of that job again);
/// - a free role goes to the nearest free teammate within [`JOB_NEAR_M`]
///   that stands out of every held line, has no role and has a spot for it
///   ([`JobTeam::spot`]), the flanker first,
///   while the team's bots in jobs off the objective are fewer than a
///   [`JOB_SHARE`]th of its players (rounded up; a job on a spot covering
///   an objective area is objective work and not counted);
/// - a held spot with no job, whose shooter has none, gets one, up to
///   [`JOBS_MAX`], only when a role of it can be given at once: a spot no
///   free bot can take keeps no slot (nor its shooter's one job), and the
///   next spot is tried ([`Count::JobNotOpened`]); a spot whose free mates in
///   reach have no spot for any role reports it ([`JobEvent::NoSpot`]) and rests.
///
/// `held`: the spots jobs open on (the holds, [`holds`]); `lanes`: the held
/// lines a role's bot stands out of (every held line). `rested`: spots
/// resting, and until when. `opening`: how a new job opens ([`Opening`]).
#[allow(clippy::too_many_arguments, reason = "one commander step: the team's jobs and rests, the lines, and what it is told of the team")]
pub(crate) fn jobs_tick(
    jobs: &mut Vec<Job>,
    rested: &mut Vec<(u32, u32)>,
    held: &[HeldLine],
    lanes: &[HeldLine],
    opening: Opening,
    team: &JobTeam,
    unheld: &dyn Fn(u32) -> JobEnd,
    now: u32,
) -> Vec<JobEvent> {
    let mates = team.mates;
    let mut events = Vec::new();
    rested.retain(|&(_, until)| now < until);
    let mate = |place: Place| mates.iter().find(|m| m.place == place);
    jobs.retain(|j| {
        let down = [Role::Flanker, Role::Pinner]
            .into_iter()
            .find_map(|role| j.holder(role).filter(|h| mate(h.place).is_none()).map(|h| JobEnd::HolderDown { role, place: h.place }));
        let end = if !held.iter().any(|l| l.id == j.spot) {
            Some(unheld(j.spot))
        } else if let Some(down) = down {
            Some(down)
        } else if now >= j.since + JOB_MS {
            Some(JobEnd::Time)
        } else {
            None
        };
        if let Some(end) = end {
            rested.push((j.spot, now + JOB_REST_MS));
            events.push(JobEvent::Ended { spot: j.spot, shooter: j.shooter, end, life_ms: now.saturating_sub(j.since) });
        }
        end.is_none()
    });
    for j in jobs.iter_mut() {
        for role in [Role::Flanker, Role::Pinner] {
            let spot = j.spot;
            let Some(h) = j.holder(role) else {
                continue;
            };
            let Some(m) = mate(h.place) else {
                continue;
            };
            let why = if let Some(busy) = m.busy {
                Some(PassedWhy::NotFree(busy))
            } else if m.playing != Some((role, spot))
                && (now >= h.since + JOB_START_MS
                    || (team.role_offer && m.offer.is_some_and(|(r, offer)| r == role && offer != Offer::Offered)))
            {
                // [A391] Not taken within the start window, or asked and not offered (no candidate now): let go, so the
                // role goes to a bot that has one.
                Some(PassedWhy::NoPlay)
            } else {
                None
            };
            if let Some(why) = why {
                if let Some(slot) = j.holder_mut(role) {
                    *slot = None;
                }
                j.passed.push(h.place);
                events.push(JobEvent::Passed { spot, role, place: h.place, why });
            }
        }
    }
    // The cap's bots off the objective, less those the team's Breaches hold.
    let share = team.size.div_ceil(JOB_SHARE).saturating_sub(team.breach_roles);
    let staff = StaffRules { mates, lanes, share, now, flank_from: team.flank_from, spot: team.spot };
    if opening == Opening::ThenDropped {
        open_then_drop(jobs, rested, held, team, &staff, &mut events);
        return events;
    }
    for i in 0..jobs.len() {
        if let Some(line) = held.iter().find(|l| l.id == jobs[i].spot) {
            staff.roles(jobs, i, line, &mut events);
        }
    }
    // A job nobody holds ends.
    jobs.retain(|j| {
        let staffed = j.flanker.is_some() || j.pinner.is_some();
        if !staffed {
            rested.push((j.spot, now + JOB_REST_MS));
            events.push(JobEvent::Ended { spot: j.spot, shooter: j.shooter, end: JobEnd::Nobody, life_ms: now.saturating_sub(j.since) });
        }
        staffed
    });
    // New jobs, each opened only when a role of it is given now.
    for line in opening_order(held, team.strongest_first) {
        if jobs.len() >= JOBS_MAX {
            break;
        }
        let free = !jobs.iter().any(|j| j.spot == line.id || j.shooter == line.shooter)
            && !rested.iter().any(|&(id, _)| id == line.id);
        if !free {
            continue;
        }
        let objective = team.objective_areas.iter().any(|&a| line.covers(a));
        jobs.push(Job {
            spot: line.id,
            objective,
            shooter: line.shooter,
            since: now,
            flanker: None,
            pinner: None,
            passed: Vec::new(),
        });
        let i = jobs.len() - 1;
        let no_spot = staff.roles(jobs, i, line, &mut events);
        if jobs[i].flanker.is_none() && jobs[i].pinner.is_none() {
            jobs.pop();
            not_opened(line, &no_spot, rested, &mut events, now);
        }
    }
    events
}

/// [fix-team 1] A new job on `line` that no role of was given: with free mates in reach and none of them with a spot
/// (`no_spot`, the roles so refused and how many mates each asked), its failure is reported ([`JobEvent::NoSpot`]) and
/// the spot rests [`JOB_REST_MS`], as a job its mates could not hold ends ([`JobEnd::Nobody`]); with no free mate, the next
/// spot is tried and this one again next tick ([`Count::JobNotOpened`]).
fn not_opened(line: &HeldLine, no_spot: &[(Role, usize)], rested: &mut Vec<(u32, u32)>, events: &mut Vec<JobEvent>, now: u32) {
    match no_spot.first() {
        Some(&(role, asked)) => {
            rested.push((line.id, now + JOB_REST_MS));
            events.push(JobEvent::NoSpot { spot: line.id, shooter: line.shooter, role, asked });
        }
        None => count(Count::JobNotOpened),
    }
}

/// [A391] The order the held spots are tried for a new job: with `strongest_first`, the most kills first (a stable sort: ties
/// as before), so a shooter's job opens on the spot his kills prove most, and falls back to his next one when that spot
/// rests or no mate can be staffed there (one job per shooter: his first spot opened takes it); off, as held.
fn opening_order(held: &[HeldLine], strongest_first: bool) -> Vec<&HeldLine> {
    let mut order: Vec<&HeldLine> = held.iter().collect();
    if strongest_first {
        order.sort_by_key(|line| std::cmp::Reverse(line.kills));
    }
    order
}

/// How [`jobs_tick`] opens a job on a held spot ([`ThreatTuning::job_open_staffed`]).
///
/// [`ThreatTuning::job_open_staffed`]: crate::v026g::bots::tuning::ThreatTuning::job_open_staffed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Opening {
    /// Only when a role of it is given at once: the next spot is tried.
    Staffed,
    /// Opened on every free spot up to [`JOBS_MAX`] first, staffed after,
    /// those with nobody dropped at the tick's end (holding a slot and their
    /// shooter's one job meanwhile).
    ThenDropped,
}

/// [`jobs_tick`]'s opening and staffing by [`Opening::ThenDropped`].
fn open_then_drop(jobs: &mut Vec<Job>, rested: &mut Vec<(u32, u32)>, held: &[HeldLine], team: &JobTeam, staff: &StaffRules, events: &mut Vec<JobEvent>) {
    let now = staff.now;
    let mut opened = Vec::new();
    for line in opening_order(held, team.strongest_first) {
        if jobs.len() >= JOBS_MAX {
            break;
        }
        let free = !jobs.iter().any(|j| j.spot == line.id || j.shooter == line.shooter)
            && !rested.iter().any(|&(id, _)| id == line.id);
        if free {
            let objective = team.objective_areas.iter().any(|&a| line.covers(a));
            jobs.push(Job {
                spot: line.id,
                objective,
                shooter: line.shooter,
                since: now,
                flanker: None,
                pinner: None,
                passed: Vec::new(),
            });
            opened.push(line.id);
        }
    }
    let mut no_spots: Vec<(u32, Vec<(Role, usize)>)> = Vec::new();
    for i in 0..jobs.len() {
        if let Some(line) = held.iter().find(|l| l.id == jobs[i].spot) {
            let no_spot = staff.roles(jobs, i, line, events);
            no_spots.push((line.id, no_spot));
        }
    }
    // A job nobody holds: a new one is not opened; an old one ends.
    let mut not_staffed = Vec::new();
    jobs.retain(|j| {
        let staffed = j.flanker.is_some() || j.pinner.is_some();
        if !staffed && !opened.contains(&j.spot) {
            rested.push((j.spot, now + JOB_REST_MS));
            events.push(JobEvent::Ended { spot: j.spot, shooter: j.shooter, end: JobEnd::Nobody, life_ms: now.saturating_sub(j.since) });
        }
        if !staffed && opened.contains(&j.spot) {
            not_staffed.push(j.spot);
        }
        staffed
    });
    for spot in not_staffed {
        if let Some(line) = held.iter().find(|l| l.id == spot) {
            let no_spot = no_spots.iter().find(|(id, _)| *id == spot).map(|(_, n)| &n[..]).unwrap_or_default();
            not_opened(line, no_spot, rested, events, now);
        }
    }
}

/// Who may take a job's free roles ([`jobs_tick`]): the team's `mates`, out
/// of every held line (`lanes`), while the team's bots in jobs off the
/// objective are fewer than `share`.
struct StaffRules<'a> {
    mates: &'a [Mate],
    lanes: &'a [HeldLine],
    share: usize,
    now: u32,
    flank_from: Option<&'a dyn Fn(Vec3) -> Vec<Vec3>>,
    /// [fix-team 1] Whether a mate has a spot for a role ([`JobTeam::spot`]).
    spot: &'a dyn Fn(Place, Role, &HeldLine) -> bool,
}

impl StaffRules<'_> {
    /// Job `i`'s free roles (on `line`) to the nearest free teammates that have a spot for them, the flanker first.
    /// Returns the roles left free because none of the free mates in reach has a spot, with how many were asked.
    fn roles(&self, jobs: &mut [Job], i: usize, line: &HeldLine, events: &mut Vec<JobEvent>) -> Vec<(Role, usize)> {
        let mut no_spot = Vec::new();
        for role in [Role::Flanker, Role::Pinner] {
            if jobs[i].holder(role).is_some() {
                continue;
            }
            let off_objective: usize = jobs
                .iter()
                .filter(|j| !j.objective)
                .map(|j| usize::from(j.flanker.is_some()) + usize::from(j.pinner.is_some()))
                .sum();
            if !jobs[i].objective && off_objective >= self.share {
                break;
            }
            let busy = |place: Place| jobs.iter().any(|j| j.role_of(place).is_some());
            let passed = &jobs[i].passed;
            let free: Vec<&Mate> = self
                .mates
                .iter()
                .filter(|m| m.free() && !busy(m.place) && !passed.contains(&m.place))
                .filter(|m| m.feet.distance_xz(line.at) <= JOB_NEAR_M)
                .filter(|m| !self.lanes.iter().any(|l| l.covers(m.feet)))
                .collect();
            // [fix-team 1] Asked nearest first (a stable sort: ties as `min_by` took them), each only until one has a spot.
            let has_spot = |m: &Mate| (self.spot)(m.place, role, line);
            let mut by_near = free.clone();
            by_near.sort_by(|a, b| a.feet.distance_xz(line.at).total_cmp(&b.feet.distance_xz(line.at)));
            let nearest = by_near.iter().find(|m| has_spot(m)).map(|m| m.place);
            // [A320 F8] A camp spot's flanker: a spare nearest one of its route starts, not the gun already on him.
            let starts = match (role, self.flank_from) {
                (Role::Flanker, Some(from)) => from(line.at),
                _ => Vec::new(),
            };
            let to_start = |m: &Mate| starts.iter().map(|&s| m.feet.distance_xz(s)).fold(f32::INFINITY, f32::min);
            let spare = (!starts.is_empty())
                .then(|| {
                    let mut by_start: Vec<&Mate> = free.iter().copied().filter(|m| Some(m.place) != nearest).collect();
                    by_start.sort_by(|a, b| to_start(a).total_cmp(&to_start(b)));
                    by_start.into_iter().find(|m| has_spot(m)).map(|m| m.place)
                })
                .flatten();
            let pick = spare.or(nearest);
            if let Some(place) = pick {
                if let Some(slot) = jobs[i].holder_mut(role) {
                    *slot = Some(Holder { place, since: self.now });
                }
                events.push(JobEvent::Given { spot: line.id, role, place });
            } else if !free.is_empty() {
                count(Count::JobRoleNoSpot);
                no_spot.push((role, free.len()));
            }
        }
        no_spot
    }
}
