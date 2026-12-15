//! What the team knows of each enemy human over the whole match ([`HumanLanes`]): the cells he was known in, halved with time, his thefts
//! and where he killed one of us.

use mapdata::Vec3;

use super::super::view::Place;

/// A lane cell's side (CG-12's memory of each enemy human), m.
pub(crate) const LANE_CELL_M: f32 = 6.0;
/// A lane cell's count halves in this, ms: what he did minutes ago still
/// counts, what he did at the start fades.
pub(super) const LANE_HALF_LIFE_MS: u32 = 180_000;
/// At most one place of a human a this, ms, goes into his lane: the count
/// is the time he was known there, not how many bots knew it.
const LANE_SAMPLE_MS: u32 = 1_000;

/// A 6 m cell of an enemy human's lanes: where he was known in it (the
/// mean of his places), how much (decayed by [`LANE_HALF_LIFE_MS`]) and
/// when last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaneCell {
    cell: (i32, i32),
    pub(crate) at: Vec3,
    pub(super) count: f32,
    time: u32,
}

impl LaneCell {
    /// Its count at `now`.
    pub(crate) fn count_at(&self, now: u32) -> f32 {
        decayed(self.count, now.saturating_sub(self.time))
    }
}

fn decayed(count: f32, ms: u32) -> f32 {
    count * 0.5f32.powf(ms as f32 / LANE_HALF_LIFE_MS as f32)
}

/// What the team knows of one enemy human for the whole match (Cologne
/// CG-12), only from its own senses and its HUD: his lanes (the cells of
/// his places the team saw, heard or was told), the batteries he stole
/// from us, and where he killed us (the kill feed: his kills went up as
/// one of us died).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EnemyHuman {
    pub(crate) who: Place,
    pub(crate) cells: Vec<LaneCell>,
    /// When a place of his last went into his lanes.
    last: Option<u32>,
    /// The batteries he stole from us: (battery, when).
    pub(super) thefts: Vec<(usize, u32)>,
    /// Where he killed one of us, and when.
    pub(super) kills: Vec<(Vec3, u32)>,
    /// His kills as the scoreboard last showed them.
    kills_shown: u32,
}

/// The team's memory of each enemy human ([`EnemyHuman`]), kept for the
/// match.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HumanLanes {
    pub(crate) humans: Vec<EnemyHuman>,
}

impl HumanLanes {
    #[cfg(test)]
    pub(super) fn get(&self, who: Place) -> Option<&EnemyHuman> {
        self.humans.iter().find(|h| h.who == who)
    }

    fn human_mut(&mut self, who: Place) -> &mut EnemyHuman {
        let i = match self.humans.iter().position(|h| h.who == who) {
            Some(i) => i,
            None => {
                self.humans.push(EnemyHuman {
                    who,
                    ..Default::default()
                });
                self.humans.len() - 1
            }
        };
        &mut self.humans[i]
    }

    /// The team knew `who` at `at` (sensed at `time`): one place a
    /// [`LANE_SAMPLE_MS`] goes into his lanes.
    pub(crate) fn knew(&mut self, who: Place, at: Vec3, time: u32) {
        let human = self.human_mut(who);
        if human.last.is_some_and(|last| time < last + LANE_SAMPLE_MS) {
            return;
        }
        human.last = Some(time);
        let cell = (
            (at.x / LANE_CELL_M).floor() as i32,
            (at.z / LANE_CELL_M).floor() as i32,
        );
        match human.cells.iter_mut().find(|c| c.cell == cell) {
            Some(c) => {
                let count = c.count_at(time);
                c.at = (c.at * count + at) * (1.0 / (count + 1.0));
                c.count = count + 1.0;
                c.time = time;
            }
            None => human.cells.push(LaneCell {
                cell,
                at,
                count: 1.0,
                time,
            }),
        }
    }

    /// He stole `battery` from us at `time` (the HUD's theft); a theft is
    /// counted once.
    pub(crate) fn stole(&mut self, who: Place, battery: usize, time: u32) {
        let human = self.human_mut(who);
        if !human.thefts.contains(&(battery, time)) {
            human.thefts.push((battery, time));
        }
    }

    /// The scoreboard shows `kills` for him: the kills since the last
    /// showing were at `at`, our latest death, if the team knows one.
    pub(super) fn shown_kills(&mut self, who: Place, kills: u32, at: Option<Vec3>, time: u32) {
        let human = self.human_mut(who);
        if kills > human.kills_shown
            && let Some(at) = at
        {
            human.kills.push((at, time));
        }
        human.kills_shown = kills;
    }

    /// The lanes near `near` (within `within_m`) of the humans who stole
    /// from us, best first: each cell's count at `now` times its human's
    /// thefts, the same cell of two thieves added. For a holder of our
    /// container (CG-1, CG-12): where a thief comes from.
    pub(crate) fn thief_lane(&self, near: Vec3, within_m: f32, now: u32) -> Vec<(Vec3, f32)> {
        let mut out: Vec<((i32, i32), Vec3, f32)> = Vec::new();
        for human in self.humans.iter().filter(|h| !h.thefts.is_empty()) {
            let thefts = human.thefts.len() as f32;
            for c in &human.cells {
                if c.at.distance_xz(near) > within_m {
                    continue;
                }
                let weight = c.count_at(now) * thefts;
                match out.iter_mut().find(|o| o.0 == c.cell) {
                    Some(o) => o.2 += weight,
                    None => out.push((c.cell, c.at, weight)),
                }
            }
        }
        out.sort_by(|a, b| b.2.total_cmp(&a.2));
        out.into_iter().map(|(_, at, w)| (at, w)).collect()
    }
}
