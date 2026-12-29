//! The weapon in hand: the rounds in it, the stock of the chosen
//! ammunition, a tab for each kind it takes, and its fire mode. The same
//! call brings the crosshair's spread, which is the crosshair's.
#![forbid(unsafe_code)]

mod tabs;

use super::crosshair::Aim;
use super::read::{Row, byte, exactly, flag, list, number, text, uint};
use crate::Value;
use crate::ui::{Canvas, Clip, Label, Scene};
use tabs::Tabs;
use ui_model::{Fault, Reply};

/// A kind of ammunition the weapon takes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Kind {
    /// The icon's frame, from 0.
    pub icon: u32,
    pub name: String,
    pub count: u32,
}

/// What a pull of the trigger fires.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum FireMode {
    Single,
    /// Both barrels.
    Pair,
    Burst,
    Automatic,
}

impl FireMode {
    const ALL: [Self; 4] = [Self::Single, Self::Pair, Self::Burst, Self::Automatic];

    /// By the entry of the weapon's `fire_queue_types`, a byte: the rounds
    /// of a burst, 255 for as long as the trigger is held (0x2450C6).
    /// Without a weapon the game sends 0.
    fn parse(value: &Value) -> Reply<Self> {
        Ok(match byte(value)? {
            0 | 1 => Self::Single,
            2 => Self::Pair,
            3 | 4 => Self::Burst,
            _ => Self::Automatic,
        })
    }

    /// The art's frame, from 0.
    fn frame(self) -> usize {
        match self {
            Self::Single => 0,
            Self::Pair => 1,
            Self::Burst => 2,
            Self::Automatic => 4,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Ammunition {
    /// The kind chosen can be past these for a tick: the game changes the
    /// weapon first.
    pub kinds: Vec<Kind>,
    /// The kind the player loads or is changing to, by its place in
    /// `kinds`.
    pub chosen: u32,
    pub fire_mode: FireMode,
    pub shown: bool,
    /// 0 while the player changes to another kind.
    pub rounds: u32,
}

/// Sent each tick when any of it changed, so nearly every tick while the
/// player moves.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Message {
    pub ammunition: Ammunition,
    pub aim: Aim,
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        if name != "update_current_player_weapon_stats" {
            return Err(Fault::UnknownMethod);
        }
        let [
            kinds,
            loaded,
            fire_mode,
            shown,
            rounds,
            crosshair,
            size,
            chosen,
        ] = exactly(args)?;
        // Nothing shows it: the rounds are 0 while it is not the one chosen.
        uint(loaded)?;
        Ok(Self {
            ammunition: Ammunition {
                kinds: list(kinds, |row| {
                    let row = Row::of(row)?;
                    Ok(Kind {
                        icon: uint(row.get("icon")?)?,
                        // Left out by an item without one in its description.
                        name: row.find("name").map(text).transpose()?.unwrap_or_default(),
                        count: uint(row.get("count")?)?,
                    })
                })?,
                chosen: uint(chosen)?,
                fire_mode: FireMode::parse(fire_mode)?,
                shown: flag(shown)?,
                rounds: uint(rounds)?,
            },
            aim: Aim {
                shown: flag(crosshair)?,
                spread: number(size)?,
            },
        })
    }
}

/// The circles of the fire mode.
struct Mode {
    art: Clip,
    /// The art draws two rounds as it draws three. These are the two.
    pair: Canvas,
}

impl Mode {
    fn new(scene: &Scene<'_>, art: Clip) -> Reply<Self> {
        const WHITE: u32 = 0xFFFFFF;
        let pair = scene.canvas(art.into(), "pair")?;
        scene.draw(pair, |pen| {
            pen.stroke(0.7, WHITE, 1.);
            pen.circle(6., 8., 2.65);
            pen.no_stroke();
            pen.fill(WHITE, 1.);
            pen.circle(10., 8., 3.);
            pen.end_fill();
        })?;
        let mode = Self { art, pair };
        // A frame without its rounds is found here, not in a match.
        for any in FireMode::ALL.into_iter().rev() {
            mode.show(scene, any)?;
        }
        Ok(mode)
    }

    fn show(&self, scene: &Scene<'_>, mode: FireMode) -> Reply<()> {
        scene.stop_at(self.art, mode.frame())?;
        let [_ground, rounds] = scene.pieces(self.art)[..] else {
            return Err(Fault::Artwork);
        };
        let pair = mode == FireMode::Pair;
        scene.show(rounds, !pair)?;
        scene.show(self.pair, pair)
    }
}

pub(super) struct Panel {
    panel: Clip,
    rounds: Label,
    stock: Label,
    /// Before the stock, faint: the digits it lacks.
    zeros: Label,
    mode: Mode,
    tabs: Tabs,
}

impl Panel {
    /// `block` is the symbol the player's body is drawn in too.
    pub fn new(scene: &Scene<'_>, block: Clip) -> Reply<Self> {
        let panel = scene.clip(block, "ammoInd").ok_or(Fault::Artwork)?;
        let label = |name| -> Reply<Label> {
            let label = scene.label(panel, name).ok_or(Fault::Artwork)?;
            scene.keep_look(label)?;
            Ok(label)
        };
        let mode = scene.clip(panel, "cQueueSize").ok_or(Fault::Artwork)?;
        let made = Self {
            panel,
            rounds: label("ammoAmmount")?,
            stock: label("clipAmmount")?,
            zeros: label("clipAmmount2")?,
            mode: Mode::new(scene, mode)?,
            tabs: Tabs::new(scene, panel, scene.position(mode)?.1)?,
        };
        scene.fade(made.zeros, 0.4)?;
        scene.show(panel, false)?;
        Ok(made)
    }

    pub fn handle(&mut self, scene: &Scene<'_>, state: &Ammunition) -> Reply<()> {
        self.tabs.set(scene, &state.kinds, state.chosen as usize)?;
        self.mode.show(scene, state.fire_mode)?;
        scene.place_x(self.mode.art, self.tabs.room_left(scene)?)?;
        match state.kinds.get(state.chosen as usize) {
            Some(kind) => self.count(scene, state.rounds, kind.count)?,
            None => self.count(scene, 0, 0)?,
        }
        scene.show(self.panel, state.shown)
    }

    fn count(&self, scene: &Scene<'_>, rounds: u32, stock: u32) -> Reply<()> {
        scene.set_text(self.rounds, &rounds.to_string())?;
        let (zeros, digits) = match stock {
            0 => ("000", String::new()),
            1..=9 => ("00", stock.to_string()),
            10..=99 => ("0", stock.to_string()),
            _ => ("", stock.to_string()),
        };
        scene.set_text(self.zeros, zeros)?;
        scene.set_text(self.stock, &digits)?;
        scene.set_field_width(self.stock, scene.text_width(self.stock)? + 3.)?;
        let start = scene.position(self.zeros)?.0 + scene.text_width(self.zeros)?;
        scene.place_x(self.stock, start)
    }

    pub fn new_match(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.show(self.panel, false)
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.tabs.frame(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_fire_is_the_byte_no_burst_has() {
        let mode = |byte: u32| FireMode::parse(&byte.into()).unwrap();
        assert_eq!([0, 1].map(mode), [FireMode::Single; 2]);
        assert_eq!(mode(2), FireMode::Pair);
        assert_eq!([3, 4].map(mode), [FireMode::Burst; 2]);
        assert_eq!([5, 255].map(mode), [FireMode::Automatic; 2]);
    }
}
