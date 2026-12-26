//! The light of a mission's world: the lights that its match's tables list, the first of which it begins with, and
//! the one that the server has turned it to, over how long and since when. The state keeps only that; the sky at a
//! time follows from the world's milliseconds, so every game shows the same, and one that comes back or plays a
//! replay shows it too. A restart takes the world back to the first light, and the server then says anew which one
//! stood at the checkpoint.

mod knobs;
mod row;
mod seen;
mod there;

#[cfg(test)]
mod tests;

pub use knobs::{Fade, Id as Knob, KNOBS};
pub use row::{LightRow, Sky};
pub use seen::{Around, Black, LEAST_PROBES, MOST_SHINE_BY_NIGHT, black_fault, mist_colour, sheet_colour, water_light, DANGER_LEAST, SHEET_LIFT, SheetKind, WATER_LEAST_SHINE};
pub use there::{DAY_LEVEL, HEARTH_REACH_M, LightSource, LightThere, MOONLIT_LEVEL, MapLight, SWITCH_REACH_M, sky_level};

use crate::state::State;
use crate::tables::Tables;

/// The lights a mission can have.
pub const LIGHTS: u8 = 16;

/// A row of the match's table of lights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LightIndex(u8);

impl LightIndex {
    pub(crate) const BITS: u32 = 4;

    pub const fn new(row: u8) -> Option<LightIndex> {
        if row < LIGHTS { Some(LightIndex(row)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// What the server commands: this light, reached over so many seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relight {
    pub to: LightIndex,
    pub over_s: u8,
}

/// What a state keeps of the light once the server has turned it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TurnedSky {
    /// The sky the fade began from: so many 255ths of the way from one row to another.
    pub from: LightIndex,
    pub from_toward: LightIndex,
    pub from_part: u8,
    pub relight: Relight,
    pub since: u32,
}

impl TurnedSky {
    /// How far the fade is at `now`, from 0 to 1.
    fn part(&self, now: u32) -> f32 {
        let over = u32::from(self.relight.over_s) * 1000;
        let gone = now.saturating_sub(self.since);
        if gone >= over { 1.0 } else { gone as f32 / over as f32 }
    }
}

impl State {
    /// The light the world is turned to, or was last: none while it still has the one it began with.
    pub fn light(&self) -> Option<LightIndex> {
        self.light.map(|turned| turned.relight.to)
    }

    /// The sky at `now`; none in a mission that sets no light, whose world has the map's own.
    pub fn sky(&self, tables: &Tables, now: u32) -> Option<Sky> {
        let row = |index: LightIndex| tables.light(index).map(Sky::of);
        let Some(turned) = self.light else {
            return row(LightIndex::default());
        };
        let began = row(turned.from)?.toward(row(turned.from_toward)?, f32::from(turned.from_part) / 255.0);
        Some(began.toward(row(turned.relight.to)?, turned.part(now)))
    }

    /// The world is turned to another light. A fade that is under way is left where it is and goes on from there;
    /// the light it already goes to is not begun again.
    pub(crate) fn relight(&mut self, relight: Relight, now: u32) {
        let (from, from_toward, from_part) = match self.light {
            Some(turned) if turned.relight.to == relight.to => return,
            None if relight.to == LightIndex::default() => return,
            None => (LightIndex::default(), LightIndex::default(), 0),
            Some(turned) => {
                let part = (turned.part(now) * 255.0) as u8;
                // A sky between two rows is kept as such. Where the fade that is left had itself begun between two
                // rows, the nearer of them stands for that beginning: a third change within one fade may step a
                // little.
                let began = if turned.from_part < 128 { turned.from } else { turned.from_toward };
                match part {
                    u8::MAX => (turned.relight.to, turned.relight.to, 0),
                    _ => (began, turned.relight.to, part),
                }
            }
        };
        self.light = Some(TurnedSky { from, from_toward, from_part, relight, since: now });
    }

    /// Whether the world goes to this light already, or has it.
    pub(crate) fn has_light(&self, relight: Relight) -> bool {
        self.light().unwrap_or_default() == relight.to
    }
}
