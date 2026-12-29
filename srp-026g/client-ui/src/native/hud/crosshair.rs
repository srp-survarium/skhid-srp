//! The middle of the screen: the crosshair's lines, the marker of a hit,
//! and the charge of a held key round them. All of it is drawn in screen
//! pixels round the middle one, at any size of the screen.
#![forbid(unsafe_code)]

pub(super) mod charge;
mod marker;

use super::frame::{Frame, HitMarkers, Options, Slot};
use super::ids::Cell;
use super::read::{always_false, exactly, flag, number, uint};
use crate::Value;
use crate::ui::{Clip, Scene};
use charge::Ring;
use marker::{Blow, Marker};
use std::time::Duration;
use ui_model::{Fault, Reply};

/// How the crosshair stands now. It comes with the weapon's state.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Aim {
    pub shown: bool,
    pub spread: f64,
}

/// Where a held key's charge is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Spot {
    /// On the quick cell of what the key will use. Without an item there it
    /// is the crosshair's (`Charge::placed`).
    Cell(Cell),
    Crosshair,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Charge {
    None,
    /// Thousandths of the hold time gone, 1 to 999.
    Filling {
        at: Spot,
        permille: u16,
    },
    /// It flashes once and goes by itself.
    Fired {
        at: Spot,
    },
}

impl Charge {
    /// A charge on a cell the quick slots do not have goes round the
    /// crosshair.
    pub fn placed(self, has_cell: impl Fn(Cell) -> bool) -> Self {
        let place = |at| match at {
            Spot::Cell(cell) if !has_cell(cell) => Spot::Crosshair,
            at => at,
        };
        match self {
            Self::None => Self::None,
            Self::Filling { at, permille } => Self::Filling {
                at: place(at),
                permille,
            },
            Self::Fired { at } => Self::Fired { at: place(at) },
        }
    }

    /// What of it one place draws. For the others there is none.
    pub fn on(self, spot: Spot) -> Self {
        match self {
            Self::Filling { at, .. } | Self::Fired { at } if at != spot => Self::None,
            charge => charge,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Message {
    /// A hit of the player's: how hard, 0 to 1, and how long its marker
    /// holds before it fades.
    Hit {
        strength: f64,
        hold: Duration,
        killed: bool,
    },
    /// The quick slots draw it too.
    Charge(Charge),
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "crosshair_enemy_hit" => {
                let [strength, hold, killed, debug] = exactly(args)?;
                always_false(debug)?;
                Ok(Self::Hit {
                    strength: number(strength)?,
                    hold: Duration::from_millis(uint(hold)?.into()),
                    killed: flag(killed)?,
                })
            }
            "srp_hold_charge" => {
                let [spot, permille] = exactly(args)?;
                let at = match uint(spot)? {
                    6 => Spot::Crosshair,
                    _ => Spot::Cell(Cell::parse(spot)?),
                };
                Ok(Self::Charge(match uint(permille)? {
                    0 => Charge::None,
                    permille @ 1..=999 => Charge::Filling {
                        at,
                        permille: permille as u16,
                    },
                    1000 => Charge::Fired { at },
                    _ => return Err(Fault::Argument),
                }))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

/// The four lines, as far apart as a shot may go.
struct Lines {
    clip: Clip,
    /// The game shows them: the weapon in hand aims with them now.
    aimed: bool,
    /// The player's setting.
    hidden: bool,
}

impl Lines {
    /// The art has a frame a step of the spread, up to this one.
    const FRAMES: f64 = 500.;
    const WIDEST: f64 = 65. * 400. / 1024.;

    /// The frame of a spread, from 0. A wider one than the widest looks
    /// like it.
    fn frame(spread: f64) -> usize {
        let part = spread.min(Self::WIDEST) / Self::WIDEST;
        ((Self::FRAMES * part).ceil() as usize).saturating_sub(1)
    }

    fn show(&self, scene: &Scene<'_>) -> Reply<()> {
        scene.show(self.clip, self.aimed && !self.hidden)
    }
}

pub(super) struct Crosshair {
    lines: Lines,
    marker: Marker,
    ring: Ring,
}

impl Crosshair {
    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let slot = frame.slot(Slot::Crosshair);
        let art = scene.spawn(slot, scene.symbol("SrvCrosshair")?, "art")?;
        let part = |name| scene.clip(art, name).ok_or(Fault::Artwork);
        let lines = Lines {
            clip: part("crosshair_mc")?,
            aimed: false,
            hidden: false,
        };
        scene.stop(lines.clip)?;
        lines.show(scene)?;
        Ok(Self {
            lines,
            marker: Marker::new(scene, part("bars")?)?,
            ring: Ring::new(scene, slot)?,
        })
    }

    pub fn handle(&mut self, scene: &Scene<'_>, message: Message) -> Reply<()> {
        match message {
            Message::Hit {
                strength,
                hold,
                killed,
            } => {
                let blow = if killed { Blow::Kill } else { Blow::Hit };
                self.marker.hit(scene, blow, strength, hold)
            }
            Message::Charge(charge) => self.ring.tell(scene, charge.on(Spot::Crosshair)),
        }
    }

    pub fn aim(&mut self, scene: &Scene<'_>, aim: Aim) -> Reply<()> {
        self.lines.aimed = aim.shown;
        scene.stop_at(self.lines.clip, Lines::frame(aim.spread))?;
        self.lines.show(scene)
    }

    pub fn set(&mut self, scene: &Scene<'_>, options: Options) -> Reply<()> {
        self.lines.hidden = options.crosshair_hidden;
        self.lines.show(scene)?;
        self.marker.set(scene, options.hit_markers)
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.marker.frame(scene)?;
        self.ring.frame(scene)
    }

    pub fn tick(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.marker.tick(scene)
    }

    /// The settings stay. A kill's marker and a flash end by themselves, as
    /// they do in the match.
    pub fn new_match(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.lines.aimed = false;
        self.lines.show(scene)?;
        self.marker.clear(scene)?;
        self.ring.tell(scene, Charge::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_stop_at_the_widest_spread() {
        for (spread, frame) in [
            (0., 0),
            (0.01, 0),
            (0.06, 1),
            (Lines::WIDEST / 2., 249),
            (25.39, 499),
            (Lines::WIDEST, 499),
            (180., 499),
        ] {
            assert_eq!(Lines::frame(spread), frame, "{spread}");
        }
    }

    #[test]
    fn a_charge_is_drawn_in_one_place() {
        let cell = |n: u32| Cell::parse(&n.into()).unwrap();
        let filling = |at| Charge::Filling { at, permille: 400 };
        let on_cell = filling(Spot::Cell(cell(2)));
        // With an item in the cell, then without.
        assert_eq!(on_cell.placed(|_| true), on_cell);
        let round = on_cell.placed(|at| at != cell(2));
        assert_eq!(round, filling(Spot::Crosshair));
        for charge in [
            on_cell,
            round,
            Charge::Fired {
                at: Spot::Crosshair,
            },
        ] {
            let drawn = [Spot::Crosshair, Spot::Cell(cell(2)), Spot::Cell(cell(0))]
                .map(|spot| charge.on(spot))
                .into_iter()
                .filter(|&drawn| drawn != Charge::None);
            assert_eq!(drawn.collect::<Vec<_>>(), [charge]);
        }
    }
}
