//! A battery carrier's static way home from a stand: its search, the pits it may start in, the ways kept for the map, and the
//! forecast read off one.

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Vec3;

use super::super::path;
use super::super::route_filter::RouteFilter;
use super::{Access, CROSS_MAX_M, CROSS_MPS, LOCATE_M, Tactics};

/// [pit carry] Floors of the zones on all match round a carrier's stand its way home may cross ([`Tactics::carrier_pit`]), at
/// most: the carriers' queue's slice a poll (`carrier_ahead::POPS_A_POLL`, about 3 ms to find them), a disc of some 12 m round
/// the stand where all are such floors.
pub(super) const CARRIER_PIT_FLOORS: usize = super::super::carrier_ahead::POPS_A_POLL;
/// [pit carry] A pit's floors lie within this walk of its stand, metres: the crossings' bound on a walk through zones on all
/// match ([`CROSS_MAX_M`]), one value for every map.
pub(super) const CARRIER_PIT_WALK_M: f32 = CROSS_MAX_M;
/// [pit carry] What a pool's whole loss counts on a carrier's way home over its pit's floors ([`Tactics::carrier_pit`]), metres:
/// as the cheapest entry's ([`zone_search`](super::super::zone_search)), so the way leaves the zones where they hurt least, then is the
/// shortest.
const CARRIER_PIT_DAMAGE_M: f32 = 1_000.0;
/// [pit carry] Stands whose pits a match keeps ([`Tactics::carrier_pit`]), at most: the batteries' stands of a map.
const CARRIER_PITS_KEPT: usize = 32;

/// [bot traps] A carry home as it is forecast ([`Tactics::carrier_forecast`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct HomeCarry {
    /// Where the battery is taken, and where it goes.
    pub(crate) stand: Vec3,
    pub(crate) home: Vec3,
    /// When it is taken, the match's clock, ms.
    pub(crate) taken: u32,
    /// The carrier's map side.
    pub(crate) side: Option<i32>,
    /// How fast it walks, m/s.
    pub(crate) speed: f32,
    /// How long it may wait for a zone to switch off, ms.
    pub(crate) max_hold_ms: u32,
}

/// [pit carry] Where a carrier's static way starts ([`Tactics::carrier_static_way`]).
#[derive(Clone)]
pub(super) enum CarrierStart {
    /// On a floor the way may cross.
    Dry,
    /// In zones that never switch off: the floors of those zones round the stand the way may cross ([`Tactics::carrier_pit`]),
    /// sorted.
    Pit(Arc<[NodeId]>),
}

/// [pit carry] The carriers' ways home this match's searches made from a stand in zones on all match, for the ways' line:
/// found, with no way (no way out of the pit, or none home from it), the longest walk out of the pit, m; the carries from such
/// stands the bots' own pools refused (`carry_forecast`: at the fetch, at the take) and those taken at the take.
#[derive(Clone, Copy, Debug, Default)]
struct CarrierPits {
    out: u32,
    shut: u32,
    longest_m: f32,
    refused_fetch: u32,
    refused_take: u32,
    taken: u32,
}

/// [pit carry] The ways' line lists at most this many ways from pits (stand, side, walk out).
const CARRIER_PIT_WAYS_LISTED: usize = 24;
/// [pit carry] A place's pit carry verdict asked again within this many ms of its last ask is the same fetch or take
/// ([`Tactics::count_pit_carry`]).
const PIT_VERDICT_GAP_MS: u32 = 10_000;

/// [pit carry] What a stand's pit is kept by: the stand's floor, the side, the zones that never switch off
/// (`carrier_home::fixed_key`).
type PitKey = (NodeId, Option<i32>, u64);

/// [pit carry] A match's pits ([`Tactics::carrier_pit`]) by [`PitKey`] ([`CARRIER_PITS_KEPT`], the oldest out first), and what
/// the ways from pits found.
#[derive(Default)]
pub(super) struct CarrierPitsKept {
    pits: Vec<(PitKey, CarrierStart)>,
    counts: CarrierPits,
    /// The first [`CARRIER_PIT_WAYS_LISTED`] ways searched from pits: the stand, the side, the walk out (m; none: no way).
    ways: Vec<(Vec3, Option<i32>, Option<f32>)>,
    /// [pit carry] Each place's last pit carry verdict counted ([`Tactics::count_pit_carry`]): the stand's floor, at the take,
    /// refused, and when it was last asked.
    verdicts: Vec<(super::super::view::Place, NodeId, bool, bool, u32)>,
}

impl Tactics {
    /// [bot traps] A carrier's way home from `stand` to `home` for side `side` over the floors open all match: off the other
    /// sides' spawn areas and the zones that never switch off, without sprint and no jump above the standing jump; its floors'
    /// points, the stand first (`carrier_home.rs`). [pit carry] From a stand inside zones that never switch off, the way also
    /// crosses those zones' floors round the stand ([`Self::carrier_pit`]), each priced by its hit, and no other floor of such
    /// a zone: the carrier walks out of the zones it took the battery in where they hurt least, and never into one. The search's
    /// path itself, never pulled straight (a pull spends walk ticks the poll's other routes share). Kept per stand, home, side
    /// and the zones that never switch; searched when not kept and `search` (one whole search), else none; none too with no
    /// floor at either end. `Some(None)`: no such way.
    pub fn carrier_static_way(
        &self,
        stand: Vec3,
        home: Vec3,
        side: Option<i32>,
        search: bool,
    ) -> Option<super::super::carrier_home::Way> {
        let key = self.carrier_key(stand, home, side)?;
        let kept = self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).get(key);
        self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).count(key, kept.as_ref().map(|(_, origin)| *origin));
        if let Some((way, _)) = kept {
            return Some(way);
        }
        if !search {
            return None;
        }
        // [carrier ahead] Named in the bench (`bench_cpu::named_ns`): a whole search in a think.
        #[cfg(test)]
        let cpu = super::super::cpu_time::thread();
        let found = match self.carrier_search_begin(key) {
            Ok(mut search) => {
                let mut iters = usize::MAX;
                // An unbounded step ends the search.
                self.carrier_search_step(key, &mut search, &mut iters)
                    .unwrap_or(mapdata::grid::Search::NoWay)
            }
            Err(answered) => answered,
        };
        let way = match found {
            mapdata::grid::Search::Found(path) => Some(self.carrier_points(key, &path)),
            mapdata::grid::Search::NoWay | mapdata::grid::Search::TooFar => None,
        };
        self.count_carrier_pit(key, way.is_some());
        #[cfg(test)]
        super::super::carrier_home::cpu::add_think(super::super::cpu_time::thread().saturating_sub(cpu).as_nanos() as u64);
        self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).put(key, way.clone(), super::super::carrier_home::Origin::Think);
        self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).searched += 1;
        Some(way)
    }

    /// [carrier ahead] The key [`Self::carrier_static_way`] keeps the way from `stand` to `home` for side `side` by: the floors
    /// under both ends, the side, the zones that never switch off. None with no floor at either end.
    pub(crate) fn carrier_key(&self, stand: Vec3, home: Vec3, side: Option<i32>) -> Option<super::super::carrier_home::Key> {
        let grid = &self.world.grid;
        Some(super::super::carrier_home::Key {
            stand: grid.locate(stand, 1.5)?,
            home: grid.locate(home, LOCATE_M)?,
            side,
            fixed: super::super::carrier_home::fixed_key(&self.hazards.fixed_zones()),
        })
    }

    /// The floors a carrier's static way may cross for side `side`: off the other sides' spawn areas, out of the zones that
    /// never switch off.
    fn carrier_floor_ok(&self, node: NodeId, side: Option<i32>) -> bool {
        self.spawn_ok(node, side, false) && !self.hazards.fixed_at(node)
    }

    /// [pit carry] Whether a carrier's stand `stand` lies in a pit: on a floor of zones that never switch off, off the other
    /// sides' spawn areas. The one test of the static way's search ([`Self::carrier_pit`]), the ways' counts, the forecast and
    /// the per-bot price (`plays::collect::carry_forecast`). A stand in another side's spawn area is no pit (no carrier walks
    /// out of there either way).
    pub(crate) fn pit_stand(&self, stand: NodeId, side: Option<i32>) -> bool {
        self.hazards.fixed_at(stand) && self.spawn_ok(stand, side, false)
    }

    /// A carrier's reach: no sprint, no jump above the standing jump.
    fn carrier_reach() -> mapdata::grid::Reach {
        RouteFilter::open().without_sprint(Some(mapdata::grid::STANDING_JUMP_M)).reach()
    }

    /// A static way's points: its floors' positions, the stand first. [pit carry] From a stand in a pit, the longest walk out of
    /// it is counted for the ways' line.
    fn carrier_points(
        &self,
        key: super::super::carrier_home::Key,
        path: &mapdata::grid::Path,
    ) -> Arc<Vec<Vec3>> {
        let grid = &self.world.grid;
        if let CarrierStart::Pit(pit) = self.carrier_start(key) {
            // The walk in the pit's floors along the whole way, wherever the way crosses them (it may leave them and come back).
            let walk_m: f32 = path
                .nodes
                .windows(2)
                .filter(|w| pit.binary_search(&w[0]).is_ok() || pit.binary_search(&w[1]).is_ok())
                .map(|w| (grid.position(w[1]) - grid.position(w[0])).length())
                .sum();
            let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
            kept.counts.longest_m = kept.counts.longest_m.max(walk_m);
            if kept.ways.len() < CARRIER_PIT_WAYS_LISTED {
                kept.ways.push((grid.position(key.stand), key.side, Some(walk_m)));
            }
        }
        Arc::new(path.nodes.iter().map(|&n| grid.position(n)).collect::<Vec<_>>())
    }

    /// [pit carry] Counts a way searched from a stand in a pit for the ways' line: found or not.
    fn count_carrier_pit(&self, key: super::super::carrier_home::Key, found: bool) {
        if !self.pit_stand(key.stand, key.side) {
            return;
        }
        let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
        if found {
            kept.counts.out += 1;
        } else {
            kept.counts.shut += 1;
            if kept.ways.len() < CARRIER_PIT_WAYS_LISTED {
                kept.ways.push((self.world.grid.position(key.stand), key.side, None));
            }
        }
    }

    /// [pit carry] Counts a bot's carry from a stand in a pit priced by its pools (`plays::collect::carry_forecast`): at the
    /// take or the fetch, refused or not (only the takes are counted then).
    pub(crate) fn count_pit_carry(&self, place: super::super::view::Place, stand: NodeId, now: u32, take: bool, refused: bool) {
        let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
        // Once a fetch or take: the same verdict asked again tick after tick (a take asks it every think in reach) is the same
        // one until the place asks another or none for `PIT_VERDICT_GAP_MS`.
        let same = kept.verdicts.iter_mut().find(|v| v.0 == place);
        let new = match same {
            Some(v) => {
                let new = (v.1, v.2, v.3) != (stand, take, refused) || now.saturating_sub(v.4) > PIT_VERDICT_GAP_MS;
                *v = (place, stand, take, refused, now);
                new
            }
            None => {
                kept.verdicts.push((place, stand, take, refused, now));
                true
            }
        };
        if !new {
            return;
        }
        let c = &mut kept.counts;
        match (take, refused) {
            (false, true) => c.refused_fetch += 1,
            (true, true) => c.refused_take += 1,
            (true, false) => c.taken += 1,
            (false, false) => {}
        }
    }

    /// [pit carry] Where a carrier's static way for `key` starts, if known without working out its pit: dry, or its pit kept
    /// for the match. None: a pit stand whose pit is not worked out yet ([`Self::carrier_start`] works it out).
    pub(super) fn carrier_start_known(&self, key: super::super::carrier_home::Key) -> Option<CarrierStart> {
        if !self.pit_stand(key.stand, key.side) {
            return Some(CarrierStart::Dry);
        }
        let id: PitKey = (key.stand, key.side, key.fixed);
        self.carrier_pits
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pits
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, start)| start.clone())
    }

    /// [pit carry] Whether `node` is a floor of `key`'s stand's pit as worked out for the match ([`Self::carrier_pit`]; false
    /// before it is worked out, and for a dry stand).
    pub(crate) fn carrier_pit_has(&self, key: super::super::carrier_home::Key, node: NodeId) -> bool {
        matches!(self.carrier_start_known(key), Some(CarrierStart::Pit(pit)) if pit.binary_search(&node).is_ok())
    }

    /// [pit carry] Where a carrier's static way for `key` starts ([`CarrierStart`]), its pit kept for the match.
    fn carrier_start(&self, key: super::super::carrier_home::Key) -> CarrierStart {
        if let Some(start) = self.carrier_start_known(key) {
            return start;
        }
        let id: PitKey = (key.stand, key.side, key.fixed);
        let start = self
            .carrier_pit(key.stand, key.side)
            .map_or(CarrierStart::Dry, CarrierStart::Pit);
        let mut kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
        if kept.pits.len() >= CARRIER_PITS_KEPT {
            kept.pits.remove(0);
        }
        kept.pits.push((id, start.clone()));
        start
    }

    /// [pit carry] The pit of a carrier's stand `stand` for side `side`: the floors of the zones that never switch off a walk
    /// with the carrier's reach gets to from the stand without leaving them (none a floor its static way may cross,
    /// [`Self::carrier_floor_ok`]), off the other sides' spawn areas, the stand among them: those within a walk of
    /// [`CARRIER_PIT_WALK_M`] (the crossings' bound), nearest first, at most [`CARRIER_PIT_FLOORS`], so a stand deep in a wide
    /// zone has no floor out next to its pit and no way, as before. Sorted.
    /// None when the stand is no pit stand ([`Self::pit_stand`]).
    ///
    /// A human carrier takes a battery standing in such zones and walks out of them. Before, a carrier's way had to start on a
    /// floor out of them, so the map kept no way home from any stand in them, and no bot of either team took such a battery.
    pub(super) fn carrier_pit(&self, stand: NodeId, side: Option<i32>) -> Option<Arc<[NodeId]>> {
        if !self.pit_stand(stand, side) {
            return None;
        }
        let grid = &self.world.grid;
        let reach = Self::carrier_reach();
        // Nearest first by the walk's metres (millimetres, so the heap orders them): a floor is in the pit once its nearest walk
        // from the stand is found, within the crossings' bound.
        let bound_mm = (CARRIER_PIT_WALK_M * 1_000.0) as u32;
        let mut best = std::collections::HashMap::from([(stand, 0u32)]);
        let mut pit = Vec::new();
        let mut queue = std::collections::BinaryHeap::from([std::cmp::Reverse((0u32, stand))]);
        while let Some(std::cmp::Reverse((mm, a))) = queue.pop() {
            if best.get(&a).is_some_and(|&b| b < mm) {
                continue;
            }
            pit.push(a);
            if pit.len() >= CARRIER_PIT_FLOORS {
                break;
            }
            for (b, kind) in grid.links(a) {
                if self.carrier_floor_ok(b, side)
                    || !self.spawn_ok(b, side, false)
                    || !grid.link_cost_reaching(a, b, kind, reach).is_finite()
                {
                    continue;
                }
                let to = mm.saturating_add(((grid.position(b) - grid.position(a)).length() * 1_000.0) as u32);
                if to > bound_mm || best.get(&b).is_some_and(|&b| b <= to) {
                    continue;
                }
                best.insert(b, to);
                queue.push(std::cmp::Reverse((to, b)));
            }
        }
        let mut floors = pit;
        floors.sort_unstable();
        Some(floors.into())
    }

    /// [carrier ahead] Whether a way is kept for `key` (a think's or the queue's).
    pub(crate) fn carrier_way_kept(&self, key: super::super::carrier_home::Key) -> bool {
        self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).has(key)
    }

    /// [carrier ahead] [`Self::carrier_static_way`]'s search for `key` set up in slices ([`mapdata::grid::SlicedSearch`], as
    /// [`WalkGrid::path_where_reaching`] sets it up): `Err` when it is answered at once.
    pub(crate) fn carrier_search_begin(&self, key: super::super::carrier_home::Key) -> Result<mapdata::grid::SlicedSearch, mapdata::grid::Search> {
        self.world.grid.start_search_reaching(key.stand, key.home, usize::MAX, Self::carrier_reach())
    }

    /// [carrier ahead] A slice of `key`'s search: at most `iters` floors popped (taken off it), its floors' test and weight
    /// those of [`Self::carrier_static_way`]'s search. The answer once it ends.
    pub(crate) fn carrier_search_step(
        &self,
        key: super::super::carrier_home::Key,
        search: &mut mapdata::grid::SlicedSearch,
        iters: &mut usize,
    ) -> Option<mapdata::grid::Search> {
        // [pit carry] A pit not worked out yet is worked out only with a whole poll's floors left (the queue's slice a poll,
        // `carrier_ahead::POPS_A_POLL`, what each poll starts with), and its floors are charged to them: a poll works out one pit at most, never one per search it
        // begins after cheap ones ended.
        let start = match self.carrier_start_known(key) {
            Some(start) => start,
            None if *iters < super::super::carrier_ahead::POPS_A_POLL => {
                *iters = 0;
                return None;
            }
            None => {
                let start = self.carrier_start(key);
                if let CarrierStart::Pit(pit) = &start {
                    *iters = iters.saturating_sub(pit.len());
                }
                start
            }
        };
        match start {
            CarrierStart::Pit(pit) => {
                let in_pit = |node: NodeId| pit.binary_search(&node).is_ok();
                search.step(
                    &self.world.grid,
                    |node| self.carrier_floor_ok(node, key.side) || in_pit(node),
                    |node| {
                        if in_pit(node) {
                            1.0 + self.hazards.cost_per_s(node, None).most()
                                / CROSS_MPS
                                * CARRIER_PIT_DAMAGE_M
                        } else {
                            1.0
                        }
                    },
                    iters,
                )
            }
            CarrierStart::Dry => search.step(
                &self.world.grid,
                |node| self.carrier_floor_ok(node, key.side),
                |_| 1.0,
                iters,
            ),
        }
    }

    /// [carrier ahead] Keeps the queue's answer for `key` as [`Self::carrier_static_way`] keeps its own: the path's points, or
    /// no way. Not kept when the zones that never switch off are not those of the key now (the search read other floors).
    pub(crate) fn keep_carrier_ahead(&self, key: super::super::carrier_home::Key, found: mapdata::grid::Search) {
        if super::super::carrier_home::fixed_key(&self.hazards.fixed_zones()) != key.fixed {
            return;
        }
        let way = match found {
            mapdata::grid::Search::Found(path) => Some(self.carrier_points(key, &path)),
            mapdata::grid::Search::NoWay | mapdata::grid::Search::TooFar => None,
        };
        self.count_carrier_pit(key, way.is_some());
        self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner()).put(key, way, super::super::carrier_home::Origin::Ahead);
    }

    /// [carrier ahead] What the ways' asks found (the tests').
    #[cfg(test)]
    pub(crate) fn carrier_way_counts(&self) -> super::super::carrier_home::Asks {
        self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// [carrier ahead] The ways' line: the asks and what served them, the ways kept and their bytes.
    #[cfg(test)]
    pub(crate) fn carrier_ways_line(&self) -> String {
        let c = self.carrier_asks.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let ways = self.base.carrier_ways.lock().unwrap_or_else(|e| e.into_inner());
        let grid = &self.world.grid;
        let misses: Vec<String> = c
            .missed_keys
            .iter()
            .map(|key| {
                format!(
                    "stand {} home {} side {:?} (the nearest kept key differs in {})",
                    super::super::nav_log::at(grid.position(key.stand)),
                    super::super::nav_log::at(grid.position(key.home)),
                    key.side,
                    ways.nearest_differs(*key).join(", ")
                )
            })
            .collect();
        let (pits, pit_ways) = {
            let kept = self.carrier_pits.lock().unwrap_or_else(|e| e.into_inner());
            let ways: Vec<String> = kept
                .ways
                .iter()
                .map(|(at, side, out)| {
                    format!(
                        "{} side {side:?} {}",
                        super::super::nav_log::at(*at),
                        out.map_or("none".to_owned(), |m| format!("{m:.1} m"))
                    )
                })
                .collect();
            (kept.counts, ways.join(", "))
        };
        format!(
            "carriers' ways home: asks served by a think's way {}, by one made ahead {}, not kept {} (searched in a think {}); the map's ways {} ({} KB); [pit carry] from stands in zones on all match {} (the longest walk out {:.1} m), none {}; refused by the bot's pools at the fetch {}, at the take {}; taken from a pit {}; ways from pits [{}]; first misses: [{}]",
            c.kept,
            c.ahead,
            c.missed,
            c.searched,
            ways.len(),
            ways.bytes() / 1024,
            pits.out,
            pits.longest_m,
            pits.shut,
            pits.refused_fetch,
            pits.refused_take,
            pits.taken,
            pit_ways,
            misses.join("; ")
        )
    }

    /// [bot traps] The forecast of a carry of side `side` from `stand`, the battery taken at `taken`, home to `home` at
    /// `speed` m/s, holds of at most `max_hold_ms` (`carrier_home::forecast`): over [`Self::carrier_static_way`] (searched
    /// when `search`), the zones' schedule (`Hazards`) as the carrier gets to each floor, and for a shut one the drive's
    /// search for a way round it then ([`path::way_exists`] with [`Self::start_route`]'s tests for the carrier: one search, at
    /// a shut floor only). [pit carry] On a way from a stand in zones that never switch off, those zones shut none of its
    /// floors (the carrier stands in them already and its way crosses no others); the zones that switch and the live fields do.
    /// None when the static way is not kept and not searched, or with no floor at either end.
    pub(crate) fn carrier_forecast(&self, carry: &HomeCarry, search: bool) -> Option<super::super::carrier_home::Forecast> {
        self.carrier_forecast_way(carry, search).map(|(forecast, _)| forecast)
    }

    /// [pit carry] [`Self::carrier_forecast`] with the static way it went over (none when there is none): a price of the walk
    /// out reads the very way the forecast read, never a second read of the store.
    pub(crate) fn carrier_forecast_way(
        &self,
        carry: &HomeCarry,
        search: bool,
    ) -> Option<(super::super::carrier_home::Forecast, Option<Arc<Vec<Vec3>>>)> {
        let HomeCarry { stand, home, taken, side, speed, max_hold_ms } = *carry;
        use super::super::carrier_home::{forecast, Floors, Forecast};
        let Some(way) = self.carrier_static_way(stand, home, side, search)? else {
            return Some((
                Forecast::Refuse { at: None, reached: taken, opens: None, why: super::super::carrier_home::RefuseWhy::Way },
                None,
            ));
        };
        struct Carry<'a> {
            tactics: &'a Tactics,
            home: NodeId,
            side: Option<i32>,
            filter: RouteFilter,
            /// [pit carry] The way starts in zones that never switch off: those shut none of its floors.
            from_pit: bool,
        }
        impl Carry<'_> {
            /// [`Hazards::allowed_for`], but for the zones that never switch off on a way from a pit.
            fn dry(&self, node: NodeId, t: u32, ms: u32) -> bool {
                let hazards = &self.tactics.hazards;
                if !self.from_pit {
                    return hazards.allowed_for(node, t, ms);
                }
                hazards
                    .zones_at(node)
                    .filter(|zone| zone.switches())
                    .all(|zone| zone.activity.off_for(t, ms))
                    && hazards.live.allowed_for(node, t, ms)
            }
        }
        impl Floors for Carry<'_> {
            fn node(&self, p: Vec3) -> Option<NodeId> {
                self.tactics.world.grid.locate(p, 1.0)
            }
            fn open(&self, node: NodeId, t: u32) -> bool {
                self.dry(node, t, self.tactics.hazards.pass_ms)
            }
            fn opens(&self, node: NodeId, t: u32) -> Option<u32> {
                self.tactics.hazards.gate_end(node, t)
            }
            fn dry_for(&self, node: NodeId, t: u32, ms: u32) -> bool {
                self.dry(node, t, ms)
            }
            fn way_round(&self, from: Vec3, t: u32) -> bool {
                let tactics = self.tactics;
                let grid = &tactics.world.grid;
                let Some(start) = grid.locate(from, 1.5) else {
                    return false;
                };
                let key = super::super::carrier_home::RoundKey { from: start, home: self.home, side: self.side, hazards: tactics.hazards.version() };
                if let Some(round) = tactics.carrier_rounds.lock().unwrap_or_else(|e| e.into_inner()).get(key, t) {
                    return round;
                }
                let legs = tactics.band_legs(start, self.home);
                #[cfg(test)]
                let _asker = path::slowest::Scope::label("Tactics carrier way_round");
                let round = path::way_exists(
                    tactics.ground(),
                    start,
                    self.home,
                    |node| tactics.route_floor_open(node, Access { time: t, side: self.side, objective: false }, from, &self.filter, &legs),
                    |region| tactics.route_region_open(region, Access { time: t, side: self.side, objective: false }, from, &self.filter, &legs),
                    self.filter.reach(),
                    self.filter.walks().as_deref(),
                );
                tactics.carrier_rounds.lock().unwrap_or_else(|e| e.into_inner()).put(key, round, t);
                round
            }
        }
        let carry = Carry {
            tactics: self,
            home: self.world.grid.locate(home, LOCATE_M)?,
            side,
            filter: RouteFilter::open().without_sprint(Some(mapdata::grid::STANDING_JUMP_M)),
            from_pit: self.carrier_key(stand, home, side).is_some_and(|key| self.pit_stand(key.stand, side)),
        };
        let verdict = forecast(&way, taken, speed, max_hold_ms, &carry);
        Some((verdict, Some(way)))
    }
}
