//! A map's base ([`TacticsBase`]): what is made of the map once, off the match loop, written to its built file and read back
//! ([`TacticsBase::build`], [`TacticsBase::write`], [`TacticsBase::read`]). What these make is the built file's content: a change
//! of it is a new [`TACTICS_ALGO`].

use std::sync::Arc;

use mapdata::NodeId;
use mapdata::Vec3;
use mapdata::World;
use mapdata::regions::Regions;

use super::super::hazards::HazardMarks;
use super::super::hazards::Hazards;
use super::super::hazards::Marking;
use super::super::hazards::PASS_MS;
use super::super::path;
use super::{EXIT_CLEAR_M, LOCATE_M, SPAWN_AREA_M, SPAWN_BITS, TACTICS_ALGO, TacticsBase, WalkParts, progress, spawn_ok_in};

/// Fixed damage-zone rate (health/s; full health is 1.0) at or above which a zone kills fast enough
/// to warrant rim avoidance and extra lip-guard drop safety margin (`fire_dead_damage`, `death_damage_zone`, fatal pits).
const LETHAL_HIT_PS: f32 = 1.0;
/// Extra horizontal rim margin (m) around a fixed lethal damage zone's refused boundary
/// flagged in [`TacticsBase::near_lethal_zone`].
const LETHAL_RIM_M: f32 = 0.85;
/// Horizontal search radius (m) above a fixed lethal floor to catch drop-off links landing inside it.
const LETHAL_DROP_REACH_M: f32 = 1.5;

/// [exit fields at load] [`Tactics::exit_of`]'s fields by spawn rule ([`Tactics::spawn_ok`]: the side whose others' spawn areas
/// are refused, none when bound for their base), and how long they took to make (for the log).
#[derive(Default)]
pub(super) struct ExitFields {
    pub(super) fields: Vec<(Option<i32>, ExitField)>,
    built_ms: f32,
}

/// [`Tactics::exit_of`]'s field: each marked floor's way out.
pub(super) type ExitField = Arc<std::collections::HashMap<NodeId, NodeId>>;

/// [F4] The objective contract of `world`'s map (`mapdata::objective::Contract::build`) at the client's use ray, with the take's
/// own eye heights and look-down stop (`plays::collect::contract_inputs`); each row logged once (the map's table).
fn objective_contract(world: &World) -> mapdata::objective::Contract {
    let stands = mapdata::UseStands::build_ray(
        world,
        mapdata::stands::EYE_STANDING,
        mapdata::stands::EYE_CROUCHED,
        mapdata::stands::USE_RAY_CLIENT_M,
    );
    let started = std::time::Instant::now();
    let contract = mapdata::objective::Contract::build(world, &stands, &super::super::plays::collect::contract_inputs());
    log::info!(
        "objective contract: {} rows on {} floors in {} ms",
        contract.rows.len(),
        world.grid.len(),
        started.elapsed().as_millis()
    );
    for row in &contract.rows {
        log::info!("objective contract: {}", row.line(&world.grid));
    }
    contract
}

impl TacticsBase {
    /// Builds them: the hazard marks, the floors' labels, the regions, the
    /// bases' exits, the walker walls. 0.15-0.3 s on the big maps on a fast
    /// machine (the walker walls as much again), so off the match loop.
    pub fn build(world: Arc<World>, marking: impl Into<Marking>) -> Self {
        let hazards = Hazards::build(&world, marking);
        let grid = &world.grid;
        // The zones' set in the high bits, the sides' spawn areas in the low.
        let mut labels: Vec<u32> = (0..grid.len() as NodeId)
            .map(|node| u32::from(hazards.set_of(node).baked()) << SPAWN_BITS)
            .collect();
        for spawn in &world.map.spawns {
            let bit = 1u32 << (spawn.team.clamp(0, SPAWN_BITS as i32 - 1));
            let p = spawn.position;
            let area = [
                p.x - SPAWN_AREA_M,
                p.z - SPAWN_AREA_M,
                p.x + SPAWN_AREA_M,
                p.z + SPAWN_AREA_M,
            ];
            for node in grid.floors_in(area) {
                if grid.position(node).distance_xz(p) < SPAWN_AREA_M {
                    labels[node as usize] |= bit;
                }
            }
        }
        let regions = Regions::build(grid, Some(&labels));
        let hot = mapdata::grid::HotIndex::for_grid(grid);
        // Only the spawn areas are read from here on: the zones' set is
        // the hazards' own.
        let spawn_areas = labels.iter().map(|&label| label as u8).collect();
        drop(labels);
        let walkable = walkable_from_spawns(&world);
        let near_lethal_zone = near_lethal_zones(&world, &hazards);
        let progress = progress::Progress::build(&world.grid, &regions, &world.map.spawns);
        let walker_walls = super::super::body::walker_walls(&world);
        let contract = objective_contract(&world);
        let mut base = Self {
            walker_walls,
            contract,
            world,
            hazards,
            exits: Vec::new(),
            spawn_areas,
            regions,
            hot,
            walkable,
            near_lethal_zone,
            progress,
            exit_fields: ExitFields::default(),
            walk_parts: WalkParts::default(),
            carrier_ways: Default::default(),
            dead_links: Default::default(),
            walks: Default::default(),
        };
        base.exit_fields = base.exit_fields();
        base.walk_parts = WalkParts::build(&base.world.grid);
        let sides: Vec<i32> = {
            let mut sides: Vec<i32> = base.world.map.spawns.iter().map(|s| s.team).collect();
            sides.sort_unstable();
            sides.dedup();
            sides
        };
        for side in sides {
            let exits = base.find_exits(side);
            base.exits.push((side, exits));
        }
        base
    }

    /// [exit fields at load] The exit fields of every spawn rule a match asks ([`ExitFields`]): none (bound for the others'
    /// base), and each map side. The edge field is made once and shared by the rules.
    fn exit_fields(&self) -> ExitFields {
        let started = std::time::Instant::now();
        let edge = self.exit_field_edge();
        let mut rules: Vec<Option<i32>> = vec![None];
        for spawn in &self.world.map.spawns {
            if !rules.contains(&Some(spawn.team)) {
                rules.push(Some(spawn.team));
            }
        }
        let fields = rules.into_iter().map(|rule| (rule, Arc::new(self.exit_field(rule, &edge)))).collect();
        ExitFields { fields, built_ms: started.elapsed().as_secs_f32() * 1000.0 }
    }

    /// [`Tactics::exit_of`]'s field for the spawn rule `rule` (the side whose others' spawn areas are refused, [`Tactics::spawn_ok`]):
    /// each marked floor's way out. [zone exit clear] To a floor clear of the zones and the refused spawn floors by
    /// [`EXIT_CLEAR_M`] ([`Self::exit_field_clear`]); where none is reached, the edge's own floor as before.
    pub(super) fn exit_field(&self, rule: Option<i32>, edge: &std::collections::HashMap<NodeId, NodeId>) -> std::collections::HashMap<NodeId, NodeId> {
        let mut field = edge.clone();
        for (floor, out) in self.exit_field_clear(rule) {
            field.insert(floor, out);
        }
        field
    }

    /// [zone exit clear] Each marked floor's way out to a floor clear of the zones by [`EXIT_CLEAR_M`]: the floors no zone
    /// marks within it of a marked floor (by its links) are the zones' band, walked as the marked ones; the field is the
    /// breadth-first search inward from the floors past the band.
    fn exit_field_clear(&self, rule: Option<i32>) -> std::collections::HashMap<NodeId, NodeId> {
        let grid = &self.world.grid;
        let marked = |n: NodeId| self.hazards.set_of(n).baked() != 0;
        // Refused as an end: a zone's floor, or a spawn area the rule refuses (the field's end is any route's end).
        let refused = |n: NodeId| marked(n) || !spawn_ok_in(&self.spawn_areas, n, rule, false);
        // The band: the floors not refused within EXIT_CLEAR_M of a refused floor at its edge, by the links over them.
        let mut near: std::collections::HashSet<NodeId> = std::collections::HashSet::new();
        for a in (0..grid.len() as NodeId).filter(|&a| refused(a)) {
            if grid.links(a).all(|(b, _)| refused(b)) {
                continue;
            }
            let at = grid.position(a);
            let mut stack: Vec<NodeId> = grid.links(a).map(|(b, _)| b).filter(|&b| !refused(b)).collect();
            while let Some(b) = stack.pop() {
                if grid.position(b).distance_xz(at) > EXIT_CLEAR_M || !near.insert(b) {
                    continue;
                }
                stack.extend(grid.links(b).map(|(c, _)| c).filter(|&c| !refused(c)));
            }
        }
        let band = |n: NodeId| refused(n) || near.contains(&n);
        let mut field = std::collections::HashMap::new();
        let mut into: std::collections::HashMap<NodeId, Vec<NodeId>> = std::collections::HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        let mut floors: Vec<NodeId> = (0..grid.len() as NodeId).filter(|&a| refused(a)).collect();
        floors.extend(near.iter().copied());
        floors.sort_unstable();
        for &a in &floors {
            for (b, _) in grid.links(a) {
                if !grid.plans(a, b) {
                    continue;
                }
                if !band(b) {
                    if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                        entry.insert(b);
                        queue.push_back(a);
                    }
                } else {
                    into.entry(b).or_default().push(a);
                }
            }
        }
        while let Some(b) = queue.pop_front() {
            let out = field[&b];
            for &a in into.get(&b).map_or(&[][..], Vec::as_slice) {
                if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                    entry.insert(out);
                    queue.push_back(a);
                }
            }
        }
        field.retain(|&floor, _| marked(floor));
        field
    }

    /// The edge field: each marked floor's way out to the first unmarked floor (the field before [zone exit clear]).
    pub(super) fn exit_field_edge(&self) -> std::collections::HashMap<NodeId, NodeId> {
        let grid = &self.world.grid;
        let marked = |n: NodeId| self.hazards.set_of(n).baked() != 0;
        let mut field = std::collections::HashMap::new();
        // The marked floors each marked floor is a link from.
        let mut into: std::collections::HashMap<NodeId, Vec<NodeId>> =
            std::collections::HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        for a in (0..grid.len() as NodeId).filter(|&a| marked(a)) {
            for (b, _) in grid.links(a) {
                if !grid.plans(a, b) {
                    continue;
                }
                if !marked(b) {
                    if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                        entry.insert(b);
                        queue.push_back(a);
                    }
                } else {
                    into.entry(b).or_default().push(a);
                }
            }
        }
        while let Some(b) = queue.pop_front() {
            let out = field[&b];
            for &a in into.get(&b).map_or(&[][..], Vec::as_slice) {
                if let std::collections::hash_map::Entry::Vacant(entry) = field.entry(a) {
                    entry.insert(out);
                    queue.push_back(a);
                }
            }
        }
        field
    }

    /// [exit fields at load] The exit fields' rules and the ms they took to make (for the log).
    pub(super) fn exit_fields_line(&self) -> String {
        let floors: usize = self.exit_fields.fields.iter().map(|(_, f)| f.len()).sum();
        format!(
            "exit fields: {} rules, {} floor answers, made in {:.0} ms; walk-up parts: {} over {} floors, made in {:.0} ms",
            self.exit_fields.fields.len(),
            floors,
            self.exit_fields.built_ms,
            self.walk_parts.parts,
            self.walk_parts.part.len(),
            self.walk_parts.built_ms
        )
    }

    /// The marking it was built for ([`Marking`]).
    pub(crate) fn marking(&self) -> Marking {
        self.hazards.marking
    }

    /// [NV3] The map's list of links dead in earlier matches, as the server's store keeps it for the map (`maps::Cache::dead_links`,
    /// by [`Self::key`]): this base's matches take it and write to it in place of a list of the base's own.
    pub(crate) fn keep_dead_links(&mut self, list: super::super::dead_links::MapList) {
        self.dead_links = list;
    }

    /// The key of the base built for `margin` from the map file whose
    /// bytes digest to `map_file` (`mapdata::digest::Digest::bytes`: the
    /// map's zones, anomalies and spawns) on the grid of `grid_key`
    /// (`mapdata::grid_key`, of the triangles as this machine placed them:
    /// a base is never read onto another grid).
    pub(crate) fn key(map_file: u64, grid_key: u64, marking: impl Into<Marking>) -> u64 {
        let mut digest = mapdata::digest::Digest::new();
        digest.u32(TACTICS_ALGO);
        digest.u64(map_file);
        digest.u64(grid_key);
        marking.into().digest_into(&mut digest);
        digest.f32(SPAWN_AREA_M);
        digest.u32(SPAWN_BITS);
        digest.u32(PASS_MS);
        digest.finish()
    }

    /// Writes the base to `path` as the base of `key` (`mapdata::built`).
    pub(crate) fn write(&self, path: &std::path::Path, key: u64) -> Result<(), mapdata::Error> {
        mapdata::built::write(
            path,
            mapdata::built::TACTICS_MAGIC,
            key,
            self.digest(),
            |out| {
                self.hazards.marks().write_body(out)?;
                out.plain(&self.spawn_areas, |&bits| [bits])?;
                self.regions.write_body(out)?;
                out.plain(&self.walkable, |&bits| bits.to_le_bytes())?;
                out.plain(&self.exits, |(side, exits)| {
                    let mut bytes = [0u8; 8];
                    bytes[..4].copy_from_slice(&side.to_le_bytes());
                    bytes[4..].copy_from_slice(&(exits.len() as u32).to_le_bytes());
                    bytes
                })?;
                let points: Vec<Vec3> = self.exits.iter().flat_map(|(_, e)| e).copied().collect();
                out.plain(&points, |p| {
                    let mut bytes = [0u8; 12];
                    for (chunk, v) in bytes.as_chunks_mut::<4>().0.iter_mut().zip([p.x, p.y, p.z]) {
                        *chunk = v.to_bits().to_le_bytes();
                    }
                    bytes
                })
            },
        )
    }

    /// Reads the base of `key` on `world` (built for `margin`) that
    /// [`Self::write`] wrote: the zones are the world's own, the rest is
    /// read, checked index by index and then by the digest.
    pub(crate) fn read(
        path: &std::path::Path,
        key: u64,
        world: Arc<World>,
        marking: impl Into<Marking>,
    ) -> Result<Self, mapdata::Error> {
        let marking = marking.into();
        let zones = Hazards::zones_of(&world);
        let floors = world.grid.len();
        mapdata::built::read(
            path,
            mapdata::built::TACTICS_MAGIC,
            key,
            |input| {
                let marks = HazardMarks::read_body(input, floors, zones.len())?;
                let spawn_areas: Vec<u8> = input.plain(|[bits]: [u8; 1]| bits)?;
                let regions = Regions::read_body(input, floors)?;
                let walkable: Vec<u64> = input.plain(u64::from_le_bytes)?;
                let sides: Vec<(i32, u32)> = input.plain(|bytes: [u8; 8]| {
                    let (side, count) = bytes.split_at(4);
                    (
                        i32::from_le_bytes(side.try_into().expect("4 bytes")),
                        u32::from_le_bytes(count.try_into().expect("4 bytes")),
                    )
                })?;
                let points: Vec<Vec3> = input.plain(|bytes: [u8; 12]| {
                    let v = bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|chunk| f32::from_bits(u32::from_le_bytes(*chunk)))
                        .collect::<Vec<_>>();
                    Vec3::new(v[0], v[1], v[2])
                })?;
                let total: u64 = sides.iter().map(|&(_, count)| u64::from(count)).sum();
                if spawn_areas.len() != floors
                    || walkable.len() != floors.div_ceil(64)
                    || total != points.len() as u64
                {
                    return Err("tactics out of range".into());
                }
                let mut rest = points.as_slice();
                let exits = sides
                    .into_iter()
                    .map(|(side, count)| {
                        let (exits, after) = rest.split_at(count as usize);
                        rest = after;
                        (side, exits.to_vec())
                    })
                    .collect();
                let progress = progress::Progress::build(&world.grid, &regions, &world.map.spawns);
                let walker_walls = super::super::body::walker_walls(&world);
                let contract = objective_contract(&world);
                let hot = mapdata::grid::HotIndex::for_grid(&world.grid);
                let hazards = Hazards::with_marks(zones, Arc::new(marks), marking);
                let near_lethal_zone = near_lethal_zones(&world, &hazards);
                let mut base = Self {
                    walker_walls,
                    contract,
                    world,
                    hazards,
                    exits,
                    spawn_areas,
                    regions,
                    hot,
                    walkable,
                    near_lethal_zone,
                    progress,
                    exit_fields: ExitFields::default(),
                    walk_parts: WalkParts::default(),
                    carrier_ways: Default::default(),
                    dead_links: Default::default(),
                    walks: Default::default(),
                };
                base.exit_fields = base.exit_fields();
                base.walk_parts = WalkParts::build(&base.world.grid);
                Ok(base)
            },
            Self::digest,
        )
    }

    /// The progress of each region: two floods of the walk grid, made with
    /// the base (shared by the map's matches).
    pub(super) fn progress(&self) -> &progress::Progress {
        &self.progress
    }

    /// Bytes held, beyond the world (the walker walls when they are not the world's sight tree).
    pub(crate) fn memory_bytes(&self) -> usize {
        let walker_walls = if Arc::ptr_eq(&self.walker_walls, &self.world.sight) { 0 } else { self.walker_walls.memory_bytes() };
        walker_walls
            + self.contract.rows.len() * std::mem::size_of::<mapdata::objective::Row>()
            + self.hazards.marks().memory_bytes()
            + self.spawn_areas.len()
            + self.regions.memory_bytes()
            + self.hot.hot_bytes()
            + self.walkable.len() * 8
            + self.near_lethal_zone.len() * 8
            + self.walk_parts.part.len() * 4
            + self
                .exits
                .iter()
                .map(|(_, exits)| exits.len() * 12)
                .sum::<usize>()
    }

    /// What the tactics answer, as one number (`mapdata::digest`): the
    /// zones, their marks, the spawn areas, the regions, the walkable
    /// floors and the exits.
    /// Equal digests, equal answers.
    pub(crate) fn digest(&self) -> u64 {
        let mut digest = mapdata::digest::Digest::new();
        self.hazards.marking.digest_into(&mut digest);
        digest.u32(self.hazards.pass_ms);
        digest.len(self.hazards.zones.len());
        for zone in &self.hazards.zones {
            digest.len(zone.zone);
            for v in [zone.centre.x, zone.centre.y, zone.centre.z] {
                digest.f32(v);
            }
        }
        self.hazards.marks().digest_into(&mut digest);
        digest.len(self.spawn_areas.len());
        self.spawn_areas
            .iter()
            .for_each(|&bits| digest.u32(u32::from(bits)));
        self.regions.digest_into(&mut digest);
        digest.len(self.walkable.len());
        self.walkable.iter().for_each(|&bits| digest.u64(bits));
        digest.len(self.exits.len());
        for (side, exits) in &self.exits {
            digest.u32(*side as u32);
            digest.len(exits.len());
            for exit in exits {
                for v in [exit.x, exit.y, exit.z] {
                    digest.f32(v);
                }
            }
        }
        digest.finish()
    }

    /// [`Tactics::exits`].
    pub(super) fn exits(&self, side: i32) -> &[Vec3] {
        self.exits
            .iter()
            .find(|(s, _)| *s == side)
            .map_or(&[], |(_, exits)| exits.as_slice())
    }

    /// [`Tactics::walkable`].
    pub(super) fn walkable(&self, node: NodeId) -> bool {
        self.walkable
            .get(node as usize / 64)
            .is_some_and(|bits| bits >> (node % 64) & 1 == 1)
    }

    /// [`Tactics::near_lethal_zone`].
    pub(super) fn near_lethal_zone(&self, node: NodeId) -> bool {
        self.near_lethal_zone
            .get(node as usize / 64)
            .is_some_and(|bits| bits >> (node % 64) & 1 == 1)
    }

    /// [`Tactics::in_spawn_area`].
    pub(super) fn in_spawn_area(&self, point: Vec3, side: Option<i32>) -> bool {
        self.world
            .map
            .spawns
            .iter()
            .filter(|spawn| side.is_none_or(|side| spawn.team == side))
            .any(|spawn| spawn.position.distance_xz(point) < SPAWN_AREA_M)
    }

    fn find_exits(&self, side: i32) -> Vec<Vec3> {
        let map = &self.world.map;
        let ours: Vec<Vec3> = map
            .spawns
            .iter()
            .filter(|s| s.team == side)
            .map(|s| s.position)
            .collect();
        let theirs: Vec<Vec3> = map
            .spawns
            .iter()
            .filter(|s| s.team != side)
            .map(|s| s.position)
            .collect();
        let Some(target) = centroid(&theirs) else {
            return Vec::new();
        };
        // The way out of our spawn toward theirs, as far as the ground goes: their spawns' centre need not be a floor
        // anyone reaches (level_02: inside a closed hut the side's spawns ring; level_05/day_2: on a raised spawn left by
        // a drop that no way climbs), and a side whose every way there failed had no exits at all. The spawn of theirs
        // nearest that centre stands in where the centre's floor is in a piece of the grid ours never joins.
        let grid = &self.world.grid;
        let goals: Vec<mapdata::NodeId> = {
            let mut by_centre = theirs.clone();
            by_centre.sort_by(|a, b| a.distance_xz(target).total_cmp(&b.distance_xz(target)));
            let mut goals: Vec<mapdata::NodeId> = grid.locate(target, LOCATE_M).into_iter().collect();
            goals.extend(by_centre.first().and_then(|&spawn| grid.locate(spawn, LOCATE_M)));
            goals
        };
        let mut exits: Vec<Vec3> = Vec::new();
        for spawn in ours.iter().step_by(ours.len().div_ceil(6).max(1)) {
            // The whole grid's search, the very cheapest way (once a map).
            let Some(route) = grid.locate(*spawn, 1.5).and_then(|from| {
                // Every zone counts as active here: no anomalies are
                // attached to the base.
                goals.iter().find_map(|&to| path::plan_toward_where(grid, from, to, |node| self.hazards.allowed(node, 0)))
            }) else {
                continue;
            };
            // The first point 30-60 m along that is out of every spawn area.
            let mut s = 30.0;
            while s <= 60.0_f32.min(route.length()) {
                let point = route.point_at(s);
                if !self.in_spawn_area(point, None) {
                    if exits.iter().all(|e| e.distance_xz(point) > 10.0) {
                        exits.push(point);
                    }
                    break;
                }
                s += 5.0;
            }
        }
        exits
    }
}

/// The floors a walk from a spawn's floor gets to, a bit each; every
/// floor when no spawn is on a floor (a map without spawns).
fn walkable_from_spawns(world: &World) -> Vec<u64> {
    walk_from_spawns(world, |_| true)
}

/// The floors a walk from the floors of the spawns `of` gets to
/// ([`walkable_from_spawns`] for all of them).
pub(super) fn walk_from_spawns(world: &World, of: impl Fn(&mapdata::Spawn) -> bool) -> Vec<u64> {
    let grid = &world.grid;
    let mut bits = vec![0u64; grid.len().div_ceil(64)];
    let mut queue: Vec<NodeId> = Vec::new();
    let mark = |bits: &mut Vec<u64>, node: NodeId, queue: &mut Vec<NodeId>| {
        let (word, bit) = (node as usize / 64, node % 64);
        if bits[word] >> bit & 1 == 0 {
            bits[word] |= 1 << bit;
            queue.push(node);
        }
    };
    for spawn in world.map.spawns.iter().filter(|s| of(s)) {
        if let Some(node) = grid.locate(spawn.position, 1.5) {
            mark(&mut bits, node, &mut queue);
        }
    }
    if queue.is_empty() {
        return vec![u64::MAX; grid.len().div_ceil(64)];
    }
    while let Some(a) = queue.pop() {
        for (b, _) in grid.links(a) {
            if grid.plans(a, b) {
                mark(&mut bits, b, &mut queue);
            }
        }
    }
    bits
}

/// Builds the per-floor [`TacticsBase::near_lethal_zone`] bitset: floors within [`LETHAL_RIM_M`] of a fixed
/// lethal damage zone (`rate_per_s >= LETHAL_HIT_PS`) or on a lip/drop-off landing inside one.
/// Returns an empty `Vec` when no floor is marked so maps without fixed lethal zones pay zero overhead.
fn near_lethal_zones(world: &World, hazards: &Hazards) -> Vec<u64> {
    let anomalies = super::super::anomalies::Anomalies::new(&world.map, 0);
    let lethal: Vec<&super::super::hazards::Hazard> = hazards
        .zones
        .iter()
        .filter(|zone| {
            let switches = match anomalies.control(zone.zone) {
                super::super::anomalies::Control::Static => false,
                super::super::anomalies::Control::Timer => true,
                super::super::anomalies::Control::Energy { threshold, per_second } => {
                    threshold > per_second * super::super::hazards::ENERGY_REACH_S
                }
            };
            !switches
                && zone
                    .damage
                    .as_ref()
                    .is_some_and(|damage| damage.rate_per_s() >= LETHAL_HIT_PS)
        })
        .collect();
    if lethal.is_empty() {
        return Vec::new();
    }
    let grid = &world.grid;
    let words = grid.len().div_ceil(64);
    let mut near = vec![0u64; words];
    let mut lethal_bits = vec![0u64; words];
    let mut lethal_nodes: Vec<NodeId> = Vec::new();
    let (top, heights) = super::super::hazards::standing_heights(grid);
    let body = grid.body();
    let inside_reach = hazards.margin.max(body.radius);
    let rim_reach = inside_reach + LETHAL_RIM_M;
    for hazard in lethal {
        for shape in &world.map.zones[hazard.zone].shapes {
            let bounds @ (lo, hi) = shape.bounds();
            let area = [lo.x - rim_reach, lo.z - rim_reach, hi.x + rim_reach, hi.z + rim_reach];
            for node in grid.floors_in(area) {
                let feet = grid.position(node);
                if !super::super::hazards::near_floor(shape, bounds, feet, top, &heights, rim_reach) {
                    continue;
                }
                let (word, bit) = (node as usize / 64, 1u64 << (node % 64));
                near[word] |= bit;
                if lethal_bits[word] & bit == 0
                    && (super::super::hazards::near_floor(shape, bounds, feet, top, &heights, inside_reach)
                        || super::super::hazards::capsule_touches(shape, feet, body.radius, body.stand_height))
                {
                    lethal_bits[word] |= bit;
                    lethal_nodes.push(node);
                }
            }
        }
    }
    for &b in &lethal_nodes {
        let pb = grid.position(b);
        let area = [
            pb.x - LETHAL_DROP_REACH_M,
            pb.z - LETHAL_DROP_REACH_M,
            pb.x + LETHAL_DROP_REACH_M,
            pb.z + LETHAL_DROP_REACH_M,
        ];
        for a in grid.floors_in(area) {
            let (word, bit) = (a as usize / 64, 1u64 << (a % 64));
            if near[word] & bit != 0 {
                continue;
            }
            let pa = grid.position(a);
            if pa.y - pb.y < mapdata::grid::LIP_DROP_M {
                continue;
            }
            let lip_over = pa.distance_xz(pb) <= LETHAL_RIM_M && (grid.is_lip(a) || grid.near_lip(a));
            let drops_in = !lip_over
                && grid.links(a).any(|(to, kind)| {
                    to == b && matches!(kind, mapdata::LinkKind::Drop | mapdata::LinkKind::GapDrop)
                });
            if lip_over || drops_in {
                near[word] |= bit;
            }
        }
    }
    if near.iter().all(|&w| w == 0) {
        return Vec::new();
    }
    near
}

fn centroid(points: &[Vec3]) -> Option<Vec3> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f32;
    let sum = points.iter().fold(Vec3::ZERO, |a, &b| a + b);
    Some(Vec3::new(sum.x / n, sum.y / n, sum.z / n))
}
