//! Icons in rows: of every item, then every bundle, then every seller. It
//! stands in for the lobby's parts until one of them draws an icon, so that
//! `tests/lobby_data.rs` can compare the sheets' cells with the movie's.
use super::catalogue::icons::{Emblem, Icon, Sheets};
use super::shared::Shared;
use super::shop::message::Bundle;
use crate::ui::{Item, Scene};
use ui_model::Reply;

const COLUMNS: usize = 10;
/// Room for the largest icon, in the lobby's units.
const ROOM: [usize; 2] = [180, 150];

pub(super) struct Samples {
    sheets: Sheets,
    shown: Item,
    pub bundles: Vec<Bundle>,
}

impl Samples {
    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        Ok(Self {
            sheets: Sheets::new(scene)?,
            shown: scene.group(scene.root(), "samples")?,
            bundles: Vec::new(),
        })
    }

    /// One place an icon, also when there is none.
    fn icons(&self, shared: &Shared) -> Vec<Option<Icon>> {
        let catalogue = &shared.catalogue;
        let items = catalogue.entries().flat_map(|entry| {
            let own = [catalogue.icon(entry), catalogue.slot_icon(entry)];
            let bonuses = entry
                .innate
                .iter()
                .map(|bonus| Some(Icon::Bonus(bonus.icon)));
            own.into_iter().chain(bonuses)
        });
        let bundles = self.bundles.iter().map(|b| b.icon.map(Icon::Bundle));
        let sellers = shared.factions.sellers().iter().flat_map(|seller| {
            [
                Some(Icon::Seller(Some(seller.faction))),
                Some(Icon::Emblem(seller.faction, Emblem::Chosen)),
            ]
        });
        items.chain(bundles).chain(sellers).collect()
    }

    pub fn show(&mut self, scene: &Scene<'_>, shared: &Shared) -> Reply<()> {
        scene.remove(self.shown)?;
        self.shown = scene.group(scene.root(), "samples")?;
        let (width, height) = scene.window_size();
        let (width, height) = (f64::from(width), f64::from(height));
        let unit = if width / height < 1.85 {
            width / 1920.
        } else {
            height / 1080.
        };
        scene.scale(self.shown, unit)?;
        for (n, icon) in self.icons(shared).into_iter().enumerate() {
            let Some(cell) = icon.and_then(|icon| self.sheets.place(icon)) else {
                continue;
            };
            let picture = scene.lay_cell(self.shown, cell, "icon")?;
            let [x, y] = [n % COLUMNS * ROOM[0], n / COLUMNS * ROOM[1]];
            scene.place(picture, x as f64, y as f64)?;
        }
        Ok(())
    }
}
