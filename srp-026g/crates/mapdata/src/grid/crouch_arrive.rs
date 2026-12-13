//! [crouch arrival] A crouch-only riser ([`super::Body::walk_ceiling_stalls`], [`super::WalkGait::Crouch`]) that no crouched walk
//! climbs in the walk's own ticks is jumped where a press lands on its top, else marked.
//!
//! The walk check ([`super::controlled`], `WalkGrid::walk_link_floors`) walks a standing body that stops short again crouched, and
//! records a link crouch-only when two of its lines arrive so. A line "arrives" by `walk_on`: the walk in its ticks
//! ([`super::controlled::walk_in_ticks`]), else the walk on past the link (`walks_on_to_level`), whose band takes a body within
//! 0.2 m of the far floor's height and up to 0.15 m short of it. On a riser that band holds a body sitting on the riser's edge.
//!
//! Vostok TDM's team-1 spawn exit (`level_03_day_4`, the Walk 505873 (60.41, 0.91, 14.49) -> 505086 (60.16, 1.41, 14.24), +0.50 m),
//! stored crouch-only: the crouched walk ends at (60.34, 1.26, 14.13), 0.15 m under the top, still, and passes only through the
//! walk on. The live bots stood at that point in all four Vostok matches of 2026-12-03/04 (5f410e1f, 0c0f96c6, 39c58c22,
//! 09df503e: speed 0 at (60.33, 1.26, 14.10)), crouched (keys 0x101) as the route asks and standing alike, 334 s of walk keys
//! with the body still (the live bug hunt's B-4).
//!
//! So each crouch-only riser (rising more than the low risers' bound [`super::walk_gait::RISE_M`]) is walked again crouched on
//! the check's lines ([`super::controlled::STARTS`]), from the same put, in the walk's own ticks with its spare ticks. Where two
//! lines climb it, it stays as it was. Else (held):
//! - where a press lands on its top ([`super::WalkGrid::best_press`] over the gap leads, as the low risers' pass flies a riser's
//!   press, each flight landing only when it ends on the ground standing on a floor of the top's level, the feet no more than
//!   [`ON_TOP_M`] under the top or over that floor: [`super::WalkGrid::crouch_on_top`]), the press itself among them and no knife edge
//!   ([`crouch_press_holds`]), it leaves the crouch-only table and is a riser with that press (the motor's riser gait jumps it),
//!   as a human climbs it;
//! - else it stays crouch-only and is marked ([`super::WalkGrid::walk_marked`]): a route prices it as a link no press makes and
//!   takes it only where no way the body makes goes.
//!
//! The exe's tick (rig_real_v3, live's revision-83 exe; the crouch key played by `feed_steps_crouch_v1`), exe = port on every step:
//! - Vostok's riser crouched ends at (60.339, 1.252, 14.365), not up; the level link beside it at the live bots' feet; no press
//!   of 23 (walk, sprint, slow) and not the sprint climb gets on its top (0.17-0.24 m under);
//! - a fixed-seed sample of 20 crouch-only links of four other maps: every held riser (5 of 5, +0.20 to +0.32 m) ends 0.15-0.19 m
//!   under its top; the flat links are mixed (5 of 11 reach the far floor after the walk's own ticks), so a link rising no more
//!   than the bound is left as it is;
//! - the risers' own landing band ([`super::rim::LAND_HEIGHT_M`], 0.2 m) takes an edge hold as landed: of 21 presses it chose on
//!   held risers, Climb 0 of 7 and Press 0 of 4 got on the top (0.15-0.17 m under), hence the strict test here;
//! - a held riser beside a human's climb (level_02 day 2, +0.33 m, crossing 14194): the sprint climb ends 0.22 m under, the sprint
//!   jump lands on the top in 6 of 6 variants.
//!
//! No link is cut here.

/// A press lands on a held riser's top only when its flight ends with the feet no more than this under the top's floor, m. The
/// exe's edge holds end 0.15-0.24 m under (module documentation); its landings on the top end 0.00-0.08 m from it.
pub const ON_TOP_M: f32 = 0.05;

/// What the pass did ([`super::BuildStats::crouch_arrive`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CrouchArriveStats {
    /// Crouch-only risers walked again …
    pub walked: usize,
    /// … kept as they were (two lines climb them in the walk's ticks) …
    pub kept: usize,
    /// … the others jumped (a press lands on the top) …
    pub pressed: usize,
    /// … or marked.
    pub marked: usize,
    /// Crouch-only links rising no more than the low risers' bound: left as they are, not walked.
    pub low: usize,
}

/// Whether a held riser's chosen press is one to teach: the press itself lands (the neighbourhood's centre,
/// [`crate::controller::jump::neighbourhood`]) and it is no knife edge (a side or a turn lands too,
/// [`super::gap::Mask::knife_edge`]), so a motor that eases onto the line still lands it.
pub(super) fn crouch_press_holds(share: super::gap::Share) -> bool {
    share.mask().is_some_and(|m| m.lands(0) && !m.knife_edge())
}

/// Whether a flight's end stands on the top: the feet `over_floor` m over the height of the floor under them no more than
/// [`ON_TOP_M`], that floor `floor_dy` m from the top's height within the risers' band ([`super::rim::LAND_HEIGHT_M`], one top),
/// and the feet no more than [`ON_TOP_M`] under the top (`feet_dy`). A body held on a lip the grid has no floor for (its feet
/// 0.14-0.24 m over the floor under them) is on no top: the press chooser took 9 such perches as landings on round 3 of this
/// pass, and the feed tool's flight of one stored press slides back off it, 0.198 m under the top in the exe (level_02 day 4,
/// 463521 -> 462143). The test is one-sided: on a sloped top the feet stand under the floor's height (its cell's height is
/// the slope's higher side), up to 0.1 m on level_02 day 2's riser 747597 -> 746617, whose stored press lands in the exe.
pub(super) fn stands_on_top(feet_dy: f32, over_floor: f32, floor_dy: f32) -> bool {
    feet_dy >= -ON_TOP_M && over_floor <= ON_TOP_M && floor_dy.abs() <= super::rim::LAND_HEIGHT_M
}

/// The risers' table with the presses this pass taught: each replaces the link's entry already there. The risers' flight
/// ([`super::WalkGrid::fly_risers`]) puts one in for every Walk link rising [`super::Body::walked_step`] or more, crouch-only
/// ones too (the grid drops those while they stay crouch-only); kept, it would ship that flight's press (its 0.2 m landing band
/// takes an edge hold as landed) in place of the taught one. Sorted by link, one entry a link.
pub(super) fn teach_risers(riser: &mut Vec<(u32, u32, super::rim::Riser)>, mut taught: Vec<(u32, u32, super::rim::Riser)>) {
    taught.sort_by_key(|&(a, b, _)| (a, b));
    riser.retain(|&(a, b, _)| taught.binary_search_by_key(&(a, b), |&(f, t, _)| (f, t)).is_err());
    riser.extend(taught);
    riser.sort_by_key(|&(a, b, _)| (a, b));
}

/// Whether a crouch-only link rising `rise` m is a riser the pass walks again (over the low risers' bound).
pub(super) fn crouch_riser(rise: f32) -> bool {
    rise > super::walk_gait::RISE_M
}

/// Whether a crouched body arrives over the link `pa` -> `pb` in the walk's own ticks on two of the walk check's lines: put
/// crouched at each line's start facing along it ([`super::controlled::put_at`]), walked by
/// [`super::controlled::walk_in_ticks`] with the check's spare ticks and its `above` band (the body's step).
pub(super) fn crouch_lines_arrive(
    world: &crate::controller::Collision,
    s: &crate::controller::tick::Settings,
    start: super::controlled::WalkStart,
    step: f32,
    pa: crate::math::Vec3,
    pb: crate::math::Vec3,
) -> bool {
    use super::controlled::{Stance, Walked};
    let side = super::controlled::link_side(pa, pb);
    let arrived = super::controlled::STARTS.iter().filter(|&&off| {
        let (from, to) = (pa + side * off, pb + side * off);
        let (dx, dz) = (to.x - from.x, to.z - from.z);
        let l = dx.hypot(dz).max(1e-6);
        let yaw = crate::motion::yaw_of((dx / l, dz / l));
        let mut c = super::controlled::put_at(world, start, Stance::Crouched, from, yaw);
        let walked = super::controlled::walk_in_ticks(world, s, &mut c, Stance::Crouched, from, to, super::controlled::SPARE_TICKS, step);
        matches!(walked, Walked::At | Walked::AtEnd(_))
    });
    arrived.count() >= 2
}

impl super::WalkGrid {
    /// The crouch-only risers of `wide` walked again (module documentation): those two lines of which climb stay as they are; the
    /// others become risers with the press that lands on their top, or stay crouch-only and are marked.
    pub(super) fn crouch_arrive_links(
        &self,
        wide: &mut super::Wide,
        world: &crate::controller::Collision,
        s: &crate::controller::tick::Settings,
    ) -> CrouchArriveStats {
        let start = self.body.walk_start();
        let step = self.body.step;
        let risers: Vec<(u32, u32)> =
            wide.crouch.iter().copied().filter(|&(a, b)| crouch_riser(self.height[b as usize] - self.height[a as usize])).collect();
        // [tie-safe] Settled: a riser two lines climb in one order of a tie's contacts and not in the other is not climbed (it
        // is pressed, or marked).
        let arrives = super::controlled::parallel(&risers, |&(a, b)| {
            let climbs = || crouch_lines_arrive(world, s, start, step, self.position(a), self.position(b));
            crate::controller::ties::settled(crate::controller::ties::Site::Other, 2, climbs, |_, _| false)
        });
        let held: Vec<(u32, u32)> = risers.iter().zip(&arrives).filter(|&(_, arrived)| !arrived).map(|(&l, _)| l).collect();
        let seen: &super::Wide = wide;
        let presses = super::controlled::parallel(&held, |&(a, b)| self.crouch_top_press(seen, world, s, a, b));
        let mut stats = CrouchArriveStats {
            walked: risers.len(),
            kept: risers.len() - held.len(),
            low: wide.crouch.len() - risers.len(),
            ..CrouchArriveStats::default()
        };
        let mut taught = Vec::new();
        for (&(a, b), press) in held.iter().zip(presses) {
            match press {
                Some(riser) => {
                    if let Ok(i) = wide.crouch.binary_search(&(a, b)) {
                        wide.crouch.remove(i);
                    }
                    taught.push((a, b, riser));
                    stats.pressed += 1;
                }
                None => {
                    wide.marked.push((a, b));
                    stats.marked += 1;
                }
            }
        }
        teach_risers(&mut wide.riser, taught);
        wide.marked.sort_unstable();
        wide.marked.dedup();
        stats
    }

    /// The press up the held riser `a` -> `b` (module documentation): the builder's choice among the gap leads along the link's
    /// grid way ([`Self::best_press`], as [`Self::walk_gait_press`] flies one), each flight landing only on the top
    /// ([`Self::crouch_on_top`]); None when none lands.
    fn crouch_top_press(
        &self,
        wide: &super::Wide,
        world: &crate::controller::Collision,
        s: &crate::controller::tick::Settings,
        a: u32,
        b: u32,
    ) -> Option<super::rim::Riser> {
        let d = (0..super::DIRS.len()).find(|&d| wide.links[a as usize][d] == b)?;
        let (di, dk) = super::DIRS[d];
        let l = ((di * di + dk * dk) as f32).sqrt();
        let kits = crate::controller::jump::Kits { body: crate::controller::jump::WALK_CAP_MS, fastest: self.body.fastest_walk_cap };
        let lands = |steps: &[crate::controller::jump::FlightStep]| self.crouch_on_top(steps, b);
        let p = self.best_press(world, s, a, b, (di as f32 / l, dk as f32 / l), &super::rim::gap_leads(), lands, kits, self.fall_ground());
        p.made.first().filter(|m| m.to == b && crouch_press_holds(m.share)).map(|m| super::rim::Riser::Pressed { press: m.press, share: m.share })
    }

    /// Whether a flight's `steps` end on the top `b`: on the ground for its last two steps, not over the floor under the feet
    /// ([`Self::floor_under`]) and that floor of `b`'s level ([`stands_on_top`]).
    fn crouch_on_top(&self, steps: &[crate::controller::jump::FlightStep], b: u32) -> Option<u32> {
        let [.., before, last] = steps else { return None };
        if !(before.on_ground && last.on_ground) {
            return None;
        }
        let level = self.height[b as usize];
        self.floor_under(last.feet)
            .filter(|&g| stands_on_top(last.feet.y - level, last.feet.y - self.height[g as usize], self.height[g as usize] - level))
            .map(|_| b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controller::Collision;
    use crate::grid::controlled::{link_side, put_at, walk_on, Stance, Walked, SPARE_TICKS, STARTS};
    use crate::math::Vec3;
    use crate::Body;

    /// A press is taught only where the press itself lands and a side or a turn does too.
    #[test]
    fn only_a_press_that_lands_off_its_edge_is_taught() {
        use super::super::gap::{Mask, Share};
        let share = |bits: u16| Share::of_mask(Mask::of_bits(bits).unwrap());
        assert!(crouch_press_holds(share(0b1_0010_0001)));
        assert!(!crouch_press_holds(share(0)), "no neighbour lands");
        assert!(!crouch_press_holds(share(0b1_1110)), "the press itself does not land");
        assert!(!crouch_press_holds(share(0b1_1111)), "a knife edge: no side or turn lands");
        assert!(!crouch_press_holds(Share::UNFLOWN));
    }

    /// A flight's end is on the top only standing on a floor of the top's level: not held under the edge, not perched on a lip
    /// over the floor under it (the perch the press chooser took on level_02 day 4, 463521 -> 462143: the feet 0.171 m over the
    /// floor), not on another level's floor.
    #[test]
    fn a_perch_over_the_floor_is_no_landing() {
        assert!(stands_on_top(0.0, 0.0, 0.0));
        assert!(stands_on_top(-0.04, 0.0, -0.04), "a sloped top a little under the link's floor");
        assert!(!stands_on_top(0.171, 0.171, 0.0), "a perch over the top's floor");
        assert!(!stands_on_top(-0.15, 0.0, -0.15), "held under the edge");
        assert!(!stands_on_top(0.56, 0.0, 0.56), "on the floor of another level");
        // level_02 day 2, 747597 -> 746617: the exe lands its stored press; the flights end on the sloped top, the feet up to
        // 0.095 m under its floor's height.
        assert!(stands_on_top(0.002, -0.095, 0.097), "on a sloped top, under its floor's height");
        assert!(!stands_on_top(-0.06, -0.1, 0.04), "under a sloped top's floor and the top");
    }

    /// A taught press replaces the entry the risers' flight already put in for a riser of a walked step or more: the table
    /// keeps one entry a link, the taught one, and every other entry as it was.
    #[test]
    fn a_taught_press_replaces_the_risers_flight_entry() {
        use super::super::gap::{PressLead, Share, Takeoff};
        use super::super::rim::Riser;
        let flown = Riser::Pressed { press: Takeoff::Press(PressLead::from_metres(0.4)), share: Share::landed(1) };
        let taught = Riser::Pressed { press: Takeoff::Climb, share: Share::landed(0) };
        let mut riser = vec![(1, 2, Riser::NoPress), (3, 4, flown), (5, 6, Riser::NoPress)];
        teach_risers(&mut riser, vec![(3, 4, taught), (0, 9, taught)]);
        assert_eq!(riser, vec![(0, 9, taught), (1, 2, Riser::NoPress), (3, 4, taught), (5, 6, Riser::NoPress)]);
    }

    /// Only a crouch-only link rising over the low risers' bound is walked again: a riser, of any height up to a climb.
    #[test]
    fn only_a_crouch_riser_is_walked_again() {
        let walked = Body::client().walked_step();
        assert!(crouch_riser(0.50));
        assert!(crouch_riser(walked));
        assert!(!crouch_riser(0.0));
        assert!(!crouch_riser(super::super::walk_gait::RISE_M));
    }

    /// Vostok TDM's team-1 spawn exit (module documentation): on the map's own shapes the crouched walk check's lines of the riser
    /// 505873 -> 505086 (+0.50 m) come onto the top only by the walk on (`walk_on` arrives on all three, the old crouch-only
    /// record), the walk's own ticks on one: the riser is no crouched walk. The floors as the grid query prints them
    /// (`srp-grid-query links #505872`, two decimals).
    #[test]
    #[ignore = "needs SRP_MAPDATA_DIR (the map files with their shapes)"]
    fn vostok_spawn_exit_is_no_crouched_walk() {
        let Some(dir) = std::env::var_os("SRP_MAPDATA_DIR").map(std::path::PathBuf::from) else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        let map = crate::MapData::from_bytes(&std::fs::read(dir.join("level_03_day_4.mapdata")).unwrap()).unwrap();
        let world = Collision::build_exe(&map).unwrap();
        // The bench's grid body's walk: the exe's collision (its wall normals by rays, the start witness) and the clear start.
        let body = Body { exe_collision: true, start_witness: true, walk_start_clear: true, ..Body::client() };
        let (_, s) = body.controller();
        let top = Vec3::new(60.16, 1.41, 14.24);
        let from = Vec3::new(60.41, 0.91, 14.49);
        let side = link_side(from, top);
        let by_walk_on = STARTS
            .iter()
            .filter(|&&off| {
                let (f, t) = (from + side * off, top + side * off);
                let (dx, dz) = (t.x - f.x, t.z - f.z);
                let l = dx.hypot(dz);
                let mut c = put_at(&world, body.walk_start(), Stance::Crouched, f, crate::motion::yaw_of((dx / l, dz / l)));
                matches!(walk_on(&world, &s, &mut c, Stance::Crouched, f, t, SPARE_TICKS, body.step), Walked::At | Walked::AtEnd(_))
            })
            .count();
        assert!(by_walk_on >= 2, "the old record's walk arrives on {by_walk_on} lines");
        assert!(!crouch_lines_arrive(&world, &s, body.walk_start(), body.step, from, top));
    }

    /// level_02 day 2, the crouch-only riser (27.454, 16.2015, 144.473) -> (27.204, 16.5279, 144.223) (+0.33 m) beside a human's
    /// climb (crossings v2, 14194): no crouched line climbs it in the walk's own ticks, so the pass judges it (the exe: the sprint
    /// jump lands on its top in 6 of 6 variants, the module documentation).
    #[test]
    #[ignore = "needs SRP_MAPDATA_DIR (the map files with their shapes)"]
    fn a_riser_a_human_climbs_is_judged() {
        let Some(dir) = std::env::var_os("SRP_MAPDATA_DIR").map(std::path::PathBuf::from) else {
            eprintln!("skipping: SRP_MAPDATA_DIR is not set");
            return;
        };
        let map = crate::MapData::from_bytes(&std::fs::read(dir.join("level_02_day_2.mapdata")).unwrap()).unwrap();
        let world = Collision::build_exe(&map).unwrap();
        let body = Body { exe_collision: true, start_witness: true, walk_start_clear: true, ..Body::client() };
        let (_, s) = body.controller();
        let (from, top) = (Vec3::new(27.454, 16.2015, 144.473), Vec3::new(27.204, 16.5279, 144.223));
        assert!(crouch_riser(top.y - from.y));
        assert!(!crouch_lines_arrive(&world, &s, body.walk_start(), body.step, from, top));
    }
}
