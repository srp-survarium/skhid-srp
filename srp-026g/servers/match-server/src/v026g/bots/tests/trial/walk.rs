//! Where a test player comes on foot: along the walk grid's floors, with no jump. A person who is told to walk somewhere climbs on no table
//! and leaps over no gap, and the shortest way of the grid would have him do both.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use mapdata::WalkGrid;

use super::super::encode::Decision;
use super::eyes::{level, turn_to};
use super::*;

/// He is at a floor when so near to it on the plane, metres.
pub(super) const THERE_M: f32 = 0.35;
/// Without a step for so long he hops, as over a kerb that the grid takes for a step, ms.
const HOPS_MS: u32 = 600;
/// Without a step for so long he goes round what is before him, ms.
const STUCK_MS: u32 = 1_500;

pub(super) struct Walks {
    from: NodeId,
    /// By floor: how far it is, in millimetres, and the floor before it. None: he does not come there.
    reached: Vec<Option<(u32, NodeId)>>,
}

impl Walks {
    /// To every floor over those that are `allowed`, or until `to` is reached.
    pub(super) fn from(grid: &WalkGrid, from: NodeId, to: Option<NodeId>, allowed: impl Fn(NodeId) -> bool) -> Self {
        let mut reached = vec![None; grid.len()];
        reached[from as usize] = Some((0, from));
        let mut open = BinaryHeap::from([Reverse((0, from))]);
        while let Some(Reverse((far, floor))) = open.pop() {
            if Some(floor) == to {
                break;
            }
            if reached[floor as usize].is_some_and(|(nearer, _)| nearer < far) {
                continue;
            }
            for (next, _) in grid.links(floor).filter(|(_, kind)| !kind.is_leap()) {
                let step = (grid.position(next) - grid.position(floor)).length();
                let far = far + (step * 1000.0) as u32;
                let is_nearer = reached[next as usize].is_none_or(|(known, _)| far < known);
                if is_nearer && (Some(next) == to || allowed(next)) {
                    reached[next as usize] = Some((far, floor));
                    open.push(Reverse((far, next)));
                }
            }
        }
        Self { from, reached }
    }

    /// All to which he comes.
    pub(super) fn floors(&self) -> impl Iterator<Item = NodeId> {
        (0..self.reached.len() as NodeId).filter(|&floor| self.reached[floor as usize].is_some())
    }

    /// How far it is there, in millimetres.
    pub(super) fn far(&self, floor: NodeId) -> Option<u32> {
        self.reached[floor as usize].map(|(far, _)| far)
    }

    /// The floors on the way there, both ends among them.
    pub(super) fn way_to(&self, to: NodeId) -> Option<Vec<NodeId>> {
        self.reached[to as usize]?;
        let before = |&floor: &NodeId| (floor != self.from).then(|| self.reached[floor as usize].expect("a floor on the way").1);
        let mut way: Vec<NodeId> = std::iter::successors(Some(to), before).collect();
        way.reverse();
        Some(way)
    }
}

/// The floors that lie before him.
pub(super) struct Way {
    floors: VecDeque<NodeId>,
    to: NodeId,
    /// When he last left a floor of it behind, ms.
    moved: u32,
    /// Where he could not get on.
    barred: Vec<Vec3>,
}

impl Way {
    /// How many floors ahead he looks for the farthest that he can walk straight to.
    const AHEAD: usize = 24;

    pub(super) fn over(tick: u32, grid: &WalkGrid, from: NodeId, to: NodeId, allowed: impl Fn(NodeId) -> bool) -> Option<Self> {
        Some(Self::along(tick, Walks::from(grid, from, Some(to), allowed).way_to(to)?))
    }

    pub(super) fn along(tick: u32, floors: Vec<NodeId>) -> Self {
        let to = *floors.last().expect("a way has a floor");
        Self { floors: floors.into(), to, moved: tick, barred: Vec::new() }
    }

    /// What takes him on along it; None: he is there.
    pub(super) fn goes_on(&mut self, tick: u32, grid: &WalkGrid, body: &Body) -> Option<Decision> {
        if grid.position(self.to).distance_xz(body.feet) <= THERE_M {
            return None;
        }
        let here = floor_at(grid, body.feet);
        if tick > self.moved + STUCK_MS {
            eprintln!("{tick} ms: he is stuck at {:?} and looks for a way round", body.feet);
            self.goes_round(tick, grid, here);
        }
        let away = |floor: &NodeId| grid.position(*floor).distance_xz(body.feet);
        let ahead = self.floors.iter().take(Self::AHEAD).enumerate();
        let (passed, _) = ahead.min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)))?;
        if passed > 0 {
            self.floors.drain(..passed);
            self.moved = tick;
        }
        let straight = |floor: &&NodeId| grid.walks_straight(here, **floor, 6.0, |_| true);
        let ahead = self.floors.iter().take(Self::AHEAD).skip(1);
        let next = ahead.take_while(straight).last().or_else(|| self.floors.get(1)).copied().unwrap_or(self.to);
        let hops = (self.moved + HOPS_MS..self.moved + HOPS_MS + TICK_MS).contains(&tick);
        let keys = key::FORWARD | if hops { key::JUMP } else { 0 };
        Some(Decision { keys, turn: (turn_to(body, grid.position(next)), level(body)) })
    }

    /// Another way from `here` than over the floors before him, which let nobody through; the same again if there is no other.
    fn goes_round(&mut self, tick: u32, grid: &WalkGrid, here: NodeId) {
        /// So many floors before him, and all so near to them, metres.
        const FLOORS: usize = 3;
        const NEAR_M: f32 = 0.6;
        self.barred.extend(self.floors.iter().skip(1).take(FLOORS).map(|&floor| grid.position(floor)));
        let barred = std::mem::take(&mut self.barred);
        let is_open = |floor: NodeId| barred.iter().all(|bar| (grid.position(floor) - *bar).length() > NEAR_M);
        if let Some(round) = Self::over(tick, grid, here, self.to, is_open) {
            *self = Self { barred, ..round };
        } else {
            *self = Self::over(tick, grid, here, self.to, |_| true).unwrap_or_else(|| panic!("no way leads on from {:?}", grid.position(here)));
        }
    }
}

/// He goes after somebody who may move.
#[derive(Default)]
pub(super) struct Chase {
    /// The way to where that one was, and since when he has it.
    way: Option<(Way, u32)>,
}

impl Chase {
    /// What takes him nearer to whoever is at `to` now; None: no way leads there.
    pub(super) fn goes_on(&mut self, tick: u32, grid: &WalkGrid, body: &Body, to: Vec3) -> Option<Decision> {
        /// So often he looks for the way anew, ms.
        const LOOKS_MS: u32 = 2_000;
        if let Some((way, since)) = &mut self.way
            && tick < *since + LOOKS_MS
            && let Some(decision) = way.goes_on(tick, grid, body)
        {
            return Some(decision);
        }
        let way = Way::over(tick, grid, floor_at(grid, body.feet), grid.locate(to, 1.5)?, |_| true)?;
        self.way = Some((way, tick));
        Some(Decision { keys: 0, turn: (0.0, level(body)) })
    }
}

pub(super) fn floor_at(grid: &WalkGrid, feet: Vec3) -> NodeId {
    grid.locate(feet, 1.5).unwrap_or_else(|| panic!("no floor at {feet:?}"))
}
