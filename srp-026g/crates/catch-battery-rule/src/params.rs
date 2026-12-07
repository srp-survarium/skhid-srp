//! The mode's parameters: the config's raw values parsed once. Never in a world: every game and
//! srp read the same config.

use crate::REACH;
use crate::geometry::Position;
use crate::shape::{Shape, View};

use crate::time::HeldMs;
use crate::{MAX_ARTEFACTS, PLACES};

/// The most places a config lists (`mode.catch_battery.spawners`).
pub const MAX_SPAWNERS: usize = 64;

/// What bounds a world's state: the goal and the map's artefacts. All a reader of the state needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    target: HeldMs,
    artefacts: u8,
}

impl Limits {
    /// The longest goal: an hour.
    const MAX_SECONDS: u32 = 3600;

    /// `seconds_to_win` 1 to 3600, `victory_items_count` 1 to [`MAX_ARTEFACTS`].
    pub const fn new(seconds_to_win: u32, artefacts: u32) -> Option<Limits> {
        if seconds_to_win == 0 || seconds_to_win > Self::MAX_SECONDS || artefacts == 0 || artefacts as usize > MAX_ARTEFACTS {
            return None;
        }
        Some(Limits { target: HeldMs::goal(seconds_to_win), artefacts: artefacts as u8 })
    }

    /// The held time that wins.
    pub const fn target(self) -> HeldMs {
        self.target
    }

    /// The artefacts the match can put in play.
    pub const fn artefacts(self) -> u8 {
        self.artefacts
    }
}

/// `mode.parameters` as the config has them (the keys kept from Catch the Battery).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawParams {
    pub seconds_to_win: u32,
    /// `victory_items_count`: the most artefacts in play.
    pub victory_items_count: u32,
    /// One artefact for every this many players begun.
    pub players_per_battery: u32,
    /// An artefact nobody takes for this long appears elsewhere, s.
    pub return_after_s: u32,
}

/// `mode.catch_battery.item`'s numbers: Artifact Hunt's artefact's own (its `artefact.options`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RawItem {
    /// The sphere the use key takes it in, m (0.3).
    pub usable_radius: f32,
    /// How far over the ground a dropped one lies, m (0.13).
    pub drop_lift: f32,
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
    /// `item.usable_radius` not over 0 and at most 10 m.
    UsableRadius,
    /// `item.drop_lift` not 0 to 2 m.
    DropLift,
    /// `spawners`: none, more than [`MAX_SPAWNERS`], or a position no map has.
    Spawners,
}

/// The parameters the rule plays with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    limits: Limits,
    players_per_artefact: u8,
    return_after_ms: u32,
    usable_radius: f32,
    drop_lift_mm: i32,
    spawner_count: u8,
    spawners: [Position; MAX_SPAWNERS],
}

impl Params {
    /// The config's values: the parameters, the item's numbers and the places the artefacts appear
    /// at (`spawners[].position`, metres, each proven to be taken from by the content's
    /// generator).
    pub fn new(raw: RawParams, item: RawItem, spawners: &[[f32; 3]]) -> Result<Params, ParamError> {
        let limits = Limits::new(raw.seconds_to_win, raw.victory_items_count).ok_or(ParamError::Limits)?;
        if raw.players_per_battery == 0 || raw.players_per_battery as usize > PLACES {
            return Err(ParamError::PlayersPerBattery);
        }
        if raw.return_after_s == 0 || raw.return_after_s > 3600 {
            return Err(ParamError::ReturnAfter);
        }
        // A not-a-number fails the comparisons too.
        if !(item.usable_radius > 0.0 && item.usable_radius <= 10.0) {
            return Err(ParamError::UsableRadius);
        }
        if !(0.0..=2.0).contains(&item.drop_lift) {
            return Err(ParamError::DropLift);
        }
        if spawners.is_empty() || spawners.len() > MAX_SPAWNERS {
            return Err(ParamError::Spawners);
        }
        let origin = Position::from_mm([0; 3]).ok_or(ParamError::Spawners)?;
        let mut list = [origin; MAX_SPAWNERS];
        for (out, metres) in list.iter_mut().zip(spawners) {
            *out = Position::from_metres(*metres).ok_or(ParamError::Spawners)?;
        }
        Ok(Params {
            limits,
            players_per_artefact: raw.players_per_battery as u8,
            return_after_ms: raw.return_after_s * 1000,
            usable_radius: item.usable_radius,
            drop_lift_mm: (item.drop_lift * 1000.0) as i32,
            spawner_count: spawners.len() as u8,
            spawners: list,
        })
    }

    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// The artefacts `players` in the match want: one for every `players_per_battery` begun, at
    /// least one, at most the map's.
    pub const fn wanted(&self, players: usize) -> u8 {
        let per = self.players_per_artefact as usize;
        let begun = players.div_ceil(per);
        let wanted = if begun == 0 { 1 } else { begun };
        let most = self.limits.artefacts as usize;
        (if wanted > most { most } else { wanted }) as u8
    }

    /// How long an artefact lies untouched before it returns, ms.
    pub const fn return_after_ms(&self) -> u32 {
        self.return_after_ms
    }

    /// The places an artefact appears at, in the config's order.
    pub fn spawners(&self) -> &[Position] {
        &self.spawners[..usize::from(self.spawner_count)]
    }

    /// Where an artefact dropped over `ground` lies.
    pub const fn dropped_at(&self, ground: Position) -> Position {
        ground.raised(self.drop_lift_mm)
    }

    /// Whether the view takes the artefact lying at `at`: its usable sphere entered within the use
    /// key's reach and before the level, which the game's ray along the view met `level` along it
    /// (none: not within the reach). Artifact Hunt's take (`artefact_hunt_rule::Params::takes`).
    pub fn takes(&self, view: &View, at: Position, level: Option<f32>) -> bool {
        let reach = level.map_or(REACH, |hit| if hit < REACH { hit } else { REACH });
        Shape::sphere(at.metres(), self.usable_radius).is_some_and(|sphere| sphere.reached(view, reach))
    }
}
