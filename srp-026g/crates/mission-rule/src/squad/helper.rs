//! The mate who helps a fallen player up: what holds him and since when, where he is to be at each step of it, and
//! what has to be free for him to pull. Nothing of it is kept: it follows from the fallen player's stance.
//!
//! Where he goes is told from the fallen player: metres to the right of and ahead of the way that one faced as he
//! fell, from his feet. It is what the clips were cut to (scripts/downed/way.tsv).

use match_place::{PLACES, Place};

use super::{Alive, HELP_MS, SquadClip, Squad, Stance};
use crate::state::State;

/// How long the helper takes from where he pressed the key to where he kneels: his clip walks in for so long.
const APPROACH_MS: u32 = 800;
/// The way of the helper's hips while he pulls: ms from the end of the bar, and the place from the fallen player,
/// right and ahead. The first is where he kneels.
const WAY: [(u32, [f32; 2]); 8] = [
    (0, [-0.05, 0.89]),
    (1_000, [-0.06, 0.78]),
    (1_800, [-0.43, 0.84]),
    (2_800, [-0.48, 0.56]),
    (3_800, [-0.84, 0.24]),
    (4_300, [-0.80, 0.25]),
    (4_800, [-1.24, -0.01]),
    (6_233, [-1.45, -0.09]),
];
/// Where the helper faces from where he kneels and on, against the way the fallen player faced: 162 degrees to the
/// left, as that angle's cosine and sine to the right.
const FACING: (f32, f32) = (-0.951, -0.309);
/// The places that the pull needs free, each a little past where one of the two comes to stand: right and ahead.
const PROBES: [[f32; 2]; 2] = [[-1.75, -0.11], [-1.13, 0.32]];
/// The pull is the helper's clip's length from the end of the bar.
const _: () = assert!(SquadClip::Pull.ms() == SquadClip::Pulled.ms());

/// What holds a helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engaged {
    /// The bar runs, since then: he may still let go.
    Helps { fallen: Place, since: u32 },
    /// The bar is full since then and he pulls: nothing of his own stops it, only a fall.
    Pulls { fallen: Place, since: u32 },
}

impl Engaged {
    pub fn fallen(self) -> Place {
        match self {
            Engaged::Helps { fallen, .. } | Engaged::Pulls { fallen, .. } => fallen,
        }
    }

    fn clip(self) -> (SquadClip, u32) {
        match self {
            Engaged::Helps { since, .. } => (SquadClip::Kneel, since),
            Engaged::Pulls { since, .. } => (SquadClip::Pull, since),
        }
    }
}

impl Squad {
    /// What holds the player at `by` as a mate's helper; nothing does one who is down himself.
    pub(super) fn engaged(&self, by: Place) -> Option<Engaged> {
        if self.stances[usize::from(by.get())] != Stance::Stands {
            return None;
        }
        (0..PLACES).filter_map(Place::new).filter(|&fallen| fallen != by).find_map(|fallen| {
            match self.stances[usize::from(fallen.get())] {
                Stance::Down { help: Some(help), .. } if help.by == by => {
                    Some(Engaged::Helps { fallen, since: help.since })
                }
                Stance::Rising { since, by: Some(puller) } if puller == by => Some(Engaged::Pulls { fallen, since }),
                Stance::Stands | Stance::Down { .. } | Stance::Rising { .. } | Stance::Dying => None,
            }
        })
    }

    /// One who pulls no longer, because he fell, died or left, is not taken up again: the one he pulled finishes alone.
    pub(super) fn let_go(&mut self, players: &[Option<Alive>; PLACES as usize]) {
        for fallen in (0..PLACES).filter_map(Place::new) {
            let Stance::Rising { since, by: Some(by) } = self.stances[usize::from(fallen.get())] else { continue };
            let at = usize::from(by.get());
            if players[at].is_none() || self.stances[at] != Stance::Stands {
                self.stances[usize::from(fallen.get())] = Stance::Rising { since, by: Some(fallen) };
            }
        }
    }
}

impl State {
    /// What holds the player at `by` as a mate's helper.
    pub fn engaged(&self, by: Place) -> Option<Engaged> {
        self.squad.engaged(by)
    }

    /// The clip that the player at `place` plays in place of his own at the time `now`, and since when.
    pub fn clip(&self, place: Place, now: u32) -> Option<(SquadClip, u32)> {
        self.stance(place).clip(now).or_else(|| self.engaged(place).map(Engaged::clip))
    }
}

/// Where a helper is to be at the end of a step of his body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelperStep {
    /// His feet: x and z.
    pub feet: [f32; 2],
    /// The way to face, level: x and z.
    pub facing: [f32; 2],
    /// How much of what is left of the turn to there is to be made now, 0 to 1.
    pub turn: f32,
}

/// The step of `ms` that ends at `now`, of a helper whose feet are at `feet`, beside a fallen player at `lies` who
/// faced `ahead` as he fell.
pub fn helper_step(
    engaged: Engaged,
    now: u32,
    ms: u32,
    lies: [f32; 3],
    ahead: [f32; 2],
    feet: [f32; 3],
) -> HelperStep {
    let [x, z] = ahead;
    // To the right of the way (x, z) is (z, -x).
    let level = |[right, forward]: [f32; 2]| [right * z + forward * x, forward * z - right * x];
    let (cos, sin) = FACING;
    let facing = level([sin, cos]);
    let here = [feet[0], feet[2]];
    match engaged {
        // Evenly from where he is, to arrive as the clip has him down.
        Engaged::Helps { since, .. } => {
            let left = since.saturating_add(APPROACH_MS).saturating_sub(now);
            let share = ms as f32 / (left + ms).max(1) as f32;
            let [dx, dz] = level(WAY[0].1);
            let kneel = [lies[0] + dx, lies[2] + dz];
            let feet = core::array::from_fn(|at| here[at] + (kneel[at] - here[at]) * share);
            HelperStep { feet, facing, turn: share }
        }
        // By the way's own steps from where he is: the fallen player's feet move as he gets up.
        Engaged::Pulls { since, .. } => {
            let into = now.saturating_sub(since);
            let [from, to] = [way(into.saturating_sub(ms)), way(into)].map(level);
            HelperStep { feet: core::array::from_fn(|at| here[at] + to[at] - from[at]), facing, turn: 1.0 }
        }
    }
}

/// Where the way is `ms` after the end of the bar.
fn way(ms: u32) -> [f32; 2] {
    let next = WAY.iter().position(|&(at, _)| at > ms);
    let (from, to) = match next {
        Some(0) => return WAY[0].1,
        Some(next) => (WAY[next - 1], WAY[next]),
        None => return WAY[WAY.len() - 1].1,
    };
    let share = (ms - from.0) as f32 / (to.0 - from.0) as f32;
    core::array::from_fn(|at| from.1[at] + (to.1[at] - from.1[at]) * share)
}

/// The points at the height of the fallen player's feet that have to be free, and on level ground, for him to be
/// pulled up: he lies with his feet at `lies` and faced `ahead` as he fell.
pub fn room_probes(lies: [f32; 3], ahead: [f32; 2]) -> [[f32; 3]; 2] {
    let [x, z] = ahead;
    PROBES.map(|[right, forward]| [lies[0] + right * z + forward * x, lies[1], lies[2] + forward * z - right * x])
}

/// The bar is longer than the way in: he is down before it is full.
const _: () = assert!(APPROACH_MS < HELP_MS);

#[cfg(test)]
pub(super) const TESTED_WAY: &[(u32, [f32; 2])] = &WAY;
