//! The quick slots: a cell for each quick key with something on it, and one
//! for the worn oxygen tank.
//!
//! The game says two things of a cell, what lies in it and what that does
//! now. They come in either order, and neither undoes the other
//! (`state.rs`).
#![forbid(unsafe_code)]

mod cell;
mod hold;
mod icons;
mod line;
mod state;

use super::crosshair::Charge;
use super::frame::{Align, Frame, Hang, Slot};
use super::ids::{Cell, Icon};
use super::read::{Row, bit, exactly, flag, text, uint};
use crate::Value;
use crate::ui::{Item as Node, Scene};
use cell::{Art, Picture};
use hold::Hold;
use state::Contents;
use std::{num::NonZeroU32, time::Duration};
use ui_model::{Fault, Reply};

/// Whole seconds left, at least one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Seconds(NonZeroU32);

impl Seconds {
    fn new(seconds: u32) -> Option<Self> {
        NonZeroU32::new(seconds).map(Self)
    }

    /// The one that runs counts as a whole one.
    fn left(time: Duration) -> Option<Self> {
        u32::try_from(time.as_millis().div_ceil(1000))
            .ok()
            .and_then(Self::new)
    }
}

/// Per cent of a wait still to go, at least one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Share(NonZeroU32);

impl Share {
    fn new(per_cent: u32) -> Option<Self> {
        NonZeroU32::new(per_cent).map(Self)
    }

    /// A wait shows until it is over, so there is always some of it left.
    fn of(left: Duration, whole: Duration) -> Self {
        let per_cent = match whole.as_millis() {
            0 => 0,
            whole => (left.as_millis() * 100).div_ceil(whole).min(100) as u32,
        };
        Self(NonZeroU32::new(per_cent).unwrap_or(NonZeroU32::MIN))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// Medicine, grenades, a tank. Its cell goes with the last one.
    Stack,
    /// An artefact's container, which keeps its cell when it is empty.
    Container,
}

/// What the game's inventory has in a cell. A cell nothing is in any more is
/// a stack of none.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Item {
    /// Row and column 0 without an item.
    pub icon: Icon,
    pub kind: Kind,
    pub count: u32,
    pub cooldown: Option<Share>,
    pub timer: Option<Seconds>,
    /// The key's name in the player's language, when it has one.
    pub key: Option<String>,
}

impl Item {
    /// Whether there is anything to use.
    fn held(&self) -> bool {
        self.kind == Kind::Container || self.count > 0
    }
}

/// What a cell's item does now, from our patches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Activity {
    Idle,
    /// A drug taken, not working yet.
    Waiting {
        left: Duration,
        whole: Duration,
    },
    Active {
        left: Duration,
    },
    /// A bullet stopped it.
    Interrupted,
    /// Oxygen Rush runs on the tank.
    Boosted,
    /// A combat artefact's copy, which each use wears.
    Worn {
        copy: u32,
        uses: u32,
        /// Its power in millionths of a fresh copy's. It can be above one.
        power: u32,
        /// The Artifact-master's keep more of it a use.
        master: bool,
    },
    /// An artefact another one switches off.
    Disabled,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) enum Message {
    Show(bool),
    Fill(Cell, Item),
    Activity(Cell, Activity),
}

fn item(row: Row<'_>) -> Reply<Item> {
    let field = |name| uint(row.get(name)?);
    let item = Item {
        icon: Icon {
            row: field("icon_row")?,
            column: field("icon_column")?,
        },
        kind: if bit(row.get("is_artefact")?)? {
            Kind::Container
        } else {
            Kind::Stack
        },
        count: field("count")?,
        cooldown: Share::new(field("cooldown")?),
        timer: Seconds::new(field("timer")?),
        key: row.find("hotkey").map(text).transpose()?,
    };
    // The game works it out from the other two (0x239D88).
    if flag(row.get("enabled")?)? == item.held() {
        Ok(item)
    } else {
        Err(Fault::Argument)
    }
}

fn activity(phase: &Value, left: &Value, whole: &Value, power: &[Value]) -> Reply<Activity> {
    let ms = |value| Ok(Duration::from_millis(uint(value)?.into()));
    Ok(match (uint(phase)?, power) {
        (0, []) => Activity::Idle,
        (1, []) => Activity::Waiting {
            left: ms(left)?,
            whole: ms(whole)?,
        },
        (2, []) => {
            // How long it works in all does not show.
            uint(whole)?;
            Activity::Active { left: ms(left)? }
        }
        (3, []) => Activity::Interrupted,
        (4, []) => Activity::Boosted,
        (phase @ (5 | 6), [power]) => Activity::Worn {
            copy: uint(whole)?,
            uses: uint(left)?,
            power: uint(power)?,
            master: phase == 6,
        },
        (7, []) => Activity::Disabled,
        _ => return Err(Fault::Argument),
    })
}

impl Message {
    pub fn parse(name: &str, args: &[Value]) -> Reply<Self> {
        match name {
            "show_slots" => {
                let [shown] = exactly(args)?;
                flag(shown).map(Self::Show)
            }
            "fill_slot" => {
                let [row] = exactly(args)?;
                let row = Row::of(row)?;
                Ok(Self::Fill(Cell::parse(row.get("slot_id")?)?, item(row)?))
            }
            "set_quick_slot_activity" => {
                let [cell, phase, left, whole, power @ ..] = args else {
                    return Err(Fault::Argument);
                };
                Ok(Self::Activity(
                    Cell::parse(cell)?,
                    activity(phase, left, whole, power)?,
                ))
            }
            _ => Err(Fault::UnknownMethod),
        }
    }
}

/// A cell's place in the row, with a picture while the cell shows.
struct Seat {
    /// Always there, so that the cells lie over each other in their order.
    node: Node,
    contents: Contents,
    picture: Option<Picture>,
}

pub(super) struct QuickSlots {
    art: Art,
    /// Hidden while the player has no body.
    row: Node,
    seats: [Seat; Cell::COUNT],
    hold: Hold,
}

impl QuickSlots {
    /// From the row's corner to its first cell.
    const MARGIN: f64 = 4.;
    /// From one cell to the next.
    const STEP: f64 = 85.;

    pub fn new(scene: &Scene<'_>, frame: &Frame) -> Reply<Self> {
        let row = scene.group(frame.slot(Slot::QuickSlots), "row")?;
        let mut seats = Vec::with_capacity(Cell::COUNT);
        for cell in Cell::ALL {
            seats.push(Seat {
                node: scene.group(row, &format!("cell{}", cell.get()))?,
                contents: Contents::default(),
                picture: None,
            });
        }
        scene.show(row, false)?;
        Ok(Self {
            art: Art::new(scene, row)?,
            row,
            seats: seats.try_into().map_err(|_| Fault::Limit)?,
            hold: Hold::new(scene, row)?,
        })
    }

    pub fn handle(&mut self, scene: &Scene<'_>, frame: &mut Frame, message: Message) -> Reply<()> {
        match message {
            Message::Show(shown) => scene.show(self.row, shown),
            Message::Fill(cell, item) => {
                self.seat(cell).contents.fill(item);
                self.draw(scene, frame, cell)
            }
            Message::Activity(cell, activity) => {
                if self.seat(cell).contents.tell(activity, scene.now()) {
                    self.draw(scene, frame, cell)?;
                }
                Ok(())
            }
        }
    }

    fn seat(&mut self, cell: Cell) -> &mut Seat {
        &mut self.seats[usize::from(cell.get())]
    }

    /// Whether the cell shows. The charge of a key without one goes round
    /// the crosshair.
    pub fn has(&self, cell: Cell) -> bool {
        self.seats[usize::from(cell.get())].picture.is_some()
    }

    fn draw(&mut self, scene: &Scene<'_>, frame: &mut Frame, cell: Cell) -> Reply<()> {
        let had = self.has(cell);
        let seat = &mut self.seats[usize::from(cell.get())];
        match (seat.contents.face(), seat.picture.take()) {
            (Some(face), Some(mut picture)) => {
                picture.draw(scene, &self.art, face)?;
                seat.picture = Some(picture);
            }
            (Some(face), None) => {
                seat.picture = Some(Picture::new(scene, seat.node, &self.art, face)?);
            }
            (None, Some(picture)) => picture.remove(scene)?,
            (None, None) => {}
        }
        if self.has(cell) == had {
            return Ok(());
        }
        self.line_up(scene, frame)
    }

    /// The cells that show stand side by side, in the middle of the screen.
    fn line_up(&self, scene: &Scene<'_>, frame: &mut Frame) -> Reply<()> {
        let shown = self.seats.iter().filter(|seat| seat.picture.is_some());
        let mut across = Self::MARGIN;
        for seat in shown {
            scene.place(seat.node, across, Self::MARGIN)?;
            across += Self::STEP;
        }
        let (width, height) = scene.size(self.row);
        let hang = Hang::Sized {
            across: Align::Centre(0.),
            down: Align::End(-15.),
            size: (width, Self::MARGIN + height),
        };
        frame.hang(scene, Slot::QuickSlots, hang)?;
        frame.reflow(scene)
    }

    /// How far a key is held that uses a cell's item. One for the crosshair
    /// ends the charge here.
    pub fn charge(&mut self, scene: &Scene<'_>, charge: Charge) -> Reply<()> {
        let seats = &self.seats;
        self.hold.tell(scene, charge, |cell| {
            let picture = seats[usize::from(cell.get())].picture.as_ref();
            picture.map(|picture| picture.area_in(scene, self.row))
        })
    }

    /// The game fills the cells anew when the player is in the match.
    pub fn new_match(&mut self, scene: &Scene<'_>) -> Reply<()> {
        scene.show(self.row, false)?;
        self.hold.end(scene)?;
        for seat in &mut self.seats {
            seat.contents = Contents::default();
            if let Some(picture) = seat.picture.take() {
                picture.remove(scene)?;
            }
        }
        Ok(())
    }

    pub fn frame(&mut self, scene: &Scene<'_>) -> Reply<()> {
        self.hold.frame(scene)?;
        let mut pictures = self.seats.iter().filter_map(|seat| seat.picture.as_ref());
        pictures.try_for_each(|picture| picture.frame(scene, &self.art))
    }
}
