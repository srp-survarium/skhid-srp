//! The sheets of icons in the movie's art, and which cell an icon is
//! (`LobbyMenu.parseSpriteSheets`, `IconContainer`).
use super::super::ids::Faction;
use super::entry::IconCell;
use crate::ui::{Scene, Sheet, SheetCell};
use ui_model::Reply;

/// A picture on one of the sheets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    Weapon(IconCell),
    Outfit(IconCell),
    /// Supplies, artefacts, attachments and rounds.
    Item(IconCell),
    /// Vouchers and money.
    Voucher(IconCell),
    Decal(IconCell),
    /// A camouflage for anything: a disc of it.
    Disc(IconCell),
    /// A camouflage made for some items, on one of them.
    Paint(IconCell),
    /// Any camouflage in the workshop's slot.
    Square(IconCell),
    Bundle(IconCell),
    /// A bonus's, by the number it comes with.
    Bonus(u32),
    /// The mark of who sells an item, `None` for no faction.
    Seller(Option<Faction>),
    Emblem(Faction, Emblem),
}

/// A faction's emblem on its tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Emblem {
    Plain = 0,
    Chosen = 2,
}

/// How a sheet is cut. All in its pixels, width before height.
#[derive(Clone, Copy, Debug)]
struct Grid {
    icon: (u32, u32),
    /// From an icon's corner to the next one's.
    pitch: (u32, u32),
    /// The first icon's corner.
    start: (u32, u32),
}

impl Grid {
    /// A cell counted from 0, on a sheet of this size.
    fn corner(self, sheet: (u32, u32), column: u32, row: u32) -> Option<(u32, u32)> {
        (column < sheet.0 / self.pitch.0 && row < sheet.1 / self.pitch.1).then_some((
            self.start.0 + column * self.pitch.0,
            self.start.1 + row * self.pitch.1,
        ))
    }
}

#[derive(Clone, Copy, Debug)]
struct Icons {
    sheet: Sheet,
    grid: Grid,
}

impl Icons {
    fn at(self, column: u32, row: u32) -> Option<SheetCell> {
        let size = (self.sheet.width, self.sheet.height);
        let (x, y) = self.grid.corner(size, column, row)?;
        let (width, height) = self.grid.icon;
        Some(SheetCell {
            sheet: self.sheet,
            x,
            y,
            width,
            height,
        })
    }

    fn cell(self, cell: IconCell) -> Option<SheetCell> {
        self.at(cell.column.get() - 1, cell.row.get() - 1)
    }

    /// Numbered down the first column, then the next one's.
    fn number(self, number: u32) -> Option<SheetCell> {
        let rows = self.sheet.height / self.grid.pitch.1;
        self.at(number.checked_div(rows)?, number % rows)
    }
}

/// The twelve sheets the lobby draws from. The art has five more, whose
/// icons nothing shows any more.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sheets {
    weapons: Icons,
    outfits: Icons,
    items: Icons,
    vouchers: Icons,
    decals: Icons,
    discs: Icons,
    paints: Icons,
    squares: Icons,
    bundles: Icons,
    bonuses: Icons,
    sellers: Icons,
    emblems: Icons,
}

impl Sheets {
    pub fn new(scene: &Scene<'_>) -> Reply<Self> {
        let icons = |art, icon, pitch, start| {
            let sheet = scene.sheet(art)?;
            Reply::Ok(Icons {
                sheet,
                grid: Grid { icon, pitch, start },
            })
        };
        let tight = |art, icon| icons(art, icon, icon, (0, 0));
        let picture = |art| icons(art, (171, 83), (171, 91), (0, 0));
        Ok(Self {
            weapons: picture("LobbyMenu_WeaponIcons")?,
            outfits: picture("LobbyMenu_EquipmentIcons")?,
            items: picture("LobbyMenu_AmmoIcons")?,
            vouchers: picture("LobbyMenu_VoucherIcons")?,
            decals: tight("LobbyMenu_DecalsIcons", (82, 82))?,
            discs: tight("LobbyMenu_CamoIcons", (72, 72))?,
            // The middle of a square, the shape of a weapon's picture.
            paints: icons("LobbyMenu_CamoIconsBig", (140, 76), (140, 140), (0, 32))?,
            squares: tight("LobbyMenu_CamoIconsBig", (140, 140))?,
            bundles: tight("LobbyMenu_BundleIcons", (171, 92))?,
            bonuses: tight("LobbyMenu_ModifierIcons", (38, 38))?,
            sellers: tight("LobbyMenu_FactionItemIcons", (20, 20))?,
            emblems: icons("LobbyMenu_FactionIconsBig", (66, 66), (68, 68), (2, 2))?,
        })
    }

    /// Where to cut the icon. `None` when its sheet has no such cell: the
    /// movie shows nothing then.
    pub fn place(&self, icon: Icon) -> Option<SheetCell> {
        match icon {
            Icon::Weapon(cell) => self.weapons.cell(cell),
            Icon::Outfit(cell) => self.outfits.cell(cell),
            Icon::Item(cell) => self.items.cell(cell),
            Icon::Voucher(cell) => self.vouchers.cell(cell),
            Icon::Decal(cell) => self.decals.cell(cell),
            Icon::Disc(cell) => self.discs.cell(cell),
            Icon::Paint(cell) => self.paints.cell(cell),
            Icon::Square(cell) => self.squares.cell(cell),
            Icon::Bundle(cell) => self.bundles.cell(cell),
            Icon::Bonus(number) => self.bonuses.number(number),
            // They stand in one row, no faction's first.
            Icon::Seller(faction) => self.sellers.at(faction.map_or(0, Faction::code), 0),
            Icon::Emblem(faction, look) => self.emblems.at(look as u32, faction.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sizes of the live movie's sheets.
    #[test]
    fn a_cell_is_on_its_sheet_or_nowhere() {
        let grid = |icon, pitch, start| Grid { icon, pitch, start };
        let weapons = grid((171, 83), (171, 91), (0, 0));
        let sheet = (1368, 2048);
        assert_eq!(weapons.corner(sheet, 1, 9), Some((171, 819)));
        assert_eq!(weapons.corner(sheet, 7, 21), Some((1197, 1911)));
        assert_eq!(weapons.corner(sheet, 8, 0), None);
        assert_eq!(weapons.corner(sheet, 0, 22), None);
        let emblems = grid((66, 66), (68, 68), (2, 2));
        assert_eq!(emblems.corner((206, 340), 2, 4), Some((138, 274)));
        let paints = grid((140, 76), (140, 140), (0, 32));
        assert_eq!(paints.corner((7280, 2100), 0, 1), Some((0, 172)));
    }
}
