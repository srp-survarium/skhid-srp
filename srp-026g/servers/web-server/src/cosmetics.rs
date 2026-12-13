//! The wiki's camouflages and decals, `/wiki/camouflages` and `/wiki/decals` on the 0.26g site:
//! every item of `items_dict` category 25 or 26 with its lobby icon, its name and how a player
//! gets it on Skhid, grouped by that. Two pages, not one: they share no item, and together they
//! would be some 1,500 entries.
//!
//! Made from the server's own game data and rules, so it is the release's:
//! - **sold**: the price list the lobby is sent ([`shop_offers::price_list`]: the factions' own
//!   camouflages, the badges, the premium items one by one), each record's seller, rank and silver
//!   (every price is silver since 2026-11-08, a premium item's too);
//! - **dropped**: an item with a drop weight of a category a drop table rolls
//!   ([`DropTable::candidates`], the roll's own choice): after a match, a first match, a drop card;
//!   a camouflage or decal the player has is never given ([`drops::COSMETIC_CATEGORIES`]);
//! - **given**: the number decals, each to the account of its number
//!   ([`number_decals::Number::of_account`], `docs/notes/number-decals.md`);
//! - nothing of these: not listed (the owner, 2026-11-28: "no need to show not obtainable at
//!   all"; the flags and arms not for sale are skipped on purpose).
//!
//! The icon is the lobby's: the cell `ui_desc.icon` ([row, column], from 1) of the camouflage or
//! decal atlas, as `build_icons.py` cuts them ([`IconSet::Camouflage`], [`IconSet::Decal`]).
//! A weapon's own camouflage (one `items_compatibility` pairs with a weapon,
//! [`OwnCamouflages`](survarium::v026g::dictionary::OwnCamouflages)) is a block of its own: the
//! weapon in that paint ([`IconSet::Paint`], `render_paints.py`) and the weapon's name (the owner,
//! 2026-12-06: "their own block with not camo circles but with weapon prerenders"). An armour
//! piece's own (the looks of the premium copies retired on 2026-12-07) is another, as the weapons'
//! paints: the piece in that look (the copy's lobby icon, `armour-own-camo/make_pack.py`) and its
//! name.
//! The page is the shelves alone (the owner, 2026-11-28: no total, no list of the shelves, no
//! "where it goes" table and no rules).

use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::OnceLock;

use binary_config_parser::tree::ConfigValue;
use session::v026g::number_decals::Number;
use survarium::v026g::dictionary::{Dictionary, Item};
use survarium::v026g::drops::{DropTable, Drops};
use survarium::v026g::item_params::{self, ItemParams};
use survarium::v026g::{armour, game_data, prices, shop_offers};

use crate::icons::{self, IconSet};
use crate::modifiers;
use crate::skills::thousands;
use crate::{Lang, equipment, escape};

/// The pages' addresses.
pub(crate) const CAMOUFLAGES: &str = "/wiki/camouflages";
pub(crate) const DECALS: &str = "/wiki/decals";

/// The two pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Camouflages,
    Decals,
}

impl Page {
    pub(crate) const ALL: [Self; 2] = [Self::Camouflages, Self::Decals];

    pub(crate) const fn path(self) -> &'static str {
        match self {
            Self::Camouflages => CAMOUFLAGES,
            Self::Decals => DECALS,
        }
    }

    /// The page at `path`, if it is one.
    pub(crate) fn at(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.path() == path)
    }

    /// Its `items_dict` category.
    const fn category(self) -> u8 {
        match self {
            Self::Camouflages => 25,
            Self::Decals => 26,
        }
    }

    pub(crate) const fn icons(self) -> IconSet {
        match self {
            Self::Camouflages => IconSet::Camouflage,
            Self::Decals => IconSet::Decal,
        }
    }

    pub(crate) fn title(self, lang: Lang) -> String {
        match self {
            Self::Camouflages => lang.t("Camouflages"),
            Self::Decals => lang.t("Decals"),
        }
    }
}

/// A cell of the lobby's atlas: `ui_desc.icon` [row, column], from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Cell {
    row: u8,
    column: u8,
}

impl Cell {
    /// The cell an item's config names, if it names one.
    fn of(config: &[u8]) -> Option<Self> {
        let root = ConfigValue::parse(config).ok()?;
        let icon = root.get("ui_desc")?.get("icon")?.children();
        let [row, column] = icon[..] else {
            return None;
        };
        let at = |value: &ConfigValue| u8::try_from(value.as_i32()?).ok().filter(|&n| n >= 1);
        Some(Self {
            row: at(row)?,
            column: at(column)?,
        })
    }

    /// Its icon's key ([`icons::url`]).
    fn key(self) -> String {
        format!("{}_{}", self.row, self.column)
    }
}

/// A drop table that gives cosmetics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Table {
    Match,
    FirstMatch,
    DropCard,
}

/// One way a player gets an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// A record of the price list: who sells it, at which reputation level with them, for how
    /// much silver.
    Sold { seller: u8, rank: u8, silver: u32 },
    /// A drop table that can give it.
    Dropped(Table),
    /// Given to the account of this id.
    Given(u16),
}

/// Where an item is listed: how it is got, by its `type` where that says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shelf {
    /// A faction's own camouflage (`stk_camo`, [`prices::SHOP_CAMO`]).
    Faction,
    /// A badge ([`prices::BADGE`]).
    Badge,
    /// A premium camouflage or decal (`prm_*`), sold one by one, but for the flags, the coats
    /// of arms and Skhid's pictures.
    Premium,
    /// A premium decal of Skhid's pictures' row ([`DecalRow::Pictures`]).
    NewPremium,
    /// A premium decal of the flags' row ([`DecalRow::Flags`]).
    Flags,
    /// A premium decal of the coats of arms' and emblems' row ([`DecalRow::Arms`]).
    Arms,
    /// A drop camouflage or decal (`drp_*`) 0.26g came with.
    Drop,
    /// A drop camouflage Skhid added ([`dropped`]).
    NewDrop,
    /// A weapon's own camouflage ([`Look::Paint`]), however it is got.
    Own,
    /// An armour piece's own camouflage ([`Look::Paint`]), however it is got.
    OwnArmour,
    /// Given to one account each.
    Given,
}

/// The rows of the game's decal naming that the page shelves apart: a decal's config is
/// `char_decal_<row>_<n>` and its texture `character/human/decal/<row>_<n>`, and 0.26g and 0.69d
/// keep their flags in row 4 and their coats of arms and emblems (NATO's, the UN's) in row 5;
/// Skhid's own flag and coat of arms of Kosovo too (`4_76`, `5_43`; docs/notes/kosovo-decals.md).
/// The owner, 2026-11-28: "separate flags and coats into their own category", "nato and UN goes
/// there too". Skhid's pictures printed on cloth (Snufkin, Neco-Arc, ...) are named in a row of
/// their own, `char_decal_art_<n>` (scripts/snufkin-decals); the owner, 2026-12-02: they are not
/// flags, a shelf of their own beside the premium decals 0.26g came with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecalRow {
    Flags,
    Arms,
    Pictures,
}

impl DecalRow {
    /// The row of `item`'s config name, when it is one of these.
    fn of(item: &Item) -> Option<Self> {
        let file = item.cfg_name.rsplit(['/', '\\']).next()?;
        let row = file.strip_prefix("char_decal_")?.split('_').next()?;
        match row {
            "4" => Some(Self::Flags),
            "5" => Some(Self::Arms),
            "art" => Some(Self::Pictures),
            _ => None,
        }
    }

    const fn shelf(self) -> Shelf {
        match self {
            Self::Flags => Shelf::Flags,
            Self::Arms => Shelf::Arms,
            Self::Pictures => Shelf::NewPremium,
        }
    }
}

/// A premium item's shelf: its row's for a flag, coat of arms or picture, else Premium.
fn premium(item: &Item) -> Shelf {
    DecalRow::of(item).map_or(Shelf::Premium, DecalRow::shelf)
}

/// A dropped item's shelf: its own for a camouflage of Skhid's Camouflage Atlas, whose config is
/// `camo_atlas_<name>` (scripts/camo-atlas), else the drops 0.26g came with. The owner,
/// 2026-12-02: the drops "separated into original and new ones", titled "Original drops and
/// drops".
fn dropped(item: &Item) -> Shelf {
    let file = item.cfg_name.rsplit(['/', '\\']).next().unwrap_or_default();
    if file.starts_with("camo_atlas_") {
        Shelf::NewDrop
    } else {
        Shelf::Drop
    }
}

/// What a card shows of an item.
#[derive(Clone, Copy, Debug)]
enum Look {
    /// The lobby's icon: the atlas's cell its config names, if it names one.
    Icon(Option<Cell>),
    /// An item's own camouflage: the weapon or armour piece in that paint (its picture by the
    /// item's name), and that item.
    Paint { host: &'static Item },
}

impl Look {
    /// The atlas cell of an icon.
    const fn cell(self) -> Option<Cell> {
        match self {
            Self::Icon(cell) => cell,
            Self::Paint { .. } => None,
        }
    }
}

/// A camouflage or decal.
#[derive(Debug)]
struct Cosmetic {
    item: &'static Item,
    look: Look,
    ways: Vec<Way>,
    shelf: Shelf,
}

/// The tables that can give `params`: those with a group of its category, and the item among
/// what a roll of it picks from (its level, unless the category goes by none).
fn tables(dictionary: &Dictionary, item: &Item, params: &ItemParams) -> Vec<Table> {
    let drops = Drops::shared();
    let gives = |table: &DropTable| {
        let rolled = table
            .categories
            .iter()
            .any(|group| group.weight > 0 && group.categories.contains(&item.category));
        // The item levels a roll can ask for: any, for a category that goes by none.
        let independent = table.level_independent.contains(&item.category);
        let columns = table.levels.iter().map(Vec::len).max().unwrap_or(0);
        let mut levels = (0..columns).filter(|&level| {
            independent
                || table
                    .levels
                    .iter()
                    .any(|row| row.get(level).is_some_and(|&weight| weight > 0))
        });
        rolled
            && levels.any(|level| {
                u8::try_from(level).is_ok_and(|level| {
                    table
                        .candidates(dictionary, item.category, level)
                        .iter()
                        .any(|candidate| candidate.dict_id == params.dict_id)
                })
            })
    };
    [
        (Table::Match, &drops.generic),
        (Table::FirstMatch, &drops.new_player),
        (Table::DropCard, &drops.drop_card),
    ]
    .into_iter()
    .filter(|(_, table)| gives(table))
    .map(|(name, _)| name)
    .collect()
}

/// The account each number decal goes to, by the decal's name.
fn given() -> &'static BTreeMap<String, u16> {
    static GIVEN: OnceLock<BTreeMap<String, u16>> = OnceLock::new();
    GIVEN.get_or_init(|| {
        (1..=Number::LAST)
            .filter_map(|id| Number::of_account(id.into()))
            .map(|number| (number.decal_name(), number.get()))
            .collect()
    })
}

/// Every item of `page`'s category, by `dict_id`.
fn all(page: Page) -> &'static [Cosmetic] {
    static ALL: [OnceLock<Vec<Cosmetic>>; 2] = [OnceLock::new(), OnceLock::new()];
    ALL[page as usize].get_or_init(|| {
        let dictionary = Dictionary::shared();
        let prices = shop_offers::price_list();
        dictionary
            .items
            .iter()
            .filter(|item| item.category == page.category())
            .filter_map(|item| {
                let params = item_params::item_params(item.dict_id);
                let mut ways: Vec<Way> = prices
                    .iter()
                    .filter(|price| price.dict_id == item.dict_id)
                    .map(|price| Way::Sold {
                        seller: price.faction_id,
                        rank: price.level,
                        silver: price.cost,
                    })
                    .collect();
                if let Some(params) = params {
                    ways.extend(
                        tables(dictionary, item, params)
                            .into_iter()
                            .map(Way::Dropped),
                    );
                }
                ways.extend(given().get(&item.name).map(|&id| Way::Given(id)));
                let kind = params.map_or("", |params| params.kind);
                if ways.is_empty() {
                    return None;
                }
                let look = match dictionary.own_camouflages.hosts(item.dict_id).next() {
                    Some(host) => Look::Paint {
                        host: dictionary.item(host)?,
                    },
                    None => Look::Icon(game_data::shared().file(&item.cfg_name).and_then(Cell::of)),
                };
                let shelf = if let Look::Paint { host } = look {
                    if armour::CATEGORIES.contains(&host.category) {
                        Shelf::OwnArmour
                    } else {
                        Shelf::Own
                    }
                } else if ways.iter().any(|way| matches!(way, Way::Given(_))) {
                    Shelf::Given
                } else if kind == prices::SHOP_CAMO {
                    Shelf::Faction
                } else if kind == prices::BADGE {
                    Shelf::Badge
                } else if ways.iter().any(|way| matches!(way, Way::Sold { .. })) {
                    // Sold, though it may drop too (Dust, camo_khaki_fabric_03, 100 silver): on
                    // a sold shelf, its price on its card (the owner, 2026-11-28).
                    premium(item)
                } else if kind.starts_with("drp_") {
                    dropped(item)
                } else if kind.starts_with("prm_") || item.is_premium {
                    premium(item)
                } else if ways.iter().any(|way| matches!(way, Way::Dropped(_))) {
                    dropped(item)
                } else {
                    premium(item)
                };
                Some(Cosmetic {
                    item,
                    look,
                    ways,
                    shelf,
                })
            })
            .collect()
    })
}

/// An item's name in `lang`: the game's (English where a language lacks it), else its
/// dictionary name.
fn name(lang: Lang, item: &Item) -> String {
    item_params::item_params(item.dict_id)
        .and_then(|params| params.name_key)
        .map_or_else(|| item.name.clone(), |key| modifiers::text(lang, key))
}

/// The address of `name`'s icon on `page` (an item of its category), for the wiki's index.
pub(crate) fn icon_of(page: Page, name: &str) -> Option<String> {
    let cosmetic = all(page)
        .iter()
        .find(|cosmetic| cosmetic.item.name == name)?;
    icons::url(page.icons(), &cosmetic.look.cell()?.key())
}

fn picture(page: Page, item: &Item, look: Look) -> String {
    let (url, width, height) = match look {
        Look::Icon(cell) => (
            cell.and_then(|cell| icons::url(page.icons(), &cell.key())),
            72,
            72,
        ),
        // The size of the site's weapon pictures (items/), which it is drawn as.
        Look::Paint { .. } => (icons::url(IconSet::Paint, &item.name), 171, 83),
    };
    url.map_or_else(
        || "<span class=cosmetic-none></span>".to_owned(),
        |url| {
            format!(
                "<img src=\"{}\" alt=\"\" width={width} height={height} loading=lazy decoding=async>",
                escape(&url)
            )
        },
    )
}

/// A seller's name and, with a rank, its rank's.
fn seller(lang: Lang, seller: u8, rank: u8) -> String {
    let faction = equipment::faction_name(lang, seller);
    let rank = Dictionary::shared()
        .factions
        .iter()
        .find(|row| row.id == seller)
        .and_then(|row| row.levels.get(usize::from(rank)))
        .filter(|_| rank > 0)
        .map(|level| modifiers::text(lang, &level.name));
    match rank {
        Some(rank) => format!("{faction} · {rank}"),
        None => faction,
    }
}

/// How a player gets a cosmetic, a line each way.
fn ways(lang: Lang, cosmetic: &Cosmetic) -> String {
    let silver = modifiers::text(lang, "st_regular_money");
    let lines: Vec<String> = cosmetic
        .ways
        .iter()
        .flat_map(|&way| match way {
            // The price, and under it who sells it (none: every trader).
            Way::Sold {
                seller: who,
                rank,
                silver: price,
            } => {
                let price = format!("<b>{}</b> {}", thousands(lang, price), escape(&silver));
                if who == 0 {
                    vec![price]
                } else {
                    vec![price, escape(&seller(lang, who, rank))]
                }
            }
            // The Drops shelf's line says it; a card does not (the owner, 2026-11-28).
            Way::Dropped(_) => vec![],
            Way::Given(id) => vec![escape(&lang.tf("Given to account {0}", &[("0", &id)]))],
        })
        .collect();
    lines
        .iter()
        .map(|line| format!("<span>{line}</span>"))
        .collect()
}

fn card(lang: Lang, page: Page, cosmetic: &Cosmetic) -> String {
    let mut ways = ways(lang, cosmetic);
    if let Look::Paint { host } = cosmetic.look {
        ways.insert_str(0, &format!("<span>{}</span>", escape(&name(lang, host))));
    }
    let ways = if ways.is_empty() {
        String::new()
    } else {
        format!("<small>{ways}</small>")
    };
    format!(
        "<li class=cosmetic id=\"i{}\">{}<b>{}</b>{ways}</li>",
        cosmetic.item.dict_id,
        picture(page, cosmetic.item, cosmetic.look),
        escape(&name(lang, cosmetic.item)),
    )
}

/// The items given to one account each that share an icon (the number decals), as one card:
/// the first's and the last's names and how many.
fn given_card(lang: Lang, page: Page, cosmetics: &[&Cosmetic]) -> String {
    let (Some(first), Some(last)) = (cosmetics.first(), cosmetics.last()) else {
        return String::new();
    };
    if cosmetics.len() == 1 {
        return card(lang, page, first);
    }
    format!(
        "<li class=\"cosmetic cosmetic-series\" id=\"i{}\">{}<b>{} – {}</b><small><span>{}</span></small></li>",
        first.item.dict_id,
        picture(page, first.item, first.look),
        escape(&name(lang, first.item)),
        escape(&name(lang, last.item)),
        escape(&lang.tf(
            "{count} items, each given to the account of the same id",
            &[("count", &thousands(lang, cosmetics.len() as u32))]
        )),
    )
}

fn shelf_title(lang: Lang, shelf: Shelf) -> String {
    match shelf {
        Shelf::Faction => lang.t("Sold by the factions"),
        Shelf::Badge => lang.t("Badges"),
        Shelf::Premium => lang.t("Sold by every trader"),
        Shelf::NewPremium => lang.t("Pictures"),
        Shelf::Flags => lang.t("Flags"),
        Shelf::Arms => lang.t("Coats of arms and emblems"),
        Shelf::Drop | Shelf::NewDrop => lang.t("Drops"),
        Shelf::Own => lang.t("Weapon paints"),
        Shelf::OwnArmour => lang.t("Armour looks"),
        Shelf::Given => lang.t("Given"),
    }
}

/// The line of how a shelf's items are got; the items' own camouflages have the drops' when
/// each of them drops, else none.
fn shelf_line(lang: Lang, shelf: Shelf, items: &[&Cosmetic]) -> Option<String> {
    let dropped = |cosmetic: &&Cosmetic| cosmetic.ways.iter().any(|way| matches!(way, Way::Dropped(_)));
    Some(match shelf {
        Shelf::Faction => lang.t("Each faction sells its own for silver."),
        Shelf::Badge => lang.t(
            "Sold for silver: a faction's badge by that faction at the rank it names, the others by every trader.",
        ),
        Shelf::Premium | Shelf::NewPremium | Shelf::Flags | Shelf::Arms => {
            lang.t("Sold for silver by every trader.")
        }
        Shelf::Drop | Shelf::NewDrop => lang.t("Found in drops, never one you already have."),
        Shelf::Own | Shelf::OwnArmour if items.iter().all(dropped) => {
            lang.t("Found in drops, never one you already have.")
        }
        Shelf::Own | Shelf::OwnArmour => return None,
        Shelf::Given => lang.t("Each is given to one account."),
    })
}

/// The page's body in `lang`.
pub(crate) fn body(lang: Lang, page: Page) -> String {
    let code = lang.code();
    let cosmetics = all(page);
    let mut shelves: BTreeMap<Shelf, Vec<&Cosmetic>> = BTreeMap::new();
    for cosmetic in cosmetics {
        shelves.entry(cosmetic.shelf).or_default().push(cosmetic);
    }
    // The long shelves by name in the page's language. The factions' camouflages and the badges
    // stay in the dictionary's order (by faction, the rank badges before the factions').
    for shelf in [
        Shelf::Premium,
        Shelf::NewPremium,
        Shelf::Flags,
        Shelf::Arms,
        Shelf::Drop,
        Shelf::NewDrop,
        Shelf::Own,
        Shelf::OwnArmour,
    ] {
        if let Some(items) = shelves.get_mut(&shelf) {
            items.sort_by_cached_key(|cosmetic| name(lang, cosmetic.item).to_lowercase());
        }
    }

    let mut sections = String::new();
    for (&shelf, items) in &shelves {
        let anchor = format!("{shelf:?}").to_lowercase();
        let title = match shelf {
            // "Original" only beside Skhid's own, the plain "Drops" (the decals have none).
            Shelf::Drop if shelves.contains_key(&Shelf::NewDrop) => lang.t("Original drops"),
            _ => shelf_title(lang, shelf),
        };
        let cards: String = if shelf == Shelf::Given {
            let mut by_icon: BTreeMap<Option<Cell>, Vec<&Cosmetic>> = BTreeMap::new();
            for &cosmetic in items {
                by_icon.entry(cosmetic.look.cell()).or_default().push(cosmetic);
            }
            by_icon
                .values()
                .map(|series| given_card(lang, page, series))
                .collect()
        } else {
            items
                .iter()
                .map(|cosmetic| card(lang, page, cosmetic))
                .collect()
        };
        let line = shelf_line(lang, shelf, items)
            .map(|line| format!("<p class=wiki-note>{}</p>", escape(&line)))
            .unwrap_or_default();
        let class = if matches!(shelf, Shelf::Own | Shelf::OwnArmour) {
            "modifiers cosmetics paints"
        } else {
            "modifiers cosmetics"
        };
        let _ = write!(
            sections,
            "<section class=\"{class}\" id={anchor}><h2>{} <small>{}</small></h2>\
             {line}<ul class=cosmetic-grid>{cards}</ul></section>",
            escape(&title),
            thousands(lang, items.len() as u32),
        );
    }

    // Just the shelves (the owner, 2026-11-28: no total, no list of the shelves, no "where it
    // goes" and no rules above them).
    let title = page.title(lang);
    format!(
        "<p class=breadcrumb><a href=\"/wiki?lang={code}\">{}</a> / {}</p>\
         <div class=wiki-heading><div><h1>{}</h1></div></div>{sections}",
        escape(&lang.t("Wiki")),
        escape(&title),
        escape(&title),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cosmetic_has_its_icon_and_a_name_in_every_language() {
        for page in Page::ALL {
            let all = all(page);
            assert!(!all.is_empty(), "{page:?}");
            for cosmetic in all {
                match cosmetic.look {
                    Look::Icon(cell) => {
                        let cell =
                            cell.unwrap_or_else(|| panic!("{}: no ui_desc.icon", cosmetic.item.name));
                        assert!(
                            icons::url(page.icons(), &cell.key()).is_some(),
                            "{}: no icon of cell {cell:?}",
                            cosmetic.item.name
                        );
                    }
                    Look::Paint { .. } => assert!(
                        icons::url(IconSet::Paint, &cosmetic.item.name).is_some(),
                        "{}: no picture (render_paints.py)",
                        cosmetic.item.name
                    ),
                }
                for lang in Lang::ALL {
                    let name = name(lang, cosmetic.item);
                    assert!(
                        !name.is_empty() && !name.starts_with("st_"),
                        "{lang:?} {}: {name}",
                        cosmetic.item.name
                    );
                }
            }
        }
    }

    #[test]
    fn flags_and_coats_of_arms_have_shelves_of_their_own() {
        let decals = all(Page::Decals);
        let on = |shelf| decals.iter().filter(move |cosmetic| cosmetic.shelf == shelf);
        assert!(on(Shelf::Flags).count() > 0 && on(Shelf::Arms).count() > 0);
        for cosmetic in on(Shelf::Flags) {
            let name = name(Lang::En, cosmetic.item);
            assert!(name.starts_with("Flag"), "{}: {name}", cosmetic.item.name);
        }
        for cosmetic in on(Shelf::Arms) {
            let name = name(Lang::En, cosmetic.item);
            assert!(!name.starts_with("Flag"), "{}: {name}", cosmetic.item.name);
        }
        // None of them left on Premium, and no camouflage on these shelves.
        for cosmetic in on(Shelf::Premium) {
            assert_eq!(DecalRow::of(cosmetic.item), None, "{}", cosmetic.item.name);
        }
        assert!(all(Page::Camouflages)
            .iter()
            .all(|cosmetic| !matches!(cosmetic.shelf, Shelf::Flags | Shelf::Arms)));
        // Skhid's pictures (not in the test data) by their row's name: Snufkin's, then the Flag
        // of Kosovo's.
        let decal = |file: &str| Item {
            dict_id: 1896,
            name: "decals_4_77".into(),
            category: 26,
            is_stack: false,
            is_premium: true,
            base_cost: 0,
            cfg_name: format!("gameplay/items/upgrades/decals/{file}.options"),
            like: None,
            start: Vec::new(),
            form_of: None,
            retired_for: None,
        };
        assert_eq!(premium(&decal("char_decal_art_77")), Shelf::NewPremium);
        assert_eq!(premium(&decal("char_decal_4_76")), Shelf::Flags);
    }

    #[test]
    fn the_ways_are_the_servers_own() {
        let dictionary = Dictionary::shared();
        for page in Page::ALL {
            for cosmetic in all(page) {
                let item = cosmetic.item;
                let params = item_params::item_params(item.dict_id).unwrap();
                let sold: Vec<Way> = shop_offers::price_list()
                    .iter()
                    .filter(|price| price.dict_id == item.dict_id)
                    .map(|price| Way::Sold {
                        seller: price.faction_id,
                        rank: price.level,
                        silver: price.cost,
                    })
                    .collect();
                for way in &sold {
                    assert!(cosmetic.ways.contains(way), "{}: {way:?}", item.name);
                }
                // A drop needs a drop weight, and a badge or shop camouflage has a seller.
                let dropped = cosmetic
                    .ways
                    .iter()
                    .any(|way| matches!(way, Way::Dropped(_)));
                assert_eq!(dropped, params.drop_weight > 0, "{}", item.name);
                if prices::is_badge(item, params) || prices::is_shop_camo(item, params) {
                    assert!(!sold.is_empty(), "{}", item.name);
                }
                if prices::is_not_sold(item) {
                    assert!(sold.is_empty(), "{}", item.name);
                }
                assert!(!cosmetic.ways.is_empty(), "{}", item.name);
            }
        }
        // The test data's: the stock drop camouflages and decals drop after a match and from a
        // drop card, never after a first one.
        let drop_decal = all(Page::Decals)
            .iter()
            .find(|cosmetic| cosmetic.item.name == "decals_3_4")
            .unwrap();
        assert_eq!(
            drop_decal.ways,
            [Way::Dropped(Table::Match), Way::Dropped(Table::DropCard)]
        );
        assert_eq!(drop_decal.shelf, Shelf::Drop);
        assert!(dictionary.item_named("decals_3_4").is_some());
    }

    #[test]
    fn badges_and_faction_camouflages_name_their_seller_and_rank() {
        // Scavengers veteran (decals_2_2): the Scavengers at rank 5 (shop.tsv).
        let veteran = all(Page::Decals)
            .iter()
            .find(|cosmetic| cosmetic.item.name == "decals_2_2")
            .unwrap();
        assert_eq!(veteran.shelf, Shelf::Badge);
        let [Way::Sold { seller, rank, .. }] = veteran.ways[..] else {
            panic!("{:?}", veteran.ways);
        };
        assert_eq!((seller, rank), (prices::faction::SCAVENGERS, 5));
        let line = ways(Lang::En, veteran);
        assert!(line.contains(&seller_name_en(seller, rank)), "{line}");

        let shop = all(Page::Camouflages)
            .iter()
            .filter(|cosmetic| cosmetic.shelf == Shelf::Faction)
            .collect::<Vec<_>>();
        assert!(!shop.is_empty());
        for cosmetic in shop {
            assert!(
                cosmetic
                    .ways
                    .iter()
                    .any(|way| matches!(way, Way::Sold { seller, .. } if *seller != 0)),
                "{}",
                cosmetic.item.name
            );
        }
    }

    fn seller_name_en(who: u8, rank: u8) -> String {
        escape(&seller(Lang::En, who, rank))
    }


    #[test]
    fn every_language_has_both_pages() {
        for page in Page::ALL {
            for lang in Lang::ALL {
                let body = body(lang, page);
                assert!(body.contains("class=cosmetic-grid"), "{lang:?}");
                assert!(body.contains(&format!("/wiki?lang={}", lang.code())));
                assert!(!body.contains('⟦'));
                let cards = body.matches("<li class=\"cosmetic").count()
                    + body.matches("<li class=cosmetic ").count();
                let icons = body.matches("<img src=\"/wiki/icons/").count();
                assert!(cards >= 1, "{page:?} {lang:?}");
                assert_eq!(icons, cards, "{page:?} {lang:?}: an icon a card");
                for (at, _) in body.match_indices("/wiki/icons/") {
                    let path = body[at..].split_once("?v=").unwrap().0;
                    assert!(icons::file(path).is_some(), "{path}");
                }
            }
        }
    }

    #[test]
    fn a_number_decal_is_given_to_its_account() {
        assert_eq!(given().get("decals_num_0042"), Some(&42));
        assert_eq!(given().get("decals_num_0004"), None, "the test account's");
        assert_eq!(given().get("decals_num_0590"), None, "System's");
        assert_eq!(given().len(), usize::from(Number::LAST) - 2);
    }

    #[test]
    fn an_icon_is_its_configs_cell() {
        // The drop decal decals_3_4: [3, 4] of the decal atlas.
        let decal = all(Page::Decals)
            .iter()
            .find(|cosmetic| cosmetic.item.name == "decals_3_4")
            .unwrap();
        assert_eq!(decal.look.cell(), Some(Cell { row: 3, column: 4 }));
        assert_eq!(decal.look.cell().unwrap().key(), "3_4");
    }

    /// The names of scripts/weapon-own-camo's camouflages: those that make an item (its
    /// `make_pack.py`), and those held.tsv holds.
    fn paint_table() -> (Vec<String>, Vec<String>) {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/weapon-own-camo/");
        let rows = |file: &str| -> Vec<Vec<String>> {
            std::fs::read_to_string(format!("{folder}{file}"))
                .unwrap()
                .lines()
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(|line| line.split('\t').map(str::to_owned).collect())
                .collect()
        };
        let held: Vec<String> = rows("held.tsv").into_iter().map(|row| row[0].clone()).collect();
        let (mut shipped, mut kept) = (Vec::new(), Vec::new());
        for row in rows("camouflages.tsv").into_iter().skip(1) {
            let list = if held.contains(&row[0]) { &mut kept } else { &mut shipped };
            list.push(row[1].clone());
        }
        (shipped, kept)
    }

    #[test]
    fn every_paint_that_ships_has_its_picture_and_a_held_one_none() {
        let (shipped, held) = paint_table();
        assert!(!shipped.is_empty());
        for name in &shipped {
            assert!(icons::url(IconSet::Paint, name).is_some(), "{name}: run render_paints.py");
        }
        for name in &held {
            assert!(icons::url(IconSet::Paint, name).is_none(), "{name} is held");
        }
    }

    /// Each armour piece's own camouflage of scripts/armour-own-camo has its picture (its copy's
    /// icon, which `make_pack.py` writes into paints/).
    #[test]
    fn every_armour_look_has_its_picture() {
        let table = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/armour-own-camo/camouflages.tsv");
        let names: Vec<String> = std::fs::read_to_string(table)
            .unwrap()
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .skip(1)
            .map(|line| line.split('\t').nth(1).unwrap().to_owned())
            .collect();
        assert_eq!(names.len(), 23);
        for name in &names {
            assert!(icons::url(IconSet::Paint, name).is_some(), "{name}: run armour-own-camo/make_pack.py");
        }
    }

    /// An armour piece's own camouflage is shelved apart from the weapons' paints, its card the
    /// piece's name under its picture.
    #[test]
    fn an_armour_look_is_shelved_apart() {
        let dictionary = Dictionary::shared();
        let vest = dictionary.item_named("edge_torso_5").unwrap();
        let look: &'static Item = Box::leak(Box::new(Item {
            dict_id: 3420,
            name: "camo_own_edge_torso_5_special".into(),
            category: 25,
            ..vest.clone()
        }));
        let cosmetic = Cosmetic {
            item: look,
            look: Look::Paint { host: vest },
            ways: vec![Way::Dropped(Table::Match)],
            shelf: Shelf::OwnArmour,
        };
        let card = card(Lang::En, Page::Camouflages, &cosmetic);
        let picture = icons::url(IconSet::Paint, &look.name).unwrap();
        assert!(card.contains(&format!("src=\"{}\"", escape(&picture))), "{card}");
        assert!(card.contains(&format!("<small><span>{}</span></small>", escape(&name(Lang::En, vest)))), "{card}");
        assert_eq!(shelf_title(Lang::Uk, Shelf::OwnArmour), "Вигляд екіпірування");
    }

    #[test]
    fn a_paint_card_is_its_weapon_in_the_paint() {
        let (shipped, _) = paint_table();
        let dictionary = Dictionary::shared();
        let weapon = dictionary.item_named("ak_74m").unwrap();
        let paint: &'static Item = Box::leak(Box::new(Item {
            dict_id: 3269,
            name: shipped[0].clone(),
            category: 25,
            ..weapon.clone()
        }));
        let cosmetic = Cosmetic {
            item: paint,
            look: Look::Paint { host: weapon },
            ways: vec![Way::Dropped(Table::Match)],
            shelf: Shelf::Own,
        };
        let card = card(Lang::En, Page::Camouflages, &cosmetic);
        let picture = icons::url(IconSet::Paint, &paint.name).unwrap();
        assert!(card.contains(&format!("src=\"{}\"", escape(&picture))), "{card}");
        assert!(card.contains("width=171 height=83"), "{card}");
        assert!(
            card.contains(&format!("<small><span>{}</span></small>", escape(&name(Lang::En, weapon)))),
            "{card}"
        );
        assert_eq!(
            shelf_line(Lang::En, Shelf::Own, &[&cosmetic]).as_deref(),
            Some("Found in drops, never one you already have.")
        );
    }
}
