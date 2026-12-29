//! The spots themselves ([`ThreatSpots`]): made and fed by the team's deaths and what it senses, held while strong enough,
//! cleared by a look, decaying; and what a held one covers, his lanes over the map's regions ([`Covered`]).

use mapdata::Vec3;

use super::super::geom::angle_xz;
use super::super::know::noticing;
use super::super::tactics::Tactics;
use super::super::view::{Place, eye_height};
#[cfg(test)]
use super::counts::look_tally;
use super::counts::{Count, count};
use super::jobs::{HeldLine, JobEnd};

/// A death adds to a spot within this of it, m.
pub(crate) const MERGE_M: f32 = 8.0;
/// A killer sensed this long before the death gives the spot, ms.
pub(crate) const SENSED_MS: u32 = 5_000;
/// A spot's strength falls this much a second: one death is forgotten in
/// two minutes (Valve).
const DECAY_PER_S: f32 = 1.0 / 120.0;
/// Strength at which a spot is held, and with its shooter sensed on it in
/// the last [`SEEN_MS`], the least that holds it.
const HELD_STRENGTH: f32 = 1.5;
const HELD_SEEN_STRENGTH: f32 = 0.8;
/// The shooter counts as on the spot within this of it, m, for this long
/// after he was sensed there, ms.
const SEEN_ON_M: f32 = 8.0;
pub(crate) const SEEN_MS: u32 = 15_000;
/// His death takes this share of the strength (he usually comes back).
const SHOOTER_DIED_KEEPS: f32 = 0.5;
/// The reach of a spot: at least this, or the longest kill from it and this
/// more, m.
const REACH_FLOOR_M: f32 = 40.0;
pub(crate) const REACH_PLUS_M: f32 = 15.0;
/// A spot is cleared when a bot of the team has a line to it within this,
/// m, for [`CLEAR_MS`], and senses no enemy within [`SEEN_ON_M`] of it.
const CLEAR_LINE_M: f32 = 40.0;
pub(crate) const CLEAR_MS: u32 = 3_000;
/// Teammates asked whether they see a spot empty, at most.
const WATCHERS_ASKED: usize = 3;
/// What a spot covers is the wedge of this many degrees either side of the
/// bearing of each of its victims, and what he sees there: the lanes he
/// killed in (44 of the 51 entries after the owner's first kill from a hold
/// on Vostok Radar Station came in a lane he had already killed in,
/// `campers.md` Q2). The first version kept out all he saw within reach, and
/// searched round it at every replan: floors expanded +8 to +20 % and 4.5 to
/// 8.6 % fewer kills in the stand-in camper smoke (seeds 1-4, off against on).
pub(crate) const LANE_DEG: f32 = 20.0;

/// Ground this near the spot is in every lane, m.
const LANE_CLOSE_M: f32 = 3.0;
/// An enemy sensed this recently counts as there now, ms.
pub(crate) const NOW_MS: u32 = 1_000;
/// Rays cast at the regions of a newly held spot in one tick.
const RAYS_PER_TICK: usize = 64;
/// Spots gone lately, kept for a job's end reason: more than go in a tick.
const GONE_KEPT: usize = 64;
/// Height of the point a ray aims at in a region's middle, m (a chest).
const TARGET_HEIGHT_M: f32 = 1.0;
/// Bearings of a spot's victims kept.
const BEARINGS_KEPT: usize = 16;
/// A spot is dropped under this strength.
const GONE_STRENGTH: f32 = 0.05;
/// Post-detonation safety lead after a frag's exact `blast_at` before teammates swing (`flushed_from`), ms.
pub(crate) const FLUSH_SAFETY_MS: u32 = 150;
/// Duration after a frag's exact `blast_at` during which the flushed/displaced window stays open (`flushed_until`), ms.
pub(crate) const FLUSH_POST_BLAST_MS: u32 = 3_200;
/// Vertical floor separation at which a freshly sensed shooter has left his previous held spot, m.
pub(crate) const RELOCATE_DY_M: f32 = 2.5;
/// Strength cap applied to a ghost kill spot once its shooter is freshly sensed alive away from it:
/// strictly below [`HELD_STRENGTH`] so teammates immediately stop detouring/flanking the empty room,
/// yet at or above [`HELD_SEEN_STRENGTH`] so returning (or `follows_m` re-anchoring) can hold it again.
const RELOCATED_STRENGTH: f32 = 1.2;
/// A kill spot with zero new kills or on-spot sightings for this long enters accelerated quiet
/// decay in [`ThreatSpots::tick`], ms.
pub(super) const QUIET_DECAY_AFTER_MS: u32 = 25_000;
/// Shorter quiet decay threshold once a teammate has looked at the spot and seen it empty (even
/// briefly, without holding sight for the full [`CLEAR_MS`]), ms.
pub(super) const LOOKED_EMPTY_DECAY_AFTER_MS: u32 = 15_000;
/// Accelerated decay multiplier applied to quiet kill spots in [`ThreatSpots::tick`].
const QUIET_DECAY_MULT: f32 = 4.0;

/// What the spots read of the map: what is seen from where, and the
/// regions' middles.
pub(crate) trait Eyes {
    /// A sight line: what a teammate sees (the clear test).
    fn sees(&self, from: Vec3, to: Vec3) -> bool;
    /// Whether a look from `eye` shows a man who stands at `feet`: a sight
    /// line to his eyes. [`FireEyes`] sees no man whom leaves hide.
    fn shows(&self, eye: Vec3, feet: Vec3) -> bool {
        self.sees(eye, feet + Vec3::new(0.0, eye_height(false, 0.0, 0.0), 0.0))
    }
    /// Whether a shooter's bullet from `from` still hurts at `to`: what his
    /// lanes cover (the casts). [`FireEyes`] answers it by the team's cover
    /// rule (#705: thin cover no longer hides a lane); any other `Eyes`, by a
    /// sight line, as before.
    fn shot_reaches(&self, from: Vec3, to: Vec3) -> bool {
        self.sees(from, to)
    }
    /// Every region and the point at its middle.
    fn region_points(&self) -> Vec<(u32, Vec3)>;
}

/// The spots' eyes with the team's cover rule (`Tuning::cover.rule()`, #705)
/// for the lane casts (`ThreatTuning::lanes_pierce`): a lane reaches through
/// what the team's bullets pierce (a crate, a car, a thin wall), as the bots'
/// own hide spots are judged (`SpotQuery::out_of_fire_of`). And with the
/// leaves, which no line meets: a man they hide is there though none sees him.
pub(crate) struct FireEyes<'a> {
    pub(crate) tactics: &'a Tactics,
    pub(crate) cover: Option<super::super::tuning::CoverRule>,
    /// `SenseTuning::leaves_s`.
    pub(crate) leaves_s: f32,
}

impl Eyes for FireEyes<'_> {
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
        self.tactics.sees(from, to)
    }

    fn shows(&self, eye: Vec3, feet: Vec3) -> bool {
        self.tactics.shows(eye, feet) && !noticing::would_hide(&self.tactics.leaves, self.leaves_s, eye, feet)
    }

    fn shot_reaches(&self, from: Vec3, to: Vec3) -> bool {
        self.tactics.shot_reaches(self.cover, from, to)
    }

    fn region_points(&self) -> Vec<(u32, Vec3)> {
        Eyes::region_points(self.tactics)
    }
}

impl Eyes for Tactics {
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
        Tactics::sees(self, from, to)
    }

    fn region_points(&self) -> Vec<(u32, Vec3)> {
        let regions = self.regions();
        (0..regions.len() as u32)
            .map(|r| (r, self.world.grid.position(regions.middle(r))))
            .collect()
    }
}

/// Whether `p` lies within [`LANE_DEG`] of one of `bearings` seen from
/// `at`.
pub(super) fn in_lane(bearings: &[f32], at: Vec3, p: Vec3) -> bool {
    // His own ground has no bearing.
    if p.distance_xz(at) < LANE_CLOSE_M {
        return true;
    }
    let bearing = angle_xz(at, p);
    bearings.iter().any(|&b| angle_between(bearing, b) <= LANE_DEG.to_radians())
}

/// The angle between two yaws, radians, 0 to pi.
fn angle_between(a: f32, b: f32) -> f32 {
    ((a - b + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs()
}

/// A spot is the shooter's area, kills within this of its centre merged,
/// and he is on it while sensed within it, m (`ThreatTuning::area`). A
/// holder works a circle about 8 m across, p90 7.9-8.0 m from his hold's
/// centre (`an-anticamper.md` §8.4, owner and 8,474 live holds: PROVEN);
/// 10 m is the hold definition those were measured with.
pub(crate) const AREA_M: f32 = 10.0;
/// A spot's lanes are cast again when its centre moved this far from where
/// they were cast from, m: at 20 m a 3 m shift turns a bearing by about 9
/// degrees, half a lane (`LANE_DEG`). GUESS.
const RECAST_MOVED_M: f32 = 3.0;
/// Spot events kept between two commander ticks, at most (the notes).
const EVENTS_KEPT: usize = 64;
/// A sensed sniper's spot follows him once he moved this far from where its lanes were cast, m (the lanes of a
/// shooter who sees as far as he does turn little with a few metres; at 10 m the first bench cast them 1,350 times a match).
const SNIPER_MOVED_M: f32 = 25.0;
/// The bearings of a sniper's spot: this many lanes round, each [`LANE_DEG`] either side: all he sees.
const SNIPER_LANES: usize = 9;
/// A remembered shooter is on his exact spot this long after he was last sensed, ms: after a kill 51 % of live snipers
/// are still on it at 10 s, 22 % at 30 s (`human25/reveal_decay.txt`, 145 live recordings of 12+ players). PROVEN.
pub(super) const AREA_EXACT_MS: u32 = 10_000;
/// ... and by this long his area has widened to [`AREA_WIDE_M`], ms (22 % still on the spot at 30 s). LIKELY.
pub(super) const AREA_WIDE_MS: u32 = 30_000;
/// The area a moved sniper holds again in, m: 85 % of the live snipers who move after a kill and hold again in the same
/// life do it within 20 m (median 3 m; `human25`). LIKELY.
pub(super) const AREA_WIDE_M: f32 = 20.0;

/// Where a remembered shooter may be now, as a distance from where the team last sensed him, m, at `age_ms` since then:
/// his exact spot for [`AREA_EXACT_MS`], then widening evenly to [`AREA_WIDE_M`] at [`AREA_WIDE_MS`], that after. Not
/// sensed since his spot was made (None): the whole area. The one value of a spot's area ([`HeldLane::area_m`]).
pub(super) fn area_m(age_ms: Option<u32>) -> f32 {
    let Some(age) = age_ms else {
        return AREA_WIDE_M;
    };
    let widening = age.saturating_sub(AREA_EXACT_MS) as f32 / (AREA_WIDE_MS - AREA_EXACT_MS) as f32;
    AREA_WIDE_M * widening.min(1.0)
}

/// How the team last sensed a sniper (`know::Source::own`): its own sight or hearing, or a teammate's word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sense {
    Seen,
    Heard,
    Told,
}

impl Sense {
    /// The team's own sense of `source`; none for the HUD or a cheat.
    pub(crate) fn of(source: super::super::know::Source) -> Option<Self> {
        use super::super::know::Source;
        match source {
            Source::Seen => Some(Self::Seen),
            Source::Heard => Some(Self::Heard),
            Source::Told { .. } => Some(Self::Told),
            Source::Hud | Source::Cheat(_) => None,
        }
    }

    /// Its index in the counters (seen, heard, told).
    fn index(self) -> usize {
        match self {
            Self::Seen => 0,
            Self::Heard => 1,
            Self::Told => 2,
        }
    }
}

/// Which held spots a consumer of [`Covered`] (the routes, K1's sprint, the lane smoke) reads: all, or (its
/// `SniperMemory` switch off) those of kills only, the sensed snipers' spots then read by the others alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeptOut {
    All,
    KillsOnly,
}

/// How a sensed sniper's spot is kept (`ThreatTuning::sniper_memory`, parsed once a call): the strength each fresh sense
/// of him fills it to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SniperLife {
    /// As #836 made it: held while he is sensed within [`SEEN_MS`] (each sense fills it to [`HELD_STRENGTH`]).
    WhileSensed,
    /// The owner's area memory: each sense fills it to [`HELD_STRENGTH`] and `memory_ms` of [`DECAY_PER_S`] more, so it
    /// is held that long after the last one; its place moves only with a fresh sense.
    Remembered { memory_ms: u32 },
}

impl SniperLife {
    fn fill(self) -> f32 {
        match self {
            Self::WhileSensed => HELD_STRENGTH,
            Self::Remembered { memory_ms } => HELD_STRENGTH + memory_ms as f32 / 1000.0 * DECAY_PER_S,
        }
    }
}

/// What a spot is: the two models (`ThreatTuning::area`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SpotModel {
    /// As it was (c3dc7241): the first kill's place; kills within
    /// [`MERGE_M`] add to the first such spot; each lane's apex is that
    /// place, its bearing taken from its own kill's place; the shooter is on
    /// it within [`SEEN_ON_M`].
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests make it now: its switch is gone"))]
    Point,
    /// The shooter's area (§8.4): kills within `m` add to the nearest such
    /// spot, its place is their middle, each lane's bearing is from there,
    /// and the shooter is on it within `m`.
    Area { m: f32 },
}

/// How the team's spots are kept, from `ThreatTuning` (parsed once a call).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpotRules {
    pub(super) model: SpotModel,
    /// Lanes cast again on a new bearing, the old cover kept meanwhile.
    pub(super) recast: bool,
    /// How a sensed sniper's spot is kept.
    pub(super) sniper: SniperLife,
    /// [A320 F7 `threat.spot_follows_m`] A kill spot whose shooter is sensed afresh farther than this from it moves to him.
    pub(super) follows_m: Option<f32>,
}

impl SpotRules {
    pub(crate) fn of(tuning: &crate::v026g::bots::tuning::ThreatTuning) -> Self {
        Self {
            model: SpotModel::Area { m: AREA_M },
            recast: true,
            sniper: match tuning.sniper_memory {
                Some(m) => SniperLife::Remembered { memory_ms: (m.memory_s.max(0.0) * 1000.0) as u32 },
                None => SniperLife::WhileSensed,
            },
            follows_m: tuning.spot_follows_m,
        }
    }

    /// Kills within this of a spot add to it, m.
    fn merge_m(self) -> f32 {
        match self.model {
            SpotModel::Point => MERGE_M,
            SpotModel::Area { m } => m,
        }
    }

    /// The distance within which the shooter is on a spot, m.
    pub(crate) fn on_m(self) -> f32 {
        match self.model {
            SpotModel::Point => SEEN_ON_M,
            SpotModel::Area { m } => m,
        }
    }

    /// Whether the spot follows its kills (its place their middle).
    fn recentres(self) -> bool {
        matches!(self.model, SpotModel::Area { .. })
    }
}

impl Default for SpotRules {
    fn default() -> Self {
        Self::of(&crate::v026g::bots::tuning::ThreatTuning::default())
    }
}

/// A kill a spot counts: where the shooter was sensed, where the victim
/// died.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Kill {
    from: Vec3,
    victim: Vec3,
    /// [A317] When.
    time: u32,
}

/// What a cast was made from: the eye's ground point, the bearings and the
/// reach.
#[derive(Clone, Debug, PartialEq)]
struct Lanes {
    from: Vec3,
    bearings: Vec<f32>,
}

/// Where a spot's lanes stand: one state, and the cover there is in each.
#[derive(Clone, Debug, PartialEq)]
enum Cast {
    /// To be cast at its next tick held; the cover of the cast before kept
    /// meanwhile (`SpotRules::recast`), if any.
    Due { kept: Option<Vec<u32>> },
    /// Rays going out, [`RAYS_PER_TICK`] a tick: the regions left, those
    /// seen so far, what the lanes are cast from, the cover kept meanwhile.
    Casting {
        todo: Vec<(u32, Vec3)>,
        seen: Vec<u32>,
        lanes: Lanes,
        kept: Option<Vec<u32>>,
    },
    /// All cast: the regions of his lanes, and what they were cast from.
    Done { cover: Vec<u32>, lanes: Lanes },
}

impl Cast {
    fn cover(&self) -> Option<&[u32]> {
        match self {
            Cast::Done { cover, .. } => Some(cover),
            Cast::Due { kept } | Cast::Casting { kept, .. } => kept.as_deref(),
        }
    }

    fn lanes(&self) -> Option<&Lanes> {
        match self {
            Cast::Done { lanes, .. } | Cast::Casting { lanes, .. } => Some(lanes),
            Cast::Due { .. } => None,
        }
    }

    /// To be cast again; the cover there is now kept when `keep`.
    fn again(&mut self, keep: bool) {
        let kept = if keep { self.cover().map(<[u32]>::to_vec) } else { None };
        *self = Cast::Due { kept };
    }
}

/// What a spot is made of: one state, and what each knows.
#[derive(Clone, Debug, PartialEq)]
enum SpotSource {
    /// Kills of the team's bots from there ([`ThreatSpots::died`]): those kept, and when the team last sensed the
    /// shooter on it since his last death (none: he died since).
    Kills { kills: Vec<Kill>, seen: Option<u32> },
    /// A sniper the team sensed ([`ThreatSpots::sniper_sensed`]), no kill behind it: lanes all round him; how and when
    /// the team last sensed him (his death lets the spot go, so there always is a last time).
    Sensed { how: Sense, last: u32 },
}

/// One place a shooter killed from, or a sniper was sensed at.
#[derive(Clone, Debug)]
pub(crate) struct Spot {
    /// The team's number for it, for the notes and the job's slots.
    pub(super) id: u32,
    /// Its centre ([`SpotModel::Area`]) or its first kill's place; a sensed sniper's: where he was last sensed.
    pub(super) at: Vec3,
    strength: f32,
    stamp: u32,
    /// Match ms of the latest kill or on-spot sensing of this spot's shooter.
    last_activity: u32,
    /// Match ms when a teammate last looked at this spot and saw it empty (even briefly).
    looked_empty_at: Option<u32>,
    /// Match ms when the post-detonation swing window opens (`blast_at + FLUSH_SAFETY_MS`).
    flushed_from: u32,
    /// Match ms until which a teammate's frag aimed at this spot is expected to flush/displace its shooter.
    flushed_until: u32,
    shooter: Place,
    reach_m: f32,
    empty_since: Option<u32>,
    cast: Cast,
    /// Held at the last commander tick (the Held note is a change of it).
    held_then: bool,
    source: SpotSource,
}

impl Spot {
    fn strength_at(&self, now: u32) -> f32 {
        let s = now.saturating_sub(self.stamp) as f32 / 1000.0;
        (self.strength - s * DECAY_PER_S).max(0.0)
    }

    /// Whether the spot is held at `now`.
    fn held(&self, now: u32) -> bool {
        let strength = self.strength_at(now);
        strength >= HELD_STRENGTH
            || (strength >= HELD_SEEN_STRENGTH
                && self.sensed().is_some_and(|t| now.saturating_sub(t) <= SEEN_MS))
    }

    /// When the team last sensed its shooter here (seen, heard or told), if since it was made and since his death.
    pub(super) fn sensed(&self) -> Option<u32> {
        match self.source {
            SpotSource::Kills { seen, .. } => seen,
            SpotSource::Sensed { last, .. } => Some(last),
        }
    }

    /// A sensed sniper's spot ([`SpotSource::Sensed`]): the jobs and the plays that read the held lines do not see it.
    pub(super) fn is_sensed(&self) -> bool {
        matches!(self.source, SpotSource::Sensed { .. })
    }

    /// [A317] Its latest kept kills, newest first (a sensed sniper's: none): when, and [A308] where the shooter was sensed.
    fn latest_kills(&self) -> [Option<LaneKill>; 3] {
        let mut out = [None; 3];
        if let SpotSource::Kills { kills, .. } = &self.source {
            let mut latest: Vec<LaneKill> = kills.iter().map(|k| LaneKill { time: k.time, from: k.from }).collect();
            latest.sort_unstable_by_key(|k| std::cmp::Reverse(k.time));
            for (slot, k) in out.iter_mut().zip(latest) {
                *slot = Some(k);
            }
        }
        out
    }

    /// The kills it counts (a sensed sniper's: none).
    pub(super) fn kill_count(&self) -> usize {
        match &self.source {
            SpotSource::Kills { kills, .. } => kills.len(),
            SpotSource::Sensed { .. } => 0,
        }
    }

    fn kills(&self) -> &[Kill] {
        match &self.source {
            SpotSource::Kills { kills, .. } => kills,
            SpotSource::Sensed { .. } => &[],
        }
    }

    /// The regions of his line, once all cast (or the last cast's, kept
    /// while a new one goes on).
    fn covered(&self) -> Option<&[u32]> {
        self.cast.cover()
    }

    /// Each lane as (its apex, the victim's bearing): the apex is the
    /// spot's place; the bearing is from there ([`SpotModel::Area`]) or, as
    /// it was, from the kill's own place ([`SpotModel::Point`], c3dc7241's
    /// `in_lane(&bearings, s.at, p)` with each bearing from `shooter_at`).
    /// A sensed sniper's: [`SNIPER_LANES`] bearings evenly round his place, all he sees.
    pub(super) fn lanes(&self, rules: SpotRules) -> Vec<(Vec3, f32)> {
        match &self.source {
            SpotSource::Kills { kills, .. } => kills
                .iter()
                .map(|k| {
                    let from = if rules.recentres() { self.at } else { k.from };
                    (self.at, angle_xz(from, k.victim))
                })
                .collect(),
            SpotSource::Sensed { .. } => (0..SNIPER_LANES)
                .map(|k| (self.at, k as f32 / SNIPER_LANES as f32 * std::f32::consts::TAU))
                .collect(),
        }
    }

    /// The way he faces: the mean of his victims' bearings from the centre (a sensed sniper's: none, 0).
    fn facing(&self) -> f32 {
        let (sx, sz) = self.kills().iter().fold((0.0_f32, 0.0_f32), |(x, z), k| {
            let b = angle_xz(self.at, k.victim);
            (x + b.sin(), z + b.cos())
        });
        sx.atan2(sz)
    }

    /// The middle of its kills' places.
    fn centre(&self) -> Vec3 {
        let kills = self.kills();
        let n = kills.len().max(1) as f32;
        let (x, y, z) = kills
            .iter()
            .fold((0.0, 0.0, 0.0), |(x, y, z), k| (x + k.from.x, y + k.from.y, z + k.from.z));
        Vec3::new(x / n, y / n, z / n)
    }
}

/// A floor's region.
pub(crate) type RegionOf = std::sync::Arc<dyn Fn(mapdata::NodeId) -> u32 + Send + Sync>;

/// The regions (and so the floors of them) the team's held spots see, shared
/// with the bots of the team. A bit by region, not by floor: a set is made
/// again whenever a spot is cast, cleared or lets go (36 times a match in
/// the bench), and a bit by floor cost 8-11 ms of every bot-second.
#[derive(Clone, Default)]
pub(crate) struct Covered {
    /// Sorted.
    regions: Vec<u32>,
    /// By region, whether it is covered.
    bits: Vec<bool>,
    region_of: Option<RegionOf>,
}

impl std::fmt::Debug for Covered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Covered").field("regions", &self.regions.len()).finish()
    }
}

impl Covered {
    pub(crate) fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }

    pub(crate) fn region(&self, region: u32) -> bool {
        self.bits.get(region as usize).copied().unwrap_or(false)
    }

    pub(crate) fn floor(&self, node: mapdata::NodeId) -> bool {
        self.region_of.as_ref().is_some_and(|of| self.region(of(node)))
    }

    /// Whether the ground at `p` is covered, on `grid`.
    pub(crate) fn exposed_at(&self, grid: &mapdata::WalkGrid, p: Vec3) -> bool {
        grid.locate(p, 1.5).is_some_and(|n| self.floor(n))
    }

    /// The covered regions.
    pub(crate) fn regions(&self) -> &[u32] {
        &self.regions
    }

    /// The covered regions of `regions` out of `total`, the region of a floor
    /// given by `region_of`.
    pub(crate) fn build(mut regions: Vec<u32>, total: usize, region_of: RegionOf) -> Self {
        regions.sort_unstable();
        regions.dedup();
        let mut bits = vec![false; total];
        for &r in &regions {
            if let Some(bit) = bits.get_mut(r as usize) {
                *bit = true;
            }
        }
        Covered { regions, bits, region_of: Some(region_of) }
    }
}

/// What happened to a spot, for its note (F4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SpotNote {
    /// A first kill from a new place.
    Made,
    /// Another kill added to it, its strength now.
    Added { strength: f32 },
    /// Held from now.
    Held,
    /// Its lanes are to be cast again, and why.
    Recast { why: &'static str },
    /// All its lanes cast: the regions they cover.
    Cast { regions: usize },
    /// Seen empty by a teammate for [`CLEAR_MS`].
    Cleared,
    /// Its strength ran out.
    Decayed,
    /// Its shooter died (it keeps [`SHOOTER_DIED_KEEPS`]).
    ShooterDied,
}

/// A spot's event: when, which spot, its shooter and place then, what.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpotEvent {
    pub(crate) time: u32,
    pub(super) id: u32,
    pub(super) shooter: Place,
    pub(super) at: Vec3,
    pub(super) note: SpotNote,
}

impl std::fmt::Display for SpotEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.note {
            SpotNote::Made => "made".to_string(),
            SpotNote::Added { strength } => format!("a kill added (strength {strength:.2})"),
            SpotNote::Held => "held".to_string(),
            SpotNote::Recast { why } => format!("cast again ({why})"),
            SpotNote::Cast { regions } => format!("cast: {regions} regions"),
            SpotNote::Cleared => "cleared, seen empty".to_string(),
            SpotNote::Decayed => "let go, decayed".to_string(),
            SpotNote::ShooterDied => "its shooter died".to_string(),
        };
        write!(
            f,
            "threat spot {} of shooter {} at ({:.1}, {:.1}, {:.1}): {what}",
            self.id, self.shooter, self.at.x, self.at.y, self.at.z
        )
    }
}

/// A team's threat spots.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThreatSpots {
    pub(super) spots: Vec<Spot>,
    /// Changes when the set of regions kept out may have.
    pub(super) version: u32,
    /// The next spot's number.
    next_id: u32,
    /// The spots gone lately and why (a job's end reads it, K2).
    gone: Vec<(u32, JobEnd)>,
    /// What happened since the commander last took them ([`Self::take_events`]).
    events: Vec<SpotEvent>,
    /// [measure] What the sensed snipers' spots did.
    sniper_lanes: SniperLaneStats,
    /// [A308] Every death of the team whose killer it sensed (the same kills the spots take), with its killer, for
    /// [`CAMP_KILLS_KEPT_MS`]: kept apart from the spots, which his death clears (`SpotNote::ShooterDied`, then seen empty),
    /// so a camper who comes back to his window after a death is remembered there ([`Self::camp_places`]).
    camp_kills: Vec<(Place, Kill)>,
}

/// [A308] A team keeps its sensed killers' kills this long, ms: `smoke.threat_lane`'s window (5 min).
pub(crate) const CAMP_KILLS_KEPT_MS: u32 = 300_000;

/// [measure] What a team's sniper spots did (the bench's owner counts; nothing decides by them): spots made, lanes cast again
/// because he moved, casts done and the regions they cover in all, and the commander ticks a sniper spot was held; the
/// spots made by the sense that made them (seen, heard, told), the held ticks by the age of the last sense (within
/// [`SEEN_MS`], past it: the owner's area memory), and the fairness count: a spot's place moved by a sense older than
/// [`SEEN_MS`] (0: only a fresh sense moves it, never his live place).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SniperLaneStats {
    pub(crate) made: u32,
    pub(crate) moved: u32,
    pub(crate) casts: u32,
    pub(crate) regions: u32,
    pub(crate) held_ticks: u32,
    pub(crate) made_by: [u32; 3],
    pub(crate) held_by_age: [u32; 2],
    pub(crate) unfair: u32,
}

impl ThreatSpots {
    fn event(&mut self, time: u32, id: u32, shooter: Place, at: Vec3, note: SpotNote) {
        if self.events.len() < EVENTS_KEPT {
            self.events.push(SpotEvent { time, id, shooter, at, note });
        }
    }

    /// The places of `shooter`'s spots that are held at `now` (before his death takes their sense) and that killed at least
    /// `min_kills` of the team's bots: a holder, not a shooter who killed once in passing.
    pub(crate) fn held_of(&self, shooter: Place, now: u32, min_kills: usize) -> Vec<Vec3> {
        self.spots
            .iter()
            .filter(|s| s.shooter == shooter && s.held(now) && s.kill_count() >= min_kills)
            .map(|s| s.at)
            .collect()
    }

    /// The events since the last call, oldest first.
    pub(crate) fn take_events(&mut self) -> Vec<SpotEvent> {
        std::mem::take(&mut self.events)
    }

    /// A bot of the team died to `shooter`, whom the team sensed at
    /// `shooter_at` at `sensed`, the victim at `victim_at`.
    pub(crate) fn died(&mut self, victim_at: Vec3, shooter: Place, shooter_at: Vec3, sensed: u32, now: u32, rules: SpotRules) {
        let reach = REACH_FLOOR_M.max(shooter_at.distance_xz(victim_at) + REACH_PLUS_M);
        let kill = Kill { from: shooter_at, victim: victim_at, time: now };
        self.camp_kills.retain(|(_, k)| now.saturating_sub(k.time) <= CAMP_KILLS_KEPT_MS && k.time <= now);
        self.camp_kills.push((shooter, kill));
        let merge_m = rules.merge_m();
        let mut matching = self
            .spots
            .iter_mut()
            .filter(|s| !s.is_sensed() && s.shooter == shooter && s.at.distance_xz(shooter_at) <= merge_m);
        // The area: the nearest; as it was, the first in the list.
        let spot = if rules.recentres() {
            matching.min_by(|a, b| a.at.distance_xz(shooter_at).total_cmp(&b.at.distance_xz(shooter_at)))
        } else {
            matching.next()
        };
        let Some(s) = spot else {
            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            self.spots.push(Spot {
                id,
                at: shooter_at,
                strength: 1.0,
                stamp: now,
                last_activity: now,
                looked_empty_at: None,
                flushed_from: 0,
                flushed_until: 0,
                shooter,
                reach_m: reach,
                empty_since: None,
                cast: Cast::Due { kept: None },
                held_then: false,
                source: SpotSource::Kills { kills: vec![kill], seen: Some(sensed) },
            });
            self.event(now, id, shooter, shooter_at, SpotNote::Made);
            return;
        };
        s.strength = s.strength_at(now) + 1.0;
        s.stamp = now;
        s.last_activity = s.last_activity.max(now);
        s.looked_empty_at = None;
        s.empty_since = None;
        let SpotSource::Kills { kills, seen } = &mut s.source else {
            return;
        };
        *seen = Some(seen.map_or(sensed, |t| t.max(sensed)));
        // The kills kept: the latest, so the centre follows him (as it was:
        // the first ones).
        let kept = if kills.len() < BEARINGS_KEPT {
            kills.push(kill);
            true
        } else if rules.recentres() {
            kills.remove(0);
            kills.push(kill);
            true
        } else {
            false
        };
        if rules.recentres() {
            s.at = s.centre();
        }
        let why = match s.cast.lanes() {
            _ if reach > s.reach_m => Some("a longer kill"),
            Some(lanes) if rules.recast && lanes.from.distance_xz(s.at) > RECAST_MOVED_M => Some("its centre moved"),
            Some(lanes)
                if rules.recast
                    && kept
                    && !in_lane(&lanes.bearings, lanes.from, victim_at) =>
            {
                Some("a kill off its lanes")
            }
            _ => None,
        };
        s.reach_m = s.reach_m.max(reach);
        if why.is_some() {
            s.cast.again(rules.recast);
            count(Count::Recast);
        }
        let (id, at, strength) = (s.id, s.at, s.strength);
        self.event(now, id, shooter, at, SpotNote::Added { strength });
        if let Some(why) = why {
            self.event(now, id, shooter, at, SpotNote::Recast { why });
        }
    }

    /// The team sensed the sniper `shooter` at `at` at `time` (`how`: by its own sense; none known, as the last one, or
    /// told for a new spot), his weapon reaching `reach_m`, at `now`: a spot with lanes all round him, kept out by the
    /// routes like any held spot's ([`Covered`]): he sees the ground before he has killed from it. Held while he is sensed
    /// ([`SEEN_MS`]), or with the area memory ([`SniperLife::Remembered`]) that long after the last sense, its place his
    /// last sensed one ([`area_m`] says how far he may be from it). Its lanes are cast again when he has moved
    /// [`SNIPER_MOVED_M`].
    #[allow(clippy::too_many_arguments, reason = "one sensing as the commander hands it over")]
    pub(crate) fn sniper_sensed(&mut self, shooter: Place, at: Vec3, time: u32, how: Option<Sense>, reach_m: f32, now: u32, rules: SpotRules) {
        let fill = rules.sniper.fill();
        let remembered = matches!(rules.sniper, SniperLife::Remembered { .. });
        let Some(s) = self.spots.iter_mut().find(|s| s.is_sensed() && s.shooter == shooter) else {
            let id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            let how = how.unwrap_or(Sense::Told);
            self.spots.push(Spot {
                id,
                at,
                strength: fill,
                stamp: time,
                last_activity: time,
                looked_empty_at: None,
                flushed_from: 0,
                flushed_until: 0,
                shooter,
                reach_m,
                empty_since: None,
                cast: Cast::Due { kept: None },
                held_then: false,
                source: SpotSource::Sensed { how, last: time },
            });
            self.sniper_lanes.made += 1;
            self.sniper_lanes.made_by[how.index()] += 1;
            self.event(time, id, shooter, at, SpotNote::Made);
            return;
        };
        let SpotSource::Sensed { how: was, last } = &mut s.source else {
            return;
        };
        // A sense older than the last (another bot's, sensed before) says nothing new: it neither fills nor moves the
        // spot (#836 moved it back to the older place).
        if time <= *last {
            return;
        }
        *last = time;
        *was = how.unwrap_or(*was);
        s.strength = fill;
        s.stamp = time;
        s.last_activity = s.last_activity.max(time);
        s.looked_empty_at = None;
        s.empty_since = None;
        // Lanes to be cast (not yet) follow him for nothing; those cast or going out are cast again when he has moved. With
        // the memory the place is always his last sensed one (the lanes keep the place they were cast from).
        let moved = s.cast.lanes().map(|lanes| lanes.from.distance_xz(at) > SNIPER_MOVED_M);
        let follows = match moved {
            None => true,
            Some(moved) if moved || reach_m > s.reach_m => {
                s.reach_m = reach_m;
                s.cast.again(rules.recast);
                self.sniper_lanes.moved += 1;
                true
            }
            Some(_) => remembered,
        };
        if follows && s.at != at {
            s.at = at;
            // [fair] Only a fresh sense moves it.
            if now.saturating_sub(time) > SEEN_MS {
                self.sniper_lanes.unfair += 1;
            }
        }
    }

    /// What the sniper spots did, summed.
    #[cfg(test)]
    pub(crate) fn sniper_stats(&self) -> SniperLaneStats {
        self.sniper_lanes
    }

    /// The shooter died: his spots keep half; a sniper's own is let go.
    pub(crate) fn shooter_died(&mut self, shooter: Place, now: u32) {
        let before = self.spots.len();
        self.spots.retain(|s| !(s.is_sensed() && s.shooter == shooter));
        if self.spots.len() != before {
            self.version = self.version.wrapping_add(1);
        }
        let mut noted = Vec::new();
        for s in self.spots.iter_mut().filter(|s| s.shooter == shooter) {
            s.strength = s.strength_at(now) * SHOOTER_DIED_KEEPS;
            s.stamp = now;
            if let SpotSource::Kills { seen, .. } = &mut s.source {
                *seen = None;
            }
            noted.push((s.id, s.at));
        }
        for (id, at) in noted {
            self.event(now, id, shooter, at, SpotNote::ShooterDied);
        }
    }

    /// The team sensed `shooter` at `at` at `time`. A sensed sniper's spot is [`Self::sniper_sensed`]'s, which moves it
    /// with the sense.
    pub(crate) fn shooter_sensed(&mut self, shooter: Place, at: Vec3, time: u32, rules: SpotRules) {
        let mut moved = Vec::new();
        let mut vacated = false;
        for s in self.spots.iter_mut().filter(|s| s.shooter == shooter) {
            let d = s.at.distance_xz(at);
            let dy = (s.at.y - at.y).abs();
            let near = d <= rules.on_m() && dy < RELOCATE_DY_M;
            let follows = rules.follows_m.is_some_and(|m| d > m || dy >= RELOCATE_DY_M);
            let was_held = s.held(time);
            let strength_now = s.strength_at(time);
            let last_activity = s.last_activity;
            let SpotSource::Kills { seen, kills } = &mut s.source else {
                continue;
            };
            if (near || follows) && seen.is_none_or(|t| time > t) {
                *seen = Some(time);
                s.last_activity = s.last_activity.max(time);
                s.looked_empty_at = None;
                // [A320 F7] He is sensed away from where he killed: the spot (and its kills' place) moves to him.
                if follows {
                    s.at = at;
                    for k in kills.iter_mut() {
                        k.from = at;
                    }
                    s.cast.again(rules.recast);
                    moved.push(s.id);
                }
            } else if !near && !follows && time > last_activity && seen.is_none_or(|t| time > t) {
                // Shooter freshly sensed alive away from this kill spot (different room or floor):
                // expire the ghost angle immediately so teammates stop detouring/flanking an empty room.
                s.strength = strength_now.min(RELOCATED_STRENGTH);
                s.stamp = time;
                s.last_activity = time;
                *seen = None;
                if was_held {
                    vacated = true;
                    log::debug!(
                        "threat: spot {} of shooter {} vacated by relocation (sensed {:.1} m / dy {:.1} m away at {time} ms)",
                        s.id,
                        shooter,
                        d,
                        dy
                    );
                }
            }
        }
        if !moved.is_empty() || vacated {
            self.version = self.version.wrapping_add(1);
        }
        for id in moved {
            self.event(time, id, shooter, at, SpotNote::Recast { why: "its shooter moved" });
        }
    }

    /// Records that a teammate threw a frag toward held spot `line_id` detonating at `blast_at` (O(1) over active spots).
    pub(crate) fn note_flushed(&mut self, line_id: u32, blast_at: u32) -> bool {
        let from = blast_at.saturating_add(FLUSH_SAFETY_MS);
        let until = blast_at.saturating_add(FLUSH_POST_BLAST_MS);
        if let Some(s) = self.spots.iter_mut().find(|s| s.id == line_id) {
            s.flushed_from = s.flushed_from.max(from);
            s.flushed_until = s.flushed_until.max(until);
            log::debug!(
                "threat: spot {} (shooter {}) marked flushed [{}, {}) ms (blast {blast_at})",
                s.id,
                s.shooter,
                s.flushed_from,
                s.flushed_until
            );
            return true;
        }
        false
    }

    /// Why spot `id` is not held at `now` (K2, a job's end): gone (cleared
    /// by a teammate, or faded out), its shooter died (his death took his
    /// sense and half its strength), the window of his last sense over
    /// ([`SEEN_MS`]), or its strength under [`HELD_STRENGTH`] with no sense.
    pub(crate) fn unheld_why(&self, id: u32, now: u32) -> JobEnd {
        let Some(s) = self.spots.iter().find(|s| s.id == id) else {
            return self.gone.iter().rev().find(|(g, _)| *g == id).map_or(JobEnd::Faded, |&(_, why)| why);
        };
        match s.sensed() {
            None => JobEnd::ShooterDied,
            Some(_) if s.strength_at(now) >= HELD_SEEN_STRENGTH => JobEnd::Unseen,
            Some(_) => JobEnd::Faded,
        }
    }

    /// The spots held at `now`.
    pub(crate) fn held(&self, now: u32) -> impl Iterator<Item = &Spot> {
        self.spots.iter().filter(move |s| s.held(now))
    }

    /// Any spot at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.spots.is_empty()
    }

    /// A commander tick at `now`: spots too weak are dropped; a spot a
    /// teammate facing it (`watchers`, [`seen_empty_now`]) has a line to within
    /// [`CLEAR_LINE_M`] for [`CLEAR_MS`] with no enemy (`enemies`, sensed
    /// points) on it is cleared; a held spot's regions are cast at,
    /// [`RAYS_PER_TICK`] a tick.
    pub(crate) fn tick(&mut self, now: u32, watchers: &[Watcher], enemies: &[Vec3], eyes: &dyn Eyes, rules: SpotRules) {
        let before = self.spots.len();
        let on_m = rules.on_m();
        let mut notes = Vec::new();
        let mut gone = Vec::new();
        self.spots.retain_mut(|s| {
            // Accelerated quiet decay for kill spots with zero recent activity (faster once a
            // teammate has looked at the spot and seen it empty, even briefly).
            if !s.is_sensed() {
                let quiet_gate = if s.looked_empty_at.is_some_and(|t| t >= s.last_activity) {
                    LOOKED_EMPTY_DECAY_AFTER_MS
                } else {
                    QUIET_DECAY_AFTER_MS
                };
                let extra_from = s.stamp.max(s.last_activity.saturating_add(quiet_gate));
                if now > extra_from {
                    let base = s.strength_at(now);
                    let extra_s = (now - extra_from) as f32 / 1000.0;
                    s.strength = (base - extra_s * DECAY_PER_S * (QUIET_DECAY_MULT - 1.0)).max(0.0);
                    s.stamp = now;
                }
            }
            if s.strength_at(now) < GONE_STRENGTH {
                notes.push((s.id, s.shooter, s.at, SpotNote::Decayed));
                gone.push((s.id, JobEnd::Faded));
                return false;
            }
            let empty = seen_empty_now(s.at, on_m, watchers, enemies, eyes);
            if !empty {
                s.empty_since = None;
                return true;
            }
            s.looked_empty_at = Some(now);
            let since = *s.empty_since.get_or_insert(now);
            let keep = now < since + CLEAR_MS;
            if !keep {
                notes.push((s.id, s.shooter, s.at, SpotNote::Cleared));
                gone.push((s.id, JobEnd::Cleared));
            }
            keep
        });
        self.gone.extend(gone);
        let extra = self.gone.len().saturating_sub(GONE_KEPT);
        self.gone.drain(..extra);
        // Held from now: noted once a change, whatever made it held (its
        // first kills, or a sense of him again).
        let mut unheld_changed = false;
        for s in self.spots.iter_mut() {
            let held = s.held(now);
            if held && !s.held_then {
                notes.push((s.id, s.shooter, s.at, SpotNote::Held));
            } else if !held && s.held_then {
                unheld_changed = true;
            }
            s.held_then = held;
        }
        let mut changed = self.spots.len() != before || unheld_changed;
        let mut points = None;
        for s in self.spots.iter_mut().filter(|s| s.held(now)) {
            let sniper = s.is_sensed();
            if sniper {
                self.sniper_lanes.held_ticks += 1;
                let fresh = s.sensed().is_some_and(|t| now.saturating_sub(t) <= SEEN_MS);
                self.sniper_lanes.held_by_age[usize::from(!fresh)] += 1;
            }
            if let Cast::Due { kept } = &mut s.cast {
                let kept = kept.take();
                let lanes = s.lanes(rules);
                let reach = s.reach_m;
                let at = s.at;
                let todo = points
                    .get_or_insert_with(|| eyes.region_points())
                    .iter()
                    .copied()
                    .filter(|(_, p)| {
                        p.distance_xz(at) <= reach && lanes.iter().any(|&(from, b)| in_lane(&[b], from, *p))
                    })
                    .collect();
                s.cast = Cast::Casting {
                    todo,
                    seen: Vec::new(),
                    lanes: Lanes { from: at, bearings: lanes.iter().map(|&(_, b)| b).collect() },
                    kept,
                };
            }
            let Cast::Casting { todo, seen, lanes, .. } = &mut s.cast else {
                continue;
            };
            // The rays go from the spot's point at a standing eye. A sniper's are by sight, one ray a region: the bullet
            // follow through cover of `shot_reaches` cast about 15 rays a region and put the lanes' rays at +9 % of the match's.
            let eye = lanes.from + Vec3::new(0.0, eye_height(false, 0.0, 0.0), 0.0);
            let take = todo.len().min(RAYS_PER_TICK);
            for (region, p) in todo.drain(..take) {
                let to = p + Vec3::new(0.0, TARGET_HEIGHT_M, 0.0);
                if if sniper { eyes.sees(eye, to) } else { eyes.shot_reaches(eye, to) } {
                    seen.push(region);
                }
            }
            if todo.is_empty() {
                let (cover, lanes) = (std::mem::take(seen), lanes.clone());
                notes.push((s.id, s.shooter, s.at, SpotNote::Cast { regions: cover.len() }));
                if sniper {
                    self.sniper_lanes.casts += 1;
                    self.sniper_lanes.regions += cover.len() as u32;
                }
                s.cast = Cast::Done { cover, lanes };
                changed = true;
            }
        }
        for (id, shooter, at, note) in notes {
            self.event(now, id, shooter, at, note);
        }
        if changed {
            self.version = self.version.wrapping_add(1);
        }
    }

    /// The regions the held spots see, those cast at so far only when all
    /// of a spot are (a half-cast line keeps nothing out, unless the cast
    /// before is kept meanwhile).
    pub(crate) fn covered_regions(&self, now: u32) -> Vec<u32> {
        self.covered_regions_kept(now, KeptOut::All)
    }

    /// [`Self::covered_regions`] of the spots `kept` keeps out of the routes.
    pub(crate) fn covered_regions_kept(&self, now: u32, kept: KeptOut) -> Vec<u32> {
        self.kept(now, kept)
            .filter_map(Spot::covered)
            .flatten()
            .copied()
            .collect()
    }

    /// The held spots `kept` keeps out of the routes.
    fn kept(&self, now: u32, kept: KeptOut) -> impl Iterator<Item = &Spot> {
        self.held(now).filter(move |s| kept == KeptOut::All || !s.is_sensed())
    }

    /// [`Self::covered_regions_kept`], less the regions `hidden` says smoke hides from the spot's shooter (given his feet, who
    /// he is and the region), and the regions so opened (covered by no held spot's clear line). `smoke.spot_rules`.
    pub(crate) fn covered_regions_smoked(&self, now: u32, kept: KeptOut, hidden: impl Fn(Vec3, Place, u32) -> bool) -> (Vec<u32>, Vec<u32>) {
        let (mut covered, mut opened) = (Vec::new(), Vec::new());
        for spot in self.kept(now, kept) {
            for &r in spot.covered().into_iter().flatten() {
                if hidden(spot.at, spot.shooter, r) {
                    opened.push(r);
                } else {
                    covered.push(r);
                }
            }
        }
        covered.sort_unstable();
        covered.dedup();
        opened.sort_unstable();
        opened.dedup();
        opened.retain(|r| covered.binary_search(r).is_err());
        (covered, opened)
    }

    /// The held spots as the plays read them ([`Picture`]).
    pub(crate) fn held_lines(&self, now: u32, rules: SpotRules) -> Vec<HeldLine> {
        self.held(now)
            .filter(|s| !s.is_sensed())
            .map(|s| HeldLine {
                id: s.id,
                at: s.at,
                shooter: s.shooter,
                lanes: s.lanes(rules),
                facing: s.facing(),
                reach_m: s.reach_m,
                kills: s.kill_count(),
                seen: s.sensed(),
                battery: None,
                flushed_from: s.flushed_from,
                flushed_until: s.flushed_until,
            })
            .collect()
    }

    /// [threat.sniper_memory] The regions the held sensed snipers' spots see (their casts, as [`Self::covered_regions`]),
    /// sorted: the ground an objective's way is weighed by.
    pub(crate) fn sniper_regions(&self, now: u32) -> Vec<u32> {
        let mut regions: Vec<u32> = self
            .held(now)
            .filter(|s| s.is_sensed())
            .filter_map(Spot::covered)
            .flatten()
            .copied()
            .collect();
        regions.sort_unstable();
        regions.dedup();
        regions
    }
}

/// A teammate who may see a spot empty ([`seen_empty_now`]): his eye and what he sees by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Watcher {
    pub(crate) eye: Vec3,
    pub(crate) view: View,
}

/// What a [`Watcher`] sees by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum View {
    /// Every way round (`threat.clear_by_look` off: a line to the spot is a look, as it was).
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests make it now: its switch is gone"))]
    Around,
    /// [threat.clear_by_look] What lies within his view, `view_deg` wide about `yaw` (the bots' own sight cone,
    /// `sense.view_deg`, `sense::in_view`): a man facing away sees nothing there.
    Facing { yaw: f32, view_deg: f32 },
}

impl Watcher {
    /// A watcher who sees every way (the tests', and the switch off).
    #[cfg(test)]
    pub(super) fn around(eye: Vec3) -> Self {
        Self { eye, view: View::Around }
    }

    /// Whether `at` lies where he looks.
    fn faces(&self, at: Vec3) -> bool {
        match self.view {
            View::Around => true,
            View::Facing { yaw, view_deg } => super::super::sense::in_view(self.eye, yaw, at, view_deg),
        }
    }
}

/// Whether a spot at `at` is seen empty now: no enemy sensed (`enemies`, sensed points) within `on_m` of it, and one of the
/// nearest [`WATCHERS_ASKED`] teammates within [`CLEAR_LINE_M`] who face it (`watchers`, [`Watcher::faces`]) would see a man who
/// stands there ([`Eyes::shows`]). The held spots' clearing rule ([`ThreatSpots::tick`], seen empty for [`CLEAR_MS`]) and a held
/// battery's (`know::keep_hold`).
pub(crate) fn seen_empty_now(at: Vec3, on_m: f32, watchers: &[Watcher], enemies: &[Vec3], eyes: &dyn Eyes) -> bool {
    !enemies.iter().any(|e| e.distance_xz(at) <= on_m) && {
        // The nearest few teammates within reach who look that way: a sight ray each.
        let within: Vec<&Watcher> = watchers.iter().filter(|w| w.eye.distance_xz(at) <= CLEAR_LINE_M).collect();
        let mut near: Vec<&Watcher> = within.iter().copied().filter(|w| w.faces(at)).collect();
        #[cfg(test)]
        look_tally::looked(within.len() - near.len());
        near.sort_by(|a, b| a.eye.distance_xz(at).total_cmp(&b.eye.distance_xz(at)));
        near.iter().take(WATCHERS_ASKED).any(|w| eyes.shows(w.eye, at))
    }
}

/// [smoke] A held spot as the team's bots read it for a smoke across its lane (`smoke.cross_lane`): where its
/// shooter killed from (a sensed sniper's: where he was last sensed), how far his line reaches, when the team last
/// sensed him there, and how far from `at` he may be by now ([`area_m`] of that age). Being in `bot.lanes` is being held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HeldLane {
    pub(crate) at: Vec3,
    pub(crate) shooter: Place,
    pub(crate) reach_m: f32,
    pub(crate) sensed: Option<u32>,
    pub(crate) area_m: f32,
    /// [A317] The team's deaths it counts, and the latest kept ones, newest first (a sensed sniper's spot: none).
    pub(crate) kills: usize,
    pub(crate) latest_kills: [Option<LaneKill>; 3],
}

/// [A317] A death a held lane counts: when, and [A308] where its shooter was sensed (`Kill::from`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaneKill {
    pub(crate) time: u32,
    pub(crate) from: Vec3,
}

impl ThreatSpots {
    /// [A308 `smoke.threat_lane`] The team's remembered camp places as lanes: for each sensed killer, his latest kill's place
    /// and the kills of his within `within_ms` made from within `one_place_m` of it (newest first), when they are at least
    /// `min_kills`. Across his deaths: the spots forget him at each (cleared), a player does not ("2 of us died from that
    /// window"; the owner, 2026-11-07: "Yes fair why not"). Its sense is the latest such kill's (the kill feed with him sensed).
    #[cfg(test)]
    pub(super) fn camp_places(&self, now: u32, one_place_m: f32, min_kills: usize, within_ms: u32) -> Vec<HeldLane> {
        let mut shooters: Vec<Place> = self.camp_kills.iter().map(|(p, _)| *p).collect();
        shooters.sort_unstable();
        shooters.dedup();
        shooters
            .into_iter()
            .filter_map(|shooter| {
                let mut kills: Vec<&Kill> = self
                    .camp_kills
                    .iter()
                    .filter(|(p, k)| *p == shooter && k.time <= now && now - k.time <= within_ms)
                    .map(|(_, k)| k)
                    .collect();
                kills.sort_unstable_by_key(|k| std::cmp::Reverse(k.time));
                let at = kills.first()?.from;
                kills.retain(|k| (k.from - at).length() <= one_place_m);
                if kills.len() < min_kills {
                    return None;
                }
                let mut latest = [None; 3];
                for (slot, k) in latest.iter_mut().zip(&kills) {
                    *slot = Some(LaneKill { time: k.time, from: k.from });
                }
                let reach_m = kills.iter().map(|k| REACH_FLOOR_M.max(k.from.distance_xz(k.victim) + REACH_PLUS_M)).fold(0.0, f32::max);
                Some(HeldLane {
                    at,
                    shooter,
                    reach_m,
                    sensed: Some(kills[0].time),
                    area_m: one_place_m,
                    kills: kills.len(),
                    latest_kills: latest,
                })
            })
            .collect()
    }

    /// The spots held at `now`, as lanes.
    #[cfg(test)]
    pub(super) fn lanes(&self, now: u32) -> Vec<HeldLane> {
        self.lanes_kept(now, KeptOut::All)
    }

    /// [`Self::lanes`] of the spots `kept` keeps (`SniperMemory::smoke`).
    pub(crate) fn lanes_kept(&self, now: u32, kept: KeptOut) -> Vec<HeldLane> {
        self.kept(now, kept)
            .map(|s| HeldLane {
                at: s.at,
                shooter: s.shooter,
                reach_m: s.reach_m,
                sensed: s.sensed(),
                area_m: area_m(s.sensed().map(|t| now.saturating_sub(t))),
                kills: s.kill_count(),
                latest_kills: s.latest_kills(),
            })
            .collect()
    }
}
