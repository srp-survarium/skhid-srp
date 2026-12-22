//! The straight lines a body walks without a route: whether one is clear, leaves a zone, steps off an edge; and where a route's
//! floors ahead are shut.

use mapdata::NodeId;
use mapdata::Vec3;
use mapdata::WalkGrid;
use mapdata::grid::MARGINAL_JUMP_M;
use mapdata::grid::STEP_UP_M;

use super::super::path::Route;
use super::super::path;
use super::super::side::Side;
use super::Tactics;
use super::way_out::mild;

/// A body on refused floors may test a line over them this much beyond the way to the nearest allowed floor
/// ([`Tactics::zone_exit`]), metres: the turns of a way out, a stride's overshoot.
const ZONE_EXIT_SLACK_M: f32 = 1.0;
/// … and looks for that floor within this height of its feet (one storey) and this far, metres.
const ZONE_EXIT_STOREY_M: f32 = 2.5;
const ZONE_EXIT_MAX_M: f32 = 64.0;
/// [`Tactics::ledge_ahead`]: a ledge to jump up is looked for from this far
/// ahead of the stuck body …
const LEDGE_NEAR_M: f32 = 0.2;
/// … to this far (a stuck body stands at the ledge's face, a world is up to
/// 0.7 s old at the press), metres …
const LEDGE_FAR_M: f32 = 1.0;
/// … and this far to either side of its facing, metres.
const LEDGE_ASIDE_M: f32 = 0.4;

/// [`Tactics::floor_free_step`]: a point of the way has a floor under it when one is this near across, metres: a grid
/// cell's diagonal (0.25 m cells) and a little, so a point half a metre off a 0.10 m rail has none.
const FLOOR_STEP_NEAR_M: f32 = 0.3;
/// A held route is looked over this far ahead for zones it would meet on,
/// metres (GUESS: 3 s of a sprint, past the time a zone's prediction is
/// sure).
const HELD_AHEAD_M: f32 = 15.0;
/// ... at points this far apart along it, metres (two floors).
const HELD_STEP_M: f32 = 0.5;
/// How a step of a body that no way leads on from may lie to the zones ([`Tactics::zone_free_step`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ZoneRule {
    /// Off every zone that is not open.
    Free,
    /// No worse than where it stands: over floors shut by no zone but those that shut its own floor, and from the band of such a zone onto
    /// the floors it hurts on only where it is a mild one. A body that stands in a zone has no other step to take: with [`Self::Free`]
    /// alone each was refused, and it stood there until it died (level_06's slow zone, 13 to 97 s at a time).
    NoWorse,
}

impl ZoneRule {
    /// The rules a stuck body of `side` tries its ways by, the better first. Two teams' bots keep to [`Self::Free`] until their bench.
    pub(crate) fn stuck_rules(side: Side) -> &'static [Self] {
        match side {
            Side::Team(_) => &[Self::Free],
            Side::Lone(_) => &[Self::Free, Self::NoWorse],
        }
    }

    /// Whether a body at `from` may step to `to`.
    pub(crate) fn lets_step(self, tactics: &Tactics, from: Vec3, to: Vec3, time: u32) -> bool {
        self.lets_pass(tactics, from, [from, to], time)
    }

    /// Whether a body at `from` may come down at `on`: the ground under its whole way there, not only where it lands, as it may come down
    /// sooner. [`Self::lets_step`] does not see that ground: it looks a metre down.
    pub(crate) fn lets_land(self, tactics: &Tactics, from: Vec3, on: Vec3, time: u32) -> bool {
        self.lets_pass(tactics, from, [Vec3::new(from.x, on.y, from.z), on], time)
    }

    /// Whether a body that stands at `from` may be on the floors from `a` to `b`.
    fn lets_pass(self, tactics: &Tactics, from: Vec3, [a, b]: [Vec3; 2], time: u32) -> bool {
        match self {
            Self::Free => tactics.zone_free_step(a, b, time),
            Self::NoWorse => (1..=3).all(|k| tactics.no_worse_at(from, a + (b - a) * (k as f32 / 3.0), time)),
        }
    }
}

/// [A395a] The route a body walking out of a zone's floors holds ([`Tactics::route_shut_ahead`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WalkRoute {
    /// The route it held when its walk out began: planned for the zones as they were then.
    Held,
    /// One planned since, from inside the zone (its search's start there, [`Tactics::escape`]).
    Planned,
}

/// How a body on floors routes keep off walks out of them ([`Tactics::zone_exit`]): the lines its walk tests may cross
/// the refused floors of their first stretch, within `reach` metres ([`Tactics::clear_line_leaving`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ZoneExit {
    /// Out of a zone's floors: on the floors the marking hurts (the margin's under `Marking::Margin`, the client's
    /// capsule's under `Marking::Capsule`), or a dry island. Its lines cross any refused floor within the reach.
    Out { reach: f32 },
    /// [A395a] Off the margin's band (`Marking::Capsule`), where the client hurts no body: its lines cross only the
    /// floors a body may stand on (`Hazards::stand_allowed`), never one the zone hurts.
    Band { reach: f32 },
}

impl ZoneExit {
    /// How far the lines may cross the refused floors, metres.
    pub(crate) fn reach(self) -> f32 {
        match self {
            Self::Out { reach } | Self::Band { reach } => reach,
        }
    }
}

impl Tactics {
    /// Whether the route a body at `feet` holds is shut ahead: a floor a
    /// zone marks within [`HELD_AHEAD_M`] along it is not open when the
    /// body can get there ([`Self::allowed_from`]'s test). A route is
    /// planned for the zones as they were then; a zone that came on since,
    /// or one the body is late for, would be walked into (the Cologne
    /// anomaly bench, runs 1 and 3: 1.2 s on a zone's floors while on).
    ///
    /// On a crossing (`crossing`, `crossing.rs`), the floors only zones on all
    /// match mark do not shut it: the crossing was weighed when planned.
    ///
    /// [A395a] A body on a zone's refused floors (`walk`: its walk out's route) is not looked over on a route planned
    /// since its walk began ([`WalkRoute::Planned`]): the search's start inside the zone ([`Self::escape`]) took the way
    /// out, or forward through a zone that stays off till the body is out; nor with no walk (`Feel::zone_lines` off). The
    /// route it held before ([`WalkRoute::Held`]) is shut when it does not leave those floors within the way out's reach
    /// ([`Self::zone_exit`]): a floor shut when the body gets there, farther off than that reach, before any open one.
    /// Its walk would follow such a route on across the zone, each tick's lines within the reach of where the feet are
    /// then ([`Self::clear_line_leaving`]): 29 to 33 of the 42 bot-seconds on hurt floors after a walk out in a
    /// Mamayev Kurgan trace. Planned again from where it stands, it takes the way out.
    pub(crate) fn route_shut_ahead(
        &self,
        route: &mut Route,
        feet: Vec3,
        time: u32,
        crossing: bool,
        walk: Option<WalkRoute>,
    ) -> bool {
        if self.hazards.zones.is_empty() && self.hazards.live.is_empty() {
            return false;
        }
        let grid = &self.world.grid;
        let (from, _) = route.progress(feet);
        let to = (from + HELD_AHEAD_M).min(route.length());
        let steps = ((to - from) / HELD_STEP_M).ceil().max(0.0) as u32;
        // [route shut] The floors the route stands on, in order: a walked leg's floor every `HELD_STEP_M`; a jump or drop leg
        // its take-off and its landing, never a point of its flight (a gap jump's air over a zone's floor in the gap is no walk
        // there: the search crossed it by the link, and `grid.locate` of the air point found the floor 2.4 m under it, tdm m6
        // s2's place 15 standing 20 s while its every route was shut so).
        let mut stood: Vec<Vec3> = Vec::with_capacity(steps as usize + 3);
        let mut last_leg = None;
        for k in 0..=steps {
            let s = (from + k as f32 * HELD_STEP_M).min(to);
            match route.flight_leg(s) {
                Some(leg) if last_leg != Some(leg) => {
                    last_leg = Some(leg);
                    stood.push(route.points()[leg - 1].at);
                    stood.push(route.points()[leg].at);
                }
                Some(_) => {}
                None => stood.push(route.floor_point(s)),
            }
        }
        #[cfg(test)]
        if last_leg.is_some() {
            shut_flights::count();
        }
        let mut points = stood.into_iter();
        // Shut at `point` when the body gets there.
        let shut_at = |point: &Vec3| {
            grid.locate(*point, 0.6).is_some_and(|node| {
                self.hazards.marked_at(node)
                    && !(crossing && self.hazards.only_fixed_at(node))
                    && !self.hazards.allowed_arriving(node, time, point.distance_xz(feet))
            })
        };
        if !grid.locate(feet, 1.5).is_some_and(|node| !self.hazards.allowed(node, time)) {
            return points.any(|point| shut_at(&point));
        }
        match (walk, self.zone_exit(feet, time)) {
            (None | Some(WalkRoute::Planned), _) | (_, None) => false,
            (Some(WalkRoute::Held), Some(exit)) => {
                let reach = exit.reach();
                points.take_while(shut_at).any(|point| point.distance_xz(feet) > reach)
            }
        }
    }

    /// Whether a step from `a` to `b` keeps off the zones' floors that are
    /// not open now ([`Hazards::allowed`]): walls and edges are not looked
    /// at (the stuck watch's keys are for those).
    pub(crate) fn zone_free_step(&self, a: Vec3, b: Vec3, time: u32) -> bool {
        let grid = &self.world.grid;
        (1..=3).all(|k| {
            let point = a + (b - a) * (k as f32 / 3.0);
            grid.locate(point, 1.0)
                .is_none_or(|node| self.hazards.allowed(node, time))
        })
    }

    /// Whether the floor at `point` is no worse for a body at `from` than its own ([`ZoneRule::NoWorse`]).
    fn no_worse_at(&self, from: Vec3, point: Vec3, time: u32) -> bool {
        let grid = &self.world.grid;
        let Some(node) = grid.locate(point, 1.0) else {
            return true;
        };
        let here: Vec<(usize, bool)> =
            grid.locate(from, 1.5).into_iter().flat_map(|node| self.hazards.shutting_zones(node, time)).map(|(zone, hurts)| (zone.zone, hurts)).collect();
        self.hazards.live_opens(node, time)
            && self.hazards.shutting_zones(node, time).all(|(zone, hurts)| {
                here.iter().any(|&(index, hurts_here)| index == zone.zone && (!hurts || hurts_here || mild(zone.hit_per_s())))
            })
    }

    /// Whether the way from `a` to `b` has a floor under it all along, every half metre: a floor a body stands on within
    /// [`FLOOR_STEP_NEAR_M`] across, no more than a lip's drop ([`mapdata::grid::LIP_DROP_M`]) under `a`'s feet and no more
    /// than the client's step ([`WalkGrid::body`]'s) over them. An edge with a fall past it, or a wall a walk does not get
    /// up, fails it. The stuck recovery's keys (`UnstickTuning::escape_floor`).
    pub(crate) fn floor_free_step(&self, a: Vec3, b: Vec3) -> bool {
        let grid = &self.world.grid;
        let step = grid.body().step;
        let n = (a.distance_xz(b) / 0.5).ceil().max(1.0) as u32;
        (1..=n).all(|k| {
            let point = a + (b - a) * (k as f32 / n as f32);
            grid.locate_within(point, FLOOR_STEP_NEAR_M, step).is_some_and(|node| {
                let y = grid.position(node).y;
                y >= a.y - mapdata::grid::LIP_DROP_M && grid.can_stand(node)
            })
        })
    }

    /// [ledge-drop escape] The fall of a way from `a` to `b` that goes down off an edge the body may take: every half metre a
    /// floor a body stands on within [`FLOOR_STEP_NEAR_M`] across (the highest under the point), no more than the client's step
    /// over the floor before it and no more than the harmless fall ([`mapdata::Body::max_drop`]) under `a`'s feet; the last one
    /// a lip's drop ([`mapdata::grid::LIP_DROP_M`]) or more under them (else [`Self::floor_free_step`] takes the way), on a
    /// floor the spawns walk to and that walks back to the main area ([`WalkGrid::reached`],
    /// [`WalkGrid::returns`]), so the step off ends on ground the routes go on from. `None` for any other way. The stuck
    /// recovery's last tries at a lip (`Bots::fixed`).
    pub(crate) fn drop_free_step(&self, a: Vec3, b: Vec3) -> Option<f32> {
        let grid = &self.world.grid;
        let (step, deepest) = (grid.body().step, a.y - grid.body().max_drop);
        let n = (a.distance_xz(b) / 0.5).ceil().max(1.0) as u32;
        let mut level = a.y;
        let mut last = None;
        for k in 1..=n {
            let point = a + (b - a) * (k as f32 / n as f32);
            let near = FLOOR_STEP_NEAR_M;
            let node = grid
                .floors_in([point.x - near, point.z - near, point.x + near, point.z + near])
                .filter(|&node| {
                    let at = grid.position(node);
                    at.distance_xz(point) <= near && at.y <= level + step && at.y >= deepest && grid.can_stand(node)
                })
                .max_by(|&p, &q| grid.position(p).y.total_cmp(&grid.position(q).y))?;
            level = grid.position(node).y;
            last = Some(node);
        }
        let fall = a.y - level;
        last.filter(|&node| fall >= mapdata::grid::LIP_DROP_M && grid.reached(node) && grid.returns(node)).map(|_| fall)
    }

    /// The rise of the lowest ledge a stuck body at `feet` facing `yaw` can
    /// jump up, if there is one ahead: a floor to stand on more than the
    /// client's step-up ([`STEP_UP_M`], which it walks up by itself) and at
    /// most [`MARGINAL_JUMP_M`] above the feet (under the standing jump's top,
    /// [`mapdata::grid::STANDING_JUMP_M`]), [`LEDGE_NEAR_M`]..[`LEDGE_FAR_M`]
    /// ahead along `yaw` and within [`LEDGE_ASIDE_M`] to a side. The
    /// unstick's forward jump (`Bots::fixed`): a body held by a ledge it
    /// walks at gets up it, any other stop backs off with no jump.
    pub(crate) fn ledge_ahead(&self, feet: Vec3, yaw: f32) -> Option<f32> {
        let grid = &self.world.grid;
        let [fx, fz] = super::super::kin::forward(yaw);
        let reach = LEDGE_FAR_M + LEDGE_ASIDE_M;
        grid.floors_in([
            feet.x - reach,
            feet.z - reach,
            feet.x + reach,
            feet.z + reach,
        ])
        .filter_map(|node| {
            let at = grid.position(node);
            let (ex, ez) = (at.x - feet.x, at.z - feet.z);
            let ahead = ex * fx + ez * fz;
            let across = (ex * fz - ez * fx).abs();
            let rise = at.y - feet.y;
            ((LEDGE_NEAR_M..=LEDGE_FAR_M).contains(&ahead)
                && across <= LEDGE_ASIDE_M
                && rise > STEP_UP_M
                && rise <= MARGINAL_JUMP_M
                && grid.can_stand(node))
            .then_some(rise)
        })
        .min_by(f32::total_cmp)
    }

    /// Whether a body walks from `a` to `b` in a line, on allowed floors; into their base if `objective`.
    pub(crate) fn clear_line_for(
        &self,
        a: Vec3,
        b: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) -> bool {
        let grid = &self.world.grid;
        let Some((from, to)) = line_ends(grid, a, b) else {
            return false;
        };
        path::straight_where(grid, from, to, |node| {
            self.allowed(node, time, side, objective)
        })
    }

    /// For a body with its feet at `feet` on floors a zone refuses at `time` ([`Hazards::allowed`]: the refusal
    /// [`Self::clear_line_for`] refuses its lines by): how it walks out ([`ZoneExit`]), and how far its walk may test a
    /// line over the refused floors, metres: the way to the nearest floor the zones allow and [`ZONE_EXIT_SLACK_M`] more.
    /// None where it stands on allowed floors. Its route out runs over the refused floors, so a line from it may cross as
    /// much of them as that way is long ([`Self::clear_line_leaving`]), and no more. A dry island counts as refused
    /// ([`Self::on_island`]): its way off crosses the ring. [A395a] With the capsule's marking
    /// (`HazardTuning::capsule_exits`) the walk out of a zone ([`ZoneExit::Out`]) starts only on the floors the client's
    /// damage zone lists a standing body on (`hazards::capsule_touches`); on the margin's band the body leaves the band
    /// over its floors and never a hurt one ([`ZoneExit::Band`]).
    pub(crate) fn zone_exit(&self, feet: Vec3, time: u32) -> Option<ZoneExit> {
        let grid = &self.world.grid;
        let here = grid.locate(feet, 1.5)?;
        let island = self.island_test();
        if self.hazards.allowed(here, time) && !island(here) {
            return None;
        }
        let nearest = |radius: f32| {
            grid.floors_in([feet.x - radius, feet.z - radius, feet.x + radius, feet.z + radius])
                .filter(|&node| {
                    self.hazards.allowed(node, time) && (grid.position(node).y - feet.y).abs() <= ZONE_EXIT_STOREY_M && !island(node)
                })
                .map(|node| grid.position(node).distance_xz(feet))
                .min_by(f32::total_cmp)
        };
        let depth = [2.0, 4.0, 8.0, 16.0, 32.0, ZONE_EXIT_MAX_M].into_iter().find_map(nearest).unwrap_or(ZONE_EXIT_MAX_M);
        let reach = depth + ZONE_EXIT_SLACK_M;
        // On the band by the floor's marks, and the client's capsule at the body's own feet touches no zone (the marks
        // test it at the floor's centre): else a walk out.
        let band = !island(here) && self.hazards.band_exit(here, time) && !self.hazards.hits_feet(grid, here, feet, time);
        Some(if band { ZoneExit::Band { reach } } else { ZoneExit::Out { reach } })
    }

    /// [`Self::clear_line_for`] for a body on refused floors ([`Self::zone_exit`]): the refused floors of the line's
    /// first stretch are walked, within the exit's reach of its start and before the first allowed floor, the way
    /// [`Self::clear_step_for`] lets a body out of a lip's band: out, not across a zone's core or back in. From the
    /// margin's band ([`ZoneExit::Band`]) only floors a body may stand on ([`Hazards::stand_allowed`]): no floor the
    /// zone hurts. The spawn rule still holds.
    pub(crate) fn clear_line_leaving(&self, a: Vec3, b: Vec3, time: u32, side: Option<i32>, objective: bool, exit: ZoneExit) -> bool {
        let grid = &self.world.grid;
        let Some((from, to)) = line_ends(grid, a, b) else {
            return false;
        };
        let left = std::cell::Cell::new(false);
        let island = self.island_test();
        let (reach, band) = match exit {
            ZoneExit::Out { reach } => (reach, false),
            ZoneExit::Band { reach } => (reach, true),
        };
        path::straight_where(grid, from, to, |node| {
            if !self.spawn_ok(node, side, objective) {
                return false;
            }
            if self.hazards.allowed(node, time) && !island(node) {
                left.set(true);
                return true;
            }
            !left.get() && grid.position(node).distance_xz(a) <= reach && (!band || self.hazards.capsule_clear(node, time))
        })
    }

    /// [`Self::clear_line_for`] over zones' floors too, those that switch
    /// as well as those on all match (the spawn rule still holds): the
    /// caller weighs every zone's damage (a battery's crossing, `collect`).
    /// No pocket or fall is checked either.
    pub(crate) fn clear_line_through_zones(
        &self,
        a: Vec3,
        b: Vec3,
        side: Option<i32>,
        objective: bool,
    ) -> bool {
        let grid = &self.world.grid;
        let Some((from, to)) = line_ends(grid, a, b) else {
            return false;
        };
        path::straight_where(grid, from, to, |node| self.spawn_ok(node, side, objective))
    }

    /// [`Self::clear_line_for`] for the fight's side step: nor into a
    /// pocket with no standing-jump way out (`escape::standing_exit`) the
    /// bot at `a` is not in already. A step off a rim into a pit it never
    /// gets out of costs the bot the match; in its own pocket it steps as
    /// it likes. Once bots sprint, a pocket with a sprint exit counts too,
    /// for one not carrying. Nor onto a floor near an unwalled fall
    /// (`WalkGrid::near_fall`): a stride's overshoot there goes over the
    /// edge (a third of the falls off route that keeping such edges
    /// added were side steps: `player_bots_mapdata.md`, "Grid: walls at
    /// the body's height").
    ///
    /// With [`Self::clear_step_sees_lip`] the same holds for a lip's band
    /// ([`WalkGrid::near_lip`], which holds the lip floors too): the step
    /// does not end in it, and does not cross it unless the body starts in
    /// it (then it may step out of it, over the band's floors; one that
    /// stays in it, or goes along it, is refused). The band is a body's
    /// width past the lip, and a stride's overshoot ends over the lip
    /// (28 % of the unplanned falls on lips in the Cologne trace came from
    /// a step or weave in the last 0.5 s). Where no step is cleared the
    /// caller leaves the keys as they were (`drive_tick`: no weave, the
    /// body stands or walks straight).
    pub(crate) fn clear_step_for(
        &self,
        a: Vec3,
        b: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
    ) -> bool {
        self.clear_step_seeing(a, b, time, side, objective, false)
    }

    /// [`Self::clear_step_for`], with `sees_open` (`aim.combat.clear_step_sees_open`, A269c) over the floors near an open side
    /// too ([`WalkGrid::near_open_side`], with the grid's table of open sides): the step does not end on one nor cross one unless the
    /// body starts on one, as at a lip's band, and the way has a floor under it all along no more than a lip's drop down
    /// ([`Self::floor_free_step`]). Such an edge has no link, so the lip's band does not see it, and the client's capsule walks off
    /// it (`kin::Edge::ClientWalksOff`): a side step at it was the lip guard's to stop, a key change a tick (A269b).
    pub(crate) fn clear_step_seeing(
        &self,
        a: Vec3,
        b: Vec3,
        time: u32,
        side: Option<i32>,
        objective: bool,
        sees_open: bool,
    ) -> bool {
        let grid = &self.world.grid;
        let (Some(from), Some(to)) = (grid.locate(a, 1.0), grid.locate(b, 0.6)) else {
            return false;
        };
        let open = |node: NodeId| sees_open && grid.near_open_side(node);
        let leaving_open = open(from);
        if open(to) || (sees_open && !self.floor_free_step(a, b)) {
            return false;
        }
        let home = grid.pocket_of(from);
        let trap = |node: NodeId| {
            grid.near_fall(node)
                || grid.pocket_of(node).is_some_and(|pocket| {
                    Some(pocket) != home
                        && !super::super::escape::standing_exit(grid, &self.escapes, pocket)
                })
        };
        // The lip band: its end always, its floors on the line unless the
        // body starts in it (`near_lip` holds the lip floors themselves).
        let sees_lip = self.clear_step_sees_lip;
        let leaving = grid.near_lip(from);
        !(trap(to) || (sees_lip && grid.near_lip(to)))
            && path::straight_where(grid, from, to, |node| {
                self.allowed(node, time, side, objective)
                    && !trap(node)
                    && !(sees_lip && !leaving && grid.near_lip(node))
                    && !(!leaving_open && open(node))
            })
    }
}

/// The floors a line from `a` to `b` runs between ([`Tactics::clear_line_for`]):
/// `a`'s, and the floor under `b`, in its cell
/// (the nearest in height, in the window [`WalkGrid::locate`] takes). The
/// nearest floor round `b` is not its end when none is under it: a jump's
/// run-up 0.8 m behind its take-off at the end of a corridor one floor wide
/// and on the diagonal was over no floor, `locate` found the bot's own floor
/// 0.55 m from it, so the line to it was clear and the bot walked at it for
/// every try (level_06 day 4's pocket at (92.1, 139.4)).
fn line_ends(grid: &WalkGrid, a: Vec3, b: Vec3) -> Option<(NodeId, NodeId)> {
    let from = grid.locate(a, 1.0)?;
    let dy = |n: NodeId| grid.position(n).y - b.y;
    let to = grid
        .floors_in([b.x, b.z, b.x, b.z])
        .filter(|&n| (-2.5..=1.0).contains(&dy(n)))
        .min_by(|&m, &n| dy(m).abs().total_cmp(&dy(n).abs()))?;
    Some((from, to))
}

/// [route shut] The bench's count of the route checks ([`Tactics::route_shut_ahead`]) that looked over a jump or drop leg by
/// its take-off and landing (test builds; logging only).
#[cfg(test)]
pub(crate) mod shut_flights {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    pub(super) fn count() {
        COUNT.fetch_add(1, Relaxed);
    }
    pub(crate) fn counts() -> [u64; 1] {
        [COUNT.load(Relaxed)]
    }
}
