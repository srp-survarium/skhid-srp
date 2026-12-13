//! What a team knows of its bear traps, and the floors its bots keep off
//! (`docs/notes/bear_traps.md`, `traps.rs`).
//!
//! The clients run every trap; the server learns of one only from a world's
//! objects section (`survarium::v026g::match_msgs::traps::find`), which gives
//! its place, state and placing time but not whose it is. So:
//!
//! - A bot that lets go of a trap **promises** it at once ([`TrapList::promise`]):
//!   a provisional entry at the point it looked at, so the team keeps off it
//!   and counts it from that tick.
//! - The next world that shows a trap within [`MATCH_M`] of the promise and
//!   placed within [`MATCH_MS`] of the release **confirms** it: the exact
//!   place, time and state replace the promise ([`TrapList::sync`]). A promise
//!   no world shows [`CONFIRM_MS`] after the release did not happen (a refused
//!   release: humans fail a third of theirs) and is dropped, counted.
//! - A confirmed trap is followed in every world: armed, fired (spent for 8 s
//!   then gone), disarmed (8 s then gone); one a world no longer shows is gone
//!   (fired out, or the oldest recycled by its owner's next).
//! - A trap a world shows that no bot of the team promised is not the team's
//!   to know: a human's, or another team's. It stays out of the list until a
//!   bot has seen it (a later change).
//!
//! The team's bots keep off the floors within [`FIELD_M`] of a standing trap
//! ([`TrapField`]): the route searches shut them (`RouteFilter::with_floors`)
//! and a route that runs over a disc is dropped to be searched again
//! (`traps::keep_off`). Round that field a ring (`TrapTuning::ring_m`, 1.3 m) is
//! kept out as a preference only (`RouteFilter::avoiding_floors`: a way round
//! where that is not much longer, else through it): the body walks 0.2-0.7 m off
//! its route and a foot point 0.6 m from the centre sets the trap off, and the hard
//! field alone left 33 % of the mates who came within 3 m of a route that cleared it by
//! under 0.8 m caught (A165). Sharing the list among the bots is the ledger's C-T1:
//! the placer could say it and the trap is a model on the floor.

use std::sync::Arc;

use mapdata::regions::ShutWalks;
use mapdata::{NodeId, Vec3, WalkGrid};
use survarium::v026g::match_msgs::traps::{PlacedTrap, TrapState};

use super::traps::{FIELD_M, leg_passes_disc, off_route_m};
use super::view::Place;

/// A world's trap is the bot's promise if it lies this near, metres.
pub const MATCH_M: f32 = 1.5;
/// [A324] The client's placing reach, metres: the trap item's `max_deploy_distance` (`[set+0x284]`, `docs/notes/bear_traps.md`).
pub const DEPLOY_M: f32 = 2.0;
/// ... and was placed within this of the release, ms.
pub const MATCH_MS: u32 = 2_000;
/// A promise no world has shown this long after the release is dropped, ms.
pub const CONFIRM_MS: u32 = 20_000;
/// A trap a world keeps is the same one if it is this near, metres.
const SAME_M: f32 = 0.3;
/// A body of the team with a broken leg this near a trap of the team's that
/// went off was probably its victim, metres.
pub const CAUGHT_NEAR_M: f32 = 8.0;

/// How the teams' own traps went off: the bench counter "own trap caught an
/// own-team body".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnTrapCounts {
    /// Traps of the teams that went off (to *fired*).
    pub fired: u32,
    /// Of them, those with a broken-legged body of the same team near (a
    /// proxy: bots only).
    pub own_team_caught: u32,
}

/// What the snap sound keeps (`Bots::hear_snaps`): the armed traps the last world showed, and the snaps given to
/// the ears.
#[derive(Clone, Debug, Default)]
pub struct Snaps {
    pub armed: Vec<Vec3>,
    pub heard: u32,
}

/// [A302] What the match log keeps of the traps (`Bots::traps_from_world`): the armed traps the last world showed, whatever the
/// tuning, and the traps that went off since the log last took them. Counts and log lines only: no bot reads it.
#[derive(Clone, Debug, Default)]
pub struct WentOffLog {
    pub armed: Vec<Vec3>,
    pub went_off: Vec<WentOff>,
}

/// [A302] A trap the last world showed armed that this one shows fired.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WentOff {
    /// The world's time, ms.
    pub time: u32,
    pub at: Vec3,
    /// When it was placed (the world's), ms.
    pub placed_ms: u32,
    /// The body nearest it as the bots' view shows it (within 3 m), if any.
    pub under: Option<Place>,
    /// Whose it was, if a team of bots knows it: the team and the placer.
    pub by: Option<(u8, Place)>,
}

/// Where a team's trap is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The bot let go at `released`; no world has shown it yet.
    Promised {
        released: u32,
    },
    Armed,
    Fired,
    Disarmed,
}

/// A trap of the team.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KnownTrap {
    pub at: Vec3,
    /// The match ms it was placed at (the world's), else the release.
    pub placed_ms: u32,
    pub by: Place,
    pub phase: Phase,
}

impl KnownTrap {
    /// It can still catch a body: promised or armed.
    pub fn standing(&self) -> bool {
        matches!(self.phase, Phase::Promised { .. } | Phase::Armed)
    }
}

/// The team's traps, and how its guesses fared.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrapList {
    traps: Vec<KnownTrap>,
    version: u64,
    /// Promises a world confirmed, and promises dropped unconfirmed.
    pub confirmed: u32,
    pub missed: u32,
}

impl TrapList {
    pub fn all(&self) -> &[KnownTrap] {
        &self.traps
    }

    /// Changes whenever the list does: the field is built again for it.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The traps that can still catch a body.
    pub fn standing(&self) -> impl Iterator<Item = &KnownTrap> {
        self.traps.iter().filter(|trap| trap.standing())
    }

    pub fn standing_count(&self) -> usize {
        self.standing().count()
    }

    /// This list with `more`'s traps after its own: a placer's view of its team's traps and the ones only it knows. Its version is
    /// the sum of the two, so it changes whenever either does.
    pub fn with(&self, more: &TrapList) -> TrapList {
        TrapList {
            traps: self.traps.iter().chain(&more.traps).copied().collect(),
            version: self.version + more.version,
            confirmed: 0,
            missed: 0,
        }
    }

    /// `by` let go of a trap at `at` at `released`.
    pub fn promise(&mut self, by: Place, at: Vec3, released: u32) {
        self.traps.push(KnownTrap {
            at,
            placed_ms: released,
            by,
            phase: Phase::Promised { released },
        });
        self.version += 1;
    }

    /// A world of `world_ms` showed `found`. Returns where the team's traps
    /// went off since the last world (to *fired*).
    pub fn sync(&mut self, world_ms: u32, found: &[PlacedTrap], match_m: f32) -> Vec<Vec3> {
        let mut fired = Vec::new();
        let mut used = vec![false; found.len()];
        let mut changed = false;
        // The confirmed ones first: followed, or gone.
        self.traps.retain_mut(|trap| {
            if matches!(trap.phase, Phase::Promised { .. }) {
                return true;
            }
            let seen = found.iter().enumerate().position(|(i, f)| {
                !used[i]
                    && f.placed_ms == trap.placed_ms
                    && Vec3::from_array(f.position).distance_xz(trap.at) < SAME_M
            });
            let Some(i) = seen else {
                changed = true;
                return false;
            };
            used[i] = true;
            let phase = phase_of(found[i].state);
            if phase != trap.phase {
                if phase == Phase::Fired {
                    fired.push(trap.at);
                }
                trap.phase = phase;
                changed = true;
            }
            true
        });
        // The promises: confirmed by the nearest unused trap, else waited
        // for, else dropped.
        let mut missed = 0;
        let mut confirmed = 0;
        self.traps.retain_mut(|trap| {
            let Phase::Promised { released } = trap.phase else {
                return true;
            };
            let best = found
                .iter()
                .enumerate()
                .filter(|(i, f)| {
                    !used[*i]
                        && f.placed_ms.abs_diff(released) <= MATCH_MS
                        && Vec3::from_array(f.position).distance_xz(trap.at) <= match_m
                })
                .min_by(|a, b| {
                    let d = |f: &PlacedTrap| Vec3::from_array(f.position).distance_xz(trap.at);
                    d(a.1).total_cmp(&d(b.1))
                });
            if let Some((i, f)) = best {
                used[i] = true;
                #[cfg(test)]
                landing_offsets::add(trap.at.distance_xz(Vec3::from_array(f.position)), world_ms.saturating_sub(released));
                trap.at = Vec3::from_array(f.position);
                trap.placed_ms = f.placed_ms;
                trap.phase = phase_of(f.state);
                if trap.phase == Phase::Fired {
                    fired.push(trap.at);
                }
                confirmed += 1;
                changed = true;
                return true;
            }
            if world_ms > released + CONFIRM_MS {
                missed += 1;
                changed = true;
                return false;
            }
            true
        });
        self.confirmed += confirmed;
        self.missed += missed;
        if changed {
            self.version += 1;
        }
        fired
    }
}

fn phase_of(state: TrapState) -> Phase {
    match state {
        TrapState::Armed => Phase::Armed,
        TrapState::Fired => Phase::Fired,
        TrapState::Disarmed => Phase::Disarmed,
    }
}

/// The floors a team's bots keep off, and the discs they are round.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrapField {
    discs: Vec<Vec3>,
    /// Sorted.
    shut: Vec<NodeId>,
    /// The wider ring the searches keep out as a preference (`TrapTuning::ring_m`): the floors within `ring_m` of
    /// a disc that are not shut. Sorted; empty with the ring off.
    ring: Vec<NodeId>,
    ring_m: f32,
    /// The trap list's version it was built for: a route is looked at against the ring once per version.
    stamp: u64,
    /// [keep_off] How far round a disc the floors are shut, metres: [`FIELD_M`], or `TrapTuning::keep_off`'s `hard_m`
    /// ([`Self::reach`]; 0 in a default field, which has no discs).
    reach: f32,
    /// [shut links] The off-mesh links between two open floors whose leg passes a disc nearer than the route check's clearance
    /// for ends outside every disc ([`Self::links`]); none in a field made without them ([`Self::shutting_links`]).
    links: Arc<TrapLinks>,
}

impl TrapField {
    /// The field of the standing traps in `list`: the floors whose centre is
    /// within [`FIELD_M`] of a trap, at about its height; a leg between
    /// two open floors is tested by [`Self::hits`] against the same.
    pub fn of(list: &TrapList, grid: &WalkGrid) -> Self {
        Self::round(list.standing().map(|trap| trap.at).collect(), grid)
    }

    /// The field of traps at `discs`.
    pub fn round(discs: Vec<Vec3>, grid: &WalkGrid) -> Self {
        Self::round_within(discs, grid, FIELD_M)
    }

    /// [keep_off] The field of traps at `discs` with its floors shut within `reach` of each.
    pub fn round_within(discs: Vec<Vec3>, grid: &WalkGrid, reach: f32) -> Self {
        let mut shut: Vec<NodeId> = discs
            .iter()
            .flat_map(|disc| {
                let area = [
                    disc.x - reach,
                    disc.z - reach,
                    disc.x + reach,
                    disc.z + reach,
                ];
                grid.floors_in(area)
                    .filter(|&node| {
                        let p = grid.position(node);
                        p.distance_xz(*disc) <= reach && (p.y - disc.y).abs() < 1.0
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        shut.sort_unstable();
        shut.dedup();
        Self {
            discs,
            shut,
            ring: Vec::new(),
            ring_m: 0.0,
            stamp: 0,
            reach,
            links: Arc::default(),
        }
    }

    /// [shut links] This field with the off-mesh links its discs shut ([`Self::links`]): for a field the route searches keep off
    /// (the team's, the fallback's narrow one), not for the fields only read for their floors.
    pub fn shutting_links(mut self, grid: &WalkGrid) -> Self {
        self.links = Arc::new(TrapLinks::crossing(&self.discs, grid, self.reach, &self.shut));
        self
    }

    /// The field of the standing traps in `list` with the ring of `ring_m` metres (0: none) round them.
    pub fn of_ringed(list: &TrapList, grid: &WalkGrid, ring_m: f32) -> Self {
        Self::of_ringed_within(list, grid, ring_m, FIELD_M)
    }

    /// [keep_off] [`Self::of_ringed`] with the floors shut within `reach` of each trap (the ring outside that).
    pub fn of_ringed_within(list: &TrapList, grid: &WalkGrid, ring_m: f32, reach: f32) -> Self {
        let mut field = Self::round_within(list.standing().map(|trap| trap.at).collect(), grid, reach).shutting_links(grid);
        field.stamp = list.version();

        if ring_m > reach {
            let mut ring: Vec<NodeId> = field
                .discs
                .iter()
                .flat_map(|disc| {
                    let area = [disc.x - ring_m, disc.z - ring_m, disc.x + ring_m, disc.z + ring_m];
                    grid.floors_in(area)
                        .filter(|&node| {
                            let p = grid.position(node);
                            p.distance_xz(*disc) <= ring_m && (p.y - disc.y).abs() < 1.0
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|node| field.shut.binary_search(node).is_err())
                .collect();
            ring.sort_unstable();
            ring.dedup();
            field.ring = ring;
            field.ring_m = ring_m;
        }
        field
    }

    /// [#2081] Shuts the floors within `wide` of each trap of `list` that is only promised, beyond what the field shut: a promised
    /// trap lies off the promise by up to `traps::PROMISE_MARGIN_M` (the press's landing against the world's trap), so its floors are
    /// shut that much farther until a world confirms it (the route check keeps the field's `reach`).
    pub fn shut_promised_within(&mut self, list: &TrapList, grid: &WalkGrid, wide: f32) {
        let mut more: Vec<NodeId> = list
            .standing()
            .filter(|trap| matches!(trap.phase, Phase::Promised { .. }))
            .flat_map(|trap| {
                let at = trap.at;
                grid.floors_in([at.x - wide, at.z - wide, at.x + wide, at.z + wide])
                    .filter(move |&node| {
                        let p = grid.position(node);
                        p.distance_xz(at) <= wide && (p.y - at.y).abs() < 1.0
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        if !more.is_empty() {
            self.shut.append(&mut more);
            self.shut.sort_unstable();
            self.shut.dedup();
            self.ring.retain(|n| self.shut.binary_search(n).is_err());
        }
    }

    /// Whether a search may use `node` without a preference against it: false on the ring.
    pub fn ring_open(&self, node: NodeId) -> bool {
        self.ring.binary_search(&node).is_err()
    }

    /// Whether there is a ring round some trap.
    pub fn has_ring(&self) -> bool {
        !self.ring.is_empty()
    }

    pub fn ring_m(&self) -> f32 {
        self.ring_m
    }

    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    pub fn is_empty(&self) -> bool {
        self.discs.is_empty()
    }

    pub fn discs(&self) -> &[Vec3] {
        &self.discs
    }

    /// Whether a search may use `node`.
    pub fn open(&self, node: NodeId) -> bool {
        self.shut.binary_search(&node).is_err()
    }

    /// Whether the polyline through `points` runs over a disc.
    pub fn hits(&self, points: &[Vec3]) -> bool {
        self.discs
            .iter()
            .any(|disc| off_route_m(points, *disc) < self.reach - 0.05)
    }

    /// [keep_off] How far round a disc its floors are shut, metres.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// [shut links] The off-mesh links the field's discs shut, by disc ([`TrapLinks`]); a search takes them through its filter
    /// (`RouteFilter::shutting_trap_links`).
    pub fn links(&self) -> &Arc<TrapLinks> {
        &self.links
    }
}

/// [shut links] The off-mesh links a trap field shuts to the route searches, one way, by disc. The route check refuses a leg that
/// passes a disc nearer than [`TrapField::reach`] less the check's slack with an end on its floor
/// ([`super::traps::route_keeps_clear`]), while the field shuts floors only: on level_07 a drop from a ledge into a pit, both
/// ends 1.48 m or more from the trap at its foot and its leg 0.40 m off it, was the search's way again and again, refused each
/// time (a bot of each play stood there 10-25 s). Walk, drop and jump links join neighbouring floors (0.71 m at most), which pass
/// no disc nearer than the slack where both ends are open, so only the off-mesh links are looked at.
///
/// That clearance is the check's for ends outside the disc. With the body's feet or the goal within a disc's reach (in xz, at
/// any height) the check holds the way to less (`clearance_leaving`, `clearance_for`: a body on a ledge above its own trap, a
/// guard's spot 1.2-1.4 m from its trap), so [`Self::for_ends`] shuts a disc's link only where it passes nearer than the check's
/// own need for those ends (`traps::clearance_need`): the search keeps off exactly the links the check would refuse.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrapLinks {
    /// The discs that shut any link (ends outside them).
    discs: Vec<DiscLinks>,
    /// Every disc's links: what a search whose ends lie outside every disc keeps off. None: no link shut.
    all: Option<Arc<ShutWalks>>,
}

/// [shut links] A disc of a [`TrapLinks`] and the links it shuts for ends outside it.
#[derive(Clone, Debug, PartialEq)]
struct DiscLinks {
    at: Vec3,
    /// Its field's reach, metres.
    reach: f32,
    /// The links with an end on its floor whose leg passes it nearer than its reach less the slack, each with how near (xz),
    /// metres; sorted, each once.
    links: Vec<((NodeId, NodeId), f32)>,
}

impl TrapLinks {
    /// The links of the discs `discs` at `reach`, between floors outside `shut` (sorted, shut already).
    fn crossing(discs: &[Vec3], grid: &WalkGrid, reach: f32, shut: &[NodeId]) -> Self {
        let need = reach - super::traps::CLEAR_SLACK_M;
        let open = |n: NodeId| shut.binary_search(&n).is_err();
        let mut by_disc: Vec<DiscLinks> = discs.iter().map(|&at| DiscLinks { at, reach, links: Vec::new() }).collect();
        if !discs.is_empty() {
            for l in grid.off_links().iter().filter(|l| open(l.from) && open(l.to)) {
                let (a, b) = (grid.position(l.from), grid.position(l.to));
                for disc in by_disc.iter_mut().filter(|disc| leg_passes_disc(disc.at, a, b, need)) {
                    disc.links.push(((l.from, l.to), off_route_m(&[a, b], disc.at)));
                }
            }
        }
        by_disc.retain(|disc| !disc.links.is_empty());
        for disc in by_disc.iter_mut() {
            disc.links.sort_unstable_by_key(|x| x.0);
            disc.links.dedup_by(|x, y| x.0 == y.0);
        }
        Self::of(by_disc)
    }

    fn of(discs: Vec<DiscLinks>) -> Self {
        let all = Self::merged(discs.iter().map(|disc| (disc, f32::INFINITY)));
        Self { discs, all }
    }

    /// The links of each disc passing it nearer than its need.
    fn merged<'a>(discs: impl Iterator<Item = (&'a DiscLinks, f32)>) -> Option<Arc<ShutWalks>> {
        let pairs: Vec<(NodeId, NodeId)> =
            discs.flat_map(|(disc, need)| disc.links.iter().filter(move |(_, pass)| *pass < need).map(|(link, _)| *link)).collect();
        (!pairs.is_empty()).then(|| Arc::new(ShutWalks::shut_walks_of(pairs)))
    }

    /// Whether no link is shut.
    pub fn is_empty(&self) -> bool {
        self.all.is_none()
    }

    /// Every disc's links, for ends outside every disc (none: no link shut).
    pub fn all(&self) -> Option<&ShutWalks> {
        self.all.as_deref()
    }

    /// The links a search keeps off for a body with its feet at `feet` going to `goal` (none: not known, as outside every disc):
    /// each disc's links that pass it nearer than the route check's need for those ends (`traps::clearance_need`). None: none.
    pub fn for_ends(&self, feet: Option<Vec3>, goal: Option<Vec3>) -> Option<Arc<ShutWalks>> {
        let full = |disc: &DiscLinks| disc.reach - super::traps::CLEAR_SLACK_M;
        let need = |disc: &DiscLinks| super::traps::clearance_need(disc.at, feet, goal, disc.reach);
        if self.discs.iter().all(|disc| need(disc) >= full(disc)) {
            return self.all.clone();
        }
        Self::merged(self.discs.iter().map(|disc| (disc, need(disc))))
    }

    /// Both sets: a link shut by either.
    pub fn and(&self, other: &Self) -> Self {
        Self::of(self.discs.iter().chain(&other.discs).cloned().collect())
    }
}

/// [#2081] The bench's promise -> world offsets: how far the trap a world confirms lies from the team's promise (the press's own
/// landing), metres, and how long after the release the world showed it, ms.
#[cfg(test)]
pub mod landing_offsets {
    use std::sync::Mutex;

    static SAMPLES: Mutex<Vec<(f32, u32)>> = Mutex::new(Vec::new());

    pub fn add(off_m: f32, after_ms: u32) {
        SAMPLES.lock().unwrap().push((off_m, after_ms));
    }

    /// The bench's line: n, the offsets' P50/P90/P95/P99/max, and the delay's P50/P90/max.
    pub fn line() -> String {
        let s = SAMPLES.lock().unwrap();
        let mut off: Vec<f32> = s.iter().map(|x| x.0).collect();
        let mut ms: Vec<u32> = s.iter().map(|x| x.1).collect();
        off.sort_by(f32::total_cmp);
        ms.sort_unstable();
        let q = |p: f32| off.get(((off.len() as f32 - 1.0) * p).round() as usize).copied().unwrap_or(f32::NAN);
        let m = |p: f32| ms.get(((ms.len() as f32 - 1.0) * p).round() as usize).copied().unwrap_or(0);
        format!(
            "n {} off m P50 {:.3} P90 {:.3} P95 {:.3} P99 {:.3} max {:.3}; after ms P50 {} P90 {} max {}",
            off.len(),
            q(0.5),
            q(0.9),
            q(0.95),
            q(0.99),
            q(1.0),
            m(0.5),
            m(0.9),
            m(1.0)
        )
    }
}

/// A team's trap state, by feature ([`super::features`]).
#[derive(Default)]
pub struct TeamTraps {
    /// The floors of the traps its bots put down, and the list's version it was built for.
    pub field: std::sync::Arc<TrapField>,
    pub field_version: u64,
    /// The armed traps the last world showed, for the bots' notice (`trap_react.rs`); empty while the switch is off.
    pub world_traps: std::sync::Arc<Vec<survarium::v026g::match_msgs::traps::PlacedTrap>>,
    /// Bots that began shooting a trap lately: which, who, when (`trap_react.rs`, the count of double shooters).
    pub shooters: Vec<(super::trap_react::TrapKey, Place, u32)>,
    /// [A292 S1] The lanes of every enemy the team sensed, for the trap habit's score when `TrapTuning::lanes` is `enemies`
    /// (`traps::learn_enemy_lanes`); empty otherwise.
    pub lanes: super::know::HumanLanes,
    /// [fix-team PvB traps] Whether an enemy human is in the match, as the commander's last tick saw it (`TrapLanes::source`);
    /// none before its first tick.
    pub faces_humans: Option<bool>,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::route_filter::RouteFilter;
    use crate::v026g::bots::view::Mode;
    use std::sync::Arc;

    fn world_trap(at: Vec3, state: TrapState, placed_ms: u32) -> PlacedTrap {
        PlacedTrap {
            state,
            position: at.to_array(),
            up: [0.0, 1.0, 0.0],
            placed_ms,
        }
    }

    /// [G61] A list with another's traps after its own has both, and a version that moves when either list does.
    #[test]
    fn a_list_with_another_has_both_and_follows_both_versions() {
        let (a, b) = (Vec3::new(30.0, 0.0, 10.0), Vec3::new(40.0, 0.0, 10.0));
        let (mut team, mut mine) = (TrapList::default(), TrapList::default());
        team.promise(1, a, 1_000);
        mine.promise(0, b, 2_000);
        let both = team.with(&mine);
        assert_eq!(both.standing().map(|t| t.at).collect::<Vec<_>>(), vec![a, b]);
        let before = both.version();
        mine.promise(0, a + b, 3_000);
        assert!(team.with(&mine).version() > before);
        team.promise(1, b, 4_000);
        assert!(team.with(&mine).version() > before + 1);
    }

    #[test]
    fn a_promise_is_confirmed_by_the_world_and_followed_to_its_end() {
        let at = Vec3::new(30.0, 0.0, 10.0);
        let mut list = TrapList::default();
        list.promise(3, at, 100_000);
        assert_eq!(list.standing_count(), 1);
        let v = list.version();
        // A world of before the release shows nothing: still waited for.
        list.sync(99_000, &[], MATCH_M);
        assert_eq!(list.standing_count(), 1);
        // A world shows it, a hand's breadth off, placed 300 ms after the release.
        let exact = Vec3::new(30.1, 0.0, 10.05);
        list.sync(103_000, &[world_trap(exact, TrapState::Armed, 100_300)], MATCH_M);
        let trap = list.all()[0];
        assert_eq!(
            (trap.phase, trap.at, trap.placed_ms),
            (Phase::Armed, exact, 100_300)
        );
        assert_eq!((list.confirmed, list.missed), (1, 0));
        assert!(list.version() > v);
        // Fired: spent, no longer standing, still known.
        list.sync(110_000, &[world_trap(exact, TrapState::Fired, 100_300)], MATCH_M);
        assert_eq!(
            (list.all()[0].phase, list.standing_count()),
            (Phase::Fired, 0)
        );
        // Gone from the next world: gone.
        list.sync(120_000, &[], MATCH_M);
        assert!(list.all().is_empty());
    }

    #[test]
    fn a_promise_no_world_shows_is_dropped_and_counted_and_a_foreign_trap_is_not_taken() {
        let at = Vec3::new(30.0, 0.0, 10.0);
        let mut list = TrapList::default();
        list.promise(3, at, 100_000);
        // A trap elsewhere (a human's) does not confirm it, and is not kept.
        let foreign = world_trap(Vec3::new(50.0, 0.0, 10.0), TrapState::Armed, 100_100);
        list.sync(105_000, &[foreign], MATCH_M);
        assert_eq!((list.all().len(), list.confirmed), (1, 0));
        // One near but placed long before is not it either.
        let old = world_trap(at, TrapState::Armed, 60_000);
        list.sync(110_000, &[old], MATCH_M);
        assert_eq!(list.all().len(), 1);
        // Not shown within the confirming time: dropped.
        list.sync(100_000 + CONFIRM_MS + 1, &[], MATCH_M);
        assert!(list.all().is_empty());
        assert_eq!(list.missed, 1);
    }

    #[test]
    fn two_promises_take_their_own_nearest_trap() {
        let (a, b) = (Vec3::new(30.0, 0.0, 10.0), Vec3::new(33.0, 0.0, 10.0));
        let mut list = TrapList::default();
        list.promise(1, a, 100_000);
        list.promise(2, b, 100_200);
        let found = [
            world_trap(b + Vec3::new(0.2, 0.0, 0.0), TrapState::Armed, 100_300),
            world_trap(a + Vec3::new(0.2, 0.0, 0.0), TrapState::Armed, 100_100),
        ];
        list.sync(104_000, &found, MATCH_M);
        assert_eq!(list.confirmed, 2);
        let by = |p: Place| list.all().iter().find(|t| t.by == p).unwrap().at;
        assert!(by(1).distance_xz(a) < 0.5 && by(2).distance_xz(b) < 0.5);
    }

    #[test]
    fn the_field_shuts_the_floors_round_a_trap_and_a_search_goes_round_them() {
        let s = Scenario::field(Mode::TeamDeathmatch);
        let grid = &s.tactics.world.grid;
        // The field is open ground between x = 10 and x = 38, z 0 to 40.
        let trap = Vec3::new(25.0, 0.0, 10.0);
        let mut list = TrapList::default();
        list.promise(0, trap, 1_000);
        let field = Arc::new(TrapField::of(&list, grid));
        assert!(!field.is_empty());
        let on = grid.locate(trap, 0.6).unwrap();
        let far = grid.locate(Vec3::new(25.0, 0.0, 14.0), 0.6).unwrap();
        assert!(!field.open(on) && field.open(far));
        // A search along z = 10 from x = 15 to 35 keeps off the trap.
        let from = grid.locate(Vec3::new(15.0, 0.0, 10.0), 1.0).unwrap();
        let to = grid.locate(Vec3::new(35.0, 0.0, 10.0), 1.0).unwrap();
        let rule = field.clone();
        let filter = RouteFilter::open().with_floors(move |node| rule.open(node));
        let plain = s
            .tactics
            .route_nodes(from, to, 0, Some(0), false, &RouteFilter::open())
            .expect("a route");
        let around = s
            .tactics
            .route_nodes(from, to, 0, Some(0), false, &filter)
            .expect("a route round it");
        let points = |r: &crate::v026g::bots::path::Route| {
            r.points().iter().map(|p| p.at).collect::<Vec<_>>()
        };
        assert!(
            field.hits(&points(&plain)),
            "the plain route runs over the trap"
        );
        assert!(
            !field.hits(&points(&around)),
            "the route round it does not: {:?}",
            points(&around)
        );
        assert!(off_route_m(&points(&around), trap) >= FIELD_M - 0.05);
    }

    #[test]
    fn the_ring_is_the_floors_between_the_field_and_its_metres_and_is_a_preference_only() {
        let s = Scenario::field(Mode::TeamDeathmatch);
        let grid = &s.tactics.world.grid;
        let trap = Vec3::new(25.0, 0.0, 10.0);
        let mut list = TrapList::default();
        list.promise(0, trap, 1_000);
        // Off: the field as it was, no ring.
        let plain = TrapField::of_ringed(&list, grid, 0.0);
        assert!(!plain.has_ring() && plain.ring_m() == 0.0);
        assert_eq!(plain.discs(), TrapField::of(&list, grid).discs());
        let ringed = TrapField::of_ringed(&list, grid, 1.3);
        assert!(ringed.has_ring() && (ringed.ring_m() - 1.3).abs() < 1e-6);
        assert_eq!(ringed.stamp(), list.version());
        let near = |r0: f32, r1: f32| -> Vec<NodeId> {
            let area = [trap.x - r1, trap.z - r1, trap.x + r1, trap.z + r1];
            grid.floors_in(area)
                .filter(|&n| {
                    let d = grid.position(n).distance_xz(trap);
                    d > r0 && d <= r1 && (grid.position(n).y - trap.y).abs() < 1.0
                })
                .collect()
        };
        let band = near(FIELD_M, 1.3);
        assert!(!band.is_empty(), "the test ground has floors in the ring");
        // The ring shuts nothing for the hard search and is closed to the soft one.
        assert!(band.iter().all(|&n| ringed.open(n) && !ringed.ring_open(n)));
        // The field's own floors are the hard part's, not the ring's; beyond the ring both are open.
        assert!(near(0.0, FIELD_M).iter().all(|&n| !ringed.open(n) && ringed.ring_open(n)));
        assert!(near(1.3, 3.0).iter().all(|&n| ringed.open(n) && ringed.ring_open(n)));
        // A soft search along the trap's row goes round the ring where there is room; the hard one may go through it.
        let from = grid.locate(Vec3::new(15.0, 0.0, 10.0), 1.0).unwrap();
        let to = grid.locate(Vec3::new(35.0, 0.0, 10.0), 1.0).unwrap();
        let hard = ringed.clone();
        let soft = ringed.clone();
        let hard_filter = RouteFilter::open().with_floors(move |node| hard.open(node));
        let soft_filter = hard_filter
            .clone()
            .avoiding_floors(move |node| soft.ring_open(node));
        let points = |r: &crate::v026g::bots::path::Route| r.points().iter().map(|p| p.at).collect::<Vec<_>>();
        let through = s
            .tactics
            .route_nodes(from, to, 0, Some(0), false, &hard_filter)
            .expect("a route");
        let round = s
            .tactics
            .route_nodes(from, to, 0, Some(0), false, &soft_filter)
            .expect("a route");
        assert!(
            off_route_m(&points(&round), trap) > off_route_m(&points(&through), trap) - 1e-3,
            "the soft search keeps further off the trap than the hard one"
        );
        assert!(points(&round).iter().all(|p| p.distance_xz(trap) > 1.3 - 0.05));
    }

    #[test]
    fn the_field_is_the_triggers_reach_and_the_routes_tolerance_not_a_metre_and_more() {
        // 0.6 m (PROVEN) and 0.15 m: a corridor of 1.6 m keeps a lane.
        assert!((FIELD_M - 0.75).abs() < 1e-6);
        let s = Scenario::field(Mode::TeamDeathmatch);
        let grid = &s.tactics.world.grid;
        let trap = Vec3::new(25.0, 0.0, 10.0);
        let mut list = TrapList::default();
        list.promise(0, trap, 1_000);
        let field = TrapField::of(&list, grid);
        let near = |r0: f32, r1: f32| -> Vec<NodeId> {
            let area = [trap.x - r1, trap.z - r1, trap.x + r1, trap.z + r1];
            grid.floors_in(area)
                .filter(|&n| {
                    let d = grid.position(n).distance_xz(trap);
                    d > r0 && d <= r1 && (grid.position(n).y - trap.y).abs() < 1.0
                })
                .collect()
        };
        let inside = near(0.0, FIELD_M);
        let outside = near(FIELD_M, 1.2);
        assert!(!inside.is_empty() && !outside.is_empty());
        assert!(
            inside.iter().all(|&n| !field.open(n)),
            "every floor within 0.75 m is shut"
        );
        assert!(
            outside.iter().all(|&n| field.open(n)),
            "every floor beyond is open"
        );
        // A leg 0.7 m off the trap hits, one 0.8 m off does not.
        let leg = |z: f32| [Vec3::new(20.0, 0.0, z), Vec3::new(30.0, 0.0, z)];
        assert!(field.hits(&leg(10.0 + 0.6)));
        assert!(!field.hits(&leg(10.0 + 0.8)));
    }

    /// [shut links] A walk-off drop from a lip 2 m down onto a floor 1.8 m past the edge (the gap test's world): the grid, and the
    /// drop's floors (from, to).
    pub(crate) fn lip_drop() -> (WalkGrid, NodeId, NodeId) {
        use crate::v026g::bots::body::tests::floor;
        use mapdata::{Body, Triangle, WalkerBehaviour};
        let mut tris = Vec::new();
        tris.extend(floor(0.0, 0.0, 10.0, 8.0, 4.0));
        tris.extend(floor(10.75, 0.0, 11.0, 4.0, 0.5));
        tris.extend(floor(11.8, 0.0, 20.0, 4.0, 2.0));
        tris.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 0.0), Vec3::new(24.0, 4.0, 4.0)], walker: WalkerBehaviour::BySlope });
        tris.push(Triangle { v: [Vec3::new(20.0, 2.0, 0.0), Vec3::new(24.0, 4.0, 4.0), Vec3::new(20.0, 2.0, 4.0)], walker: WalkerBehaviour::BySlope });
        tris.extend(floor(24.0, 0.0, 26.0, 8.0, 4.0));
        tris.extend(floor(10.0, 6.0, 24.0, 8.0, 4.0));
        let grid = WalkGrid::build_with_links(&tris, [0.0, -1.0, 27.0, 9.0], 0.25, Body::default(), mapdata::OffMeshLinks::Gaps);
        let drop = grid
            .off_links()
            .iter()
            .find(|l| (grid.position(l.to).y - 2.0).abs() < 0.05 && grid.position(l.from).y > 3.9)
            .unwrap_or_else(|| panic!("no drop from the lip: {:?}", grid.off_links()));
        let (from, to) = (drop.from, drop.to);
        (grid, from, to)
    }

    /// [shut links] With a trap under the lip's drop, on the landing's floor, both its ends open (the landing 1.6 m off, the lip on
    /// another floor): the field shuts the link, as the grid has it (from the lip down), and neither floor; the route check refuses
    /// that leg from far ends too, and a search between far ends keeps off it, also with the stuck walks a caller sets after the
    /// trap links (`shutting_walks` replaces those only). A trap 4 m to the side shuts no link.
    #[test]
    fn a_drop_over_a_trap_between_two_open_floors_is_shut_as_a_link_and_its_floors_stay_open() {
        use crate::v026g::bots::traps::{OWN_TRAP_CLEAR_M, route_keeps_clear};
        let (grid, from, to) = lip_drop();
        let (top, low) = (grid.position(from), grid.position(to));
        let length = top.distance_xz(low);
        assert!(length > 1.6, "a leg longer than the trap's offset: {length}");
        let along = Vec3::new((top.x - low.x) / length, 0.0, (top.z - low.z) / length);
        let trap = Vec3::new(low.x + along.x * 1.6, low.y, low.z + along.z * 1.6);
        let field = TrapField::round_within(vec![trap], &grid, OWN_TRAP_CLEAR_M).shutting_links(&grid);
        assert!(field.open(from) && field.open(to), "both ends open");
        let all = field.links().all().expect("the links shut");
        assert!(all.shut_walk_is(from, to), "{:?}", all.shut_walk_pairs());
        // Each pair shut is a link of the grid, from its start to its end.
        for &(a, b) in all.shut_walk_pairs() {
            assert!(grid.off_links().iter().any(|l| l.from == a && l.to == b), "{a} -> {b} is no link the grid has");
        }
        // The check refuses the same leg, walked from far off to a goal far off.
        let (far, goal) = (Vec3::new(0.0, 4.0, 2.0), Vec3::new(19.0, 2.0, 2.0));
        assert!(!route_keeps_clear(&[top, low], &[trap], far, Some(goal), OWN_TRAP_CLEAR_M));
        // A search between far ends keeps off it, with a stuck walk set after the trap links as well.
        let far_n = grid.locate(far, 1.5).unwrap();
        let stuck = (far_n, far_n + 1);
        let filter = RouteFilter::open()
            .shutting_trap_links(field.links())
            .with_trap_ends(far, Some(goal))
            .shutting_walks(Some(Arc::new(mapdata::regions::ShutWalks::shut_walks_of(vec![stuck]))));
        let walks = filter.walks().expect("walks shut");
        assert!(walks.shut_walk_is(from, to) && walks.shut_walk_is(stuck.0, stuck.1), "{:?}", walks.shut_walk_pairs());
        // A search that reached the drop's start met a shut trap link; one that never came to any start did not.
        assert!(filter.met_trap_links(|node| node == from));
        assert!(!filter.met_trap_links(|_| false));
        // A trap 4 m to the side shuts no link.
        let side = TrapField::round_within(vec![trap + Vec3::new(0.0, 0.0, 4.0)], &grid, OWN_TRAP_CLEAR_M).shutting_links(&grid);
        assert!(side.links().all().is_none_or(|all| !all.shut_walk_is(from, to)));
    }

    /// [shut links] A body on the lip 0.3 m (in xz) from its own trap 2 m below, the drop landing 2 m or more off it: the route check
    /// lets the drop through from there (its clearance leaving the disc is the feet's own distance less the slack), so the search
    /// from there keeps it open; from far off to a far goal, or to a guard's spot 1.3 m from the trap (the check's need 1.05 m, the
    /// drop 0.3 m off), it is shut. For every link the field holds and each of those ends, the search's verdict is the check's.
    #[test]
    fn trap_links_are_shut_for_a_search_exactly_where_the_route_check_refuses_them() {
        use crate::v026g::bots::traps::{OWN_TRAP_CLEAR_M, route_keeps_clear};
        let (grid, from, to) = lip_drop();
        let (top, low) = (grid.position(from), grid.position(to));
        let length = top.distance_xz(low);
        let along = Vec3::new((top.x - low.x) / length, 0.0, (top.z - low.z) / length);
        // Behind the lip's edge, under it, on the landing's height.
        let trap = Vec3::new(top.x + along.x * 0.3, low.y, top.z + along.z * 0.3);
        let field = TrapField::round_within(vec![trap], &grid, OWN_TRAP_CLEAR_M).shutting_links(&grid);
        assert!(field.open(from) && field.open(to), "both ends open");
        let all = field.links().all().expect("the field's links");
        assert!(all.shut_walk_is(from, to), "the field's links hold the drop");
        let (far, goal) = (Vec3::new(0.0, 4.0, 2.0), Vec3::new(19.0, 2.0, 2.0));
        let guard = Vec3::new(trap.x + along.x * 1.3, top.y, trap.z + along.z * 1.3);
        let shut = |feet: Vec3, goal: Vec3, a: NodeId, b: NodeId| field.links().for_ends(Some(feet), Some(goal)).is_some_and(|w| w.shut_walk_is(a, b));
        assert!(shut(far, goal, from, to), "far ends: shut");
        assert!(!shut(top, goal, from, to), "from the lip: open");
        assert!(shut(far, guard, from, to), "to the guard's spot: shut, the check's need 1.05 m");
        for (feet, goal) in [(far, goal), (top, goal), (far, guard), (top, guard)] {
            for &(a, b) in all.shut_walk_pairs() {
                let refused = !route_keeps_clear(&[grid.position(a), grid.position(b)], &[trap], feet, Some(goal), OWN_TRAP_CLEAR_M);
                assert_eq!(shut(feet, goal, a, b), refused, "link {a} -> {b}, feet {feet:?}, goal {goal:?}");
            }
        }
        // Through the filter, by the ends it is given.
        let walks = |feet: Vec3| RouteFilter::open().shutting_trap_links(field.links()).with_trap_ends(feet, Some(goal)).walks();
        assert!(walks(top).is_none_or(|w| !w.shut_walk_is(from, to)));
        assert!(walks(far).is_some_and(|w| w.shut_walk_is(from, to)));
        // With no ends: as from far off.
        assert!(RouteFilter::open().shutting_trap_links(field.links()).walks().is_some_and(|w| w.shut_walk_is(from, to)));
    }

    #[test]
    fn keep_off_shuts_the_floors_to_its_hard_metres_and_the_ring_outside_them() {
        let s = Scenario::field(Mode::TeamDeathmatch);
        let grid = &s.tactics.world.grid;
        let trap = Vec3::new(25.0, 0.0, 10.0);
        let mut list = TrapList::default();
        list.promise(0, trap, 1_000);
        let near = |r0: f32, r1: f32| -> Vec<NodeId> {
            let area = [trap.x - r1, trap.z - r1, trap.x + r1, trap.z + r1];
            grid.floors_in(area)
                .filter(|&n| {
                    let d = grid.position(n).distance_xz(trap);
                    d > r0 && d <= r1 && (grid.position(n).y - trap.y).abs() < 1.0
                })
                .collect()
        };
        // The default: reach FIELD_M, the same field as before.
        let narrow = TrapField::of_ringed(&list, grid, 1.3);
        assert!((narrow.reach() - FIELD_M).abs() < 1e-6);
        // keep_off 1.3 m: every floor within 1.3 m shut, beyond open; no ring left inside it.
        let wide = TrapField::of_ringed_within(&list, grid, 1.3, 1.3);
        assert!((wide.reach() - 1.3).abs() < 1e-6 && !wide.has_ring());
        let band = near(FIELD_M, 1.3);
        assert!(!band.is_empty());
        assert!(band.iter().all(|&n| !wide.open(n) && narrow.open(n)));
        assert!(near(1.3, 3.0).iter().all(|&n| wide.open(n)));
        // Its hits are its reach: a leg 1.0 m off hits the wide field, not the narrow one.
        let leg = |z: f32| [Vec3::new(20.0, 0.0, z), Vec3::new(30.0, 0.0, z)];
        assert!(wide.hits(&leg(11.0)) && !narrow.hits(&leg(11.0)));
        assert!(!wide.hits(&leg(11.4)));
        // A ring wider than the reach stays the soft band outside it.
        let ringed = TrapField::of_ringed_within(&list, grid, 2.0, 1.3);
        assert!(ringed.has_ring());
        assert!(near(1.3, 2.0).iter().all(|&n| ringed.open(n) && !ringed.ring_open(n)));
        // A search along the trap's row keeps 1.3 m off it.
        let from = grid.locate(Vec3::new(15.0, 0.0, 10.0), 1.0).unwrap();
        let to = grid.locate(Vec3::new(35.0, 0.0, 10.0), 1.0).unwrap();
        let rule = Arc::new(wide);
        let filter = RouteFilter::open().with_floors(move |node| rule.open(node));
        let round = s.tactics.route_nodes(from, to, 0, Some(0), false, &filter).expect("a route");
        let points: Vec<Vec3> = round.points().iter().map(|p| p.at).collect();
        assert!(off_route_m(&points, trap) >= 1.3 - 0.3, "{:?}", points);
    }

    #[test]
    fn a_sync_says_which_of_the_teams_traps_went_off() {
        let at = Vec3::new(30.0, 0.0, 10.0);
        let mut list = TrapList::default();
        list.promise(3, at, 100_000);
        assert!(
            list.sync(103_000, &[world_trap(at, TrapState::Armed, 100_300)], MATCH_M)
                .is_empty()
        );
        assert_eq!(
            list.sync(110_000, &[world_trap(at, TrapState::Fired, 100_300)], MATCH_M),
            vec![at]
        );
        // Once: the next world still showing it fired says nothing.
        assert!(
            list.sync(112_000, &[world_trap(at, TrapState::Fired, 100_300)], MATCH_M)
                .is_empty()
        );
        // A promise first shown already fired is a trap that went off.
        let mut list = TrapList::default();
        list.promise(3, at, 100_000);
        assert_eq!(
            list.sync(105_000, &[world_trap(at, TrapState::Fired, 100_200)], MATCH_M)
                .len(),
            1
        );
    }

    #[test]
    fn an_empty_field_hits_nothing_and_opens_everything() {
        let field = TrapField::default();
        assert!(field.is_empty() && field.open(7));
        assert!(!field.hits(&[Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0)]));
    }
}
