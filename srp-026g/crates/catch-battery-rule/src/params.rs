//! The mode's parameters: the config's raw values parsed once. Never in a
//! world: every game and srp read the same config.

use crate::time::HeldMs;
use crate::{MAX_BATTERIES, PLACES};

/// What bounds a world's state: the goal and the map's batteries. All a
/// reader of the state needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    target: HeldMs,
    batteries: u8,
}

impl Limits {
    /// The longest goal: an hour.
    pub const MAX_SECONDS: u32 = 3600;

    /// `seconds_to_win` 1 to 3600, `victory_items_count` 1 to [`MAX_BATTERIES`].
    pub const fn new(seconds_to_win: u32, batteries: u32) -> Option<Limits> {
        if seconds_to_win == 0 || seconds_to_win > Self::MAX_SECONDS || batteries == 0 || batteries as usize > MAX_BATTERIES {
            return None;
        }
        Some(Limits { target: HeldMs::goal(seconds_to_win), batteries: batteries as u8 })
    }

    /// The held time that wins.
    pub const fn target(self) -> HeldMs {
        self.target
    }

    /// The batteries the match can put in play.
    pub const fn batteries(self) -> u8 {
        self.batteries
    }
}

/// `mode.parameters` as the config has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawParams {
    pub seconds_to_win: u32,
    /// `victory_items_count`: the batteries the cook makes, the most in play.
    pub victory_items_count: u32,
    /// One battery for every this many players begun.
    pub players_per_battery: u32,
    /// A battery nobody takes for this long appears elsewhere, s.
    pub return_after_s: u32,
}

/// Why a config's values are no mode's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParamError {
    /// `seconds_to_win` or `victory_items_count` out of their ranges.
    Limits,
    /// `players_per_battery` not 1 to 20.
    PlayersPerBattery,
    /// `return_after_s` not 1 to 3600.
    ReturnAfter,
}

/// The parameters the rule plays with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    limits: Limits,
    players_per_battery: u8,
    return_after_ms: u32,
}

impl Params {
    pub const fn new(raw: RawParams) -> Result<Params, ParamError> {
        let Some(limits) = Limits::new(raw.seconds_to_win, raw.victory_items_count) else {
            return Err(ParamError::Limits);
        };
        if raw.players_per_battery == 0 || raw.players_per_battery as usize > PLACES {
            return Err(ParamError::PlayersPerBattery);
        }
        if raw.return_after_s == 0 || raw.return_after_s > 3600 {
            return Err(ParamError::ReturnAfter);
        }
        Ok(Params { limits, players_per_battery: raw.players_per_battery as u8, return_after_ms: raw.return_after_s * 1000 })
    }

    pub const fn limits(self) -> Limits {
        self.limits
    }

    /// The batteries `players` in the match want: one for every
    /// `players_per_battery` begun, at least one, at most the map's.
    pub const fn wanted(self, players: usize) -> u8 {
        let per = self.players_per_battery as usize;
        let begun = players.div_ceil(per);
        let wanted = if begun == 0 { 1 } else { begun };
        let most = self.limits.batteries as usize;
        (if wanted > most { most } else { wanted }) as u8
    }

    /// How long a battery lies untouched before it returns, ms.
    pub const fn return_after_ms(self) -> u32 {
        self.return_after_ms
    }
}
