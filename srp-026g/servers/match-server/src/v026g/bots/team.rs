//! A team's commander (`player_bots_research.md` B1, B2; Killzone's
//! squads): every ~0.5 s it hands each bot of the team a play.
//!
//! - Each bot's candidates are sorted by rank band, then score. An
//!   objective the curves all but rule out (under [`Bands::floor`]) is no
//!   objective: it competes in the roam band by its score ([`Bands`]). So
//!   the bands still put a real objective first, whatever its score
//!   against a fight or a roam.
//! - **One bot does the job:** a second bot on a container a teammate
//!   already has (a second raider, a second guard of the lead) needs
//!   [`Bands::second`] to keep the objective band.
//! - **Behind on points** (the HUD's score), an attack on the enemy's
//!   container (`Play::attacks_container`) has [`Bands::behind_floor`] and
//!   [`Bands::behind_second`] instead: it keeps the objective band, and a
//!   second attacker may join it (F0 of the owner's matches 0x652d4e6e,
//!   0x1a0961e2, 0x7298fb57); one scoring under 0.06 still does not.
//! - **Commitment:** a bot keeps its play unless a candidate of a higher
//!   band comes, or one of the same band beats it by [`MARGIN`] (research
//!   B9: no flapping between near-equal plays).
//! - **Arrival:** a hold still walking to its spot (`Asking::commit`
//!   [`Commit::Band`], `commit.hold_to_arrival`) keeps its play against any of
//!   its band but a heal or a retreat;
//!   the bench showed 39 % of the commander's switches away from a hold to
//!   be a same-band win by the margin, while the bot was 6 s into a 15 s walk.
//! - **A started play held** ([`Commit::Held`], `commit.hold_started`, fix-team 2): a raid, a late
//!   denial, a job role, a Breach role, a CoverHuman or a Collect run keeps the bot against every
//!   candidate but a named interrupter ([`interrupts`]: a survival play that is its best, or an alarm
//!   when it runs below the alarm band), until its own step ends it, it is no longer a free
//!   candidate, or its way failed lately. An interrupter suspends it ([`INTERRUPT_REASON`]); once the
//!   interrupter is no longer kept, the suspended play is taken back over every candidate but another
//!   interrupter while it is still a free candidate ([`Commit::Resumes`], [`RESUME_REASON`]): Left 4
//!   Dead's SuspendFor, Guild Wars 2's "do not interrupt" with named interrupters. In the owner's 16
//!   local matches bots changed plays 58-65 times per 100 alive bot-minutes, 97 % of those by a higher
//!   band or a play dropping out, and 1,028 raids reached a container 10 times.
//! - **A fresh play** ([`Commit::Fresh`], PL2): any other play the bot took less than [`FRESH_MS`] ago keeps it against the
//!   candidates of its band but a survival play and a role the team gave it ([`team_role`]), while it is a free candidate:
//!   the slot rule's [`HOLD_FRESH_MS`] for the bot's own play. In six live Batteries matches of 2026-12-03/04, 189 Collects
//!   were beaten by the margin within 3 s of their take (104 by another Collect); plays held under 3 s were 18-46 % of a
//!   match's plays.
//! - **A take finished** ([`Commit::Finish`], `commit.finish_take`, A394 (b)):
//!   a Collect within reach of its battery, in no enemy's sight and before its
//!   first press keeps its play against every play but a heal or a retreat, of
//!   any band, and while it is no longer a candidate; its slot is its own for
//!   the pass. The live recordings had 21 plays replaced within 3 m of their
//!   battery, 20 of those bots killed there; players finish every take they
//!   start (the batteries findings of 2026-11-14, C2).
//! - **Slots:** a candidate with a slot (an ambush on a battery, a battery
//!   to fetch, a guard post) goes to one bot only; bots are served in the
//!   order of their best score, so the best-placed bot gets the slot.
//!   A slot already held stays with its holder while its play is still a
//!   candidate, unless another bot's candidate for it beats the holder's
//!   by [`MARGIN`] (else two bots near one battery swap it every tick,
//!   neither going for it; seen in the soaks). A bot farther from the
//!   target than the holder needs [`MARGIN_FAR`], and a holder within
//!   [`COMMIT_M`] of it keeps it against any claim: each bot scores from
//!   its own memory, and the holder, nearest and in sight of the danger
//!   there, knew of more enemies by the battery than a teammate behind,
//!   so the slot went back and forth and nobody took it (Cologne
//!   0x60aeff4f, battery 2: six hand-offs in 20 s).
//!   A holder also keeps it against any claim of its rank or lower for
//!   its first [`HOLD_FRESH_MS`] of running the play: commitment by time,
//!   as [`COMMIT_M`] is by distance (Game AI Pro ch. 9 §9.7, inertia).
//!   Taken by a teammate's better score a moment later, the holder went
//!   back to its roam and took the play again within seconds (bench of the
//!   3D routes, 2026-10-25: Roam, Crossfire, Roam). A holder whose way to
//!   the play failed lately, or that carries a battery, has no such hold
//!   (`shaky` of [`assign_trapped`]); a dead one is not asking at all.
//!   The holder's and the claimant's scores are compared as the two bots'
//!   fitness for the slot ([`fitness`]): without their personalities
//!   (each bot's taste for a family of plays, which picks its own play,
//!   is no measure of who is better placed for a slot: Gerkey & Matarić
//!   2004 §3, utilities compared between robots must be comparable), and
//!   with the same count of friends near the target (each counts the other
//!   when the other is near it). The personality decided about a third of
//!   the hand-overs, which the margins and the 3 s hold only moved later
//!   (Game AI Pro 3 ch. 13 §13.5.3).
//! - **Gang-up cap** (PR C item 20, [`gang_factor`]): a play aimed at one enemy
//!   ([`GANG_KINDS`] on a `TargetRef::Place`) is scored lower in the choice for each
//!   teammate (the trade partner and the first mate free) whose play, kept or given
//!   this pass, is aimed at the same enemy: "we don't want everybody targeting the
//!   same guy" (Uncharted 2), across plays. A play past the free mates competes in the
//!   roam band by its scored-down score (as an objective under its floor does), so a
//!   bot with a roam of its own goes there; with nothing else it still takes the play.
//!   Never a running play. It reads only the team's own assignments, and the
//!   enemies the plays are aimed at are the ones the team knows (seen, heard or told).
//! - The commander says why: each assignment carries the winner's score and
//!   the runners-up for the trace.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::curve::{Explain, Input};
use super::plays::collect::take_counts;
use super::plays::{Candidate, PlayKind, Rank, SlotKey, TargetRef};
use super::tuning::GangRule;
use super::view::Place;
use mapdata::Vec3;

/// A candidate of the same band must beat the running play by this.
const MARGIN: f32 = 0.12;

/// A bot farther from a held slot's target than its holder must beat the
/// holder's score by this to take it.
const MARGIN_FAR: f32 = 0.30;

/// A holder this near its slot's target (its way there, metres) keeps the
/// slot against any other bot's claim.
const COMMIT_M: f32 = 5.0;

/// A holder keeps its slot against any claim of its rank or lower for this
/// long after it took the play, ms (the module's doc).
const HOLD_FRESH_MS: u32 = 3_000;

/// [PL2] A bot keeps a play it took against the candidates of its band for this long, ms ([`Commit::Fresh`]): the slot
/// rule's [`HOLD_FRESH_MS`], the same commitment by time for the bot's own play.
pub(super) const FRESH_MS: u32 = HOLD_FRESH_MS;

/// The personality result a held slot's comparison puts for both bots:
/// a weight of 1 (`plays::considerations::personality`, 0..2 linear).
const NEUTRAL_PERSONALITY: f32 = 0.5;

/// The candidate's way to its target, metres, when it weighs one.
fn path_m(c: &Candidate) -> Option<f32> {
    c.why
        .parts
        .iter()
        .find(|(input, _, _)| *input == Input::PathDist)
        .map(|&(_, value, _)| value)
}

/// A slot held by a running play still asked for.
struct Held {
    slot: SlotKey,
    holder: Place,
    /// The holder's candidate for it: its score and rank.
    score: f32,
    rank: Rank,
    /// The holder's way to the target, metres.
    holder_m: Option<f32>,
    /// Within [`HOLD_FRESH_MS`] of taking the play, and not `shaky`.
    fresh: bool,
    /// Why the holder's candidate scores as it does ([`fitness`]).
    why: Explain,
}

/// The scores of `claim` and of the holder's candidate (`held`) as each
/// bot's fitness for the slot: each without its personality (the result of
/// a weight of 1 instead), and both with the lower count of friends near the
/// target the two have (each counts the other when the other is near it:
/// the lower one is the friends there but the two, unless both are near).
fn fitness(claim: &Candidate, held: &Held) -> (f32, f32) {
    let friends = |why: &Explain| {
        why.parts
            .iter()
            .find(|p| p.0 == Input::FriendsNearTarget)
            .map(|p| p.2)
    };
    // Inverted: the higher result is the lower count.
    let fewer = match (friends(&claim.why), friends(&held.why)) {
        (Some(a), Some(b)) => Some(a.max(b)),
        _ => None,
    };
    let as_fit = |input: Input, result: f32| match input {
        Input::Personality => NEUTRAL_PERSONALITY,
        Input::FriendsNearTarget => fewer.unwrap_or(result),
        _ => result,
    };
    (
        claim.score.get() * claim.why.rescaled(as_fit),
        held.score * held.why.rescaled(as_fit),
    )
}

/// Whether `c` (another bot's) may take the slot `held`.
fn takes_held(c: &Candidate, held: &Held) -> bool {
    if held.fresh && c.rank <= held.rank {
        return false;
    }
    let holder_m = held.holder_m;
    let margin = match (holder_m, path_m(c)) {
        (Some(held), _) if held <= COMMIT_M => return false,
        (Some(held), Some(mine)) if mine > held => MARGIN_FAR,
        _ => MARGIN,
    };
    let (mine, score) = fitness(c, held);
    mine >= score + margin
}

/// How the commander reads a candidate's band (F2 of the owner's matches
/// of 2026-10-16, `player_bots_behaviour.md` §3 "The commander's bands").
/// In those two matches 192 of 226 raids were taken at a score under 0.05,
/// over a roam at 1.00, and gave no steal; half were replaced within
/// 10 s; the two raids that scored were taken at 0.21 and 0.24.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bands {
    /// An objective candidate scoring under this competes in
    /// [`Bands::demote_to`] by its score.
    floor: f32,
    /// The band an objective under the floor competes in: roam (in the
    /// fight band a raid at 0.02 still beat every roam; bench, 600 s).
    demote_to: Rank,
    /// The bot's running play keeps its band down to this share of the
    /// bars (no flapping across the floor).
    keep: f32,
    /// A second bot on the same container (a raid's or a guard's second
    /// slot, a sneak or a late denial a teammate already has) needs this
    /// score to keep the objective band.
    second: f32,
    /// While the team is behind on points, an attack on the enemy's
    /// container (`Play::attacks_container`) is held to this floor instead of
    /// [`Bands::floor`]: their scores are products of many parts
    /// (enemies dead, near the target, the way, aggression), so most sit
    /// under 0.10. With the floor the team behind took none of those in
    /// three real 7v7 matches (Hold, Group and Roam instead, 2-5 points
    /// down, every battery home); before it, 25-43 % of them, and it came
    /// back from -3 to 0 in one. Not 0: since a raid once taken holds
    /// (`raid::raid_candidate`), the raids under it ran on for nothing.
    /// In the owner's PvB matches 0x6da44bbb and 0x1b8ee975 the team
    /// behind took 47 and 57 raids at 0.00-0.16 and stole none (14 raid
    /// deaths in one); 0.06 would have left 11 and 11. Bench (600 s,
    /// `SRP_BENCH_START=3,7` and `7,3`, 8 maps, 4 v 4 and 7 v 7, 6 seeds):
    /// the side behind raided 299 -> 166 times a seed, 6,097 -> 2,846
    /// bot-s, its raid deaths 29.5 -> 18.8, its raid steals 8.3 -> 9.2 and
    /// the points won back held (10.8 -> 10.3); its kills rose 421 -> 434.
    /// At 0.10 the points won back fell (-6.3 ± 2.9).
    behind_floor: f32,
    /// ... and a second attacker on the same container to this bar
    /// instead of [`Bands::second`] (attacks in pairs, not one by one: a
    /// late denial alone died 2.0-2.7 times a minute).
    behind_second: f32,
}

impl Default for Bands {
    fn default() -> Self {
        Self {
            floor: 0.10,
            demote_to: Rank::Roam,
            keep: 0.5,
            second: 0.20,
            behind_floor: 0.06,
            behind_second: 0.0,
        }
    }
}

/// [fix-team 4 `mods.comeback`] What a team knows at its attacks, for [`local_confidence`]: its living players, its bots
/// attacking a container now (place, feet, the container's place), the enemies it knows by its own senses (where), and the
/// kill feed's recent deaths there, enemies' (our kills) and its own (our losses), with when.
pub(super) struct AttackPicture<'a> {
    pub(super) mates: &'a [(Place, Vec3)],
    pub(super) raiders: &'a [(Place, Vec3, Vec3)],
    pub(super) enemies: &'a [Vec3],
    pub(super) kills: &'a [(Vec3, u32)],
    pub(super) losses: &'a [(Vec3, u32)],
    pub(super) now: u32,
}

/// The ground distance from `p` to the segment `a`-`b`.
pub(super) fn to_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (dx, dz) = (b.x - a.x, b.z - a.z);
    let len2 = dx * dx + dz * dz;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.z - a.z) * dz) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cz) = (a.x + dx * t, a.z + dz * t);
    ((p.x - cx).powi(2) + (p.z - cz).powi(2)).sqrt()
}

/// [fix-team 4 `mods.comeback`] The local confidence of an attack by the bot `bot` at `feet` on the container at `target`
/// (Killzone 3's squads judge their own attack; Days Gone's confidence counts the squad's kills toward its strength and its
/// losses toward the enemy's): the group is the bot and the mates attacking the same container; ours are the team's players
/// within `group_m` of one of them, plus the kills there; theirs the known enemies there, plus the losses there; "there" is
/// within `enemy_m` of the container or of a group member's straight way to it; a kill or a loss weighs `exp(-age / fade_s)`.
/// `(ours + kills) / max(theirs + losses, 1)`.
pub(super) fn local_confidence(p: &AttackPicture, bot: Place, feet: Vec3, target: Vec3, rule: &crate::v026g::bots::tuning::Comeback) -> f32 {
    let group: Vec<Vec3> =
        std::iter::once(feet).chain(p.raiders.iter().filter(|&&(place, _, at)| place != bot && at.distance_xz(target) < 1.0).map(|&(_, f, _)| f)).collect();
    let there = |at: Vec3| at.distance_xz(target) <= rule.enemy_m || group.iter().any(|&g| to_segment(at, g, target) <= rule.enemy_m);
    let ours = p.mates.iter().filter(|&&(_, at)| group.iter().any(|&g| g.distance_xz(at) <= rule.group_m)).count().max(1) as f32;
    let theirs = p.enemies.iter().filter(|&&at| there(at)).count() as f32;
    let faded = |events: &[(Vec3, u32)]| -> f32 {
        events
            .iter()
            .filter(|&&(at, time)| time <= p.now && there(at))
            .map(|&(_, time)| (-((p.now - time) as f32 / 1000.0) / rule.fade_s).exp())
            .sum()
    };
    (ours + faded(p.kills)) / (theirs + faded(p.losses)).max(1.0)
}

/// [fix-team 4 `mods.comeback`] The comeback's counts (the bench's; nothing live): attack candidates held back while the team
/// was outnumbered, and container holders not offered behind late.
pub(super) mod comeback_counts {
    #[derive(Clone, Copy, Debug)]
    pub(crate) enum Count {
        AttacksHeldBack,
        HolderOffBehindLate,
    }

    #[cfg(test)]
    thread_local! {
        static COUNTS: std::cell::Cell<[u64; 2]> = const { std::cell::Cell::new([0; 2]) };
    }

    #[cfg(test)]
    pub(crate) fn add(c: Count, n: u64) {
        COUNTS.with(|cell| {
            let mut all = cell.get();
            all[c as usize] += n;
            cell.set(all);
        });
    }

    #[cfg(not(test))]
    pub(crate) fn add(_: Count, _: u64) {}
}

/// The ticks under each plan so far (tests only).
#[cfg(test)]
pub(super) fn plan_ticks() -> [u64; 3] {
    [0; 3]
}

impl Bands {
    /// The bands the commander uses: the defaults; in the bench (tests
    /// only) changed by `SRP_BENCH_BANDS=name=value,...` (`floor`, `keep`,
    /// `second`, `behind_floor`, `behind_second`).
    fn used() -> Self {
        #[cfg(test)]
        {
            static BANDS: std::sync::OnceLock<Bands> = std::sync::OnceLock::new();
            *BANDS.get_or_init(|| {
                let mut bands = Self::default();
                let given = std::env::var("SRP_BENCH_BANDS").unwrap_or_default();
                for pair in given.split(',').filter(|p| !p.is_empty()) {
                    let (name, value) = pair.split_once('=').expect("SRP_BENCH_BANDS: name=value");
                    let value: f32 = value.parse().expect("SRP_BENCH_BANDS: a number");
                    match name {
                        "floor" => bands.floor = value,
                        "keep" => bands.keep = value,
                        "second" => bands.second = value,
                        "behind_floor" => bands.behind_floor = value,
                        "behind_second" => bands.behind_second = value,
                        _ => panic!("SRP_BENCH_BANDS: no band {name}"),
                    }
                }
                bands
            })
        }
        #[cfg(not(test))]
        Self::default()
    }

    /// The band `c` competes in: its rank, or [`Bands::demote_to`] for an
    /// objective under the floor, or under [`Bands::second`] when a
    /// teammate already has its container (`second`); an attack of a
    /// team `behind` on points has [`Bands::behind_floor`] and
    /// [`Bands::behind_second`] instead. The bot's own running play
    /// (`running`) is held to [`Bands::keep`] of the bar.
    fn band(&self, c: &Candidate, running: bool, second: bool, behind: bool) -> Rank {
        if c.rank != Rank::Objective {
            return c.rank;
        }
        let (floor, second_bar) = if behind && c.kind.attacks_container() {
            (self.behind_floor, self.behind_second)
        } else {
            (self.floor, self.second)
        };
        let bar = if second { floor.max(second_bar) } else { floor };
        let bar = if running { bar * self.keep } else { bar };
        if c.score.get() < bar {
            self.demote_to.min(c.rank)
        } else {
            c.rank
        }
    }

    /// The order of a bot's candidates: band, then score; the best first.
    fn better(&self, a: &Candidate, b: &Candidate, behind: bool) -> std::cmp::Ordering {
        self.band(b, false, false, behind)
            .cmp(&self.band(a, false, false, behind))
            .then(b.score.get().total_cmp(&a.score.get()))
    }
}

/// A bot's play from the commander.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Assignment {
    pub(super) kind: PlayKind,
    pub(super) target: TargetRef,
    pub(super) slot: Option<SlotKey>,
    pub(super) score: f32,
    /// Since when (match ms).
    pub(super) since: u32,
    pub(super) reason: &'static str,
}

/// [fix-team 2] Whether the play `kind` on `target`, once started, is held ([`Commit::Held`], `commit.hold_started`): an
/// attack on the enemy's container (a raid, a late denial), a job's flanker or pinner role on a held spot, a Breach role,
/// cover of a human mate, a Collect run on a real battery (`TargetRef::Battery(_)`), and the way to the mode's artefact of a
/// bot its team sends (`slot`: a player alone goes for himself): the plays whose start is a
/// commitment the team counts on, and which end by their own step (arrival, a steal or a take, the job's or the human's
/// end, "no way", stuck) or the bot's death. Speculative spawner/look-spot Collect walks (`Spawner`, `Point`) are not
/// held so they never block Push, Breach, or Flank recruitment. Held is not kept from everything: an alarm still takes a
/// held play ([`interrupts`]). What nothing may take from a bot but its own life is [`Commit::Finish`]'s.
pub(super) fn held_kind(kind: PlayKind, target: TargetRef, slot: Option<SlotKey>) -> bool {
    match kind {
        PlayKind::Raid | PlayKind::LateDenial | PlayKind::Breach | PlayKind::CoverHuman => true,
        PlayKind::Collect => matches!(target, TargetRef::Battery(_)),
        PlayKind::Flank | PlayKind::Crossfire => matches!(target, TargetRef::ThreatSpot(_)),
        PlayKind::Grab => slot.is_some(),
        PlayKind::Roam | PlayKind::Ambush | PlayKind::Intercept | PlayKind::Escort | PlayKind::Sneak
        | PlayKind::Retreat | PlayKind::PairUp | PlayKind::HoldExit | PlayKind::GuardLead | PlayKind::Trade
        | PlayKind::Heal | PlayKind::Hunt | PlayKind::Station | PlayKind::Buddy | PlayKind::Cut | PlayKind::Resupply
        | PlayKind::TrapSpot | PlayKind::Capture | PlayKind::Contest
        | PlayKind::Evade | PlayKind::Strike | PlayKind::Prowl | PlayKind::Bring | PlayKind::Sentry | PlayKind::LookInto | PlayKind::Round | PlayKind::Follow | PlayKind::Lead | PlayKind::Carry | PlayKind::Shelter => false,
    }
}

/// [fix-team 2, review of #2177] A CoverHuman is held for this long from its start, then kept by its band and the margin
/// as any play, ms: a commitment that wears off with its run time (Lewis, Game AI Pro 3 ch. 13), not one that keeps a support
/// bot by the human against every objective play for the cover's own 60-120 s. The design's 15-20 s; not measured.
const COVER_HUMAN_HOLD_MS: u32 = 20_000;

/// [fix-team 2] Whether the `running` play is held at `now` ([`Commit::Held`]): a play of [`held_kind`], a CoverHuman only for
/// its first [`COVER_HUMAN_HOLD_MS`].
pub(super) fn held(running: &Assignment, now: u32) -> bool {
    held_kind(running.kind, running.target, running.slot)
        && (running.kind != PlayKind::CoverHuman || now < running.since.saturating_add(COVER_HUMAN_HOLD_MS))
}

/// [PL2] Whether `c` is a role the team gave its bot: a Breach's, a Flank job's flanker or pinner on a held spot, or the
/// cover of a mate's fight the commander made it the answerer of (`Trade` on the mate's place, `threat.support`). The team
/// counts on these from the moment it gives them (a job role not taken within `threat::JOB_START_MS` is let go; a fight is
/// answered by one bot), so a fresh play ([`Commit::Fresh`]) does not keep the bot from one.
fn team_role(c: &Candidate) -> bool {
    match c.kind {
        PlayKind::Breach => true,
        PlayKind::Flank | PlayKind::Crossfire => matches!(c.target, TargetRef::ThreatSpot(_)),
        PlayKind::Trade => matches!(c.target, TargetRef::Place(_)),
        PlayKind::Roam | PlayKind::Collect | PlayKind::Ambush | PlayKind::Intercept | PlayKind::Escort
        | PlayKind::Sneak | PlayKind::Retreat | PlayKind::CoverHuman | PlayKind::PairUp | PlayKind::HoldExit
        | PlayKind::LateDenial | PlayKind::GuardLead | PlayKind::Heal | PlayKind::Hunt | PlayKind::Station
        | PlayKind::Raid | PlayKind::Buddy | PlayKind::Cut | PlayKind::Resupply | PlayKind::TrapSpot | PlayKind::Capture
        | PlayKind::Contest
        | PlayKind::Grab | PlayKind::Evade | PlayKind::Strike | PlayKind::Prowl | PlayKind::Bring | PlayKind::Sentry | PlayKind::LookInto | PlayKind::Round | PlayKind::Follow | PlayKind::Lead | PlayKind::Carry | PlayKind::Shelter => false,
    }
}

/// [fix-team 3 `threat.support`] Whether a bot running `current` (its play, target and the play's band) may be given a mate's
/// fight: one whose play is under the objective band and, with `commit.hold_started`, not a held play (a held CoverHuman or a
/// job's flank in the fight band keeps the bot against the fight-band cover, so the fight would wait on it every pass).
pub(super) fn may_support(current: Option<(&Assignment, Rank)>, hold_started: bool, now: u32) -> bool {
    current.is_none_or(|(a, rank)| rank < Rank::Objective && !(hold_started && held(a, now)))
}

/// [fix-team 2] Whether `best` (the bot's best other candidate, competing in band `best_band`) is a named interrupter of a
/// held play competing in `held_band`: a survival play, or an alarm (a mate's death to trade, a carrier to escort, a thief
/// to intercept, a hit to heal) over a play below the alarm band. Nothing else takes a held play.
fn interrupts(best: &Candidate, best_band: Rank, held_band: Rank) -> bool {
    best.kind.keeps_alive() || (best_band == Rank::Alarm && held_band < Rank::Alarm)
}

/// [`Assignment::reason`] of a play a named interrupter gave the bot over its held play ([`interrupts`]): the held play is
/// suspended while the bot's play keeps this reason (`Commit::Resumes`).
pub(super) const INTERRUPT_REASON: &str = "a named interrupter: the held play suspended";

/// [`Assignment::reason`] of a suspended play taken back once its interrupter was no longer kept.
pub(super) const RESUME_REASON: &str = "its interrupter over: the suspended play resumed";

/// [`Assignment::reason`] of a play that beat the running play of its band by the margin (the trace's `ended`, `commander.rs`).
pub(super) const MARGIN_REASON: &str = "a better play by the margin";

/// [`Assignment::reason`] of a play taken when the running play was not kept: no longer a free candidate, or a higher band
/// came (the trace's `ended`, `commander.rs`).
pub(super) const RAN_OUT_REASON: &str = "the play ran out or a higher band came";

/// [fix-team 2] A bot's held play suspended by an interrupter ([`INTERRUPT_REASON`]), and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Suspended {
    pub(super) place: Place,
    pub(super) kind: PlayKind,
    pub(super) target: TargetRef,
    pub(super) at: u32,
}

/// [fix-team 2] The commander's held-play counts (the bench's; nothing live): passes that kept a held play against a
/// candidate that would have taken it (by the margin of its band, or a higher band), interrupters that took one,
/// suspended plays resumed, and those dropped (no longer a free candidate when their interrupter ended).
mod hold_counts {
    #[derive(Clone, Copy, Debug)]
    pub(super) enum Count {
        KeptSameBand,
        KeptHigherBand,
        Interrupted,
        Resumed,
        ResumeDropped,
        /// [PL2] A fresh play kept against a candidate of its band that beat it by the margin ([`super::Commit::Fresh`]).
        KeptFresh,
    }

    #[cfg(test)]
    thread_local! {
        static COUNTS: std::cell::Cell<[u64; 6]> = const { std::cell::Cell::new([0; 6]) };
    }

    #[cfg(test)]
    pub(super) fn count(c: Count) {
        COUNTS.with(|cell| {
            let mut all = cell.get();
            all[c as usize] += 1;
            cell.set(all);
        });
    }

    #[cfg(not(test))]
    pub(super) fn count(_: Count) {}

    /// The counts so far on this thread, in [`Count`] order.
    #[cfg(test)]
    pub(super) fn counted() -> [u64; 6] {
        COUNTS.with(|cell| cell.get())
    }
}

/// One bot's input to the commander.
pub(super) struct Asking<'a> {
    pub(super) place: Place,
    pub(super) candidates: Vec<Candidate>,
    pub(super) current: Option<&'a Assignment>,
    /// How its running play is held against the others ([`Commit`]).
    pub(super) commit: Commit,
}

/// How a bot's running play is held against the other candidates in a
/// commander pass. Whatever holds it, a survival play ([`survival`]) that is
/// its best candidate takes the bot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Commit {
    /// By its band and the margin ([`MARGIN`]) while it is a free candidate.
    #[default]
    Free,
    /// Kept against any play of its band, whatever the score; a higher band
    /// still takes it, and so does its no longer being a candidate: a hold
    /// still walking to its spot (`commit.hold_to_arrival`), a comeback's
    /// attack or Collect (`mods.team_plan`).
    Band,
    /// [A394 (b), `commit.finish_take`] A take within reach of its battery, in
    /// no enemy's sight, before its first press (`collect::finishing`): kept
    /// against every play of any band, and while it is no longer a candidate;
    /// its slot is the bot's from the start of the pass. So is a take of the mode's
    /// artefact by a bot its team sends, from a few metres off until a world shows
    /// who has it (`grab::finishing`), and its delivery in the carrier's last
    /// metres (`bring::finishing`).
    Finish,
    /// [anomaly batteries] A take inside an energy core's zones (`collect::State::ZoneTake`): kept as [`Commit::Finish`] is,
    /// and against a survival play too, until the take has walked out by its own way (its re-forecast reads the pools now and
    /// walks out when hurt; another play's walk would leave the cloud by a way no forecast priced).
    ZoneWalk,
    /// [fix-team 2, `commit.hold_started`] A started play of [`held_kind`]: kept against every play but a named
    /// interrupter ([`interrupts`]), while it is a free candidate. An interrupter that takes the bot suspends it
    /// ([`INTERRUPT_REASON`]).
    Held,
    /// [PL2] A play taken less than [`FRESH_MS`] ago and held by nothing else: kept against any play of its band but a survival
    /// play and a role the team gave ([`team_role`]), while it is a free candidate; a higher band still takes it, and so
    /// does its no longer being a candidate or its own step's end.
    Fresh,
    /// [fix-team 2] The bot's held play `kind` on `target` is suspended by the play it runs: that play is kept by its band
    /// and the margin as any; once it is not, the suspended play is taken back ([`RESUME_REASON`]) over every candidate but
    /// another interrupter (which keeps it suspended), if it is a free candidate.
    Resumes { kind: PlayKind, target: TargetRef },
}

/// [`Assignment::reason`] of a take kept by [`Commit::Finish`].
const FINISH_REASON: &str = "a take within reach, unseen: finished first";

/// A command and the candidates considered for it, in the order shown in
/// the trace. The commander's stable ranking preserves ties in play order.
#[derive(Debug)]
pub(super) struct Decision {
    pub(super) place: Place,
    pub(super) assignment: Assignment,
    pub(super) changed: bool,
    pub(super) ranked: Vec<Candidate>,
    /// [PL2] The running play was kept only for being fresh ([`Commit::Fresh`]): a candidate of its band beat it by the
    /// margin.
    kept_fresh: bool,
}

/// [PL2] How a team's commander gave, replaced and kept its bots' plays over a match (decision-neutral; the match-end line
/// `the bots' plays: ...`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PlayCounts {
    /// Plays given: a new play or target.
    taken: u32,
    /// Of those, the ones that replaced a running play, and of these the ones whose play ran under 3 s.
    replaced: u32,
    replaced_under_3s: u32,
    /// The replaced plays by why ([`Assignment::reason`]): beaten by the margin ([`MARGIN_REASON`]), a higher band or no
    /// longer a candidate ([`RAN_OUT_REASON`]), a named interrupter ([`INTERRUPT_REASON`]); the rest (a suspended play
    /// resumed) are counted in `replaced` only.
    margin: u32,
    ran_out: u32,
    interrupted: u32,
    /// Fresh plays kept against a candidate of their band that beat them by the margin ([`Decision::kept_fresh`]).
    kept_fresh: u32,
}

impl PlayCounts {
    /// Counts `decision` for a bot whose play before it was `old`.
    pub(super) fn add(&mut self, decision: &Decision, old: Option<&Assignment>, now: u32) {
        self.kept_fresh += u32::from(decision.kept_fresh);
        if !decision.changed {
            return;
        }
        self.taken += 1;
        let Some(old) = old else {
            return;
        };
        self.replaced += 1;
        self.replaced_under_3s += u32::from(now.saturating_sub(old.since) < 3_000);
        match decision.assignment.reason {
            MARGIN_REASON => self.margin += 1,
            RAN_OUT_REASON => self.ran_out += 1,
            INTERRUPT_REASON => self.interrupted += 1,
            _ => {}
        }
    }
}

impl std::ops::AddAssign for PlayCounts {
    fn add_assign(&mut self, other: Self) {
        self.taken += other.taken;
        self.replaced += other.replaced;
        self.replaced_under_3s += other.replaced_under_3s;
        self.margin += other.margin;
        self.ran_out += other.ran_out;
        self.interrupted += other.interrupted;
        self.kept_fresh += other.kept_fresh;
    }
}

impl std::fmt::Display for PlayCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "taken {}, replaced {} ({} under 3 s): by the margin {}, a higher band or no longer a candidate {}, interrupted {}; fresh plays kept {}",
            self.taken, self.replaced, self.replaced_under_3s, self.margin, self.ran_out, self.interrupted, self.kept_fresh
        )
    }
}

/// The assignments for one commander tick, the score level. A bot with
/// no candidate at all gets none.
#[cfg(test)]
pub(super) fn assign(asking: Vec<Asking>, now: u32) -> Vec<Decision> {
    assign_at(asking, now, 0.0)
}

/// [`assign`] for a team at score gap `gap` (the HUD's points, ours less
/// theirs).
#[cfg(test)]
fn assign_at(asking: Vec<Asking>, now: u32, gap: f32) -> Vec<Decision> {
    assign_with(asking, now, &Bands::used(), gap)
}

/// Whether a teammate's play already goes to this container (one bot
/// there does the job; a second needs [`Bands::second`]).
fn on_container(c: &Candidate, given: &[(PlayKind, TargetRef)]) -> bool {
    matches!(c.target, TargetRef::Container(_)) && given.contains(&(c.kind, c.target))
}

/// [`assign_at`] for a team whose bots of `given_up` gave up in a pocket
/// (`escape.rs`): a slot one holds goes to a teammate as a free one, even
/// within [`COMMIT_M`] of its target, and none takes a slotted play. The
/// bots of `shaky` (a way to their play failed lately, a carrier) have no
/// [`HOLD_FRESH_MS`] hold on their slots. With no `gap` (a lone side) the team is never behind.
pub(super) fn assign_trapped(
    asking: Vec<Asking>,
    now: u32,
    gap: Option<f32>,
    given_up: &[Place],
    shaky: &[Place],
    pass: Pass,
) -> Vec<Decision> {
    assign_given_up(asking, now, &Bands::used(), gap, given_up, shaky, pass)
}

/// [`assign`] with the bands given.
#[cfg(test)]
fn assign_with(
    asking: Vec<Asking>,
    now: u32,
    bands: &Bands,
    gap: f32,
) -> Vec<Decision> {
    assign_given_up(asking, now, bands, Some(gap), &[], &[], Pass::default())
}

/// The plays aimed at one enemy that the gang-up cap counts together (PairUp on a top, Crossfire on his last
/// place, Trade of a death, Intercept, Flank): the ones whose target is a [`TargetRef::Place`].
const GANG_KINDS: [PlayKind; 5] = [PlayKind::PairUp, PlayKind::Crossfire, PlayKind::Trade, PlayKind::Intercept, PlayKind::Flank];

/// The enemy a play is aimed at, if it is one of [`GANG_KINDS`] on a place.
fn aimed_at(kind: PlayKind, target: TargetRef) -> Option<Place> {
    match target {
        TargetRef::Place(enemy) if GANG_KINDS.contains(&kind) => Some(enemy),
        _ => None,
    }
}

/// What the gang-up cap counted, by play of [`GANG_KINDS`] and for the pass (the bench's `gang_up` topic reads it).
#[derive(Debug, Default)]
pub(super) struct GangTally {
    /// The commander passes counted, the enemies the team's bots were aimed at at the end of a pass, and those with 3 or
    /// more bots aimed at them.
    pub(super) passes: AtomicU64,
    pub(super) enemies_aimed: AtomicU64,
    pub(super) enemies_3plus: AtomicU64,
    /// The assignments by the teammates (not the partner) already aimed at the chosen enemy: none, one, two, three or more.
    chosen_on: [[AtomicU64; 4]; GANG_KINDS.len()],
    /// New plays whose best candidate by its own score was scored down (counted by that play) ...
    penalised: [AtomicU64; GANG_KINDS.len()],
    /// ... and the ones that lost the pick to another candidate: the bots redirected.
    redirected: [AtomicU64; GANG_KINDS.len()],
}

impl GangTally {
    /// The plays' counters, for the bench's report: (play, chosen_on, penalised, redirected).
    #[cfg(test)]
    pub(super) fn read(&self) -> Vec<(PlayKind, [u64; 4], u64, u64)> {
        GANG_KINDS
            .iter()
            .enumerate()
            .map(|(i, &kind)| (kind, self.chosen_on[i].each_ref().map(|c| c.load(Relaxed)), self.penalised[i].load(Relaxed), self.redirected[i].load(Relaxed)))
            .collect()
    }
}

/// The rules of one team's pass that its tuning sets (the commander's).
#[derive(Clone, Copy, Default)]
pub(super) struct Pass<'a> {
    /// The gang-up cap (`threat.gang_up`), or none.
    pub(super) gang: Option<&'a GangUp<'a>>,
    /// [A192] `commit.held_in_pass`: a slot held at the start of the pass is
    /// free for the rest of it once its holder is given another play.
    pub(super) held_in_pass: bool,
}

/// What the gang-up cap needs of the team (the commander builds it for a team whose tuning has the switch on).
pub(super) struct GangUp<'a> {
    pub(super) rule: GangRule,
    /// Each bot's trade partner (play 21), if it has one.
    pub(super) partners: &'a [(Place, Place)],
    /// High-priority enemies (active `HeldLine` with `kills >= 2`, or marked top enemy) that get `+1` extra free
    /// attacker when the team is trailing (`score_gap < 0.0`).
    pub(super) focus: &'a [Place],
    pub(super) tally: &'a GangTally,
}

impl GangUp<'_> {
    /// The teammates, `bot` and its partner left out, whose plays (`intents`: place, kind, target) are aimed at `enemy`.
    fn on_enemy(&self, intents: &[(Place, PlayKind, TargetRef)], bot: Place, enemy: Place) -> usize {
        let partner = self.partners.iter().find(|(p, _)| *p == bot).map(|&(_, partner)| partner);
        intents
            .iter()
            .filter(|&&(place, kind, target)| place != bot && Some(place) != partner && aimed_at(kind, target) == Some(enemy))
            .count()
    }

    /// Effective gang-up rule for `enemy`: when trailing (`behind`) and `enemy` is in `focus`,
    /// raises `free` by `+1` so a 3-angle collapse is not demoted to `Rank::Roam`.
    fn effective_rule(&self, enemy: Place, behind: bool) -> GangRule {
        let bonus = u32::from(behind && self.focus.contains(&enemy));
        GangRule { free: self.rule.free.saturating_add(bonus), ..self.rule }
    }
}

/// The factor a play aimed at one enemy with `on_enemy` teammates already aimed at him is scored by: 1 up to the
/// rule's free mates, then `step` less for each one more, never under the floor. One function for the whole team
/// and for every play aimed at an enemy (PR C item 20); also the form a piling consideration on any other target
/// takes (`bots/piling`).
fn gang_factor(rule: &GangRule, on_enemy: usize) -> f32 {
    let over = on_enemy.saturating_sub(rule.free as usize) as f32;
    (1.0 - rule.step * over).max(rule.floor)
}

fn assign_given_up(
    mut asking: Vec<Asking>,
    now: u32,
    bands: &Bands,
    gap: Option<f32>,
    given_up: &[Place],
    shaky: &[Place],
    pass: Pass,
) -> Vec<Decision> {
    let gang = pass.gang;
    let behind = gap.is_some_and(|gap| gap < 0.0);
    for bot in &mut asking {
        bot.candidates.sort_by(|a, b| bands.better(a, b, behind));
    }
    // The best-placed bots first.
    asking.sort_by(|a, b| {
        let best = |x: &Asking| {
            x.candidates.first().map_or((Rank::Roam, 0.0), |c| {
                (bands.band(c, false, false, behind), c.score.get())
            })
        };
        let (ra, sa) = best(a);
        let (rb, sb) = best(b);
        rb.cmp(&ra).then(sb.total_cmp(&sa))
    });
    // Slots held by running plays still asked for.
    let mut held: Vec<Held> = asking
        .iter()
        .filter(|bot| !given_up.contains(&bot.place))
        .filter_map(|bot| {
            let current = bot.current?;
            let slot = current.slot?;
            bot.candidates
                .iter()
                .find(|c| {
                    c.slot == Some(slot) && c.kind == current.kind && c.target == current.target
                })
                .map(|c| Held {
                    slot,
                    holder: bot.place,
                    score: c.score.get(),
                    rank: c.rank,
                    holder_m: path_m(c),
                    why: c.why.clone(),
                    fresh: !shaky.contains(&bot.place)
                        && now < current.since.saturating_add(HOLD_FRESH_MS),
                })
        })
        .collect();
    // [A394 (b)] The slots of the takes finished first are their bots' for the whole pass.
    let mut taken: Vec<SlotKey> = asking
        .iter()
        .filter(|bot| matches!(bot.commit, Commit::Finish | Commit::ZoneWalk))
        .filter_map(|bot| bot.current?.slot)
        .collect();
    // The plays given this tick, by kind and target.
    let mut given: Vec<(PlayKind, TargetRef)> = Vec::new();
    // The plays the team's bots are aimed at enemies with (PR C item 20): the plays kept from the last tick first,
    // whatever the order of this pass, each replaced by its bot's new choice.
    let mut intents: Vec<(Place, PlayKind, TargetRef)> = if gang.is_some() {
        asking
            .iter()
            .filter_map(|bot| {
                let current = bot.current?;
                bot.candidates
                    .iter()
                    .any(|c| c.kind == current.kind && c.target == current.target)
                    .then_some((bot.place, current.kind, current.target))
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut out = Vec::new();
    for bot in asking {
        let trapped = given_up.contains(&bot.place);
        let free = |c: &&Candidate| {
            c.slot.is_none_or(|slot| {
                !trapped
                    && !taken.contains(&slot)
                    && held
                        .iter()
                        .all(|h| h.slot != slot || h.holder == bot.place || takes_held(c, h))
            })
        };
        let is_running = |c: &Candidate| {
            bot.current
                .is_some_and(|current| c.kind == current.kind && c.target == current.target)
        };
        let band = |c: &Candidate| bands.band(c, is_running(c), on_container(c, &given), behind);
        // The score a candidate competes by: scored down for the teammates already aimed at its enemy (the gang-up
        // cap); the band is read from the score as it was, so a candidate stays in its band and only its place in it
        // moves.
        let on_enemy = |c: &Candidate| match (gang, aimed_at(c.kind, c.target)) {
            (Some(g), Some(enemy)) => g.on_enemy(&intents, bot.place, enemy),
            _ => 0,
        };
        let by = |c: &Candidate| match (gang, aimed_at(c.kind, c.target)) {
            (Some(g), Some(enemy)) => {
                let rule = g.effective_rule(enemy, behind);
                c.score.get() * gang_factor(&rule, on_enemy(c))
            }
            _ => c.score.get(),
        };
        // The band a candidate competes in: its own, but a play aimed at an enemy past the free mates in the roam band
        // (except Rank::Alarm, which keeps its alarm band so base-theft intercepts still preempt held plays).
        let cband = |c: &Candidate| match (gang, aimed_at(c.kind, c.target)) {
            (Some(g), Some(enemy))
                if band(c) != Rank::Alarm
                    && on_enemy(c) > g.effective_rule(enemy, behind).free as usize =>
            {
                band(c).min(Rank::Roam)
            }
            _ => band(c),
        };
        // The best free candidate, its band read with the plays given so
        // far (the order above is the bands alone).
        let pick = |score: &dyn Fn(&Candidate) -> f32, banded: &dyn Fn(&Candidate) -> Rank| {
            bot.candidates
                .iter()
                .filter(free)
                .filter(|c| !is_running(c))
                .fold(None, |best: Option<&Candidate>, c| match best {
                    Some(b) if (banded(b), score(b)) >= (banded(c), score(c)) => Some(b),
                    _ => Some(c),
                })
        };
        // [A394 (b), `commit.finish_take`] A take within reach, unseen, before its first press: kept against every play but
        // a survival one that is the bot's best, of any band, and while it is no longer a candidate.
        if matches!(bot.commit, Commit::Finish | Commit::ZoneWalk)
            && let Some(current) = bot.current
        {
            let other = pick(&by, &cband);
            if bot.commit == Commit::Finish && other.is_some_and(|c| c.kind.keeps_alive()) {
                take_counts::count(take_counts::Count::FinishLeftToSurvive);
            } else {
                take_counts::count(take_counts::Count::FinishKept);
                match other {
                    Some(o) => log::debug!(
                        "commander: bot {} finishes its take of {:?} at {now} ms (within reach, unseen) over {:?} {:?} {:.2}",
                        bot.place,
                        current.target,
                        o.kind,
                        cband(o),
                        by(o)
                    ),
                    None => log::debug!(
                        "commander: bot {} finishes its take of {:?} at {now} ms (within reach, unseen), no other play",
                        bot.place,
                        current.target
                    ),
                }
                if gang.is_some() {
                    intents.retain(|&(place, _, _)| place != bot.place);
                    intents.push((bot.place, current.kind, current.target));
                }
                given.push((current.kind, current.target));
                out.push(Decision {
                    place: bot.place,
                    assignment: Assignment { reason: FINISH_REASON, ..current.clone() },
                    changed: false,
                    ranked: bot.candidates,
                    kept_fresh: false,
                });
                continue;
            }
        }
        let Some(best) = pick(&by, &cband).or_else(|| bot.candidates.iter().find(free)) else {
            continue;
        };
        // The running play, if it is still a candidate and its slot free.
        let running = bot.current.and_then(|current| {
            bot.candidates
                .iter()
                .filter(free)
                .find(|c| c.kind == current.kind && c.target == current.target)
                .map(|c| (current, c))
        });
        // Whether the running play is kept by its band and the margin (a [`Commit::Band`] against any of its band; an active
        // survival play against non-Alarm plays so `Retreat`/`Heal` are not evicted by `Objective` plays, while urgent
        // `Rank::Alarm` plays such as `Deliver`/`Escort`/`Intercept` still take precedence).
        let by_margin = |c: &Candidate| {
            (c.kind.keeps_alive() && !best.kind.keeps_alive() && cband(best) < Rank::Alarm)
                || band(c) > cband(best)
                || (band(c) == cband(best) && ((bot.commit == Commit::Band && !best.kind.keeps_alive()) || by(best) < c.score.get() + MARGIN))
        };
        // [PL2] A fresh play is kept against its band but a survival play and a role the team gave.
        let fresh = |c: &Candidate| bot.commit == Commit::Fresh && band(c) == cband(best) && !best.kind.keeps_alive() && !team_role(best);
        let kept = |c: &Candidate| by_margin(c) || fresh(c);
        // [fix-team 2] A held play is kept against all but a named interrupter, which suspends it.
        let hold = match (bot.commit, running) {
            (Commit::Held, Some((current, c))) => {
                let interrupted = interrupts(best, cband(best), band(c));
                if interrupted {
                    hold_counts::count(hold_counts::Count::Interrupted);
                } else if !kept(c) {
                    let higher = cband(best) > band(c);
                    hold_counts::count(if higher { hold_counts::Count::KeptHigherBand } else { hold_counts::Count::KeptSameBand });
                }
                log::debug!(
                    "commander: bot {} {} its held {:?} on {:?} at {now} ms (best other {:?} {:?} {:.2})",
                    bot.place,
                    if interrupted { "suspends" } else { "keeps" },
                    current.kind,
                    current.target,
                    best.kind,
                    cband(best),
                    by(best)
                );
                Some(interrupted)
            }
            _ => None,
        };
        // [fix-team 2] The suspended play, once the play that interrupted it is no longer kept: taken back unless another
        // interrupter comes first (which keeps it suspended); dropped when it is no longer a free candidate.
        let resume = match bot.commit {
            Commit::Resumes { kind, target } if !running.is_some_and(|(_, c)| kept(c) || c.kind.keeps_alive()) => {
                match bot.candidates.iter().filter(free).find(|c| c.kind == kind && c.target == target) {
                    Some(s) if interrupts(best, cband(best), band(s)) => Some((best, true, INTERRUPT_REASON)),
                    Some(s) => {
                        hold_counts::count(hold_counts::Count::Resumed);
                        Some((s, true, RESUME_REASON))
                    }
                    None => {
                        hold_counts::count(hold_counts::Count::ResumeDropped);
                        None
                    }
                }
            }
            _ => None,
        };
        let kept_fresh = matches!((resume, hold, running), (None, None, Some((_, c))) if fresh(c) && !by_margin(c));
        if let (true, Some((current, c))) = (kept_fresh, running) {
            hold_counts::count(hold_counts::Count::KeptFresh);
            log::debug!(
                "commander: bot {} keeps its fresh {:?} on {:?} at {now} ms ({:.1} s in, {:.2}) over {:?} {:?} {:.2}",
                bot.place,
                current.kind,
                current.target,
                now.saturating_sub(current.since) as f32 / 1000.0,
                c.score.get(),
                best.kind,
                best.target,
                by(best)
            );
        }
        let (choice, changed, reason) = match (resume, hold, running) {
            (Some(decision), _, _) => decision,
            (None, Some(false), Some((current, c))) => (c, false, current.reason),
            (None, Some(true), _) => (best, true, INTERRUPT_REASON),
            (None, _, Some((current, c))) if kept(c) => (c, false, current.reason),
            (None, _, Some((_, c))) if band(c) == cband(best) => (best, true, MARGIN_REASON),
            _ if bot.current.is_some() => (best, true, RAN_OUT_REASON),
            _ => (best, true, "the best play"),
        };
        // [A320 F1 bench] A camp flank taken by another play: the winner's band and score against the walk's (its own
        // candidate, bonus included), or that the walk was no candidate.
        #[cfg(test)]
        if changed
            && let Some(current) = bot.current
            && current.kind == PlayKind::Flank
            && matches!(current.target, TargetRef::ThreatSpot(_))
            && choice.kind != PlayKind::Flank
        {
            let walk = running.map_or("no candidate".to_string(), |(_, c)| format!("{:?} {:.2}", band(c), c.score.get()));
            eprintln!(
                "A320 camp_flank taken: t {now} place {} by {:?} {:?} {:.2} over the walk {walk} ({reason})",
                bot.place,
                choice.kind,
                cband(choice),
                by(choice)
            );
        }
        if let Some(g) = gang {
            if let Some(enemy) = aimed_at(choice.kind, choice.target)
                && let Some(i) = GANG_KINDS.iter().position(|&k| k == choice.kind)
            {
                let already = on_enemy(choice);
                g.tally.chosen_on[i][already.min(3)].fetch_add(1, Relaxed);
                if behind && g.focus.contains(&enemy) && already > g.rule.free as usize && already <= g.effective_rule(enemy, behind).free as usize {
                    log::debug!(
                        "commander: bot {} gets trailing focus gang_up +1 on enemy {enemy} ({:?}, on_enemy={already}) at {now} ms",
                        bot.place,
                        choice.kind
                    );
                }
            }
            // A new play whose best candidate by its own score was scored down; and the ones that lost the pick to
            // another candidate (the bot redirected).
            if changed
                && let Some(plain) = pick(&|c: &Candidate| c.score.get(), &band)
                && let Some(enemy) = aimed_at(plain.kind, plain.target)
                && let Some(i) = GANG_KINDS.iter().position(|&k| k == plain.kind)
                && gang_factor(&g.effective_rule(enemy, behind), g.on_enemy(&intents, bot.place, enemy)) < 1.0
            {
                g.tally.penalised[i].fetch_add(1, Relaxed);
                g.tally.redirected[i].fetch_add(u64::from(!std::ptr::eq(plain, choice)), Relaxed);
            }
            intents.retain(|&(place, _, _)| place != bot.place);
            intents.push((bot.place, choice.kind, choice.target));
        }
        if let Some(slot) = choice.slot {
            taken.push(slot);
        }
        // [A192] Its held slot, left for another play, is free for the bots
        // after it in this pass (off: held until the next pass, where a bot
        // that lost a slot to it took a filler for one pass).
        if pass.held_in_pass {
            held.retain(|h| h.holder != bot.place || choice.slot == Some(h.slot));
        }
        given.push((choice.kind, choice.target));
        let since = match (changed, bot.current) {
            (false, Some(current)) => current.since,
            _ => now,
        };
        out.push(Decision {
            place: bot.place,
            assignment: Assignment {
                kind: choice.kind,
                target: choice.target,
                slot: choice.slot,
                score: choice.score.get(),
                since,
                reason,
            },
            changed,
            ranked: bot.candidates,
            kept_fresh,
        });
    }
    if let Some(g) = gang {
        // The enemies the team's bots are aimed at at the end of the pass, and those with three or more.
        let mut enemies: Vec<(Place, usize)> = Vec::new();
        for &(_, kind, target) in &intents {
            if let Some(enemy) = aimed_at(kind, target) {
                match enemies.iter_mut().find(|(e, _)| *e == enemy) {
                    Some((_, n)) => *n += 1,
                    None => enemies.push((enemy, 1)),
                }
            }
        }
        g.tally.passes.fetch_add(1, Relaxed);
        g.tally.enemies_aimed.fetch_add(enemies.len() as u64, Relaxed);
        g.tally.enemies_3plus.fetch_add(enemies.iter().filter(|(_, n)| *n >= 3).count() as u64, Relaxed);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::curve::{Explain, Score};
    use crate::v026g::bots::plays::Rank;

    fn c(kind: PlayKind, rank: Rank, score: f32, slot: Option<u32>, target: usize) -> Candidate {
        Candidate {
            kind,
            target: TargetRef::Battery(target),
            rank,
            score: Score::new(score),
            why: Explain::default(),
            slot: slot.map(|key| SlotKey { kind, key }),
        }
    }

    #[test]
    fn a_slot_goes_to_the_best_placed_bot_and_the_other_takes_its_next_play() {
        let asking = vec![
            Asking {
                place: 1,
                candidates: vec![
                    c(PlayKind::Collect, Rank::Objective, 0.5, Some(0), 0),
                    c(PlayKind::Roam, Rank::Roam, 0.9, None, 9),
                ],
                current: None,
                commit: Commit::Free,
            },
            Asking {
                place: 2,
                candidates: vec![c(PlayKind::Collect, Rank::Objective, 0.8, Some(0), 0)],
                current: None,
                commit: Commit::Free,
            },
        ];
        let out = assign(asking, 1_000);
        let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
        assert_eq!(of(2), PlayKind::Collect);
        assert_eq!(
            of(1),
            PlayKind::Roam,
            "the band below once the slot is taken"
        );
    }

    #[test]
    fn a_held_slot_stays_with_its_holder_unless_beaten_by_the_margin() {
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: Some(SlotKey {
                kind: PlayKind::Collect,
                key: 0,
            }),
            score: 0.5,
            since: 100,
            reason: "the best play",
        };
        let run = |other: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![
                        c(PlayKind::Collect, Rank::Objective, 0.5, Some(0), 0),
                        c(PlayKind::Roam, Rank::Roam, 0.9, None, 9),
                    ],
                    current: Some(&current),
                    commit: Commit::Free,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        c(PlayKind::Collect, Rank::Objective, other, Some(0), 0),
                        c(PlayKind::Roam, Rank::Roam, 0.9, None, 8),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
            ];
            let out = assign(asking, 1_000 + HOLD_FRESH_MS);
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        // A little better placed: the holder keeps it.
        assert_eq!(run(0.55), (PlayKind::Collect, PlayKind::Roam));
        // Much better placed: it goes over.
        assert_eq!(run(0.8), (PlayKind::Roam, PlayKind::Collect));
    }

    /// Cologne's battery 2: the holder by the battery knew more enemies
    /// there and scored less than a teammate behind it.
    #[test]
    fn a_held_slot_goes_to_a_farther_bot_by_the_far_margin_and_never_from_by_its_target() {
        let at = |score: f32, path_m: f32| Candidate {
            why: Explain {
                parts: vec![(Input::PathDist, path_m, 0.9)],
            },
            ..c(PlayKind::Collect, Rank::Objective, score, Some(0), 0)
        };
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: Some(SlotKey {
                kind: PlayKind::Collect,
                key: 0,
            }),
            score: 0.6,
            since: 100,
            reason: "the best play",
        };
        let run = |holder: Candidate, other: Candidate, alarm: bool| {
            let mut mine = vec![holder, c(PlayKind::Roam, Rank::Roam, 0.9, None, 9)];
            if alarm {
                mine.push(c(PlayKind::Trade, Rank::Alarm, 0.7, None, 7));
            }
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: mine,
                    current: (!alarm).then_some(&current),
                    commit: Commit::Free,
                },
                Asking {
                    place: 2,
                    candidates: vec![other, c(PlayKind::Roam, Rank::Roam, 0.9, None, 8)],
                    current: None,
                    commit: Commit::Free,
                },
            ];
            let out = assign(asking, 1_000 + HOLD_FRESH_MS);
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        let (collect, roam) = (PlayKind::Collect, PlayKind::Roam);
        // By the battery: kept against a far better score.
        assert_eq!(run(at(0.36, 3.0), at(0.61, 12.0), false), (collect, roam));
        assert_eq!(run(at(0.36, 3.0), at(0.95, 2.0), false), (collect, roam));
        // Farther off: a farther bot needs the far margin.
        assert_eq!(run(at(0.36, 12.0), at(0.61, 20.0), false), (collect, roam));
        assert_eq!(run(at(0.36, 12.0), at(0.70, 20.0), false), (roam, collect));
        // A nearer bot, the usual margin.
        assert_eq!(run(at(0.36, 12.0), at(0.50, 8.0), false), (roam, collect));
        // An alarm takes the holder (the poll after, it runs the alarm),
        // and the slot goes.
        assert_eq!(
            run(at(0.36, 3.0), at(0.61, 12.0), true),
            (PlayKind::Trade, collect)
        );
    }

    /// A holder keeps its slot against a better teammate for its first
    /// `HOLD_FRESH_MS` of running the play, but not against a claim of a
    /// higher rank, nor when its way failed lately or it carries
    /// (`shaky`), nor when it is dead (not asking); past the hold, the
    /// margin rules again.
    #[test]
    fn a_fresh_holder_keeps_its_slot_unless_shaky_dead_or_outranked() {
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: Some(SlotKey {
                kind: PlayKind::Collect,
                key: 0,
            }),
            score: 0.5,
            since: 1_000,
            reason: "the best play",
        };
        let run = |now: u32, rank: Rank, shaky: &[Place], holder_asks: bool| {
            let mut asking = vec![Asking {
                place: 2,
                candidates: vec![
                    c(PlayKind::Collect, rank, 0.9, Some(0), 0),
                    c(PlayKind::Roam, Rank::Roam, 0.9, None, 8),
                ],
                current: None,
                commit: Commit::Free,
            }];
            if holder_asks {
                asking.push(Asking {
                    place: 1,
                    candidates: vec![
                        c(PlayKind::Collect, Rank::Objective, 0.5, Some(0), 0),
                        c(PlayKind::Roam, Rank::Roam, 0.9, None, 9),
                    ],
                    current: Some(&current),
                    commit: Commit::Free,
                });
            }
            let out = assign_trapped(asking, now, Some(0.0), &[], shaky, Pass::default());
            out.iter().find(|d| d.place == 2).unwrap().assignment.kind
        };
        let (collect, roam) = (PlayKind::Collect, PlayKind::Roam);
        let fresh = 1_000 + HOLD_FRESH_MS - 1;
        // The plain hold: a far better teammate does not take it.
        assert_eq!(run(fresh, Rank::Objective, &[], true), roam);
        // Past the hold: the margin rules, and it goes over.
        assert_eq!(
            run(1_000 + HOLD_FRESH_MS, Rank::Objective, &[], true),
            collect
        );
        // A claim of a higher rank takes it within the hold.
        assert_eq!(run(fresh, Rank::Alarm, &[], true), collect);
        // A holder whose way failed lately, or that carries: no hold.
        assert_eq!(run(fresh, Rank::Objective, &[1], true), collect);
        // A dead holder is not asking: the slot is free.
        assert_eq!(run(fresh, Rank::Objective, &[], false), collect);
    }

    /// A Collect candidate scored by the curves from its way (metres), the
    /// bot's personality weight and its count of friends near the target.
    fn scored(path_m: f32, weight: f32, friends: f32) -> Candidate {
        use crate::v026g::bots::curve::{self, Consideration, Curve};
        use crate::v026g::bots::plays::considerations::{near, personality};
        let cs = [
            near(60.0),
            personality(),
            Consideration::new(Input::FriendsNearTarget, 0.0, 3.0, Curve::Linear).inverted(),
        ];
        let (score, why) = curve::score(&cs, |input| match input {
            Input::PathDist => path_m,
            Input::Personality => weight,
            _ => friends,
        });
        Candidate {
            score,
            why,
            ..c(PlayKind::Collect, Rank::Objective, 0.0, Some(0), 0)
        }
    }

    /// Who has slot 0 after a poll: the holder (place 1, running it since
    /// 100, past the hold) with `holder`, a free teammate (place 2) with
    /// `other`; both have a roam besides.
    fn held_by(holder: Candidate, other: Candidate) -> Place {
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: Some(SlotKey {
                kind: PlayKind::Collect,
                key: 0,
            }),
            score: holder.score.get(),
            since: 100,
            reason: "the best play",
        };
        let asking = vec![
            Asking {
                place: 1,
                candidates: vec![holder, c(PlayKind::Roam, Rank::Roam, 0.05, None, 9)],
                current: Some(&current),
                commit: Commit::Free,
            },
            Asking {
                place: 2,
                candidates: vec![other, c(PlayKind::Roam, Rank::Roam, 0.05, None, 8)],
                current: None,
                commit: Commit::Free,
            },
        ];
        let out = assign(asking, 1_000 + HOLD_FRESH_MS);
        out.iter()
            .find(|d| d.assignment.kind == PlayKind::Collect)
            .map_or(usize::MAX, |d| d.place)
    }

    /// A held slot is compared without the two bots' personalities: a
    /// camper (hold 1.8) does not take a battery ambush from a rusher (hold
    /// 0.5) as well placed as itself, though its score is far higher; a bot
    /// much nearer takes it whatever the personalities.
    #[test]
    fn a_held_slot_is_compared_without_personalities() {
        let (rusher, camper) = (scored(30.0, 0.5, 0.0), scored(30.0, 1.8, 0.0));
        assert!(
            camper.score.get() > rusher.score.get() + MARGIN_FAR,
            "{camper:?} {rusher:?}"
        );
        assert_eq!(held_by(rusher, camper), 1);
        // Much nearer, with the lower weight: it takes the slot.
        assert_eq!(held_by(scored(50.0, 1.8, 0.0), scored(5.0, 0.5, 0.0)), 2);
        // Equally placed, the same personality: kept.
        assert_eq!(held_by(scored(30.0, 1.0, 0.0), scored(30.0, 1.0, 0.0)), 1);
    }

    /// The count of friends near a held target is the same for both bots
    /// (`plays::tests::friends_near_a_held_target_count_the_other_contender`:
    /// each counts the other when the other is near the target): a holder on
    /// its way, whose count has the claimant already near the target in it,
    /// keeps the slot against that claimant otherwise as well placed.
    #[test]
    fn a_held_slot_is_compared_with_the_same_friends_near() {
        let (holder, claimant) = (scored(20.0, 1.0, 2.0), scored(20.0, 1.0, 1.0));
        assert!(
            claimant.score.get() > holder.score.get() + MARGIN,
            "{claimant:?} {holder:?}"
        );
        assert_eq!(held_by(holder, claimant), 1);
        // The other way round: the holder by the target is counted by the
        // claimant; the holder's lower count is the claimant's too.
        assert_eq!(held_by(scored(20.0, 1.0, 1.0), scored(20.0, 1.0, 2.0)), 1);
    }

    /// The personality still picks a free bot's plays and a free slot: of
    /// two plays alike but for the bot's weights, the one of its higher
    /// weight; of two bots alike but for their weights, a free slot goes to
    /// the higher one.
    #[test]
    fn a_free_bot_still_picks_by_personality() {
        let weighted = |kind, weight: f32, slot: Option<u32>, target| Candidate {
            kind,
            target: TargetRef::Battery(target),
            slot: slot.map(|key| SlotKey { kind, key }),
            ..scored(30.0, weight, 0.0)
        };
        let out = assign(
            vec![Asking {
                place: 1,
                candidates: vec![
                    weighted(PlayKind::Collect, 0.8, None, 0),
                    weighted(PlayKind::Cut, 1.6, None, 1),
                ],
                current: None,
                commit: Commit::Free,
            }],
            1_000,
        );
        assert_eq!(out[0].assignment.kind, PlayKind::Cut);
        let out = assign(
            vec![
                Asking {
                    place: 1,
                    candidates: vec![
                        weighted(PlayKind::Collect, 0.6, Some(0), 0),
                        c(PlayKind::Roam, Rank::Roam, 0.05, None, 9),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        weighted(PlayKind::Collect, 1.6, Some(0), 0),
                        c(PlayKind::Roam, Rank::Roam, 0.05, None, 8),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
            ],
            1_000,
        );
        let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
        assert_eq!((of(1), of(2)), (PlayKind::Roam, PlayKind::Collect));
    }

    /// The neutral personality is a weight of 1; every default weight's
    /// result is at least 0.25 (a weight of 0.5), and a result of 0 (a
    /// tuning's weight of 0) rescales by 1, never by a division by 0.
    #[test]
    fn the_personality_taken_out_never_divides_by_zero() {
        use crate::v026g::bots::plays::considerations::personality;
        use crate::v026g::bots::tuning::Personality;
        assert_eq!(personality().eval(1.0).get(), NEUTRAL_PERSONALITY);
        for p in Personality::defaults() {
            for weight in [p.hold, p.push, p.sneak, p.support] {
                assert!(personality().eval(weight).get() >= 0.25, "{p:?}");
            }
        }
        let neutral = |c: Candidate| {
            c.why.rescaled(|input, result| match input {
                Input::Personality => NEUTRAL_PERSONALITY,
                _ => result,
            })
        };
        let zero = scored(30.0, 0.0, 0.0);
        assert_eq!(zero.score.get(), 0.0);
        let factor = neutral(zero);
        assert!(factor.is_finite() && factor == 1.0, "{factor}");
        let factor = neutral(scored(30.0, 0.5, 0.0));
        assert!(factor.is_finite() && factor > 1.0, "{factor}");
    }

    /// A holder by its target that gave up in a pocket (`escape.rs`) lets
    /// the slot go to a teammate, and takes no slotted play itself.
    #[test]
    fn a_holder_given_up_in_a_pocket_lets_its_slot_go() {
        let at = |score: f32, path_m: f32| Candidate {
            why: Explain {
                parts: vec![(Input::PathDist, path_m, 0.9)],
            },
            ..c(PlayKind::Collect, Rank::Objective, score, Some(0), 0)
        };
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: Some(SlotKey {
                kind: PlayKind::Collect,
                key: 0,
            }),
            score: 0.6,
            since: 100,
            reason: "the best play",
        };
        let run = |given_up: &[Place]| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![at(0.9, 3.0), c(PlayKind::Roam, Rank::Roam, 0.9, None, 9)],
                    current: Some(&current),
                    commit: Commit::Free,
                },
                Asking {
                    place: 2,
                    candidates: vec![at(0.5, 12.0), c(PlayKind::Roam, Rank::Roam, 0.9, None, 8)],
                    current: None,
                    commit: Commit::Free,
                },
            ];
            let out = assign_trapped(asking, 1_000, Some(0.0), given_up, &[], Pass::default());
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        let (collect, roam) = (PlayKind::Collect, PlayKind::Roam);
        assert_eq!(run(&[]), (collect, roam));
        assert_eq!(run(&[1]), (roam, collect));
    }

    /// [A192] A holder that leaves its slot for a higher band frees it for
    /// the bots after it in the same pass with `commit.held_in_pass`; off,
    /// the slot stays held to the next pass and the teammate takes a filler.
    #[test]
    fn a_slot_left_earlier_in_the_pass_is_free_for_the_rest_of_it_with_the_switch() {
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: Some(SlotKey { kind: PlayKind::Collect, key: 0 }),
            score: 0.6,
            since: 900,
            reason: "the best play",
        };
        let run = |held_in_pass: bool| {
            let asking = vec![
                Asking {
                    place: 2,
                    candidates: vec![
                        c(PlayKind::Collect, Rank::Objective, 0.5, Some(0), 0),
                        c(PlayKind::Crossfire, Rank::Fight, 0.9, None, 8),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
                Asking {
                    place: 1,
                    candidates: vec![
                        c(PlayKind::Collect, Rank::Objective, 0.6, Some(0), 0),
                        c(PlayKind::Trade, Rank::Alarm, 0.9, None, 5),
                    ],
                    current: Some(&current),
                    commit: Commit::Free,
                },
            ];
            let out = assign_trapped(asking, 1_000, Some(0.0), &[], &[], Pass { gang: None, held_in_pass });
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        assert_eq!(run(false), (PlayKind::Trade, PlayKind::Crossfire), "off: a filler for one pass");
        assert_eq!(run(true), (PlayKind::Trade, PlayKind::Collect));
    }

    #[test]
    fn a_running_play_is_kept_unless_beaten_by_the_margin_or_a_higher_band() {
        let current = Assignment {
            kind: PlayKind::Roam,
            target: TargetRef::Battery(1),
            slot: None,
            score: 0.5,
            since: 100,
            reason: "the best play",
        };
        let ask = |candidates| {
            assign(
                vec![Asking {
                    place: 0,
                    candidates,
                    current: Some(&current),
                    commit: Commit::Free,
                }],
                2_000,
            )
        };
        // A slightly better roam: kept, with its start time.
        let out = ask(vec![
            c(PlayKind::Roam, Rank::Roam, 0.5, None, 1),
            c(PlayKind::Roam, Rank::Roam, 0.6, None, 2),
        ]);
        assert!(!out[0].changed && out[0].assignment.since == 100);
        // Much better: changed.
        let out = ask(vec![
            c(PlayKind::Roam, Rank::Roam, 0.3, None, 1),
            c(PlayKind::Roam, Rank::Roam, 0.6, None, 2),
        ]);
        assert!(out[0].changed && out[0].assignment.target == TargetRef::Battery(2));
        // A higher band, however low its score: changed.
        let out = ask(vec![
            c(PlayKind::Roam, Rank::Roam, 0.9, None, 1),
            c(PlayKind::Collect, Rank::Objective, 0.1, None, 3),
        ]);
        assert_eq!(out[0].assignment.kind, PlayKind::Collect);
    }

    /// [PL2] A fresh play (`Commit::Fresh`, its first `FRESH_MS`) is kept against a same-band candidate that beats it by the
    /// margin (58a6ff4d, bot 3 at 234,838 ms: a Collect beaten by another Collect 1.0 s after its take); a higher band, a
    /// survival play of its band and a role the team gave still take it; so does its no longer being a candidate; with no
    /// commit the margin decides as before.
    #[test]
    fn a_fresh_play_is_kept_against_its_band_but_not_a_higher_band_a_survival_play_or_a_team_role() {
        let current = Assignment { kind: PlayKind::Collect, target: TargetRef::Battery(0), slot: None, score: 0.17, since: 234_838, reason: "the best play" };
        let now = current.since + 1_018;
        let ask = |candidates: Vec<Candidate>, commit| {
            assign(vec![Asking { place: 3, candidates, current: Some(&current), commit }], now).pop().unwrap()
        };
        let running = c(PlayKind::Collect, Rank::Objective, 0.17, None, 0);
        let other = c(PlayKind::Collect, Rank::Objective, 0.35, None, 6);
        let before = hold_counts::counted()[hold_counts::Count::KeptFresh as usize];
        // The other battery beats it by the margin: kept while fresh, taken without the commit.
        let out = ask(vec![running.clone(), other.clone()], Commit::Fresh);
        assert!(!out.changed && out.assignment.target == TargetRef::Battery(0) && out.assignment.since == current.since);
        assert!(out.kept_fresh);
        assert_eq!(hold_counts::counted()[hold_counts::Count::KeptFresh as usize], before + 1);
        let out = ask(vec![running.clone(), other.clone()], Commit::Free);
        assert!(out.changed && out.assignment.target == TargetRef::Battery(6) && out.assignment.reason == MARGIN_REASON);
        assert!(!out.kept_fresh);
        // Within the margin it is kept by the margin, not for being fresh.
        let near = c(PlayKind::Collect, Rank::Objective, 0.2, None, 6);
        let out = ask(vec![running.clone(), near], Commit::Fresh);
        assert!(!out.changed && !out.kept_fresh);
        // A higher band takes it.
        let out = ask(vec![running.clone(), c(PlayKind::Escort, Rank::Alarm, 0.2, None, 1)], Commit::Fresh);
        assert_eq!(out.assignment.kind, PlayKind::Escort);
        // A survival play of its band takes it.
        let out = ask(vec![running.clone(), c(PlayKind::Retreat, Rank::Objective, 0.9, None, 0)], Commit::Fresh);
        assert_eq!(out.assignment.kind, PlayKind::Retreat);
        // A role the team gave takes it: a Breach, a job's flank on a held spot, the cover of a mate's fight.
        for (kind, target) in [
            (PlayKind::Breach, TargetRef::ThreatSpot(4)),
            (PlayKind::Flank, TargetRef::ThreatSpot(4)),
            (PlayKind::Crossfire, TargetRef::ThreatSpot(4)),
            (PlayKind::Trade, TargetRef::Place(2)),
        ] {
            let role = Candidate { target, ..c(kind, Rank::Objective, 0.7, None, 0) };
            assert!(team_role(&role));
            let out = ask(vec![running.clone(), role], Commit::Fresh);
            assert_eq!((out.assignment.kind, out.assignment.target), (kind, target));
        }
        // A Flank or Crossfire on an enemy's place is no team role: kept against it.
        let flank = Candidate { target: TargetRef::Place(9), ..c(PlayKind::Flank, Rank::Objective, 0.7, None, 0) };
        assert!(!team_role(&flank));
        assert!(!ask(vec![running.clone(), flank], Commit::Fresh).changed);
        // No longer a candidate: replaced.
        let out = ask(vec![other], Commit::Fresh);
        assert!(out.changed && out.assignment.target == TargetRef::Battery(6) && out.assignment.reason == RAN_OUT_REASON);
    }

    /// [PL2] The match-end line's counts: plays given, the running ones replaced (under 3 s) by why, and fresh plays kept.
    #[test]
    fn the_play_counts_count_takes_replacements_by_why_and_fresh_keeps() {
        let old = Assignment { kind: PlayKind::Collect, target: TargetRef::Battery(0), slot: None, score: 0.2, since: 10_000, reason: "the best play" };
        let decision = |reason: &'static str, changed, kept_fresh| Decision {
            place: 3,
            assignment: Assignment { kind: PlayKind::Collect, target: TargetRef::Battery(6), reason, ..old },
            changed,
            ranked: Vec::new(),
            kept_fresh,
        };
        let mut counts = PlayCounts::default();
        counts.add(&decision("the best play", true, false), None, 12_000);
        counts.add(&decision(MARGIN_REASON, true, false), Some(&old), 12_000);
        counts.add(&decision(RAN_OUT_REASON, true, false), Some(&old), 14_000);
        counts.add(&decision(INTERRUPT_REASON, true, false), Some(&old), 12_500);
        counts.add(&decision("the best play", false, true), Some(&old), 11_000);
        counts.add(&decision("the best play", false, false), Some(&old), 11_500);
        assert_eq!(
            counts,
            PlayCounts { taken: 4, replaced: 3, replaced_under_3s: 2, margin: 1, ran_out: 1, interrupted: 1, kept_fresh: 1 }
        );
        assert_eq!(
            counts.to_string(),
            "taken 4, replaced 3 (2 under 3 s): by the margin 1, a higher band or no longer a candidate 1, interrupted 1; fresh plays kept 1"
        );
        let mut both = counts;
        both += counts;
        assert_eq!(both, PlayCounts { taken: 8, replaced: 6, replaced_under_3s: 4, margin: 2, ran_out: 2, interrupted: 2, kept_fresh: 2 });
    }

    #[test]
    fn the_trace_keeps_tied_plays_in_their_original_order() {
        let asks = vec![Asking {
            place: 0,
            candidates: vec![
                c(PlayKind::Roam, Rank::Roam, 0.1, None, 2),
                c(PlayKind::Roam, Rank::Roam, 0.8, None, 9),
                c(PlayKind::Roam, Rank::Roam, 0.8, None, 1),
            ],
            current: None,
            commit: Commit::Free,
        }];
        let decision = assign(asks, 1_000).pop().unwrap();
        assert_eq!(decision.assignment.target, TargetRef::Battery(9));
        assert_eq!(
            decision.ranked.iter().map(|c| c.target).collect::<Vec<_>>(),
            [TargetRef::Battery(9), TargetRef::Battery(1), TargetRef::Battery(2)]
        );
    }

    #[test]
    fn a_hold_walking_to_its_spot_is_kept_against_its_band_but_not_a_higher_one() {
        let current = Assignment {
            kind: PlayKind::Crossfire,
            target: TargetRef::Battery(1),
            slot: None,
            score: 0.4,
            since: 100,
            reason: "the best play",
        };
        let ask = |committed: bool, candidates| {
            assign(
                vec![Asking {
                    place: 0,
                    candidates,
                    current: Some(&current),
                    commit: if committed { Commit::Band } else { Commit::Free },
                }],
                2_000,
            )
        };
        let fight = || {
            vec![
                c(PlayKind::Crossfire, Rank::Fight, 0.4, None, 1),
                c(PlayKind::PairUp, Rank::Fight, 0.9, None, 2),
            ]
        };
        // Not committed: the far better play of its band takes the bot.
        let out = ask(false, fight());
        assert!(out[0].changed && out[0].assignment.kind == PlayKind::PairUp);
        // Committed: kept, with its start time.
        let out = ask(true, fight());
        assert!(!out[0].changed && out[0].assignment.kind == PlayKind::Crossfire && out[0].assignment.since == 100);
        // A play that keeps it alive still takes it: a heal, a retreat.
        for kind in [PlayKind::Heal, PlayKind::Retreat] {
            let out = ask(
                true,
                vec![
                    c(PlayKind::Crossfire, Rank::Fight, 0.4, None, 1),
                    c(kind, Rank::Fight, 0.9, None, 2),
                ],
            );
            assert!(out[0].changed && out[0].assignment.kind == kind);
        }
        // A higher band still takes it, however low its score.
        let out = ask(
            true,
            vec![
                c(PlayKind::Crossfire, Rank::Fight, 0.9, None, 1),
                c(PlayKind::Collect, Rank::Objective, 0.1, None, 3),
            ],
        );
        assert_eq!(out[0].assignment.kind, PlayKind::Collect);
        // Its play no longer a candidate: it changes (commitment is not a candidate).
        let out = ask(true, vec![c(PlayKind::PairUp, Rank::Fight, 0.5, None, 2)]);
        assert!(out[0].changed && out[0].assignment.kind == PlayKind::PairUp);
    }

    /// [A394 (b), `commit.finish_take`] A take finished first: kept against a far better play of its band, a higher band and
    /// its no longer being a candidate, with its start time; its slot is its own against a teammate served first; a heal or
    /// a retreat that is its best still takes it; free, the far better play takes it.
    #[test]
    fn a_take_within_reach_unseen_is_finished_before_another_play() {
        let current = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(1),
            slot: Some(SlotKey { kind: PlayKind::Collect, key: 7 }),
            score: 0.3,
            since: 100,
            reason: "the best play",
        };
        let ask = |commit, candidates| {
            assign(vec![Asking { place: 0, candidates, current: Some(&current), commit }], 2_000)
        };
        let collect = || c(PlayKind::Collect, Rank::Objective, 0.3, Some(7), 1);
        let kept = |out: &[Decision]| {
            !out[0].changed
                && out[0].assignment.kind == PlayKind::Collect
                && out[0].assignment.since == 100
                && out[0].assignment.reason == FINISH_REASON
        };
        let better = || vec![collect(), c(PlayKind::Raid, Rank::Objective, 0.9, None, 2)];
        assert!(ask(Commit::Free, better())[0].changed, "free: the far better play of its band takes it");
        assert!(kept(&ask(Commit::Finish, better())), "finished: kept against its band");
        let alarm = vec![collect(), c(PlayKind::Escort, Rank::Alarm, 0.9, None, 2)];
        assert!(kept(&ask(Commit::Finish, alarm)), "finished: kept against a higher band");
        assert!(kept(&ask(Commit::Finish, vec![c(PlayKind::Roam, Rank::Roam, 0.9, None, 2)])), "and while no candidate");
        assert!(kept(&ask(Commit::Finish, Vec::new())), "and with no candidate at all");
        for kind in [PlayKind::Heal, PlayKind::Retreat] {
            let out = ask(Commit::Finish, vec![collect(), c(kind, Rank::Alarm, 0.9, None, 2)]);
            assert!(out[0].changed && out[0].assignment.kind == kind, "a survival play still takes it: {kind:?}");
        }
        // Its slot: a teammate served first (the better best score) does not get it, whatever his score.
        let mate = vec![c(PlayKind::Collect, Rank::Objective, 0.95, Some(7), 1), c(PlayKind::Roam, Rank::Roam, 0.2, None, 3)];
        let out = assign(
            vec![
                Asking { place: 0, candidates: vec![collect()], current: Some(&current), commit: Commit::Finish },
                Asking { place: 1, candidates: mate, current: None, commit: Commit::Free },
            ],
            2_000,
        );
        let of = |place: Place| out.iter().find(|d| d.place == place).map(|d| d.assignment.kind);
        assert_eq!((of(0), of(1)), (Some(PlayKind::Collect), Some(PlayKind::Roam)));
    }

    fn on(kind: PlayKind, score: f32, slot: u32) -> Candidate {
        Candidate {
            target: TargetRef::Container(0),
            ..c(kind, Rank::Objective, score, Some(slot), 0)
        }
    }

    const BANDS: Bands = Bands {
        floor: 0.10,
        demote_to: Rank::Roam,
        keep: 0.5,
        second: 0.2,
        behind_floor: 0.06,
        behind_second: 0.0,
    };

    /// One bot's play: (kind, changed).
    fn one(
        bands: &Bands,
        candidates: Vec<Candidate>,
        current: Option<&Assignment>,
    ) -> (PlayKind, bool) {
        one_at(bands, candidates, current, 0.0)
    }

    /// [`one`] at a score gap.
    fn one_at(
        bands: &Bands,
        candidates: Vec<Candidate>,
        current: Option<&Assignment>,
        gap: f32,
    ) -> (PlayKind, bool) {
        let out = assign_with(
            vec![Asking {
                place: 0,
                candidates,
                current,
                commit: Commit::Free,
            }],
            2_000,
            bands,
            gap,
        );
        (out[0].assignment.kind, out[0].changed)
    }

    #[test]
    fn an_objective_the_curves_all_but_rule_out_is_no_objective() {
        // The owner's match, 15a 593.4: a raid at 0.02 over a roam at 1.00.
        let low = || {
            vec![
                on(PlayKind::Raid, 0.02, 0),
                c(PlayKind::Cut, Rank::Fight, 0.08, None, 1),
                c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
            ]
        };
        assert_eq!(one(&BANDS, low(), None).0, PlayKind::Cut);
        // Under the floor it is a roam-band play by its score.
        let mut no_fight = low();
        no_fight.remove(1);
        assert_eq!(one(&BANDS, no_fight.clone(), None).0, PlayKind::Roam);
        // In the fight band (tried) it still beat every roam.
        let to_fight = Bands {
            demote_to: Rank::Fight,
            ..BANDS
        };
        assert_eq!(one(&to_fight, no_fight, None).0, PlayKind::Raid);
        // A raid that means it (the two that scored were at 0.21, 0.24).
        let real = vec![
            on(PlayKind::Raid, 0.21, 0),
            c(PlayKind::Cut, Rank::Fight, 0.9, None, 1),
            c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
        ];
        assert_eq!(one(&BANDS, real, None).0, PlayKind::Raid);
    }

    #[test]
    fn meaningful_objectives_and_alarms_still_win() {
        let fights = || {
            vec![
                c(PlayKind::Cut, Rank::Fight, 0.9, None, 1),
                c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
            ]
        };
        for (play, score) in [
            (
                c(PlayKind::Collect, Rank::Objective, 0.15, Some(3), 3),
                0.15,
            ),
            (c(PlayKind::Escort, Rank::Objective, 0.3, Some(3), 3), 0.3),
            (
                c(PlayKind::Intercept, Rank::Objective, 0.12, Some(3), 3),
                0.12,
            ),
            (on(PlayKind::LateDenial, 0.12, 0), 0.12),
            // An alarm is never demoted, however low.
            (c(PlayKind::Intercept, Rank::Alarm, 0.01, Some(3), 3), 0.01),
            (c(PlayKind::Collect, Rank::Alarm, 0.02, Some(3), 3), 0.02),
        ] {
            let kind = play.kind;
            let mut all = fights();
            all.push(play);
            assert_eq!(one(&BANDS, all, None).0, kind, "{kind:?} at {score}");
        }
    }

    #[test]
    fn a_running_objective_keeps_its_band_down_to_the_keep_share_of_the_floor() {
        let current = Assignment {
            kind: PlayKind::Raid,
            target: TargetRef::Container(0),
            slot: Some(SlotKey {
                kind: PlayKind::Raid,
                key: 0,
            }),
            score: 0.2,
            since: 100,
            reason: "the best play",
        };
        let with = |raid: f32| {
            vec![
                on(PlayKind::Raid, raid, 0),
                c(PlayKind::Cut, Rank::Fight, 0.5, None, 1),
            ]
        };
        // 0.07: under the floor for a new take, over half of it: kept.
        assert_eq!(
            one(&BANDS, with(0.07), Some(&current)),
            (PlayKind::Raid, false)
        );
        assert_eq!(one(&BANDS, with(0.07), None).0, PlayKind::Cut);
        // 0.03: under both: the fight wins.
        assert_eq!(
            one(&BANDS, with(0.03), Some(&current)),
            (PlayKind::Cut, true)
        );
    }

    #[test]
    fn a_second_bot_on_one_container_needs_the_second_bar() {
        let run = |second: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![
                        on(PlayKind::Raid, 0.4, 0),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 1),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        on(PlayKind::Raid, second, 0x100),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 2),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
            ];
            let out = assign_with(asking, 1_000, &BANDS, 0.0);
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        assert_eq!(run(0.15), (PlayKind::Raid, PlayKind::Cut));
        assert_eq!(run(0.25), (PlayKind::Raid, PlayKind::Raid));
        // Two guards of the lead the same way.
        let guards = |score: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![on(PlayKind::GuardLead, 0.6, 0)],
                    current: None,
                    commit: Commit::Free,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        on(PlayKind::GuardLead, score, 1),
                        c(PlayKind::HoldExit, Rank::Fight, 0.3, None, 2),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
            ];
            let out = assign_with(asking, 1_000, &BANDS, 0.0);
            out.iter().find(|d| d.place == 2).unwrap().assignment.kind
        };
        assert_eq!(guards(0.12), PlayKind::HoldExit);
        assert_eq!(guards(0.5), PlayKind::GuardLead);
    }

    #[test]
    fn a_team_behind_attacks_the_enemy_container_under_the_floor() {
        // 7298 600.9 s, bot 12 at 0-5: LateDenial 0.102 lost to Roam 1.0;
        // most attacks score under 0.10.
        for attack in [PlayKind::Raid, PlayKind::Sneak, PlayKind::LateDenial] {
            let all_at = |score| {
                vec![
                    on(attack, score, 0),
                    c(PlayKind::Crossfire, Rank::Fight, 0.85, None, 1),
                    c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
                ]
            };
            let all = || all_at(0.07);
            assert_eq!(one_at(&BANDS, all(), None, -2.0).0, attack, "{attack:?}");
            // Level or ahead the floor stands (PR 123's anti-churn).
            assert_eq!(one_at(&BANDS, all(), None, 0.0).0, PlayKind::Crossfire);
            assert_eq!(one_at(&BANDS, all(), None, 1.0).0, PlayKind::Crossfire);
            // Behind, one under 0.06 is no attack (0x6da44bbb: 47 raids
            // at 0.00-0.16, none stole).
            assert_eq!(one_at(&BANDS, all_at(0.03), None, -2.0).0, PlayKind::Crossfire);
        }
        // Other objectives keep the floor behind too: a hold (an ambush, a
        // guard) gains a team behind nothing.
        let ambush = vec![
            c(PlayKind::Ambush, Rank::Objective, 0.03, Some(4), 4),
            c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
        ];
        assert_eq!(one_at(&BANDS, ambush, None, -2.0).0, PlayKind::Roam);
    }

    #[test]
    fn a_team_behind_sends_a_second_attacker() {
        let run = |gap: f32| {
            let asking = vec![
                Asking {
                    place: 1,
                    candidates: vec![
                        on(PlayKind::Raid, 0.4, 0),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 1),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
                Asking {
                    place: 2,
                    candidates: vec![
                        on(PlayKind::Raid, 0.07, 0x100),
                        c(PlayKind::Cut, Rank::Fight, 0.3, None, 2),
                    ],
                    current: None,
                    commit: Commit::Free,
                },
            ];
            let out = assign_with(asking, 1_000, &BANDS, gap);
            let of = |place| out.iter().find(|d| d.place == place).unwrap().assignment.kind;
            (of(1), of(2))
        };
        assert_eq!(run(-1.0), (PlayKind::Raid, PlayKind::Raid));
        assert_eq!(run(0.0), (PlayKind::Raid, PlayKind::Cut));
    }

    #[test]
    fn a_floor_of_zero_is_the_old_lexicographic_order() {
        let off = Bands {
            floor: 0.0,
            second: 0.0,
            ..BANDS
        };
        let all = vec![
            on(PlayKind::Raid, 0.01, 0),
            c(PlayKind::Cut, Rank::Fight, 0.9, None, 1),
            c(PlayKind::Roam, Rank::Roam, 1.0, None, 2),
        ];
        assert_eq!(one(&off, all, None).0, PlayKind::Raid);
    }

    // --- PR C item 20: the gang-up cap ---

    fn aimed(kind: PlayKind, rank: Rank, enemy: Place, score: f32) -> Candidate {
        Candidate { kind, target: TargetRef::Place(enemy), rank, score: Score::new(score), why: Explain::default(), slot: None }
    }

    fn running(kind: PlayKind, enemy: Place) -> Assignment {
        Assignment { kind, target: TargetRef::Place(enemy), slot: None, score: 0.5, since: 100, reason: "the best play" }
    }

    fn rule() -> GangRule {
        GangRule { free: 1, step: 0.5, floor: 0.25 }
    }

    fn capped(asking: Vec<Asking>, partners: &[(Place, Place)], tally: &GangTally) -> Vec<Decision> {
        let gang = GangUp { rule: rule(), partners, focus: &[], tally };
        assign_given_up(asking, 1_000, &Bands::default(), Some(0.0), &[], &[], Pass { gang: Some(&gang), held_in_pass: false })
    }

    #[test]
    fn trailing_gang_up_raises_free_allowance_on_focus_enemy_without_roam_demotion() {
        let tally = GangTally::default();
        let focus = [10];
        let gang = GangUp { rule: rule(), partners: &[], focus: &focus, tally: &tally };

        // Level/ahead (gap = 0.0): focus enemy 10 still caps the 3rd bot (redirects to enemy 11).
        let level_out = assign_given_up(
            three_on_a_top(),
            1_000,
            &Bands::default(),
            Some(0.0),
            &[],
            &[],
            Pass { gang: Some(&gang), held_in_pass: false },
        );
        assert_eq!(targets(&level_out)[2], (3, TargetRef::Place(11)), "level team keeps normal gang_up cap");

        // Trailing (gap = -2.0): focus enemy 10 gets free + 1 = 2, so all 3 bots collapse on enemy 10
        // without demoting the 3rd bot to Rank::Roam (even over a 0.85 Roam alternative).
        let mut asking = three_on_a_top();
        asking[2].candidates.push(Candidate {
            kind: PlayKind::Roam,
            target: TargetRef::None,
            rank: Rank::Roam,
            score: Score::new(0.85),
            why: Explain::default(),
            slot: None,
        });
        let trailing_out = assign_given_up(
            asking,
            1_000,
            &Bands::default(),
            Some(-2.0),
            &[],
            &[],
            Pass { gang: Some(&gang), held_in_pass: false },
        );
        assert_eq!(
            targets(&trailing_out),
            vec![(1, TargetRef::Place(10)), (2, TargetRef::Place(10)), (3, TargetRef::Place(10))],
            "trailing team allows 3rd bot on kills>=2 held-line / top focus enemy"
        );

        // A 4th bot on enemy 10 is still capped past free + 1 = 2.
        let mut four = three_on_a_top();
        four.push(Asking {
            place: 4,
            candidates: vec![aimed(PlayKind::Flank, Rank::Fight, 10, 0.9), aimed(PlayKind::Flank, Rank::Fight, 11, 0.6)],
            current: None,
            commit: Commit::Free,
        });
        let four_out = assign_given_up(
            four,
            1_000,
            &Bands::default(),
            Some(-2.0),
            &[],
            &[],
            Pass { gang: Some(&gang), held_in_pass: false },
        );
        assert_eq!(targets(&four_out)[3], (4, TargetRef::Place(11)), "4th bot still redirects");
    }

    /// Three bots that each prefer enemy 10 (0.9) to enemy 11 (0.6), as a PairUp, Intercept and Flank.
    fn three_on_a_top() -> Vec<Asking<'static>> {
        [PlayKind::PairUp, PlayKind::Intercept, PlayKind::Flank]
            .into_iter()
            .enumerate()
            .map(|(i, kind)| Asking {
                place: i + 1,
                candidates: vec![aimed(kind, Rank::Fight, 10, 0.9), aimed(kind, Rank::Fight, 11, 0.6)],
                current: None,
                commit: Commit::Free,
            })
            .collect()
    }

    fn targets(out: &[Decision]) -> Vec<(Place, TargetRef)> {
        let mut v: Vec<_> = out.iter().map(|d| (d.place, d.assignment.target)).collect();
        v.sort_by_key(|&(p, _)| p);
        v
    }

    #[test]
    fn the_third_bot_aimed_at_one_enemy_takes_its_next_best_and_off_is_today() {
        let tally = GangTally::default();
        let out = capped(three_on_a_top(), &[], &tally);
        assert_eq!(
            targets(&out),
            vec![(1, TargetRef::Place(10)), (2, TargetRef::Place(10)), (3, TargetRef::Place(11))],
            "one mate is free, the third is scored 0.9 x 0.5 under 0.6"
        );
        let flank = GANG_KINDS.iter().position(|&k| k == PlayKind::Flank).unwrap();
        assert_eq!(tally.penalised[flank].load(Relaxed), 1);
        assert_eq!(tally.redirected[flank].load(Relaxed), 1);
        let pair_up = GANG_KINDS.iter().position(|&k| k == PlayKind::PairUp).unwrap();
        assert_eq!(tally.chosen_on[pair_up].each_ref().map(|c| c.load(Relaxed)), [1, 0, 0, 0]);
        // Passes, enemies aimed at and enemies with 3+ at the end of the pass: 2 enemies, none with 3.
        assert_eq!([&tally.passes, &tally.enemies_aimed, &tally.enemies_3plus].map(|c| c.load(Relaxed)), [1, 2, 0]);
        let today = assign_given_up(three_on_a_top(), 1_000, &Bands::default(), Some(0.0), &[], &[], Pass::default());
        assert!(targets(&today).iter().all(|&(_, t)| t == TargetRef::Place(10)), "without the cap all three go");
    }

    #[test]
    fn the_trade_partner_is_free_and_other_targets_are_not_counted() {
        // Bot 3's partner is bot 2: only bot 1 counts, which is free.
        let out = capped(three_on_a_top(), &[(3, 2)], &GangTally::default());
        assert_eq!(targets(&out)[2], (3, TargetRef::Place(10)));
        // A Collect on a battery and a Crossfire on an exit are no play aimed at an enemy: bot 3 is not capped.
        let asking = vec![
            Asking { place: 1, candidates: vec![aimed(PlayKind::PairUp, Rank::Fight, 10, 0.9)], current: None, commit: Commit::Free },
            Asking {
                place: 2,
                candidates: vec![Candidate { kind: PlayKind::Crossfire, target: TargetRef::Exit(0), rank: Rank::Fight, score: Score::new(0.8), why: Explain::default(), slot: None }],
                current: None,
                commit: Commit::Free,
            },
            Asking {
                place: 3,
                candidates: vec![aimed(PlayKind::Flank, Rank::Fight, 10, 0.5), aimed(PlayKind::Flank, Rank::Fight, 11, 0.4)],
                current: None,
                commit: Commit::Free,
            },
        ];
        let out = capped(asking, &[], &GangTally::default());
        assert_eq!(targets(&out)[2], (3, TargetRef::Place(10)));
    }

    #[test]
    fn the_cap_keeps_a_candidate_in_its_band_and_a_running_play_and_the_order_of_the_pass() {
        // Bots 1 and 2 keep their plays on enemy 10; bot 3, served first (its best score is the highest), sees them.
        let (a, b) = (running(PlayKind::PairUp, 10), running(PlayKind::Crossfire, 10));
        let asking = vec![
            Asking {
                place: 3,
                candidates: vec![aimed(PlayKind::Flank, Rank::Fight, 10, 0.95), aimed(PlayKind::Flank, Rank::Fight, 11, 0.7)],
                current: None,
                commit: Commit::Free,
            },
            Asking { place: 1, candidates: vec![aimed(PlayKind::PairUp, Rank::Fight, 10, 0.9)], current: Some(&a), commit: Commit::Free },
            Asking { place: 2, candidates: vec![aimed(PlayKind::Crossfire, Rank::Fight, 10, 0.9)], current: Some(&b), commit: Commit::Free },
        ];
        let out = capped(asking, &[], &GangTally::default());
        assert_eq!(targets(&out)[2], (3, TargetRef::Place(11)));
        assert!(out.iter().filter(|d| d.place != 3).all(|d| !d.changed), "a running play is not dropped for the cap");
        // With nothing else the capped candidate is still taken (a floor, no veto).
        let lone = vec![
            Asking { place: 1, candidates: vec![aimed(PlayKind::PairUp, Rank::Fight, 10, 0.9)], current: None, commit: Commit::Free },
            Asking { place: 2, candidates: vec![aimed(PlayKind::Flank, Rank::Fight, 10, 0.9)], current: None, commit: Commit::Free },
            Asking { place: 3, candidates: vec![aimed(PlayKind::Intercept, Rank::Fight, 10, 0.9)], current: None, commit: Commit::Free },
        ];
        let out = capped(lone, &[], &GangTally::default());
        assert!(targets(&out).iter().all(|&(_, t)| t == TargetRef::Place(10)), "no other candidate: the third still goes");
    }

    #[test]
    fn a_play_past_the_free_mates_competes_in_the_roam_band_by_its_scored_down_score() {
        // Bots 1 and 2 are aimed at enemy 10 (kept plays); bot 3 has a PairUp on him at 0.9 and a Roam at `roam`.
        let (a, b) = (running(PlayKind::PairUp, 10), running(PlayKind::Intercept, 10));
        let kind_of = |roam: f32| {
            let asking = vec![
                Asking { place: 1, candidates: vec![aimed(PlayKind::PairUp, Rank::Fight, 10, 0.9)], current: Some(&a), commit: Commit::Free },
                Asking { place: 2, candidates: vec![aimed(PlayKind::Intercept, Rank::Fight, 10, 0.9)], current: Some(&b), commit: Commit::Free },
                Asking {
                    place: 3,
                    candidates: vec![
                        aimed(PlayKind::Flank, Rank::Fight, 10, 0.9),
                        Candidate { kind: PlayKind::Roam, target: TargetRef::None, rank: Rank::Roam, score: Score::new(roam), why: Explain::default(), slot: None },
                    ],
                    current: None,
                    commit: Commit::Free,
                },
            ];
            let out = capped(asking, &[], &GangTally::default());
            out.iter().find(|d| d.place == 3).unwrap().assignment.kind
        };
        // 0.9 x 0.5 = 0.45: a roam of 0.6 beats it across the band, a roam of 0.3 does not.
        assert_eq!(kind_of(0.6), PlayKind::Roam);
        assert_eq!(kind_of(0.3), PlayKind::Flank);
    }

    #[test]
    fn alarm_intercept_is_not_demoted_by_gang_cap_and_interrupts_held_play() {
        // Bots 1 and 2 are already aimed at thief 10 (a Trade and an Intercept, exceeding free = 1).
        // Bot 3 holds a Collect (Commit::Held) and gets a Rank::Alarm Intercept on thief 10:
        // Rank::Alarm must not be demoted to Rank::Roam, so bot 3 interrupts its held play.
        let trade = running(PlayKind::Trade, 10);
        let intercept = running(PlayKind::Intercept, 10);
        let held_collect = Assignment {
            kind: PlayKind::Collect,
            target: TargetRef::Battery(0),
            slot: None,
            score: 0.7,
            since: 100,
            reason: "the best play",
        };
        let asking = vec![
            Asking {
                place: 1,
                candidates: vec![aimed(PlayKind::Trade, Rank::Fight, 10, 0.9)],
                current: Some(&trade),
                commit: Commit::Free,
            },
            Asking {
                place: 2,
                candidates: vec![aimed(PlayKind::Intercept, Rank::Alarm, 10, 0.9)],
                current: Some(&intercept),
                commit: Commit::Free,
            },
            Asking {
                place: 3,
                candidates: vec![
                    Candidate {
                        kind: PlayKind::Collect,
                        target: TargetRef::Battery(0),
                        rank: Rank::Objective,
                        score: Score::new(0.7),
                        why: Explain::default(),
                        slot: None,
                    },
                    aimed(PlayKind::Intercept, Rank::Alarm, 10, 0.8),
                    Candidate {
                        kind: PlayKind::Roam,
                        target: TargetRef::None,
                        rank: Rank::Roam,
                        score: Score::new(0.6),
                        why: Explain::default(),
                        slot: None,
                    },
                ],
                current: Some(&held_collect),
                commit: Commit::Held,
            },
        ];
        let out = capped(asking, &[], &GangTally::default());
        let Decision { assignment: assigned, changed, .. } = out.iter().find(|d| d.place == 3).unwrap();
        assert_eq!(assigned.kind, PlayKind::Intercept);
        assert_eq!(assigned.target, TargetRef::Place(10));
        assert!(*changed);
        assert_eq!(assigned.reason, INTERRUPT_REASON);
    }

    #[test]
    fn the_gang_factor_never_goes_under_its_floor() {
        let rule = rule();
        assert_eq!([gang_factor(&rule, 0), gang_factor(&rule, 1)], [1.0, 1.0]);
        assert_eq!(gang_factor(&rule, 2), 0.5);
        assert_eq!(gang_factor(&rule, 9), 0.25);
    }

    /// [fix-team 4] The comeback's confidence: attacks while not outnumbered.
    #[test]
    fn a_team_attacks_only_while_it_is_not_outnumbered() {
        use crate::v026g::bots::tuning::{AttackGate, Comeback};
        let rule = Comeback::default();
        assert_eq!(rule.gate(1.0), AttackGate::Open);
        assert_eq!(rule.gate(0.8), AttackGate::NoStart, "outnumbered: none started, a running one goes on");
        assert_eq!(rule.gate(0.5), AttackGate::NoStart, "above 0.45 drop_confidence: a running attack keeps going");
        assert_eq!(rule.gate(0.4), AttackGate::Drop, "decimated: let go");
        assert!(rule.check().is_ok() && Comeback { drop_confidence: 1.5, ..rule }.check().is_err());
    }

    /// [fix-team 4] The confidence is local to the attack: the raiders and the mates by them against the enemies known at the
    /// container or on the way; enemies elsewhere do not count; kills and losses there fade.
    #[test]
    fn an_attacks_confidence_is_its_own_group_against_the_known_enemies_there() {
        use crate::v026g::bots::tuning::Comeback;
        let rule = Comeback::default();
        let v = |x: f32, z: f32| Vec3::new(x, 0.0, z);
        let target = v(100.0, 0.0);
        // Bot 1 at 0, mate 2 raiding the same container at 10, mate 3 by 2, mate 4 far behind.
        let mates = [(1, v(0.0, 0.0)), (2, v(10.0, 0.0)), (3, v(12.0, 5.0)), (4, v(-80.0, 0.0))];
        let raiders = [(2, v(10.0, 0.0), target)];
        let base = AttackPicture { mates: &mates, raiders: &raiders, enemies: &[], kills: &[], losses: &[], now: 60_000 };
        assert_eq!(local_confidence(&base, 1, v(0.0, 0.0), target, &rule), 3.0, "three on the attack, none known there");
        // Four known enemies: two at the container, one on the way, one far off the way (not counted).
        let enemies = [v(98.0, 2.0), v(105.0, 0.0), v(50.0, 20.0), v(50.0, 90.0)];
        let p = AttackPicture { enemies: &enemies, ..base };
        assert_eq!(local_confidence(&p, 1, v(0.0, 0.0), target, &rule), 1.0);
        // A loss at the container just now tips it under 1; the same loss a minute old barely counts.
        let fresh = [(v(99.0, 0.0), 60_000)];
        let p2 = AttackPicture { losses: &fresh, ..p };
        assert!((local_confidence(&p2, 1, v(0.0, 0.0), target, &rule) - 0.75).abs() < 1e-5);
        let old = [(v(99.0, 0.0), 0)];
        let p3 = AttackPicture { losses: &old, ..p };
        assert!(local_confidence(&p3, 1, v(0.0, 0.0), target, &rule) > 0.98);
        // A kill there counts for us.
        let kills = [(v(101.0, 0.0), 60_000)];
        let p4 = AttackPicture { kills: &kills, ..p };
        assert!((local_confidence(&p4, 1, v(0.0, 0.0), target, &rule) - 4.0 / 3.0).abs() < 1e-5);
    }

    /// [fix-team 2] A held play is kept against a far better play of its band and against a higher band that is no alarm;
    /// a survival play or an alarm takes it, suspending it; once the interrupter is over, it is taken back over a better
    /// play, unless it is no longer a candidate.
    #[test]
    fn a_held_play_is_kept_but_for_a_named_interrupter_and_resumed_after_it() {
        let held = Assignment {
            kind: PlayKind::CoverHuman,
            target: TargetRef::Battery(1),
            slot: None,
            score: 0.6,
            since: 100,
            reason: "the best play",
        };
        let ask = |commit: Commit, current: Option<&Assignment>, candidates: Vec<Candidate>| {
            assign(vec![Asking { place: 0, candidates, current, commit }], 2_000)
        };
        let cover = || c(PlayKind::CoverHuman, Rank::Fight, 0.6, None, 1);
        // A higher band (a Collect in the objective band) and a better play of its band: kept while held.
        for other in [c(PlayKind::Collect, Rank::Objective, 0.3, None, 2), c(PlayKind::PairUp, Rank::Fight, 0.95, None, 3)] {
            let out = ask(Commit::Held, Some(&held), vec![cover(), other.clone()]);
            assert!(!out[0].changed && out[0].assignment.kind == PlayKind::CoverHuman && out[0].assignment.since == 100, "{other:?}: {out:?}");
            let free = ask(Commit::Free, Some(&held), vec![cover(), other.clone()]);
            assert!(free[0].changed && free[0].assignment.kind == other.kind, "not held: taken ({other:?})");
        }
        // An alarm and a survival play take it, suspending it.
        for other in [c(PlayKind::Trade, Rank::Alarm, 0.2, None, 4), c(PlayKind::Heal, Rank::Fight, 0.9, None, 5)] {
            let out = ask(Commit::Held, Some(&held), vec![cover(), other.clone()]);
            assert!(out[0].changed && out[0].assignment.kind == other.kind && out[0].assignment.reason == INTERRUPT_REASON, "{other:?}: {out:?}");
        }
        let resumes = Commit::Resumes { kind: PlayKind::CoverHuman, target: TargetRef::Battery(1) };
        let trade = Assignment { kind: PlayKind::Trade, target: TargetRef::Battery(4), reason: INTERRUPT_REASON, ..held.clone() };
        // The interrupter still kept: it runs on, the held play still suspended.
        let out = ask(resumes, Some(&trade), vec![c(PlayKind::Trade, Rank::Alarm, 0.2, None, 4), cover()]);
        assert!(!out[0].changed && out[0].assignment.kind == PlayKind::Trade && out[0].assignment.reason == INTERRUPT_REASON);
        // The interrupter over (its play ended): the held play back, over a better one of a higher band.
        let out = ask(resumes, None, vec![c(PlayKind::Collect, Rank::Objective, 0.9, None, 2), cover()]);
        assert!(out[0].changed && out[0].assignment.kind == PlayKind::CoverHuman && out[0].assignment.reason == RESUME_REASON, "{out:?}");
        // ... but another interrupter first, the held play still suspended.
        let out = ask(resumes, None, vec![c(PlayKind::Escort, Rank::Alarm, 0.4, None, 6), cover()]);
        assert!(out[0].assignment.kind == PlayKind::Escort && out[0].assignment.reason == INTERRUPT_REASON, "{out:?}");
        // No longer a candidate: the best play.
        let out = ask(resumes, None, vec![c(PlayKind::Collect, Rank::Objective, 0.9, None, 2)]);
        assert!(out[0].assignment.kind == PlayKind::Collect && out[0].assignment.reason == "the best play", "{out:?}");
    }

    #[test]
    fn the_held_plays_are_the_commitments_the_team_counts_on() {
        let slot = |kind| Some(SlotKey { kind, key: 0 });
        let held_kind = |kind, target| super::held_kind(kind, target, slot(kind));
        assert!(held_kind(PlayKind::Raid, TargetRef::Container(0)));
        assert!(held_kind(PlayKind::Flank, TargetRef::ThreatSpot(3)));
        assert!(!held_kind(PlayKind::Flank, TargetRef::Place(3)), "a flank of its own is no job role");
        assert!(held_kind(PlayKind::Collect, TargetRef::Battery(0)), "real battery fetch/carry is held");
        assert!(
            !held_kind(PlayKind::Collect, TargetRef::Spawner(0)),
            "speculative spawner check does not lock bots out of Push/Breach/Flank"
        );
        assert!(
            !held_kind(PlayKind::Collect, TargetRef::Point(mapdata::Vec3::new(10.0, 0.0, 10.0))),
            "speculative look-spot walk is not held"
        );
        assert!(!held_kind(PlayKind::Roam, TargetRef::Battery(0)));
        assert!(!held_kind(PlayKind::Trade, TargetRef::Place(2)), "an alarm is not held: it is kept by its band");
        let artefact = TargetRef::Point(mapdata::Vec3::new(10.0, 0.0, 10.0));
        assert!(held_kind(PlayKind::Grab, artefact), "the bot its team sends for the artefact");
        assert!(!super::held_kind(PlayKind::Grab, artefact, None), "a player alone goes for himself");
    }

    /// [fix-team 3] A fight goes only to a bot that can take the fight-band cover: none on an objective or an alarm, none held.
    #[test]
    fn a_mates_fight_goes_only_to_a_bot_free_to_support_it() {
        let play = |kind, target| Assignment { kind, target, slot: None, score: 0.5, since: 1_000, reason: "the best play" };
        let now = 5_000;
        assert!(may_support(None, true, now));
        assert!(may_support(Some((&play(PlayKind::Roam, TargetRef::Battery(0)), Rank::Roam)), true, now));
        assert!(!may_support(Some((&play(PlayKind::Collect, TargetRef::Battery(0)), Rank::Objective)), false, now));
        // Held in the fight band: a CoverHuman, a job's flank.
        for (kind, target) in [(PlayKind::CoverHuman, TargetRef::Place(3)), (PlayKind::Flank, TargetRef::ThreatSpot(2))] {
            assert!(!may_support(Some((&play(kind, target), Rank::Fight)), true, now), "{kind:?} held");
            assert!(may_support(Some((&play(kind, target), Rank::Fight)), false, now), "{kind:?} not held with the hold off");
        }
        assert!(may_support(Some((&play(PlayKind::Flank, TargetRef::Place(3)), Rank::Fight)), true, now), "a flank of its own is not held");
        // A CoverHuman past its hold may support.
        let late = 1_000 + COVER_HUMAN_HOLD_MS;
        assert!(may_support(Some((&play(PlayKind::CoverHuman, TargetRef::Place(3)), Rank::Fight)), true, late));
    }

    /// [review of #2177] A CoverHuman is held for its first COVER_HUMAN_HOLD_MS only; the other held plays to their end.
    #[test]
    fn a_cover_human_is_held_only_for_its_first_seconds() {
        let play = |kind, target| Assignment { kind, target, slot: None, score: 0.5, since: 1_000, reason: "test" };
        let cover = play(PlayKind::CoverHuman, TargetRef::Place(3));
        assert!(held(&cover, 1_000 + COVER_HUMAN_HOLD_MS - 1) && !held(&cover, 1_000 + COVER_HUMAN_HOLD_MS));
        assert!(held(&play(PlayKind::Raid, TargetRef::Container(0)), 1_000 + 10 * COVER_HUMAN_HOLD_MS));
        assert!(!held(&play(PlayKind::Roam, TargetRef::Battery(0)), 1_001));
    }

    #[test]
    fn active_retreat_is_not_evicted_by_higher_band_or_resumes() {
        let ask = |commit: Commit, current: Option<&Assignment>, candidates: Vec<Candidate>| {
            assign(vec![Asking { place: 0, candidates, current, commit }], 2_000)
        };
        let retreat_cur = Assignment {
            kind: PlayKind::Retreat,
            target: TargetRef::None,
            slot: None,
            score: 0.85,
            since: 500,
            reason: INTERRUPT_REASON,
        };
        let retreat_cand = || Candidate {
            kind: PlayKind::Retreat,
            target: TargetRef::None,
            rank: Rank::Fight,
            score: Score::new(0.85),
            why: Explain::default(),
            slot: None,
        };
        let trade_obj = c(PlayKind::Trade, Rank::Objective, 0.9, None, 10);
        let escort_alarm = c(PlayKind::Escort, Rank::Alarm, 0.9, None, 11);
        let collect_held = c(PlayKind::Collect, Rank::Alarm, 0.7, None, 0);

        // Running `Retreat` (`Rank::Fight`) must NOT be evicted by `Objective` candidates (`Commit::Free`),
        // while urgent `Rank::Alarm` plays (`Escort`/`Deliver`/`Intercept`) still take precedence.
        let out_obj = ask(Commit::Free, Some(&retreat_cur), vec![retreat_cand(), trade_obj.clone()]);
        assert!(
            !out_obj[0].changed && out_obj[0].assignment.kind == PlayKind::Retreat,
            "active Retreat evicted by Objective: {out_obj:?}"
        );
        let out_alarm = ask(Commit::Free, Some(&retreat_cur), vec![retreat_cand(), escort_alarm.clone()]);
        assert!(
            out_alarm[0].changed && out_alarm[0].assignment.kind == PlayKind::Escort,
            "urgent Alarm play should take precedence over Retreat: {out_alarm:?}"
        );

        // Running `Retreat` with `Commit::Resumes` must NOT bounce back to the suspended `Objective` play.
        let resumes_obj = Commit::Resumes { kind: PlayKind::Trade, target: trade_obj.target };
        let out = ask(resumes_obj, Some(&retreat_cur), vec![retreat_cand(), trade_obj.clone()]);
        assert!(
            !out[0].changed && out[0].assignment.kind == PlayKind::Retreat,
            "active Retreat must stay over Commit::Resumes: {out:?}"
        );

        // Once `Retreat` exits candidates, the suspended `Collect` resumes normally.
        let resumes = Commit::Resumes { kind: PlayKind::Collect, target: TargetRef::Battery(0) };
        let out = ask(resumes, None, vec![collect_held, trade_obj]);
        assert!(
            out[0].changed && out[0].assignment.kind == PlayKind::Collect && out[0].assignment.reason == RESUME_REASON,
            "{out:?}"
        );

        // A higher-band `Heal` (`survival`) can still replace an active `Retreat`.
        let heal = c(PlayKind::Heal, Rank::Alarm, 0.95, None, 99);
        let out = ask(Commit::Free, Some(&retreat_cur), vec![retreat_cand(), heal]);
        assert!(out[0].changed && out[0].assignment.kind == PlayKind::Heal);
    }
}
