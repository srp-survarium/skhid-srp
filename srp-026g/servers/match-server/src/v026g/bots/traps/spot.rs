//! Where a trap goes: the candidates round the bot, their score, and the floors no trap goes on ([`choose`]).

use std::sync::Arc;

use mapdata::{Vec3, WalkGrid};

use super::super::SideState;
use super::super::know::{HumanLanes, Track, LANE_CELL_M};
use super::super::match_spawns::MatchSpawns;
use super::super::objective::BASE_KEEP_M;
use super::super::side::Side;
use super::super::trap_clear::{OTHER_FLOOR_M, off_route_m};
use super::super::tuning::{LaneSource, TrapTuning};
use super::tally;
use super::aim::{dir, press_look};
use super::guard::PROMISE_MARGIN_M;
use super::habit::turn;
use super::keep_off::FIELD_M;
use super::own_route::OWN_TRAP_CLEAR_M;
#[cfg(test)]
use super::counts::{defeated, gates};

/// The metres round a trap's centre kept clear of the bot's own steps and of
/// a mate's: the sensor reaches 0.6 m from a foot point (PROVEN) and a body
/// has a margin.
pub(super) const AVOID_M: f32 = 0.9;

/// The yaws tried round the bot: eight, 45 degrees apart.
const YAWS: usize = 8;

/// A lane cell counts toward a spot this near, metres (the cell is 6 m).
const PRESENCE_M: f32 = 6.0;

/// Whether a trap let go of for `at` may come to lie where players spawn, every player being alone: the points are many and the
/// ground kept clear round each is small, so the landing's own error counts ([`PROMISE_MARGIN_M`]), and a placer that walked on
/// since it chose the spot asks again before it presses. Two teams: never; their spawn areas are kept clear where a spot is chosen.
pub(super) fn may_lie_at_a_solo_point(spawns: &MatchSpawns, at: Vec3) -> bool {
    spawns.solo_point_within(at, PROMISE_MARGIN_M)
}

/// What the habit needs of the world to pick a spot.
pub(super) struct Search<'a> {
    pub(super) t: &'a TrapTuning,
    /// How far ahead of the feet the candidates lie, metres: where the head ray meets a level floor at the look
    /// the bot will press with ([`press_look`]).
    pub(super) reach_m: f32,
    /// With the landing rule: the pose the look is made in (crouched or not) and the distance it aims at, so that each
    /// candidate's own floor height gets its own look (a ramp or a stair moves the landing).
    pub(super) press: Option<(bool, f32)>,
    /// The view's yaw now: the spot that turns it least wins a tie.
    pub(super) view_yaw: f32,
    pub(super) grid: &'a WalkGrid,
    pub(super) now: u32,
    /// Where the bot's feet will be when it presses, and its yaw of walk.
    pub(super) feet: Vec3,
    pub(super) staying: bool,
    /// Points of the route ahead, one a metre, `route_ahead_m` of them.
    pub(super) ahead: &'a [Vec3],
    /// The bot's mates: place, feet and velocity (ground, m/s).
    pub(super) mates: &'a [(Vec3, [f32; 2])],
    pub(super) lanes: &'a HumanLanes,
    /// Where the team's standing traps are.
    pub(super) own: &'a [Vec3],
    /// [own way out] Those of `own` still only promised (their floors shut wider, [`PROMISE_MARGIN_M`]).
    pub(super) promised: &'a [Vec3],
    /// Where the mode's objective is.
    pub(super) keep_outs: &'a [KeepOut],
    /// [carrier ways] The team's carriers' ways home kept for the map ([`carrier_ways_of`]): no trap within [`OWN_TRAP_CLEAR_M`]
    /// of one on its floor ([`on_carrier_way`]).
    pub(super) carrier_ways: Option<&'a CarrierWays<'a>>,
    /// Whether a point is in a spawn area.
    pub(super) in_spawn: &'a dyn Fn(Vec3) -> bool,
    /// [A145] The spots of killed holders this bot's route passes.
    pub(super) wish: Option<Wish<'a>>,
    /// [A309] With `TrapTuning::forward`: its side's home and the enemy's (the spawns' centres, [`homes_of`]) and the least share
    /// of the way between them a spot must lie past ([`forward_share`]).
    pub(super) homes: Option<(Vec3, Vec3, f32)>,
}

/// [A309] The centres of the spawns of `side` and of the other sides, on the ground: what every player knows of a map. None when
/// either has no spawn.
#[cfg(test)]
pub(super) fn homes_of(spawns: &MatchSpawns, side: Option<i32>) -> Option<(Vec3, Vec3)> {
    let centre = |points: Vec<Vec3>| {
        let n = points.len() as f32;
        (n > 0.0).then(|| Vec3::new(points.iter().map(|p| p.x).sum::<f32>() / n, 0.0, points.iter().map(|p| p.z).sum::<f32>() / n))
    };
    Some((centre(spawns.of_side(side).map(|s| s.position).collect())?, centre(spawns.of_others(side).map(|s| s.position).collect())?))
}

/// [A309] How far forward `at` lies on the way from `own` to `enemy`: `d_own / (d_own + d_enemy)` on the ground (0 at home, 1 at
/// the enemy's).
pub(super) fn forward_share(own: Vec3, enemy: Vec3, at: Vec3) -> f32 {
    let (a, b) = (at.distance_xz(own), at.distance_xz(enemy));
    if a + b <= 1e-3 { 0.5 } else { a / (a + b) }
}

/// [A145, A324] The bench's counts of the wished spot (a sent bot's camper job point): its thinks, waits and plans, and what refused the candidates by it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Wish<'a> {
    pub(super) spots: &'a [Vec3],
    /// A candidate within this of one is wanted: it need not pass the lanes' `min_score`, it wins over any other, and a mate must
    /// be farther off than `friend_m` (now, in 2 s and in 4 s).
    pub(super) within_m: f32,
    pub(super) friend_m: f32,
}

impl Wish<'_> {
    fn wants(&self, at: Vec3) -> bool {
        self.spots.iter().any(|spot| spot.distance_xz(at) <= self.within_m)
    }
}

/// A spot picked: the yaw to look along, the floor point, its score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chosen {
    pub(super) yaw: f32,
    pub(super) spot: Vec3,
    pub(super) score: f32,
    /// On the spot of a killed holder ([`Wish`]).
    pub(super) wished: bool,
}

/// What a wished candidate is worth over every other (the scores are under 1).
const WISH_RANK: f32 = 2.0;

/// Enemy presence at `at`: the lane counts of the enemy humans within
/// [`PRESENCE_M`], decayed, falling off linearly with the distance.
pub(super) fn presence(lanes: &HumanLanes, at: Vec3, now: u32) -> f32 {
    lanes
        .humans
        .iter()
        .flat_map(|human| &human.cells)
        .map(|cell| {
            let near = 1.0 - cell.at.distance_xz(at) / PRESENCE_M;
            cell.count_at(now) * near.max(0.0)
        })
        .sum()
}

/// [A292 S1] The team's own senses of every enemy into the trap habit's lane map (`TrapLanes::Enemies`), by the rule
/// `TeamKnowledge::learn_humans_as` takes for the humans: its bots' own senses only (no callout), within a lane cell of error, the
/// latest place of each enemy at each poll, at most one a second into his lane (`HumanLanes::knew`).
pub(crate) fn learn_enemy_lanes<'a>(lanes: &mut HumanLanes, side: Side, view: &super::super::view::MatchView, tracks: impl Iterator<Item = &'a Track>) {
    let enemy = |who: super::super::view::Place| view.place(who).is_some_and(|p| p.side != side);
    let mut latest: Vec<(super::super::view::Place, Vec3, u32, f32)> = Vec::new();
    for t in tracks {
        if !t.source.own() || t.error_m > LANE_CELL_M || !enemy(t.who) {
            continue;
        }
        match latest.iter_mut().find(|l| l.0 == t.who) {
            Some(l) if (t.time, -t.error_m) > (l.2, -l.3) => *l = (t.who, t.at, t.time, t.error_m),
            Some(_) => {}
            None => latest.push((t.who, t.at, t.time, t.error_m)),
        }
    }
    latest.sort_by_key(|l| l.0);
    for (who, at, time, _) in latest {
        lanes.knew(who, at, time);
    }
}

/// The lanes the spot score reads (`SideState::trap_lanes`).
pub(super) fn lanes_of(state: &SideState) -> &HumanLanes {
    match state.trap_lanes {
        LaneSource::Humans => &state.knowledge.enemies.humans,
        LaneSource::Enemies => &state.features.traps.lanes,
    }
}

/// [A292] The enemy human whose lane cell lies nearest `at`, and how far (for the log only).
pub(super) fn nearest_lane(lanes: &HumanLanes, at: Vec3) -> Option<(super::super::view::Place, f32)> {
    lanes
        .humans
        .iter()
        .flat_map(|human| human.cells.iter().map(move |cell| (human.who, cell.at.distance_xz(at))))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// A mate at `at` or where it will be in 2 and 4 s weighs on the spot:
/// 1 for each of the three that is within `friend_m`, 0 if none. The hard
/// rule is any one.
fn friend_flow(mates: &[(Vec3, [f32; 2])], at: Vec3, friend_m: f32) -> usize {
    mates
        .iter()
        .map(|(feet, v)| {
            [0.0_f32, 2.0, 4.0]
                .iter()
                .filter(|s| {
                    let p = Vec3::new(feet.x + v[0] * **s, feet.y, feet.z + v[1] * **s);
                    p.distance_xz(at) < friend_m
                })
                .count()
        })
        .sum()
}

/// The score of a spot: presence less friend flow, both in the units of
/// expected catches (`1 - exp(-x / scale)`).
fn score(presence: f32, friends: usize, t: &TrapTuning) -> f32 {
    let e = 1.0 - (-presence / t.presence_scale).exp();
    e - t.w_friend * friends as f32 * 0.5
}

/// Whether the floor at `spot` is level (every link of its floor within
/// 0.5 of rise per metre), a standing body fits, it is no lip, and floor
/// all round it is open (`open_floors` outside the trap's disc within 2 m,
/// as high as the spot to 0.4 m).
pub(super) fn good_floor(grid: &WalkGrid, spot: Vec3, t: &TrapTuning) -> Option<Vec3> {
    let node = grid.locate(spot + Vec3::new(0.0, 0.5, 0.0), 0.6)?;
    if !grid.can_stand(node) || grid.is_lip(node) || grid.near_fall(node) {
        return None;
    }
    let at = grid.position(node);
    for (to, _) in grid.links(node) {
        let p = grid.position(to);
        let run = p.distance_xz(at).max(0.01);
        if (p.y - at.y).abs() / run > 0.5 {
            return None;
        }
    }
    let spot = Vec3::new(spot.x, at.y, spot.z);
    let area = [spot.x - 2.0, spot.z - 2.0, spot.x + 2.0, spot.z + 2.0];
    let open = grid
        .floors_in(area)
        .filter(|&n| {
            let p = grid.position(n);
            let d = p.distance_xz(spot);
            d > AVOID_M && d <= 2.0 && (p.y - spot.y).abs() < 0.4
        })
        .count() as u32;
    (open >= t.open_floors).then_some(spot)
}

/// Minimum ground clearance of an own trap from any base container (same floor), metres.
const CONTAINER_KEEP_OUT_M: f32 = 3.0;

/// Minimum ground clearance of an own trap from any battery spawner (same floor), metres.
pub(super) const SPAWNER_KEEP_OUT_M: f32 = 2.0;

/// Vertical window for objective keep-out checks around containers and spawners, metres.
const OBJECTIVE_FLOOR_M: f32 = 2.0;

/// Minimum ground clearance of an own trap from any place where Artifact Hunt's artefact appears, metres: the room round it where both
/// teams go for it (GUESS).
const ARTEFACT_KEEP_OUT_M: f32 = 5.0;

/// A place of the mode's objective that no trap is laid by: a mate walks there as often as an enemy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KeepOut {
    at: Vec3,
    within_m: f32,
    /// How far over or under it still counts, metres.
    up_m: f32,
}

impl KeepOut {
    pub(super) fn container(at: Vec3) -> Self {
        Self { at, within_m: CONTAINER_KEEP_OUT_M, up_m: OBJECTIVE_FLOOR_M }
    }

    pub(super) fn spawner(at: Vec3) -> Self {
        Self { at, within_m: SPAWNER_KEEP_OUT_M, up_m: OBJECTIVE_FLOOR_M }
    }

    /// A base of Artifact Hunt, on every storey: the ways into it may climb.
    pub(super) fn base(at: Vec3) -> Self {
        Self { at, within_m: BASE_KEEP_M, up_m: f32::INFINITY }
    }

    /// A place where Artifact Hunt's artefact appears, on every storey: it may lie by a slope or by steps.
    pub(super) fn artefact(at: Vec3) -> Self {
        Self { at, within_m: ARTEFACT_KEEP_OUT_M, up_m: f32::INFINITY }
    }

    fn covers(&self, spot: Vec3) -> bool {
        (self.at.y - spot.y).abs() < self.up_m && self.at.distance_xz(spot) < self.within_m
    }
}

/// [carrier ways] Whether a trap at `spot` would lie on the carriers' way `way`: a leg of it on the spot's floor (an end within
/// [`OTHER_FLOOR_M`] of its height) passes nearer than the own-trap clearance [`OWN_TRAP_CLEAR_M`], the clearance the carriers'
/// own searches keep. Own traps catch mates (`Kill::Mate`), so a carrier's search refuses every way past one: on level_07 two
/// carriers stood 30 s in a pit with their batteries, its one way out (the ledge) shut by the trap a mate had put down there
/// on its camper job's point, refusing every route home till they died.
pub(super) fn on_carrier_way(way: &[Vec3], spot: Vec3) -> bool {
    way.windows(2).any(|leg| {
        (leg[0].y - spot.y).abs().min((leg[1].y - spot.y).abs()) < OTHER_FLOOR_M && off_route_m(leg, spot) < OWN_TRAP_CLEAR_M
    })
}

/// [own way out] Whether a trap at `spot` would shut its placer in where it stands at the press (`feet`): from its floor, a walk
/// that only goes farther from the new trap (the floors the placer's own searches may take by its fresh trap: off the trap's
/// height band, or past [`FIELD_M`] and farther from it than the feet by 0.1 m, `keep_off_open`; the nearer ones `fresh_shut`)
/// and keeps off the floors the team's other traps `own` shut (`hard_m` round each at about its height, and `hard_m` +
/// [`PROMISE_MARGIN_M`] round those still only `promised`, `TrapField::shut_promised_within`) comes to no floor out of them all:
/// beyond `hard_m` + [`PROMISE_MARGIN_M`] of the new trap and of every other one, where the searches keep off none. The walk is
/// held to [`WAY_OUT_M`] of the feet. Timed level_07 s12: a placer 1.14 m from its trap, in a pocket whose one way out passed
/// 0.86 m from it (inside even the fallback's [`FALLBACK_REACH_M`]), stood 154 s, every search "no way over the allowed floors".
/// A player does not put a trap between himself and the only way out of where he stands. Feet on no floor: not refused.
pub(super) fn shuts_placer_in(grid: &WalkGrid, feet: Vec3, spot: Vec3, hard_m: f32, own: &[Vec3], promised: &[Vec3]) -> bool {
    let Some(start) = grid.locate(feet, 1.0) else {
        return false;
    };
    let mine = feet.distance_xz(spot);
    let clear = hard_m + PROMISE_MARGIN_M;
    let others: Vec<(Vec3, f32)> = own
        .iter()
        .map(|&at| (at, if promised.iter().any(|p| p.distance_xz(at) < 0.05) { clear } else { hard_m }))
        .collect();
    let level = |p: Vec3, at: Vec3| (p.y - at.y).abs() < 1.0;
    let shut = |p: Vec3| others.iter().any(|&(at, r)| level(p, at) && p.distance_xz(at) <= r);
    let out = |p: Vec3| {
        p.distance_xz(spot) > clear && others.iter().all(|&(at, r)| !level(p, at) || p.distance_xz(at) > r + PROMISE_MARGIN_M)
    };
    let away = |p: Vec3| {
        let d = p.distance_xz(spot);
        !level(p, spot) || (d >= FIELD_M && d > mine + 0.1)
    };
    let mut seen = std::collections::HashSet::from([start]);
    let mut queue = std::collections::VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        for (next, _) in grid.links(node) {
            if !seen.insert(next) {
                continue;
            }
            let at = grid.position(next);
            if shut(at) {
                continue;
            }
            if out(at) {
                return false;
            }
            if away(at) && at.distance_xz(feet) <= WAY_OUT_M {
                queue.push_back(next);
            }
        }
    }
    true
}

/// [own way out] How far from its feet [`shuts_placer_in`] looks for the placer's way out, metres.
const WAY_OUT_M: f32 = 6.0;

/// [carrier ways] The ways home of [`carrier_ways_of`] for a [`Search`], made at the first candidate that reaches their check (a
/// think whose candidates all fail the rules before it reads none), once.
pub(super) struct CarrierWays<'a> {
    ways: std::cell::OnceCell<Vec<Arc<Vec<Vec3>>>>,
    make: Option<&'a dyn Fn() -> Vec<Arc<Vec<Vec3>>>>,
}

impl<'a> CarrierWays<'a> {
    /// The ways `make` gives, made when first asked.
    pub(super) fn later(make: &'a dyn Fn() -> Vec<Arc<Vec<Vec3>>>) -> Self {
        Self { ways: std::cell::OnceCell::new(), make: Some(make) }
    }

    /// The ways `ways`, known already.
    #[cfg(test)]
    pub(super) fn known(ways: Vec<Arc<Vec<Vec3>>>) -> Self {
        Self { ways: std::cell::OnceCell::from(ways), make: None }
    }

    fn get(&self) -> &[Arc<Vec<Vec3>>] {
        self.ways.get_or_init(|| self.make.map_or_else(Vec::new, |make| make()))
    }
}

/// [carrier ways] The ways home of `side`'s carriers (map side `map_side`) that the map keeps (`Tactics::carrier_static_way`,
/// read only: none is searched here): from the stand of every battery spawner `spawners` and of every battery lying now.
pub(super) fn carrier_ways_of(
    tactics: &super::super::tactics::Tactics,
    view: &super::super::view::MatchView,
    side: Side,
    map_side: Option<i32>,
    spawners: &[Vec3],
) -> Vec<Arc<Vec<Vec3>>> {
    let Some(home) = side.team().and_then(|team| view.container_of(team)).map(|c| c.at) else {
        return Vec::new();
    };
    let lying = view.batteries.iter().filter_map(|b| match b {
        super::super::view::BatteryState::Free(at) => Some(*at),
        _ => None,
    });
    let mut ways: Vec<Arc<Vec<Vec3>>> = Vec::new();
    for at in spawners.iter().copied().chain(lying) {
        let Some(stand) = tactics.stand_to_take(at) else {
            continue;
        };
        if !tactics.carrier_key(stand, home, map_side).is_some_and(|key| tactics.carrier_way_kept(key)) {
            continue;
        }
        if let Some(Some(way)) = tactics.carrier_static_way(stand, home, map_side, false)
            && !ways.iter().any(|w| Arc::ptr_eq(w, &way))
        {
            ways.push(way);
        }
    }
    ways
}

/// The best spot of the eight round the bot, if one passes.
#[cfg(test)]
pub(super) fn choose(s: &Search) -> Option<Chosen> {
    choose_counted(s, &mut [0; tally::Candidate::ALL.len()])
}

/// [`choose`], counting each refused candidate by [`tally::Candidate`] into `refused` (counts only: the pick is the same).
pub(super) fn choose_counted(s: &Search, refused: &mut [u32; tally::Candidate::ALL.len()]) -> Option<Chosen> {
    use tally::Candidate;
    let mut refuse = |c: Candidate| refused[c.index()] += 1;
    let t = s.t;
    let mut best: Option<(Chosen, f32)> = None;
    for k in 0..YAWS {
        let yaw = std::f32::consts::TAU * k as f32 / YAWS as f32;
        let d = dir(yaw);
        let spot = Vec3::new(
            s.feet.x + d[0] * s.reach_m,
            s.feet.y,
            s.feet.z + d[1] * s.reach_m,
        );
        // [A145] A candidate on the spot of a killed holder is the one the carrier waited for.
        let wished = s.wish.is_some_and(|w| w.wants(spot));
        #[cfg(test)]
        if wished {
            defeated::count(defeated::CANDIDATES);
        }
        let Some(spot) = good_floor(s.grid, spot, t) else {
            refuse(Candidate::Floor);
            #[cfg(test)]
            {
                gates::count(gates::R_FLOOR);
                if wished {
                    defeated::count(defeated::R_FLOOR);
                }
            }
            continue;
        };
        // With the landing rule the candidate lies where the look for its own floor lands (a spot higher or lower than
        // the feet is reached by another steepness); none where no look reaches.
        let spot = match s.press {
            None => spot,
            Some((crouched, wanted)) => {
                let Some(look) = press_look(crouched, wanted, s.feet.y - spot.y) else {
                    refuse(Candidate::NoLook);
                    #[cfg(test)]
                    {
                        gates::count(gates::NO_LOOK);
                        if wished {
                            defeated::count(defeated::R_LOOK);
                        }
                    }
                    continue;
                };
                Vec3::new(s.feet.x + d[0] * look.run_m, spot.y, s.feet.z + d[1] * look.run_m)
            }
        };
        if (s.in_spawn)(spot) {
            refuse(Candidate::Spawn);
            #[cfg(test)]
            {
                gates::count(gates::R_SPAWN);
                if wished {
                    defeated::count(defeated::R_SPAWN);
                }
            }
            continue;
        }
        if s.keep_outs.iter().any(|keep_out| keep_out.covers(spot)) {
            refuse(Candidate::Objective);
            continue;
        }
        if s.carrier_ways.is_some_and(|ways| ways.get().iter().any(|way| on_carrier_way(way, spot))) {
            refuse(Candidate::CarrierWay);
            continue;
        }
        if s.own.iter().any(|own| own.distance_xz(spot) < t.near_own_m) {
            refuse(Candidate::Own);
            #[cfg(test)]
            {
                gates::count(gates::R_OWN);
                if wished {
                    defeated::count(defeated::R_OWN);
                }
            }
            continue;
        }
        // Off its own route ahead, unless it stands.
        if !s.staying && off_route_m(s.ahead, spot) < t.lateral_m.max(AVOID_M) - 1e-3 {
            refuse(Candidate::Route);
            #[cfg(test)]
            {
                gates::count(gates::R_ROUTE);
                if wished {
                    defeated::count(defeated::R_ROUTE);
                }
            }
            continue;
        }
        // [A309] Only forward enough on the way to the enemy's home: nearer its own, enemies rarely come.
        if let Some((own, enemy, least)) = s.homes
            && forward_share(own, enemy, spot) < least
        {
            refuse(Candidate::LowScore);
            continue;
        }
        // Where its own body will be: it keeps off the disc.
        if s.feet.distance_xz(spot) < AVOID_M - 0.2 {
            refuse(Candidate::Body);
            #[cfg(test)]
            {
                gates::count(gates::R_BODY);
                if wished {
                    defeated::count(defeated::R_BODY);
                }
            }
            continue;
        }
        // [own way out] Not where its placer would be shut in by it.
        if shuts_placer_in(s.grid, s.feet, spot, t.keep_off.hard_m, s.own, s.promised) {
            refuse(Candidate::ShutsIn);
            continue;
        }
        // The mates are the ones who walk onto a killed holder's spot next: a wider guard there.
        let friend_m = match s.wish {
            Some(w) if wished => w.friend_m.max(t.friend_m),
            _ => t.friend_m,
        };
        let friends = friend_flow(s.mates, spot, friend_m);
        if friends > 0 {
            refuse(Candidate::Friend);
            #[cfg(test)]
            {
                gates::count(gates::R_FRIEND);
                if wished {
                    defeated::count(defeated::R_FRIEND);
                }
            }
            continue;
        }
        let present = presence(s.lanes, spot, s.now);
        let value = score(present, friends, t);
        if value < t.min_score && !wished {
            refuse(if present > 0.0 { Candidate::LowScore } else { Candidate::NoLane });
            #[cfg(test)]
            gates::count(gates::R_SCORE);
            continue;
        }
        // The better score wins; a look that turns the view less is worth a
        // little (a half turn costs 0.1).
        let rank = value - 0.1 * turn(s.view_yaw, yaw).abs() / std::f32::consts::PI + if wished { WISH_RANK } else { 0.0 };
        if best.is_none_or(|(_, r)| rank > r) {
            best = Some((
                Chosen {
                    yaw,
                    spot,
                    score: value,
                    wished,
                },
                rank,
            ));
        }
    }
    best.map(|(chosen, _)| chosen)
}
