//! The pictures of what can lie in a cell: most of them in one sheet, by
//! the place the game's own icon has in the lobby's.
#![forbid(unsafe_code)]
use super::state::{Face, Mood};
use super::{Icon, Kind};
use crate::ui::{Clip, Cutout, Grain, Item, Scene};
use ui_model::{Fault, Reply};

/// When an icon loses its colours.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Greys {
    Never,
    Cooling,
    /// And while it has nothing left, as a tank without air.
    CoolingOrEmpty,
}
use Greys::{Cooling, CoolingOrEmpty, Never};

/// The cells of the sheet with something in them, down its columns, with
/// the row and the column of the game's icon.
const SHEET: [(u32, (u32, u32), Greys); 25] = [
    // Artefacts.
    (0, (18, 1), Cooling),
    (1, (19, 1), Cooling),
    (2, (20, 1), Cooling),
    (3, (21, 1), Cooling),
    (4, (22, 1), Cooling),
    (5, (1, 2), Cooling),
    // The game's oxygen tanks.
    (6, (14, 1), CoolingOrEmpty),
    (7, (21, 2), CoolingOrEmpty),
    (8, (2, 4), CoolingOrEmpty),
    (9, (9, 4), CoolingOrEmpty),
    // Medicines, grenades and traps.
    (10, (15, 1), Never),
    (11, (16, 1), Never),
    (12, (10, 1), Never),
    (13, (2, 2), Never),
    (14, (13, 1), Never),
    (15, (6, 3), Never),
    (16, (7, 3), Never),
    (17, (17, 1), Never),
    (18, (11, 1), Never),
    (19, (12, 1), Never),
    (20, (8, 3), Never),
    (21, (9, 3), Never),
    (22, (10, 3), Never),
    // The backs of the exoskeletons, with their air.
    (28, (1, 6), CoolingOrEmpty),
    (29, (4, 6), CoolingOrEmpty),
];

/// Our own items, a bitmap each.
const OURS: [(&str, (u32, u32), Greys); 4] = [
    ("HudItemDoubleCylinder", (17, 14), Cooling),
    ("HudItemMilitaryMedkit", (16, 3), Cooling),
    ("HudItemBlackMarketMedkit", (17, 3), Cooling),
    ("HudItemScienceMedkit", (18, 3), Cooling),
];

struct Entry {
    icon: Icon,
    coloured: Cutout,
    grey: Option<(Cutout, Greys)>,
}

impl Entry {
    fn new(
        scene: &Scene<'_>,
        (row, column): (u32, u32),
        coloured: Cutout,
        greys: Greys,
    ) -> Reply<Self> {
        Ok(Self {
            icon: Icon { row, column },
            grey: match greys {
                Never => None,
                Cooling | CoolingOrEmpty => Some((scene.grey(&coloured)?, greys)),
            },
            coloured,
        })
    }
}

/// Which picture a cell shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Look {
    Coloured(Icon),
    Grey(Icon),
}

pub(super) struct Icons {
    entries: Vec<Entry>,
    /// For an empty container, and an item the sheet does not have.
    none: Cutout,
}

impl Icons {
    pub const SIZE: (u32, u32) = (171, 83);

    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        let sheet = scene.symbol("hudItems")?;
        let (width, height) = Self::SIZE;
        let rows = (scene.picture_size(sheet)?.1 / f64::from(height)) as u32;
        let mut entries = Vec::with_capacity(SHEET.len() + OURS.len());
        for (cell, icon, greys) in SHEET {
            let at = (
                cell.checked_div(rows).ok_or(Fault::Artwork)? * width,
                cell % rows * height,
            );
            let coloured = scene.cut(sheet, at, Self::SIZE)?;
            entries.push(Entry::new(scene, icon, coloured, greys)?);
        }
        for (name, icon, greys) in OURS {
            let coloured = scene.whole(scene.symbol(name)?)?;
            entries.push(Entry::new(scene, icon, coloured, greys)?);
        }
        Ok(Self {
            entries,
            none: scene.clear(Self::SIZE)?,
        })
    }

    fn find(&self, icon: Icon) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.icon == icon)
    }

    pub fn look(&self, face: &Face) -> Look {
        let greys = self.find(face.icon).and_then(|entry| entry.grey.as_ref());
        let grey = greys.is_some_and(|&(_, greys)| {
            face.cooldown.is_some()
                || face.mood == Mood::Disabled
                || greys == CoolingOrEmpty && face.seconds.is_none()
        });
        if grey {
            Look::Grey(face.icon)
        } else {
            Look::Coloured(face.icon)
        }
    }

    /// The grey copies keep their hard pixels, as in the old movie.
    pub fn lay(&self, scene: &Scene<'_>, bed: Clip, look: Look) -> Reply<Item> {
        let (picture, grain) = match look {
            Look::Coloured(icon) => (
                self.find(icon).map_or(&self.none, |entry| &entry.coloured),
                Grain::Smooth,
            ),
            Look::Grey(icon) => (
                self.find(icon)
                    .and_then(|entry| entry.grey.as_ref())
                    .map_or(&self.none, |(grey, _)| grey),
                Grain::Hard,
            ),
        };
        scene.lay(bed, picture, grain, "icon")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_items_have_one_icon() {
        let sheet = SHEET.iter().map(|&(_, icon, _)| icon);
        let mut icons: Vec<_> = sheet.chain(OURS.iter().map(|&(_, icon, _)| icon)).collect();
        icons.sort_unstable();
        assert!(icons.windows(2).all(|pair| pair[0] != pair[1]));
        assert!(SHEET.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
}
