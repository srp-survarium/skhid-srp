//! The wiki's supplies, `/wiki/supplies` on the 0.26g site: every item a kit's pockets take (the
//! dictionary's `slots_restrictions` of the pocket slots, the lobby's rule: medicines, boosters,
//! grenades, traps), grouped by what the game makes of it in a kit ([`ItemClass`]). Each with its
//! lobby card as the lobby draws it (its config's `ui_desc.props_list`, the rows its properties
//! make comparable) and its built-in bonuses, and how many kits of the players' active presets
//! hold it ([`Wearers`], as the equipment page counts), the most held first. Made from the
//! server's own game data, so a new item or a retune shows by itself.

use std::fmt::Write;
use std::sync::OnceLock;

use session::v026g::Wearers;
use survarium::v026g::dictionary::{Dictionary, Item};
use survarium::v026g::game_data;
use survarium::v026g::item_params::{self, ItemClass};
use survarium::v026g::loadouts::POCKET_SLOTS;
use survarium::v026g::ui_properties::{UiProperties, UiProperty};

use crate::{Lang, equipment, escape, modifiers};

/// The page's address.
pub(crate) const PATH: &str = "/wiki/supplies";

/// What a pocket item is, the page's groups in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Medicine,
    Booster,
    /// A grenade or a trap.
    Thrown,
    /// Any other class a pocket may take.
    Other,
}

impl Kind {
    fn of(class: ItemClass) -> Self {
        match class {
            ItemClass::Medkit { .. } => Self::Medicine,
            ItemClass::Booster => Self::Booster,
            ItemClass::GrenadeSet | ItemClass::TrapSet => Self::Thrown,
            _ => Self::Other,
        }
    }

    fn anchor(self) -> &'static str {
        match self {
            Self::Medicine => "medicine",
            Self::Booster => "boosters",
            Self::Thrown => "grenades",
            Self::Other => "other",
        }
    }

    fn title(self, lang: Lang) -> String {
        match self {
            Self::Medicine => lang.t("Medicine"),
            Self::Booster => lang.t("Boosters"),
            Self::Thrown => lang.t("Grenades and traps"),
            Self::Other => lang.t("Other"),
        }
    }
}

/// A stat row of a lobby card: its property and value.
pub(crate) struct CardLine {
    pub(crate) property: &'static UiProperty,
    pub(crate) value: f32,
}

/// A pocket item.
struct Supply {
    item: &'static Item,
    kind: Kind,
    level: u8,
    card: Card,
}

/// An item's lobby card's stat rows by what they say: its timing (activation and duration, a
/// grenade's fuse and throw speed, a trap's defuse time) on a line together, each effect on a line
/// of its own, the weight last (the card's `weightLast`).
#[derive(Default)]
struct Card {
    timing: Vec<CardLine>,
    effects: Vec<CardLine>,
    weight: Option<CardLine>,
}

impl Card {
    #[cfg(test)]
    fn len(&self) -> usize {
        self.timing.len() + self.effects.len() + usize::from(self.weight.is_some())
    }
}

/// The card's timing properties (`ui_properties` ids): activation (19), duration (18), fuse
/// (168), throw speed (169), defuse time (170).
const TIMING: [u32; 5] = [19, 18, 168, 169, 170];
/// The weight's property.
const WEIGHT: u32 = 15;

/// The stat rows of an item's lobby card (`ItemCompare`): each row of its config's
/// `ui_desc.props_list` whose property the card draws, its value a number (the item's own, before
/// its modifications), in the card's order: the config's, the weight last (`weightLast`).
pub(crate) fn card_lines(cfg_name: &str) -> Vec<CardLine> {
    let config = game_data::config(game_data::shared(), cfg_name)
        .expect("an item's config reads (item_params read every one at start)")
        .expect("an item of the dictionary has its config");
    let Some(rows) = config.get("ui_desc").and_then(|ui| ui.get("props_list")) else {
        return Vec::new();
    };
    let properties = UiProperties::shared();
    let mut lines: Vec<CardLine> = rows
        .children()
        .into_iter()
        .filter_map(|row| {
            let id = u32::try_from(row.i32_at("prop_id").ok()?).ok()?;
            let property = properties.get(id).filter(|property| property.comparable)?;
            property.name.as_ref()?;
            let value = row.get("prop_value")?;
            let value = match value.as_str() {
                Some(text) => text.trim().parse().ok()?,
                None => value.as_f32()?,
            };
            Some(CardLine { property, value })
        })
        .collect();
    lines.sort_by_key(|line| line.property.id == WEIGHT);
    lines
}

/// The stat rows of an item's lobby card ([`card_lines`]) in the parts of the [`Card`].
fn card(cfg_name: &str) -> Card {
    let mut card = Card::default();
    for line in card_lines(cfg_name) {
        if line.property.id == WEIGHT {
            card.weight = Some(line);
        } else if TIMING.contains(&line.property.id) {
            card.timing.push(line);
        } else {
            card.effects.push(line);
        }
    }
    card
}

/// Every item a pocket takes, in the dictionary's order, read once.
fn all() -> &'static [Supply] {
    static ALL: OnceLock<Vec<Supply>> = OnceLock::new();
    ALL.get_or_init(|| {
        let dictionary = Dictionary::shared();
        dictionary
            .items
            .iter()
            .filter(|item| {
                POCKET_SLOTS
                    .iter()
                    .any(|&slot| dictionary.fits(item.dict_id, slot))
            })
            .filter_map(|item| {
                let params = item_params::item_params(item.dict_id)?;
                Some(Supply {
                    item,
                    kind: Kind::of(params.class),
                    level: params.equipment_level().number(),
                    card: card(&item.cfg_name),
                })
            })
            .collect()
    })
}

/// A card line's value as the lobby prints it: the number and its unit.
pub(crate) fn value(lang: Lang, line: &CardLine) -> String {
    let number = modifiers::number(line.value);
    match line.property.postfix.as_deref() {
        Some(key) => modifiers::with_unit(&number, &modifiers::text(lang, key)),
        None => number,
    }
}

/// An item's row, in the equipment's rows' look: its picture with the kits that hold it, its name
/// and level over its built-in bonuses, beside them its card's stat lines, a line each.
fn row(lang: Lang, supply: &Supply, wearers: &Wearers) -> String {
    let dict_id = supply.item.dict_id;
    let pair = |line: &CardLine| {
        format!(
            "<dt>{}</dt><dd>{}</dd>",
            escape(&modifiers::property_name(lang, line.property)),
            escape(&value(lang, line))
        )
    };
    let card = &supply.card;
    let mut stats = String::new();
    if !card.timing.is_empty() {
        let timing: String = card.timing.iter().map(pair).collect();
        let _ = write!(stats, "<div class=together>{timing}</div>");
    }
    for line in &card.effects {
        let _ = write!(stats, "<div>{}</div>", pair(line));
    }
    if let Some(line) = &card.weight {
        let _ = write!(stats, "<div class=weight>{}</div>", pair(line));
    }
    let stats = if stats.is_empty() {
        stats
    } else {
        format!("<dl class=supply-stats>{stats}</dl>")
    };
    let bonuses: String = modifiers::comes_with(lang, dict_id)
        .into_iter()
        .map(|(glyph, name, strength)| {
            format!(
                "<li>{glyph}<span>{}</span> <b>{}</b></li>",
                escape(&name),
                escape(&strength)
            )
        })
        .collect();
    let bonuses = if bonuses.is_empty() {
        bonuses
    } else {
        format!("<ul class=gear-bonuses>{bonuses}</ul>")
    };
    let level = if supply.level > 0 {
        format!("<span>{} {}</span>", lang.t("level"), supply.level)
    } else {
        String::new()
    };
    format!(
        "<div class=\"weapon gear\" id=\"{}\"><div class=weapon-row>{}\
         <span class=weapon-title><strong>{}</strong>{level}{bonuses}</span>\
         {stats}</div></div>",
        escape(&supply.item.name),
        equipment::picture(lang, supply.item, wearers),
        escape(&modifiers::item_name(lang, dict_id)),
    )
}

/// The page's body in `lang`, with how many kits hold each item.
pub(crate) fn body(lang: Lang, wearers: &Wearers) -> String {
    let mut supplies: Vec<&Supply> = all().iter().collect();
    supplies.sort_by_key(|supply| {
        (
            supply.kind,
            std::cmp::Reverse(wearers.of(supply.item.dict_id)),
            supply.item.dict_id,
        )
    });
    let mut groups = String::new();
    for kind in [Kind::Medicine, Kind::Booster, Kind::Thrown, Kind::Other] {
        let rows: String = supplies
            .iter()
            .filter(|supply| supply.kind == kind)
            .map(|supply| row(lang, supply, wearers))
            .collect();
        if !rows.is_empty() {
            let _ = write!(
                groups,
                "<section class=\"modifiers supplies\" id={}><h2>{}</h2>{head}{rows}</section>",
                kind.anchor(),
                escape(&kind.title(lang)),
                head = equipment::catalogue_head("gear-head", &lang.t("Item"), &[]),
            );
        }
    }
    format!(
        "<p class=breadcrumb><a href=\"/wiki?lang={}\">{}</a> / {title}</p>\
         <div class=wiki-heading><div><h1>{title}</h1></div></div>{groups}",
        lang.code(),
        lang.t("Wiki"),
        title = lang.t("Supplies"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dict_id(name: &str) -> u16 {
        Dictionary::shared().item_named(name).unwrap().dict_id
    }

    #[test]
    fn every_pocket_item_is_in_its_group_with_its_card() {
        let names: Vec<&str> = all()
            .iter()
            .map(|supply| supply.item.name.as_str())
            .collect();
        for name in [
            "medkit",
            "bandages",
            "painkiller",
            "antitoxin",
            "regeneration_booster",
            "rgd-5",
            "base_trap",
        ] {
            assert!(names.contains(&name), "{name}: {names:?}");
        }
        // Ammo and weapons go elsewhere.
        assert!(
            !names
                .iter()
                .any(|name| name.starts_with("ammo_") || name.starts_with("wpn_"))
        );
        let page = body(Lang::En, &Wearers::default());
        let at = |text: &str| page.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(at("id=medicine>") < at("id=\"medkit\""));
        assert!(at("id=boosters>") < at("id=\"regeneration_booster\""));
        assert!(at("id=grenades>") < at("id=\"rgd-5\""));
        assert!(at("id=grenades>") < at("id=\"base_trap\""));
        // The card's rows as the config has them, with their units; a booster's built-in bonuses.
        assert!(
            page.contains("<div class=together><dt>Activation</dt><dd>2\u{a0}s</dd><dt>Duration</dt><dd>3\u{a0}s</dd></div>"),
            "{page}"
        );
        assert!(page.contains("<dt>Explosion radius</dt><dd>10\u{a0}m</dd>"));
        // The weight is the list's last line.
        assert!(page.contains("<div class=weight><dt>Weight</dt><dd>0.2\u{a0}kg</dd></div></dl>"));
        assert!(page.contains("<span>Regeneration</span> <b>+"));
        // A bonus whose property has no `mod_type` is a percentage, as the lobby shows it.
        assert!(
            page.contains("<span>Respawn time</span> <b>-20%</b>"),
            "{page}"
        );
        assert!(page.contains("<span>Sight sway</span> <b>-20%</b>"));
        assert!(!page.contains("id=other>"));
        // Every comparable row of every pocket item reads as a number.
        let properties = UiProperties::shared();
        for item in Dictionary::shared()
            .items
            .iter()
            .filter(|item| names.contains(&item.name.as_str()))
        {
            let config = game_data::config(game_data::shared(), &item.cfg_name)
                .unwrap()
                .unwrap();
            let rows = config
                .get("ui_desc")
                .and_then(|ui| ui.get("props_list"))
                .map_or(0, |rows| {
                    rows.children()
                        .iter()
                        .filter(|row| {
                            row.i32_at("prop_id")
                                .ok()
                                .and_then(|id| properties.get(u32::try_from(id).ok()?))
                                .is_some_and(|property| property.comparable)
                        })
                        .count()
                });
            let supply = all()
                .iter()
                .find(|supply| supply.item.dict_id == item.dict_id)
                .unwrap();
            assert_eq!(supply.card.len(), rows, "{}", item.name);
        }
    }

    #[test]
    fn the_most_held_come_first_in_each_group() {
        let medkit = dict_id("medkit");
        let bandages = dict_id("bandages");
        let page = |held: &[(u16, u32)]| body(Lang::En, &held.iter().copied().collect());
        let first = page(&[(medkit, 3), (bandages, 9)]);
        assert!(first.find("id=\"bandages\"") < first.find("id=\"medkit\""));
        assert!(first.contains("<span class=gear-wearers title=\"In players' kits\">9</span>"));
        let second = page(&[(medkit, 9), (bandages, 3)]);
        assert!(second.find("id=\"medkit\"") < second.find("id=\"bandages\""));
    }

    #[test]
    fn every_language_has_the_page() {
        for lang in Lang::ALL {
            let page = body(lang, &Wearers::default());
            assert!(page.contains("class=\"modifiers supplies\""), "{lang:?}");
            assert!(page.contains("<span class=gear-picture>"), "{lang:?}");
            assert!(!page.contains('⟦'));
        }
    }
}
