//! How far a man sees another by night: by the hour, by what gives light where the other is, and by how he moves. A
//! mission's day, and a mission that sets no light, have nothing of this: whoever looks sees as he always does.
//! Times are milliseconds only where the caller tells of a shot: nothing here counts ticks or keeps anything.
//!
//! All the numbers stand here, to be tuned after a play. Each is how far somebody sees straight ahead, in metres,
//! where by day he sees [`DAY_M`]; to the sides it falls in the same share.

#![forbid(unsafe_code)]

use mission_rule::{DAY_LEVEL, MapLight};

/// How far a man sees straight ahead by day, the scale of the numbers below.
const DAY_M: f32 = 70.0;

/// How far a bare eye makes somebody out, by the level of the sky (`mission_rule::sky_level`) and the way he goes, in the
/// order of [`Way`]: still, crouched still, crouched walking, walking, sprinting. Between two hours it goes evenly in
/// the level's logarithm. The levels are those of the Courier's three lights, and they move when those lights do.
const HOURS: [(f32, [f32; 5]); 4] = [
    // The moon gone ("dark").
    (0.018, [7.0, 5.0, 6.0, 9.0, 14.0]),
    // The camp's hour ("camp").
    (0.0266, [14.0, 10.0, 12.0, 19.0, 28.0]),
    // The start, by moonlight ("moonlit").
    (0.0308, [16.0, 12.0, 14.0, 22.0, 32.0]),
    (DAY_LEVEL, [DAY_M; 5]),
];
/// Beside a fire or a lamp that burns, whatever the hour and the way: full to half its reach, none at its end.
const BY_FIRE_M: f32 = 40.0;
/// With a fire or lamp behind him, somebody stands as a shape against it.
const SHAPE_M: f32 = 30.0;
/// The flash of a shot whose gun has a silencer. A loud shot's is seen as by day.
const QUIET_FLASH_M: f32 = 20.0;
/// Through night vision, at every hour of the night.
const NIGHT_GLASS_M: f32 = 63.0;

/// A light behind somebody makes a shape of him within so far of him...
const SHAPE_BEHIND_M: f32 = 15.0;
/// ...and so far to the side of the line of sight.
const SHAPE_ASIDE_M: f32 = 2.5;
/// ...and within this vertical distance of the man's chest.
const SHAPE_VERT_M: f32 = 3.5;

/// What somebody looks with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    Bare,
    NightGlass,
}

/// How somebody goes, as far as an eye in the dark is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Still,
    CrouchedStill,
    CrouchedWalk,
    Walk,
    Sprint,
}

/// The shot he fired a moment ago.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flash {
    #[default]
    None,
    Loud,
    Silenced,
}

/// How somebody is lit where he stands, whoever looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lit {
    /// The level of the sky.
    level: f32,
    flash: Flash,
    /// How much of the light of the brightest burning light near him falls on him, 0 to 1.
    fire: f32,
    /// The two nearest burning lights about him (x, z), against which he may stand as a shape.
    about: [Option<[f32; 2]>; 2],
}

impl Lit {
    /// Somebody whose feet are at `feet` under a sky of `level`, `burning` being the map's lights that burn. None by
    /// day.
    pub fn at<'a>(level: f32, flash: Flash, burning: impl Iterator<Item = &'a MapLight>, feet: [f32; 3]) -> Option<Lit> {
        if level >= DAY_LEVEL {
            return None;
        }
        // A light shines on a man's chest.
        let chest = [feet[0], feet[1] + 1.0, feet[2]];
        let mut lit = Lit { level, flash, fire: 0.0, about: [None; 2] };
        let mut squares = [f32::MAX; 2];
        for light in burning {
            let square: f32 = (0..3).map(|axis| (light.at[axis] - chest[axis]) * (light.at[axis] - chest[axis])).sum();
            // Full to half its reach, none at its end.
            lit.fire = lit.fire.max((2.0 - 2.0 * square.sqrt() / light.reach_m).clamp(0.0, 1.0));
            if square > SHAPE_BEHIND_M * SHAPE_BEHIND_M || (light.at[1] - chest[1]).abs() > SHAPE_VERT_M {
                continue;
            }
            let place = Some([light.at[0], light.at[2]]);
            if square < squares[0] {
                (squares, lit.about) = ([square, squares[0]], [place, lit.about[0]]);
            } else if square < squares[1] {
                (squares[1], lit.about[1]) = (square, place);
            }
        }
        Some(lit)
    }

    /// How far somebody who looks with `eyes` from `from` (x, z) sees him, who is at `at` and goes `way`. None: as
    /// far as by day.
    pub fn seen_within_m(&self, eyes: Eyes, way: Way, from: [f32; 2], at: [f32; 2]) -> Option<f32> {
        if self.flash == Flash::Loud {
            return None;
        }
        if eyes == Eyes::NightGlass {
            return Some(NIGHT_GLASS_M);
        }
        let dark = hour_m(self.level, way);
        let mut within = dark + (BY_FIRE_M - dark).max(0.0) * self.fire;
        if self.about.iter().flatten().any(|&light| is_behind(light, from, at)) {
            within = within.max(SHAPE_M);
        }
        if self.flash == Flash::Silenced {
            within = within.max(QUIET_FLASH_M);
        }
        Some(within)
    }
}

/// How far a bare eye makes somebody out who goes `way`, away from every light, under a sky of `level`.
pub fn hour_m(level: f32, way: Way) -> f32 {
    let way = way as usize;
    let (mut below, mut metres) = (HOURS[0].0, HOURS[0].1[way]);
    for (above, there) in HOURS {
        if level <= above {
            if above > below && level > below {
                metres += (there[way] - metres) * (level / below).ln() / (above / below).ln();
            } else {
                metres = there[way];
            }
            return metres;
        }
        (below, metres) = (above, there[way]);
    }
    metres
}

/// Whether `light` is behind a man at `at` as seen from `from`.
fn is_behind(light: [f32; 2], from: [f32; 2], at: [f32; 2]) -> bool {
    let line = [at[0] - from[0], at[1] - from[1]];
    let length = line[0].hypot(line[1]);
    if length <= 0.0 {
        return false;
    }
    let to = [light[0] - at[0], light[1] - at[1]];
    let past = (to[0] * line[0] + to[1] * line[1]) / length;
    let aside = (to[0] * line[1] - to[1] * line[0]) / length;
    past > 0.0 && past <= SHAPE_BEHIND_M && aside.abs() <= SHAPE_ASIDE_M
}

#[cfg(test)]
mod tests;
