//! The hop of a body caught on rising ground ([`Motor::hop_key`]).

use mapdata::Vec3;

use super::super::kin::TICK_S;
use super::super::path::Route;
use super::Motor;
use super::press::JumpBy;
use super::walk::LOW_AHEAD_M;
use crate::v026g::drive::key;
#[cfg(test)]
use super::counters::hop_off_drops;

/// The hop's trail keeps this many walking ticks (4 s: more than a
/// world's period while a bot walks) …
const HOP_TRAIL_TICKS: usize = 80;
/// … and is dropped after this many ticks of not walking a route (1 s).
const HOP_GAP_TICKS: u32 = 20;
/// A move of a tick longer than this, metres, is a world's correction,
/// not the keys' (a sprint moves 0.26 m a tick).
const HOP_STEP_M: f32 = 0.5;
/// The trail's floors this far to a side of the way, metres, are the
/// ground about the body.
const HOP_SIDE_M: f32 = 1.0;
/// [fix-lip] The route's heights are read this often, metres, between the feet and a drop's take-off ([`Motor::climbs_before`]): a
/// grid cell.
const HOP_CLIMB_STEP_M: f32 = 0.25;

impl Motor {
    /// [fix-lip] The log line of the last hop kept off the route's drop, once.
    pub(crate) fn take_hop_line(&mut self) -> Option<String> {
        self.hops.hop_line.take()
    }

    /// The hop of this tick: a jump when a world has just put the body
    /// well behind where its keys took the reckoning ([`Self::stalled`])
    /// while the ground about it climbs a little ([`Self::rises`]): a lip,
    /// a step the grid walks up and the body caught on. Players jump over
    /// such things on the move; a bot's route jumps only at its jump
    /// links, and the stuck watch (`stuck.rs`) steps in only once the body
    /// has not moved for 1.5 s.
    ///
    /// The signal is the reckoned feet going back along the way from one
    /// tick to the next: the keys never move them back, only a world does
    /// (`body`: the world's feet and the inputs since played again), and by
    /// as much as the body was short of the reckoning (`last_error`, along
    /// the way). It is read from the poses the motor is given, and the
    /// ground from the floors the reckoning walked (the route's corners are
    /// far apart: a lip between two is not in its heights).
    ///
    /// `may`: walking the way, not turning hard, not hurt so it does not
    /// jump. None by a low floor (where
    /// it walks crouched), nor by a jump of the route or soon after one,
    /// nor within [`Feel::hop_every_s`] of the last. Both looked for from
    /// [`Feel::hop_look_m`] behind: a world may put the body back behind a
    /// corner the route has it past ([`Route::progress`] never goes back).
    /// Keeps the trail.
    pub(super) fn hop_key(
        &mut self,
        route: &Route,
        s: f32,
        feet: Vec3,
        way: Option<[f32; 2]>,
        may: bool,
        held_short_m: f32,
    ) -> u32 {
        let feel = &self.feel;
        let fresh = self
            .hops.trail
            .back()
            .is_some_and(|&(at, _)| self.decision.clock.wrapping_sub(at) <= HOP_GAP_TICKS);
        if !fresh {
            self.hops.trail.clear();
        }
        let cooled = self
            .hops.hopped
            .is_none_or(|at| self.decision.clock.wrapping_sub(at) as f32 * TICK_S >= feel.hop_every_s.get());
        let jumped = self
            .route_jump.jump_try
            .and_then(|jump| jump.pressed)
            .is_some_and(|at| self.since(at) < feel.hop_after_jump_s);
        let from = (s - feel.hop_look_m).max(0.0);
        let low = route.low_ahead(from, feel.hop_look_m + LOW_AHEAD_M);
        let jump_near = route
            .next_jump(from)
            .is_some_and(|(_, before)| before <= 2.0 * feel.hop_look_m);
        // [fix-lip] And off the route's own drops: a drop's waypoint has no jump (`next_jump` passed it). In the spot suite (887697d4a)
        // S222 hopped 0.38 m before a drop's take-off (keys 0x11), and the hop flew the body 2.4 m past the drop's landing.
        // [fix-lip] Only a take-off ahead of the feet, or at most the capsule's hold radius behind them (a body standing at the rim may
        // project that far past it, `Body::hold_radius`, 0.311 m with the clients' numbers): the window starts `hop_look_m` back, and a
        // take-off further behind is a drop the body is past (the combined bench's tdm-m6-s2, a hop kept off 2.31 m past one).
        // The window's end stays where the jumps' is (`from` + 2 `hop_look_m`); a drop leg the feet are on already reads as its take-off.
        let back = (s - mapdata::Body::client().hold_radius()).max(from);
        let drop_edge = route
            .next_drop_edge_along(back, from + 2.0 * feel.hop_look_m - back)
            .filter(|&edge| edge >= back);
        // [fix-lip] But not when the route climbs a hop's rise between the feet and that take-off ([`Self::climbs_before`]): the rise
        // the body is caught on lies before the drop, and the drop's top is out of reach until it is over it. The combined bench's
        // tdm-m5-s3 and batt-m5-s2 (d501b9da8): 5 bots held 2-3 s at a 0.35 m lip at (-56.0, 8.4, 11.3) whose top carries a drop's
        // take-off 0.96 m on, the hop kept off it ("stalls at a step"); the grid's floors on the way are 8.86-8.96 against the
        // feet's 8.45, and the game's own lip top is 8.735 (the capture, `under_feet_v1.py`). S222's hop was on the drop's top.
        let climb = drop_edge.is_some_and(|edge| self.climbs_before(route, s, edge, feet));
        let drop_near = drop_edge.filter(|_| !climb);
        let hop_but_drop = may
            && !self.route_jump.carrying
            && cooled
            && !jumped
            && !low
            && !jump_near
            && self.stalled(feet, held_short_m)
            && self.rises(route, s, feet);
        let hop = hop_but_drop && drop_near.is_none();
        if hop && climb {
            bench!(hop_off_drops::climbed());
            self.hops.hop_line = Some(format!(
                "{}hop over a rise before the route's drop: feet ({:.2}, {:.2}, {:.2}), its take-off {:.2} m on along the route",
                super::super::nav_log::PREFIX,
                feet.x,
                feet.y,
                feet.z,
                drop_edge.map_or(0.0, |edge| edge - s)
            ));
        }
        if hop_but_drop && let Some(edge) = drop_near {
            bench!(hop_off_drops::kept());
            self.hops.hop_line = Some(format!(
                "{}hop kept off the route's drop: feet ({:.2}, {:.2}, {:.2}), its take-off {:.2} m on along the route",
                super::super::nav_log::PREFIX,
                feet.x,
                feet.y,
                feet.z,
                edge - s
            ));
        }
        self.hops.trail.push_back((self.decision.clock, feet));
        while self.hops.trail.len() > HOP_TRAIL_TICKS {
            self.hops.trail.pop_front();
        }
        if let Some(way) = way {
            self.hops.way = way;
        }
        if hop {
            self.hops.hopped = Some(self.decision.clock);
            self.decision.jump = Some(JumpBy::Hop);
            key::JUMP
        } else {
            0
        }
    }

    /// [fix-lip] Whether the route climbs by a hop's rise ([`Feel::hop_rise_m`]) from the feet to the take-off at `edge` metres along
    /// it: its highest point from `s` to `edge` (each [`HOP_CLIMB_STEP_M`]), against the feet's height.
    fn climbs_before(&self, route: &Route, s: f32, edge: f32, feet: Vec3) -> bool {
        let (low, high) = self.feel.hop_rise_m.get();
        let height = self.heights();
        let steps = ((edge - s).max(0.0) / HOP_CLIMB_STEP_M).ceil() as usize;
        let top = (0..=steps)
            .map(|k| route.at((s + k as f32 * HOP_CLIMB_STEP_M).min(edge.max(s)), height).y)
            .fold(f32::NEG_INFINITY, f32::max);
        let rise = top - feet.y;
        rise >= low && rise <= high
    }

    /// Whether the feet now are well behind the last tick's along the way
    /// the keys took them: by [`Feel::hop_behind_m`], and by
    /// [`Feel::hop_behind_share`] of the way the reckoning went since the
    /// correction before (a tick's move longer than a step is one).
    fn stalled(&self, feet: Vec3, held_short_m: f32) -> bool {
        let Some(&(_, before)) = self.hops.trail.back() else {
            return false;
        };
        // [A318] The kept controller holds the reckoning where the body is (a step the grid walks up and the client's walk tick
        // does not), so no world puts it back: the grid's steps it was held short of since the last world are the same "behind"
        // (zero without the grid's walker, where this is as it was).
        let behind = ((before.x - feet.x) * self.hops.way[0] + (before.z - feet.z) * self.hops.way[1]).max(held_short_m);
        if behind < self.feel.hop_behind_m {
            return false;
        }
        let mut meant = held_short_m;
        let mut later = before;
        for &(_, at) in self.hops.trail.iter().rev().skip(1) {
            let step = at.distance_xz(later);
            if step > HOP_STEP_M {
                break;
            }
            meant += step;
            later = at;
        }
        behind >= self.feel.hop_behind_share * meant
    }

    /// Whether the ground about the feet climbs along the way by
    /// [`Feel::hop_rise_m`] within [`Feel::hop_look_m`]: the floors the
    /// reckoning walked near the feet (behind and ahead: the inputs played
    /// again after a world may have taken the reckoning up the lip
    /// already), or the route's own heights ahead.
    fn rises(&self, route: &Route, s: f32, feet: Vec3) -> bool {
        let (low, high) = self.feel.hop_rise_m.get();
        let look = self.feel.hop_look_m;
        let within = |rise: f32| rise >= low && rise <= high;
        let height = self.heights();
        let base = route.at(s, height).y;
        let route_rise = (1..=3)
            .map(|k| route.at(s + look * k as f32 / 3.0, height).y - base)
            .fold(f32::NEG_INFINITY, f32::max);
        if within(route_rise) {
            return true;
        }
        let [wx, wz] = self.hops.way;
        let mut ground: Vec<(f32, f32)> = self
            .hops.trail
            .iter()
            .map(|&(_, at)| at)
            .chain([feet])
            .filter_map(|at| {
                let (dx, dz) = (at.x - feet.x, at.z - feet.z);
                let along = dx * wx + dz * wz;
                let side = (dx * wz - dz * wx).abs();
                (along.abs() <= look && side <= HOP_SIDE_M).then_some((along, at.y))
            })
            .collect();
        ground.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut rise = f32::NEG_INFINITY;
        for (k, &(along, y)) in ground.iter().enumerate() {
            for &(earlier, below) in &ground[..k] {
                if along - earlier <= look {
                    rise = rise.max(y - below);
                }
            }
        }
        within(rise)
    }
}
