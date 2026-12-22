//! The map's look spots, and when one bot last saw the ground at each: where a player alone goes to look when it knows of nobody
//! (`prowl.rs`).

use mapdata::Vec3;
use mapdata::grid::LinkKind;
use mapdata::regions::Regions;

use super::goals;
use super::memo::STOREY_GAP_M;
use crate::v026g::bots::sense::in_view;
use crate::v026g::bots::smoke::Veil;
use crate::v026g::bots::tactics::Tactics;
use crate::v026g::bots::view::PlaceView;

/// Two look spots of one storey are at least this far apart, metres: a room or a stretch of street each, so that a map has one or two
/// hundred of them.
const APART_M: f32 = 12.0;
/// A look spot's floor has at least this many walk links out (8: open floor all round): not a crate's top or a ledge.
const OPEN_LINKS: usize = 6;
/// The ground at a spot is seen from this far at most, metres: a man standing there would be made out.
const SEE_M: f32 = 40.0;
/// ... and within this whichever way the bot looks: it stands there.
const AT_M: f32 = 3.0;
/// The height over a spot's floor that has to show, metres: a standing man's chest.
const CHEST_M: f32 = 1.2;
/// A spot seen this lately is not looked at again, ms: a ray saved, nothing learnt.
const LOOK_AGAIN_MS: u32 = 1_000;

/// One look spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LookSpot {
    /// Where the drive walks to for it (`goals::drive_goal`).
    pub(super) at: Vec3,
    /// Its region, for the walk to it ([`walks_from`]).
    pub(super) region: u32,
}

/// The map's look spots, made once a match (`Memo::look_spots`): the regions' middles, thinned out ([`APART_M`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LookSpots(Vec<LookSpot>);

impl LookSpots {
    /// The floors to look from on `tactics`' map: open, reached by a walk that also leads back, not past zones that are on all match,
    /// not by a spawn point (who waits there kills men as they come to life).
    pub(super) fn of(tactics: &Tactics) -> Self {
        let (grid, regions) = (&tactics.world.grid, tactics.regions());
        let mut spots: Vec<LookSpot> = Vec::new();
        for region in 0..regions.len() as u32 {
            let node = regions.middle(region);
            let open = grid.links(node).filter(|&(_, kind)| kind == LinkKind::Walk).count() >= OPEN_LINKS;
            if !(open && tactics.walkable(node) && grid.returns(node) && grid.can_stand(node) && tactics.past_fixed_zones(node)) {
                continue;
            }
            let Some(at) = goals::drive_goal(grid, grid.position(node)) else {
                continue;
            };
            let near = |s: &LookSpot| (s.at.y - at.y).abs() < STOREY_GAP_M && s.at.distance_xz(at) < APART_M;
            if !tactics.in_spawn_area(at, None) && !spots.iter().any(near) {
                spots.push(LookSpot { at, region });
            }
        }
        Self(spots)
    }

    pub(super) fn all(&self) -> &[LookSpot] {
        &self.0
    }
}

/// When one bot last saw the ground at each look spot, by the spot's place in [`LookSpots::all`]; none: not yet in this match.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Seen(Vec<Option<u32>>);

impl Seen {
    /// What `eyes` see of the ground at `now`.
    pub(super) fn look(&mut self, spots: &LookSpots, eyes: &Eyes<'_>, now: u32) {
        self.0.resize(spots.0.len(), None);
        for (spot, seen) in spots.0.iter().zip(&mut self.0) {
            if seen.is_none_or(|at| at.saturating_add(LOOK_AGAIN_MS) <= now) && eyes.see_ground(spot.at) {
                *seen = Some(now);
            }
        }
    }

    /// When the ground at spot `k` was last seen.
    pub(super) fn last(&self, k: usize) -> Option<u32> {
        self.0.get(k).copied().flatten()
    }
}

/// The bot's eyes: where it stands and looks, and what may be in between.
pub(super) struct Eyes<'a> {
    pub(super) me: &'a PlaceView,
    pub(super) view_deg: f32,
    pub(super) tactics: &'a Tactics,
    pub(super) smoke: Veil<'a>,
}

impl Eyes<'_> {
    /// Whether they see the ground at `at`: a man standing there would show.
    pub(super) fn see_ground(&self, at: Vec3) -> bool {
        let Self { me, view_deg, tactics, ref smoke } = *self;
        let far = me.feet.distance_xz(at);
        if far <= AT_M && (at.y - me.feet.y).abs() < STOREY_GAP_M {
            return true;
        }
        let (eye, chest) = (me.eye(), at + Vec3::new(0.0, CHEST_M, 0.0));
        far <= SEE_M && in_view(me.feet, me.yaw, at, view_deg) && !smoke.hides(eye, chest) && tactics.sees(eye, chest)
    }
}

/// The walk from region `from` to every region along the directed links, in the regions' own metres (coarse: for choosing between
/// places, not for a route); infinite where no way leads. One search a choice: the walks to a hundred spots together, where
/// `Tactics::walk_estimate` makes one search for each goal.
pub(super) fn walks_from(regions: &Regions, from: u32) -> Vec<f32> {
    use std::cmp::Reverse;
    let mut walks = vec![f32::INFINITY; regions.len()];
    walks[from as usize] = 0.0;
    let mut heap = std::collections::BinaryHeap::from([Reverse((0f32.to_bits(), from))]);
    while let Some(Reverse((bits, region))) = heap.pop() {
        let walked = f32::from_bits(bits);
        if walked > walks[region as usize] {
            continue;
        }
        for &(to, cost) in regions.out(region) {
            let next = walked + cost;
            if next < walks[to as usize] {
                walks[to as usize] = next;
                heap.push(Reverse((next.to_bits(), to)));
            }
        }
    }
    walks
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scenario;
    use super::*;
    use crate::v026g::bots::geom::yaw_to;
    use crate::v026g::bots::objective::LoneMode;
    use crate::v026g::bots::view::Mode;

    /// The look spots are spread over the open floor, none by a spawn point; the ground behind a wall or behind the bot's back is not
    /// seen, the ground in front of it is.
    #[test]
    fn the_look_spots_are_spread_and_a_wall_hides_the_ground_behind_it() {
        let mut s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
        let spots = LookSpots::of(&s.tactics);
        assert!(spots.all().len() >= 4, "{spots:?}");
        for (k, a) in spots.all().iter().enumerate() {
            assert!(!s.tactics.in_spawn_area(a.at, None));
            assert!(spots.all()[..k].iter().all(|b| b.at.distance_xz(a.at) >= APART_M));
        }
        // The wall stands across x = 40 up to z = 25.
        s.bot(0, 0, Vec3::new(36.0, 0.0, 10.0));
        let mut sees = |to: Vec3, look_at: Vec3| {
            let me = &mut s.view.places[0];
            me.yaw = yaw_to(me.feet, look_at);
            Eyes { me, view_deg: 90.0, tactics: &s.tactics, smoke: Veil::Clear }.see_ground(to)
        };
        let (behind_wall, open) = (Vec3::new(50.0, 0.0, 10.0), Vec3::new(20.0, 0.0, 10.0));
        assert!(!sees(behind_wall, behind_wall));
        assert!(sees(open, open));
        assert!(!sees(open, behind_wall), "behind its back");
        assert!(sees(Vec3::new(37.0, 0.0, 10.0), open), "at its feet, whichever way it looks");
    }

    /// The walks go round the wall, by the links' own direction, and are finite over the whole field.
    #[test]
    fn the_walks_from_a_region_go_round_a_wall() {
        let s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
        let (grid, regions) = (&s.tactics.world.grid, s.tactics.regions());
        let region = |x: f32, z: f32| regions.of(grid.locate(Vec3::new(x, 0.0, z), 1.0).expect("a floor"));
        let walks = walks_from(regions, region(36.0, 4.0));
        assert!(walks.iter().all(|walk| walk.is_finite()));
        let (across, along) = (walks[region(44.0, 4.0) as usize], walks[region(28.0, 4.0) as usize]);
        assert!(across > 40.0 && along < 12.0, "across the wall {across}, along it {along}");
    }
}
