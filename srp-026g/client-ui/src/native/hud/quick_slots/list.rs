//! The art's list, which the cells stand in, stretched to their number.
#![forbid(unsafe_code)]
use crate::ui::{Clip, Item, Scene};
use ui_model::{Fault, Reply};

/// The cells do not stretch with their ground. The movie took its scale off them
/// again, by sizes cut to twentieths of a unit, so they are wider than drawn
/// by five millionths. An icon's pixels show it.
pub(super) struct List {
    clip: Clip,
    ground: Clip,
    cells: Item,
    /// The ground's width in its own units.
    wide: f64,
    /// Its height in the clip, and its scale down.
    tall: f64,
    scale: f64,
    /// Its size by the scale the art gave it, as the movie worked it out.
    drawn: (f64, f64),
}

impl List {
    /// From the list's corner to its first cell.
    const MARGIN: f64 = 4.;
    /// From one cell to the next.
    pub const STEP: f64 = 85.;

    pub fn new(scene: &Scene<'_>, slot: Item) -> Reply<Self> {
        let clip = scene.spawn(slot, scene.symbol("SrvQuickSlots")?, "list")?;
        let ground = scene.clip(clip, "slots_list").ok_or(Fault::Artwork)?;
        scene.stop_at(ground, 0)?;
        let (width, tall) = scene.size(ground);
        let (across, down) = scene.scale_now(ground)?;
        Ok(Self {
            clip,
            ground,
            wide: scene.area_in(ground, ground).width,
            tall,
            scale: down,
            drawn: (width / across, tall / down),
            cells: scene.group(ground.into(), "cells")?,
        })
    }

    /// What the cells are in.
    pub fn cells(&self) -> Item {
        self.cells
    }

    pub fn show(&self, scene: &Scene<'_>, shown: bool) -> Reply<()> {
        scene.show(self.clip, shown)
    }

    /// These cells side by side, in their order.
    pub fn line_up(&self, scene: &Scene<'_>, seats: impl Iterator<Item = Item>) -> Reply<()> {
        let mut across = 0.;
        for seat in seats {
            scene.place(seat, Self::MARGIN + across, Self::MARGIN)?;
            across += Self::STEP;
        }
        let width = across + 2. * Self::MARGIN;
        scene.stretch(self.ground, (width / self.wide, self.scale))?;
        let undone = (1. / (width / self.drawn.0), 1. / (self.tall / self.drawn.1));
        scene.stretch(self.cells, undone)
    }
}

impl From<&List> for Item {
    fn from(list: &List) -> Self {
        list.clip.into()
    }
}
