//! Research's units on the map ([`UnitSpots`]): each unit's stands (the floors a bot captures it from) and watch spots (the
//! floors it watches the unit from), made once a match at its map's load (`plays::memo::MapLoad`, its unit spots part) from
//! the world, the hazards and the match's units (`MapMode::research`), and so for the map the match is on (its config: a
//! layout B is another list). No file is written: no grid, sight or tactics key moves (`private/research-bots/DESIGN.md`
//! 5.2-5.4, 6).
//!
//! - **A stand** is a floor a walk from a spawn gets to and a body may stand on ([`Ground`]: clear, a zone's band, under
//!   zones that switch while they are off, or under zones on all match of a known hit at a price), where a standing and a
//!   crouched capsule are both inside the unit ([`research_rule::inside`], the rule's own test). Its cover (how many of
//!   eight sides have something within [`COVER_M`] at chest height: humans stand by cover 78-83 % of their time near units)
//!   and its distance from the unit's station (humans spend 54 % of their inside time 4 m or more from it) are kept for the
//!   plays. A unit may lie in a zone: level_03/day_5's unit C in toxic gas on all match (0.2 a second), which humans
//!   capture it in; a floor under a zone of no known hit (lethal to the bots' reckoning) is no stand.
//! - **A watch spot** is such a floor [`WATCH_NEAR_M`] to [`WATCH_FAR_M`] off the unit's shapes (the band humans stand in
//!   when near a unit), with its cover and whether a standing eye there sees the station.
//! - **The build check** ([`check_built`], `srp-build-maps`): every unit has a stand that both sides' spawns reach, or the
//!   map is no map for the bots; the zones that switch are known as a match knows them at its load (its anomalies
//!   attached, `Bots::tactics_ready`), and a refusal counts what kept the unit's floors from being stands.

use std::sync::Arc;

use mapdata::{NodeId, Vec3};
use research_rule::Params;

use super::anomalies::Anomalies;
use super::maps::{MapState, Maps};
use super::tactics::{Tactics, TacticsBase};

/// Cover: something this near the floor's chest height, metres.
pub(crate) const COVER_M: f32 = 2.0;
/// The height the cover is looked for at, metres: a crouched body's chest.
const CHEST_M: f32 = 1.0;
/// The eye a watch spot sees the station from, metres (the game's standing eye, `view::eye_height`).
const EYE_M: f32 = 1.46;
/// How high over the station's foot the watch's line goes, metres (its object's middle).
const STATION_M: f32 = 1.0;
/// The watch band: this near to this far off the unit's shapes, metres (the study's 3-10 m band).
pub(crate) const WATCH_NEAR_M: f32 = 3.0;
pub(crate) const WATCH_FAR_M: f32 = 10.0;
/// A crouched capsule's half height, metres (a standing one's is the rule's `half_height`).
const HALF_CROUCHED_M: f32 = 0.55;
/// The eight sides the cover is looked for on.
const SIDES: usize = 8;

/// What zones a stand or a watch spot is under: when, and at what cost, a body may be on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Ground {
    /// No zone marks it.
    Clear,
    /// A zone's band only: the client's contact test lists no standing body there in a zone (`Hazards::band_stand`).
    Band,
    /// Zones that switch hurt a body there while on: stood on only while they are off (`Hazards::stand_allowed`).
    Switching,
    /// Zones on all match hurt a body there, `hit_per_s` a second at their full hit (summed, `Hazards::hit_per_s`): stood
    /// on only by a play that pays it, priced as a zone walk is (`zone_cost`, the bot's own pools).
    Priced { hit_per_s: f32 },
}

impl Ground {
    /// The plays' order: no zone, a band, zones that switch, then a price, the least first.
    fn order(self, other: Self) -> std::cmp::Ordering {
        let rank = |ground: Self| match ground {
            Self::Clear => (0, 0.0),
            Self::Band => (1, 0.0),
            Self::Switching => (2, 0.0),
            Self::Priced { hit_per_s } => (3, hit_per_s),
        };
        let ((a, a_hit), (b, b_hit)) = (rank(self), rank(other));
        a.cmp(&b).then(a_hit.total_cmp(&b_hit))
    }
}

/// A floor's [`Ground`], or none where a body may never stand: off the walk from the spawns, or under a zone on all match of
/// no known hit (lethal to the bots' reckoning, `Hazard::hit_per_s`).
fn ground(tactics: &Tactics, node: NodeId) -> Option<Ground> {
    let hazards = &tactics.hazards;
    if !tactics.walkable(node) {
        None
    } else if hazards.zones_at(node).next().is_none() {
        Some(Ground::Clear)
    } else if hazards.band_stand(node) {
        Some(Ground::Band)
    } else if !hazards.fixed_at(node) {
        Some(Ground::Switching)
    } else {
        let hit_per_s = hazards.hit_per_s(node);
        hit_per_s.is_finite().then_some(Ground::Priced { hit_per_s })
    }
}

/// A floor a bot captures a unit from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    pub(crate) node: NodeId,
    pub(crate) at: Vec3,
    pub(crate) ground: Ground,
    /// Sides of eight with something within [`COVER_M`] at chest height.
    pub(crate) cover: u8,
    /// Metres from the unit's station, across.
    pub(crate) from_station_m: f32,
}

/// A floor a bot watches a unit from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Watch {
    pub(crate) node: NodeId,
    pub(crate) at: Vec3,
    pub(crate) ground: Ground,
    pub(crate) cover: u8,
    /// Whether a standing eye here sees the station (a line into the unit).
    pub(crate) sees_station: bool,
}

/// One unit's spots: the stands by their ground ([`Ground::order`]), then the most covered, then the farthest from the
/// station; the watch spots that see the station first, then by their ground, then the most covered.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct UnitSpot {
    /// The unit's letter (`capture_zones[].cp_id`).
    pub(crate) cp_id: u32,
    pub(crate) station: Vec3,
    pub(crate) stands: Vec<Stand>,
    pub(crate) watches: Vec<Watch>,
}

/// Every unit's spots, in the config's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct UnitSpots {
    pub(crate) units: Vec<UnitSpot>,
}

/// The letter of a unit's `cp_id`.
fn letter(cp_id: u32) -> char {
    char::from(b'A' + (cp_id.min(25) as u8))
}

impl UnitSpots {
    /// Every unit's spots at once ([`UnitSpotsBuild`] run to its end).
    pub(crate) fn build(tactics: &Tactics, params: &Params) -> Self {
        let mut build = UnitSpotsBuild::begin(params);
        let mut floors = u64::MAX;
        build.run(tactics, &mut floors).expect("an unbounded run ends")
    }

    /// The build check: every unit (of `params`, which these spots were made of) has a stand that a spawn of each side
    /// reaches (the grid's pieces: a way may exist). The units' line, or why the map is no map for the bots.
    pub(crate) fn check(&self, tactics: &Tactics, params: &Params) -> Result<String, String> {
        let grid = &tactics.world.grid;
        let mut sides: Vec<i32> = tactics.world.map.spawns.iter().map(|spawn| spawn.team).collect();
        sides.sort_unstable();
        sides.dedup();
        if sides.len() < 2 {
            return Err(format!("the map has spawns of {} side(s), not two", sides.len()));
        }
        let floors: Vec<Vec<NodeId>> = sides
            .iter()
            .map(|&side| {
                tactics.world.map.spawns.iter().filter(|spawn| spawn.team == side).filter_map(|spawn| grid.locate(spawn.position, 2.0)).collect()
            })
            .collect();
        let mut line = Vec::new();
        for (index, unit) in self.units.iter().enumerate() {
            let reached: Vec<usize> = floors
                .iter()
                .map(|floors| unit.stands.iter().filter(|stand| floors.iter().any(|&from| grid.may_reach(from, stand.node))).count())
                .collect();
            let switching = unit.stands.iter().filter(|stand| stand.ground == Ground::Switching).count();
            let priced = unit.stands.iter().filter(|stand| matches!(stand.ground, Ground::Priced { .. })).count();
            let seeing = unit.watches.iter().filter(|watch| watch.sees_station).count();
            let this = format!(
                "unit {}: {} stands ({} under zones that switch, {} under zones on all match; sides {:?} reach {:?}), {} watch spots ({} see the station)",
                letter(unit.cp_id),
                unit.stands.len(),
                switching,
                priced,
                sides,
                reached,
                unit.watches.len(),
                seeing
            );
            if reached.contains(&0) {
                return Err(format!("{this}: a side reaches none of its stands; {}", refused_line(tactics, params, index)));
            }
            line.push(this);
        }
        if self.units.is_empty() {
            return Err("no units".to_owned());
        }
        Ok(line.join("; "))
    }

    /// The units' spots.
    #[cfg_attr(not(test), expect(dead_code, reason = "the Research plays read them (Capture, Contest, UnitGuard); none does yet"))]
    pub(crate) fn units(&self) -> &[UnitSpot] {
        &self.units
    }
}

/// A unit's floors left to look at, made at its first run.
struct UnitWork {
    unit: usize,
    nodes: Vec<NodeId>,
    at: usize,
    spot: UnitSpot,
}

/// [sliced load] The units' spots made a few floors a poll ([`Self::run`]).
pub(crate) struct UnitSpotsBuild {
    params: Params,
    /// The rule's units with the capsule this far round: the watch band's inner and outer edges.
    near: Params,
    far: Params,
    work: Option<UnitWork>,
    next: usize,
    made: Vec<UnitSpot>,
    looked: u64,
}

impl UnitSpotsBuild {
    pub(crate) fn begin(params: &Params) -> Self {
        let with_reach = |reach: f32| Params { reach, ..*params };
        Self {
            params: *params,
            near: with_reach(WATCH_NEAR_M),
            far: with_reach(WATCH_FAR_M),
            work: None,
            next: 0,
            made: Vec::new(),
            looked: 0,
        }
    }

    /// The floors looked at so far.
    pub(crate) fn looked(&self) -> u64 {
        self.looked
    }

    /// Looks at up to `floors` floors (counted down): every unit's spots once they are all made.
    pub(crate) fn run(&mut self, tactics: &Tactics, floors: &mut u64) -> Option<UnitSpots> {
        let units = (self.params.zone_count as usize).min(research_rule::MAX_ZONES);
        loop {
            if self.work.is_none() {
                if self.next >= units {
                    return Some(UnitSpots { units: std::mem::take(&mut self.made) });
                }
                self.work = Some(self.unit_work(tactics, self.next));
                self.next += 1;
            }
            let work = self.work.as_mut().expect("made above");
            while work.at < work.nodes.len() {
                if *floors == 0 {
                    return None;
                }
                *floors -= 1;
                self.looked += 1;
                let node = work.nodes[work.at];
                work.at += 1;
                look(tactics, (&self.params, &self.near, &self.far), work.unit, node, &mut work.spot);
            }
            let mut done = self.work.take().expect("made above").spot;
            done.stands.sort_by(|a, b| {
                a.ground.order(b.ground).then(b.cover.cmp(&a.cover)).then(b.from_station_m.total_cmp(&a.from_station_m))
            });
            done.watches.sort_by(|a, b| b.sees_station.cmp(&a.sees_station).then(a.ground.order(b.ground)).then(b.cover.cmp(&a.cover)));
            self.made.push(done);
        }
    }

    /// Unit `unit`'s floors to look at ([`unit_floors`]) and its spot to fill.
    fn unit_work(&self, tactics: &Tactics, unit: usize) -> UnitWork {
        let def = &self.params.zones[unit];
        let station = Vec3::from_array(def.position);
        let nodes = unit_floors(tactics, &self.params, unit);
        UnitWork { unit, nodes, at: 0, spot: UnitSpot { cp_id: def.cp_id, station, stands: Vec::new(), watches: Vec::new() } }
    }
}

/// Unit `unit`'s floors: those within the watch band's box round its station, in the grid's order.
fn unit_floors(tactics: &Tactics, params: &Params, unit: usize) -> Vec<NodeId> {
    let def = &params.zones[unit];
    let station = Vec3::from_array(def.position);
    let reach = def
        .shapes
        .iter()
        .take(def.shape_count as usize)
        .map(|shape| {
            let half = Vec3::from_array(shape.half);
            Vec3::from_array(shape.centre).distance_xz(station) + half.length()
        })
        .fold(0.0_f32, f32::max)
        + WATCH_FAR_M
        + params.reach;
    tactics.world.grid.floors_in([station.x - reach, station.z - reach, station.x + reach, station.z + reach]).collect()
}

/// Whether a standing and a crouched capsule with their feet at `feet` are both inside unit `unit`.
fn holds_both(params: &Params, unit: usize, feet: &[f32; 3]) -> bool {
    research_rule::inside(params, unit, feet, params.half_height) && research_rule::inside(params, unit, feet, HALF_CROUCHED_M)
}

/// One floor of `unit`: a stand, a watch spot or neither.
fn look(tactics: &Tactics, (params, near, far): (&Params, &Params, &Params), unit: usize, node: NodeId, spot: &mut UnitSpot) {
    let Some(ground) = ground(tactics, node) else {
        return;
    };
    let at = tactics.world.grid.position(node);
    let feet = at.to_array();
    let standing = params.half_height;
    if research_rule::inside(params, unit, &feet, standing) {
        if research_rule::inside(params, unit, &feet, HALF_CROUCHED_M) {
            spot.stands.push(Stand { node, at, ground, cover: cover(tactics, at), from_station_m: at.distance_xz(spot.station) });
        }
        return;
    }
    if research_rule::inside(far, unit, &feet, standing) && !research_rule::inside(near, unit, &feet, standing) {
        let eye = at + Vec3::new(0.0, EYE_M, 0.0);
        let sees_station = tactics.world.sight.visible(eye, spot.station + Vec3::new(0.0, STATION_M, 0.0));
        spot.watches.push(Watch { node, at, ground, cover: cover(tactics, at), sees_station });
    }
}

/// What kept unit `unit`'s floors from being stands, for the build check's refusal: of its floors that hold both
/// capsules inside it, how many no walk from a spawn gets to and how many zones on all match of no known hit keep a body
/// off (by zone on all match there: its name, damage type and hit a second at full intensity).
fn refused_line(tactics: &Tactics, params: &Params, unit: usize) -> String {
    let (mut inside, mut off_walk, mut kept_off) = (0, 0, 0);
    let mut zones: Vec<(String, usize)> = Vec::new();
    for node in unit_floors(tactics, params, unit) {
        if !holds_both(params, unit, &tactics.world.grid.position(node).to_array()) {
            continue;
        }
        inside += 1;
        if !tactics.walkable(node) {
            off_walk += 1;
            continue;
        }
        if ground(tactics, node).is_some() {
            continue;
        }
        kept_off += 1;
        for zone in tactics.hazards.zones_at(node).filter(|zone| !zone.switches()) {
            let name = format!("{} ({}, {:.1} a second)", zone.name, zone.damage_type, zone.hit_per_s());
            match zones.iter_mut().find(|(known, _)| *known == name) {
                Some((_, count)) => *count += 1,
                None => zones.push((name, 1)),
            }
        }
    }
    let zones: Vec<String> = zones.into_iter().map(|(name, count)| format!("{name} on {count}")).collect();
    format!(
        "{inside} floors hold a body inside the unit: {off_walk} off the walk from the spawns, {kept_off} under zones on all match of no known hit [{}]",
        zones.join(", ")
    )
}

/// How many of eight sides have something within [`COVER_M`] at chest height over `at`.
fn cover(tactics: &Tactics, at: Vec3) -> u8 {
    let chest = at + Vec3::new(0.0, CHEST_M, 0.0);
    (0..SIDES)
        .filter(|&side| {
            let a = std::f32::consts::TAU * side as f32 / SIDES as f32;
            tactics.world.sight.ray_cast(chest, Vec3::new(a.cos(), 0.0, a.sin()), COVER_M).is_some()
        })
        .count() as u8
}

/// How [`check_built`]'s refusal of a map whose built files are not there begins.
const NOT_PREBUILT: &str = "not prebuilt: ";

/// The build check of a built map ([`UnitSpots::check`]) with the units of one of its Research configs: the map read back
/// from `maps` (waiting for its load), its spots made at once. The units' line, or why the map is no map for the bots
/// (`srp-build-maps`, after its build; the ignored test over the built maps).
pub fn check_built(maps: &Maps, project: &str, units: &Params) -> Result<String, String> {
    loop {
        match maps.get(project) {
            MapState::Ready(base) => return check_base(base, units),
            MapState::Loading | MapState::Waiting(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
            MapState::Absent(why) => return Err(why),
            MapState::NotPrebuilt(unbuilt) => return Err(format!("{NOT_PREBUILT}{}", super::maps::not_prebuilt_line(project, &unbuilt))),
        }
    }
}

fn check_base(base: Arc<TacticsBase>, units: &Params) -> Result<String, String> {
    let mut tactics = Tactics::of(base);
    // As a match's load has them (`Bots::tactics_ready`): which zones switch is known once the anomalies are attached;
    // before, every zone counts as on all match. Which switch does not hang on the seed, only when.
    tactics.hazards.attach(Anomalies::new(&tactics.world.map, 0));
    UnitSpots::build(&tactics, units).check(&tactics, units)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::objective::Mode;
    use crate::v026g::bots::plays::tests::Scenario;
    use research_rule::{ShapeKind, prepare};

    /// Three units on the test field (80 x 40 m, side 0 spawning on the left, side 1 on the right): A a 3 m sphere, B a
    /// 4 x 2 m box, C a 3 m cylinder.
    pub(crate) fn field_units() -> Params {
        let mut p = Params::ZERO;
        p.capture_count = 1;
        p.capture_ms[0] = 20_000;
        p.owned_count = 1;
        p.points_rate[0] = 375;
        p.target = 100 * research_rule::MICRO;
        p.reach = 0.38;
        p.half_height = 0.9;
        p.zone_count = 3;
        let shapes = [(ShapeKind::Sphere, 25.0, [3.0, 0.0, 0.0]), (ShapeKind::Box, 40.0, [4.0, 2.0, 2.0]), (ShapeKind::Cylinder, 55.0, [3.0, 2.0, 0.0])];
        for (z, (kind, x, half)) in shapes.into_iter().enumerate() {
            let def = &mut p.zones[z];
            def.cp_id = z as u32;
            def.position = [x, 0.0, 20.0];
            def.shape_count = 1;
            let shape = &mut def.shapes[0];
            shape.kind = kind;
            shape.centre = [x, 0.5, 20.0];
            shape.axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            shape.half = half;
        }
        assert!(prepare(&mut p, 500));
        p
    }

    /// On the open field every unit has stands inside it (both capsules), watch spots in the band that see the station, and
    /// both sides reach the stands; the stands are inside and the watch spots outside the unit.
    #[test]
    fn every_unit_has_stands_inside_and_watch_spots_around_it() {
        let s = Scenario::field(Mode::Research);
        let units = field_units();
        let spots = UnitSpots::build(&s.tactics, &units);
        assert_eq!(spots.units().len(), 3);
        for (z, unit) in spots.units().iter().enumerate() {
            assert!(!unit.stands.is_empty(), "unit {z}");
            assert!(!unit.watches.is_empty(), "unit {z}");
            for stand in &unit.stands {
                assert!(research_rule::inside(&units, z, &stand.at.to_array(), HALF_CROUCHED_M), "unit {z} {stand:?}");
            }
            for watch in &unit.watches {
                assert!(!research_rule::inside(&units, z, &watch.at.to_array(), units.half_height), "unit {z} {watch:?}");
            }
            assert!(unit.watches.iter().any(|watch| watch.sees_station), "unit {z}");
            assert!(unit.stands.iter().all(|stand| stand.ground == Ground::Clear), "unit {z}: no zone on the field");
        }
        let line = spots.check(&s.tactics, &units).unwrap();
        assert!(line.starts_with("unit A: "), "{line}");
    }

    /// A run a few floors at a time makes what a run at once makes.
    #[test]
    fn a_build_in_slices_makes_what_one_at_once_does() {
        let s = Scenario::field(Mode::Research);
        let units = field_units();
        let whole = UnitSpots::build(&s.tactics, &units);
        let mut build = UnitSpotsBuild::begin(&units);
        let mut runs = 0;
        let sliced = loop {
            runs += 1;
            let mut floors = 50;
            if let Some(made) = build.run(&s.tactics, &mut floors) {
                break made;
            }
        };
        assert_eq!(sliced, whole);
        assert!(runs > 3, "{runs}");
        assert!(build.looked() > 0);
    }

    /// A unit off every floor has no stand: the build check names it.
    #[test]
    fn a_unit_with_no_stand_fails_the_check() {
        let s = Scenario::field(Mode::Research);
        let mut units = field_units();
        units.zones[1].position = [40.0, 30.0, 20.0];
        units.zones[1].shapes[0].centre = [40.0, 30.0, 20.0];
        let why = UnitSpots::build(&s.tactics, &units).check(&s.tactics, &units).unwrap_err();
        assert!(why.starts_with("unit B: 0 stands"), "{why}");
        assert!(why.contains("0 floors hold a body inside the unit"), "{why}");
    }

    /// The test field with a damage zone round unit B (a 6 m sphere over its station) hitting `damage` (none: no known
    /// hit).
    fn zone_over_b(damage: Option<mapdata::Damage>) -> Scenario {
        use mapdata::{Rotation, Shape, Zone, ZoneKind};
        let mut s = Scenario::field(Mode::Research);
        let world = crate::v026g::bots::tactics::tests::field_with(|map| {
            map.zones.push(Zone {
                kind: ZoneKind::Damage,
                name: "toxic".into(),
                team: -1,
                position: Vec3::new(40.0, 0.0, 20.0),
                protection: None,
                damage_type: "toxic".into(),
                damage,
                shapes: vec![Shape {
                    kind: mapdata::ShapeKind::Sphere,
                    center: Vec3::new(40.0, 1.0, 20.0),
                    rotation: Rotation::IDENTITY,
                    half: Vec3::new(6.0, 6.0, 6.0),
                }],
            });
        });
        s.tactics = Tactics::new(world, 1.0);
        s
    }

    /// A unit in a damage zone: of no known hit (lethal to the bots' reckoning) on all match, B has no stand and the build
    /// check names the zone; of a known hit, B's floors are its stands at a price ([`Ground::Priced`], as level_03/day_5's
    /// unit C in toxic gas); switching (an anomaly on a timer), stands while it is off ([`Ground::Switching`]). Each time
    /// the units off the zone keep stands under none.
    #[test]
    fn a_unit_in_a_zone_has_stands_only_at_a_known_hit_or_while_it_is_off() {
        let units = field_units();
        let s = zone_over_b(None);
        let why = UnitSpots::build(&s.tactics, &units).check(&s.tactics, &units).unwrap_err();
        assert!(why.starts_with("unit B: 0 stands"), "{why}");
        assert!(why.contains("0 off the walk from the spawns"), "{why}");
        assert!(why.contains("under zones on all match of no known hit [toxic (toxic, inf a second) on "), "{why}");
        let mut s = zone_over_b(Some(mapdata::Damage { max_hit: 0.5, interval_ms: 1000, parts: 2, ..mapdata::Damage::default() }));
        let spots = UnitSpots::build(&s.tactics, &units);
        let b = &spots.units()[1];
        assert!(!b.stands.is_empty());
        assert!(
            b.stands.iter().all(|stand| matches!(stand.ground, Ground::Priced { hit_per_s } if hit_per_s > 0.0 && hit_per_s.is_finite())),
            "{:?}",
            b.stands[0]
        );
        assert!(spots.units()[0].stands.iter().all(|stand| stand.ground == Ground::Clear));
        let line = spots.check(&s.tactics, &units).unwrap();
        let n = b.stands.len();
        assert!(line.contains(&format!("unit B: {n} stands (0 under zones that switch, {n} under zones on all match;")), "{line}");
        s.tactics.hazards.zones[0].control = crate::v026g::bots::anomalies::Control::Timer;
        let spots = UnitSpots::build(&s.tactics, &units);
        let b = &spots.units()[1];
        assert_eq!(b.stands.len(), n);
        assert!(b.stands.iter().all(|stand| stand.ground == Ground::Switching), "{:?}", b.stands[0]);
        let line = spots.check(&s.tactics, &units).unwrap();
        assert!(line.contains(&format!("unit B: {n} stands ({n} under zones that switch, 0 under zones on all match;")), "{line}");
    }

    /// The map's load makes the units' spots after the use stands, in polls, as one build at once makes them; on a map
    /// without units it makes none and its line says nothing of them.
    #[test]
    fn the_maps_load_makes_them_only_with_units() {
        use crate::v026g::bots::plays::memo::{LoadBudget, MapLoad, Memo, stand_eyes};
        let mut s = Scenario::field(Mode::Research);
        let units = field_units();
        let load = |s: &mut Scenario, units: Option<&Params>| {
            let memo = Memo::default();
            let mut load = MapLoad::begin(&s.tactics, Vec::new(), stand_eyes(), 1.0, units);
            let mut polls = 0;
            while !load.run(&memo, &mut s.tactics, Some(LoadBudget::POLL), polls * 50) {
                polls += 1;
            }
            (memo.unit_spots().cloned(), load.done_line(&s.tactics))
        };
        let (made, line) = load(&mut s, Some(&units));
        assert_eq!(made, Some(UnitSpots::build(&s.tactics, &units)));
        assert!(line.contains("unit spots made in"), "{line}");
        let (none, line) = load(&mut s, None);
        assert_eq!(none, None);
        assert!(!line.contains("unit spots"), "{line}");
    }

    /// Every built Research map the game data names (`SRP_GAME_DATA`; the map files in `SRP_MAPDATA_DIR`, the built files in
    /// one of the folders `SRP_MAPDATA_BUILT` lists, by `:`) passes the build check, as `srp-build-maps` runs it: each unit
    /// has stands both sides reach. Prints each map's line.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (the built Research maps); run alone"]
    fn the_built_research_maps_have_stands_both_sides_reach() {
        use crate::v026g::bots::maps::{AT_ONCE, AtLoad, KEEP};
        let dir = crate::v026g::bots::tests::real_maps::dir().expect("SRP_MAPDATA_DIR");
        let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
        let tuning = crate::v026g::bots::tuning::LoadedTuning::from_env().unwrap().tuning().clone();
        let maps: Vec<_> = survarium::v026g::maps::all()
            .iter()
            .filter(|map| map.research.is_some() && dir.join(mapdata::format::file_name(map.project)).exists())
            .collect();
        assert!(!maps.is_empty(), "no Research map's file in {}", dir.display());
        let mut checked = 0;
        for map in maps {
            let units = map.research.expect("filtered");
            let (mut line, mut failed) = (None, Vec::new());
            for folder in built.split(':').filter(|folder| !folder.is_empty()) {
                let store = crate::v026g::bot_maps(dir.clone(), KEEP, AT_ONCE, Some(folder.into()), &tuning, AtLoad::Refuse);
                match check_built(&store, map.project, units) {
                    Ok(made) => {
                        line = Some(made);
                        break;
                    }
                    Err(error) if error.starts_with(NOT_PREBUILT) => {}
                    Err(error) => failed.push(error),
                }
            }
            assert!(failed.is_empty(), "{} (map {}): {failed:?}", map.project, map.id);
            match line {
                Some(line) => {
                    eprintln!("{} (map {}): {line}", map.project, map.id);
                    checked += 1;
                }
                None => eprintln!("{} (map {}): built in none of the folders", map.project, map.id),
            }
        }
        assert!(checked > 0, "no built Research map checked");
    }
}
