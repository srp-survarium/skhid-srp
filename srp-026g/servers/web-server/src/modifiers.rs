//! The wiki's modifiers, `/wiki/modifiers` on the 0.26g site: every kind of
//! modification an item can roll or comes with, its strengths and the items
//! that take it; and, for the item `?item=` names, what it can roll and what
//! it comes with. Made from the server's own game data
//! ([`survarium::v026g`]), the tables and the roll rule
//! ([`Modification::rolls`]) the lobby gives modifications by, so the page
//! says what drops, whatever a release changes. A gun players can come by
//! nowhere is on no page ([`in_game`]). The icons are the lobby's
//! ([`crate::icons`]).

use sha2::Digest as _;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use survarium::v026g::dictionary::{Dictionary, Item};
use survarium::v026g::item_params::{self, ItemParams};
use survarium::v026g::localization::{self, Language};
use survarium::v026g::modifications::{Modification, Modifications};
use survarium::v026g::roulette;
use survarium::v026g::ui_properties::{Change, UiProperties, UiProperty};

use crate::icons::{self, IconSet};
use crate::built::Script;
use crate::{Lang, escape, words};

/// The page's script: the weapons page's chooser and the page's own part,
/// built by `srp-026g/scripts/wiki/build.py`. Its words are the page's
/// `page-words` ([`Script::words`]).
static SCRIPT: Script = Script::new(include_bytes!("../wiki/modifiers.js"));
pub(crate) const SCRIPT_PATH: &str = "/wiki/modifiers.js";

/// The page's script, by [`SCRIPT_PATH`].
pub(crate) fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    (path == SCRIPT_PATH).then_some(("text/javascript; charset=utf-8", SCRIPT.source()))
}

/// The script's address with its version, so it can be kept for good.
fn script_url() -> &'static str {
    static URL: OnceLock<String> = OnceLock::new();
    URL.get_or_init(|| {
        let digest: String = sha2::Sha256::digest(SCRIPT.source())[..6]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("{SCRIPT_PATH}?v={digest}")
    })
}

/// The lobby's kinds of item that take modifications: its shop filters,
/// weapons first, then the kit slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    AssaultRifle,
    SubmachineGun,
    MachineGun,
    SniperRifle,
    Shotgun,
    Pistol,
    Helmet,
    Mask,
    Jacket,
    Back,
    Gloves,
    Pants,
    Boots,
}

impl Group {
    /// The group of an item of `category` (`items_dict`'s `item_category`).
    pub(crate) fn of(category: u8) -> Option<Self> {
        Some(match category {
            8 => Self::AssaultRifle,
            15 => Self::SubmachineGun,
            16 => Self::MachineGun,
            13 => Self::SniperRifle,
            14 => Self::Shotgun,
            17 => Self::Pistol,
            1 => Self::Helmet,
            2 => Self::Mask,
            3 => Self::Jacket,
            4 => Self::Back,
            6 => Self::Gloves,
            5 => Self::Pants,
            7 => Self::Boots,
            _ => return None,
        })
    }

    /// Its `item_category`, which names its icon.
    pub(crate) fn category(self) -> u8 {
        match self {
            Self::AssaultRifle => 8,
            Self::SubmachineGun => 15,
            Self::MachineGun => 16,
            Self::SniperRifle => 13,
            Self::Shotgun => 14,
            Self::Pistol => 17,
            Self::Helmet => 1,
            Self::Mask => 2,
            Self::Jacket => 3,
            Self::Back => 4,
            Self::Gloves => 6,
            Self::Pants => 5,
            Self::Boots => 7,
        }
    }

    pub(crate) fn is_weapon(self) -> bool {
        self <= Self::Pistol
    }

    /// The localization key of the lobby's name for it.
    pub(crate) fn name_key(self) -> &'static str {
        match self {
            Self::AssaultRifle => "st_filter_assault_rifle",
            Self::SubmachineGun => "st_filter_submachine_gun",
            Self::MachineGun => "st_filter_machine_gun",
            Self::SniperRifle => "st_filter_sniper_rifle",
            Self::Shotgun => "st_filter_shotgun",
            Self::Pistol => "st_filter_pistol",
            Self::Helmet => "st_filter_helmet",
            Self::Mask => "st_filter_mask",
            Self::Jacket => "st_filter_body_armor",
            Self::Back => "st_backpack",
            Self::Gloves => "st_filter_gloves",
            Self::Pants => "st_filter_pants",
            Self::Boots => "st_filter_boots",
        }
    }
}

/// The items of a group that take a kind, of all the group's.
struct Fit {
    group: Group,
    /// By level, then dictionary order.
    items: Vec<u16>,
    of: usize,
}

/// How an item gets a kind: by a roll (a drop, an upgrade, a reroll), or
/// only built into some items (`default_modifications`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Rolled,
    BuiltIn,
}

/// One kind of modification (`type_mask`): what the lobby prints for it,
/// at each strength, and the items that take it.
struct Kind {
    id: u8,
    property: &'static UiProperty,
    /// Its `ui_desc.icon`.
    icon: u32,
    /// The values the lobby prints, the commonest first.
    strengths: Vec<f32>,
    source: Source,
    fits: Vec<Fit>,
}

impl Kind {
    fn for_weapons(&self) -> bool {
        self.fits.iter().all(|fit| fit.group.is_weapon())
    }

    fn takes(&self, dict_id: u16) -> bool {
        self.fits.iter().any(|fit| fit.items.contains(&dict_id))
    }
}

/// An item that takes a kind, with its group: what the chooser offers.
struct Choice {
    group: Group,
    item: &'static Item,
    params: &'static ItemParams,
}

/// Whether the wiki shows `item`, whose config is `params`: a gun only when players can come by it
/// ([`roulette::obtainable`], the rule the modes deal by), anything else always.
fn shows(item: &Item, params: &ItemParams) -> bool {
    !Group::of(item.category).is_some_and(Group::is_weapon) || roulette::obtainable(item, params)
}

/// Whether the wiki shows the item `dict_id`: one of the dictionary that it [`shows`]. A gun's
/// other form (the RPD with its bipod) is that gun.
pub(crate) fn in_game(dict_id: u16) -> bool {
    let dictionary = Dictionary::shared();
    dictionary.item(dict_id).is_some_and(|item| {
        let item = item.form_of.and_then(|base| dictionary.item(base)).unwrap_or(item);
        item_params::item_params(item.dict_id).is_none_or(|params| shows(item, params))
    })
}

/// Every item of a group that the wiki [`shows`], by group, level and dictionary order: a gun's
/// other form (the RPD with its bipod) is that gun.
fn grouped() -> &'static [Choice] {
    static ITEMS: OnceLock<Vec<Choice>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let mut items: Vec<Choice> = Dictionary::shared()
            .items
            .iter()
            .filter_map(|item| {
                let group = Group::of(item.category)?;
                let params = item_params::item_params(item.dict_id)?;
                let form = group.is_weapon() && item.form_of.is_some();
                (!form && shows(item, params)).then_some(Choice { group, item, params })
            })
            .collect();
        items.sort_by_key(|choice| (choice.group, choice.params.equipment_level().number(), choice.item.dict_id));
        items
    })
}

/// Every kind an item takes, in the game's order.
fn kinds() -> &'static [Kind] {
    static KINDS: OnceLock<Vec<Kind>> = OnceLock::new();
    KINDS.get_or_init(|| {
        let properties = UiProperties::shared();
        let mut by_kind: BTreeMap<u8, Vec<&Modification>> = BTreeMap::new();
        for modification in &Modifications::shared().modifications {
            by_kind
                .entry(modification.kind)
                .or_default()
                .push(modification);
        }
        let mut group_size: BTreeMap<Group, usize> = BTreeMap::new();
        for choice in grouped() {
            *group_size.entry(choice.group).or_default() += 1;
        }
        by_kind
            .into_values()
            .filter_map(|mut rows| {
                let rolled: Vec<&Modification> =
                    rows.iter().copied().filter(|row| row.rolls()).collect();
                let source = if rolled.is_empty() {
                    Source::BuiltIn
                } else {
                    rows = rolled;
                    Source::Rolled
                };
                rows.sort_by(|a, b| {
                    b.drop_weight
                        .total_cmp(&a.drop_weight)
                        .then(a.id.cmp(&b.id))
                });
                let kind = rows[0].kind;
                let ids: Vec<u32> = rows.iter().map(|row| row.id).collect();
                let takes = |params: &ItemParams| match source {
                    // What a roll may give the item: the server's own candidates,
                    // which leave out a kind the item already comes with.
                    Source::Rolled => Modifications::shared()
                        .candidates(params.dict_id, &[])
                        .iter()
                        .any(|row| row.kind == kind),
                    Source::BuiltIn => params
                        .default_modifications
                        .iter()
                        .any(|id| ids.contains(id)),
                };
                let mut fits: Vec<Fit> = Vec::new();
                for choice in grouped() {
                    if !takes(choice.params) {
                        continue;
                    }
                    match fits.last_mut() {
                        Some(fit) if fit.group == choice.group => {
                            fit.items.push(choice.item.dict_id);
                        }
                        _ => fits.push(Fit {
                            group: choice.group,
                            items: vec![choice.item.dict_id],
                            of: group_size[&choice.group],
                        }),
                    }
                }
                if fits.is_empty() {
                    return None;
                }
                Some(Kind {
                    id: kind,
                    property: properties
                        .get(rows[0].shown.property)
                        .expect("srp checked every modification's property at start"),
                    icon: rows[0].shown.icon,
                    strengths: rows.iter().map(|row| row.shown.value).collect(),
                    source,
                    fits,
                })
            })
            .collect()
    })
}

/// The items the chooser offers: those that take a kind.
fn choices() -> impl Iterator<Item = &'static Choice> {
    grouped()
        .iter()
        .filter(|choice| kinds().iter().any(|kind| kind.takes(choice.item.dict_id)))
}

/// The item `query` (a request's text after `?`) names by `item=`, its
/// `items_dict` name, if the chooser offers it.
pub(crate) fn chosen(query: &str) -> Option<u16> {
    let name = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("item="))?;
    choices()
        .find(|choice| choice.item.name == name)
        .map(|choice| choice.item.dict_id)
}

pub(crate) fn language(lang: Lang) -> Language {
    lang.game()
}

/// The game's text of `key`, else the key.
pub(crate) fn text(lang: Lang, key: &str) -> String {
    localization::text(language(lang), key)
        .unwrap_or(key)
        .trim()
        .to_owned()
}

/// A number as the lobby would print it: at most two decimals, no trailing
/// zeros.
pub(crate) fn number(value: f32) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A value and its unit as one piece that never breaks across lines: a
/// percentage close up ("10%"), any other unit after a no-break space
/// ("0.2 kg"), with a word joiner after a slash in it ("1000 выстр./мин").
pub(crate) fn with_unit(value: &str, unit: &str) -> String {
    let unit = words::unit(unit);
    if unit.starts_with('%') {
        format!("{value}{unit}")
    } else {
        format!("{value}\u{a0}{unit}")
    }
}

/// One strength as the lobby prints it: a signed percentage for a change
/// that multiplies, a signed amount with its unit for one that adds.
pub(crate) fn strength(lang: Lang, property: &UiProperty, value: f32) -> String {
    // The lobby gets this same text key in its generated SetBonusLines.
    if let Some(rule) = &property.rule {
        return text(lang, &rule.value_text);
    }
    let sign = if value > 0.0 { "+" } else { "" };
    match property.change {
        Change::Multiplies => format!("{sign}{}%", number(value * 100.0)),
        Change::Adds => match &property.postfix {
            Some(unit) => with_unit(&format!("{sign}{}", number(value)), &text(lang, unit)),
            None => format!("{sign}{}", number(value)),
        },
    }
}

/// The name the lobby prints for `property`.
pub(crate) fn property_name(lang: Lang, property: &UiProperty) -> String {
    text(
        lang,
        property
            .name
            .as_deref()
            .expect("srp checked every modification's property names itself"),
    )
}

/// An item's name for the lists.
pub(crate) fn item_name(lang: Lang, dict_id: u16) -> String {
    let item = Dictionary::shared()
        .item(dict_id)
        .expect("an item of the dictionary");
    item_params::item_params(dict_id)
        .and_then(|params| params.name_key)
        .map_or_else(|| item.name.clone(), |key| text(lang, key))
}

/// A lobby glyph drawn in the text's colour (a CSS mask), or nothing if the
/// build made no icon for it.
pub(crate) fn glyph(set: IconSet, key: &str) -> String {
    icons::url(set, key).map_or_else(String::new, |url| {
        format!(
            "<span class=glyph style=\"--icon:url('{}')\" aria-hidden=true></span>",
            escape(&url)
        )
    })
}

/// An item's lobby picture, or nothing.
pub(crate) fn picture(dict_id: u16) -> String {
    let item = Dictionary::shared()
        .item(dict_id)
        .expect("an item of the dictionary");
    icons::url(IconSet::Item, &item.name).map_or_else(String::new, |url| {
        format!(
            "<img src=\"{}\" alt=\"\" width=86 height=42 loading=lazy>",
            escape(&url)
        )
    })
}

/// A group's icon with its name for the reader and as a tip; its name as
/// text if the build made no icon.
pub(crate) fn group_label(lang: Lang, group: Group) -> String {
    let name = escape(&text(lang, group.name_key()));
    match icons::url(IconSet::Group, &group.category().to_string()) {
        Some(_) => format!(
            "<span class=group title=\"{name}\">{}<span class=sr>{name}</span></span>",
            glyph(IconSet::Group, &group.category().to_string())
        ),
        None => format!("<span class=group>{name}</span>"),
    }
}

/// A kind's icon and name.
fn kind_title(lang: Lang, kind: &Kind) -> String {
    format!(
        "{}<span>{}</span>",
        glyph(IconSet::Modifier, &kind.icon.to_string()),
        escape(&property_name(lang, kind.property))
    )
}

fn strengths_html(lang: Lang, kind: &Kind) -> String {
    let strengths: Vec<String> = kind
        .strengths
        .iter()
        .map(|&value| format!("<li>{}</li>", escape(&strength(lang, kind.property, value))))
        .collect();
    format!("<ol class=strengths>{}</ol>", strengths.concat())
}

/// An item of a list: its picture and name, a link to its own modifiers.
fn item_link(lang: Lang, dict_id: u16) -> String {
    let item = Dictionary::shared()
        .item(dict_id)
        .expect("an item of the dictionary");
    format!(
        "<li><a href=\"?lang={}&amp;item={}#item\">{}<span>{}</span></a></li>",
        lang.code(),
        escape(&item.name),
        picture(dict_id),
        escape(&item_name(lang, dict_id))
    )
}

fn kind_html(lang: Lang, kind: &Kind) -> String {
    let fits: Vec<String> = kind
        .fits
        .iter()
        .map(|fit| {
            let group = group_label(lang, fit.group);
            if fit.items.len() == fit.of {
                format!("<li class=fit>{group}</li>")
            } else {
                let items: Vec<String> = fit
                    .items
                    .iter()
                    .map(|&dict_id| item_link(lang, dict_id))
                    .collect();
                format!(
                    "<li class=fit><details><summary>{group} <span class=count>{}</span></summary>\
                     <ul class=fit-items>{}</ul></details></li>",
                    lang.tf("{0} of {1}", &[("0", &fit.items.len()), ("1", &fit.of)]),
                    items.concat(),
                )
            }
        })
        .collect();
    format!(
        "<div class=modifier id=kind-{}><h3>{}</h3>{}<ul class=fits>{}</ul></div>",
        kind.id,
        kind_title(lang, kind),
        strengths_html(lang, kind),
        fits.concat(),
    )
}

/// The chooser and, for `item`, what it can roll and what it comes with.
fn item_html(lang: Lang, item: Option<u16>) -> String {
    let options: Vec<String> = choices()
        .map(|choice| {
            let dict_id = choice.item.dict_id;
            format!(
                "<div id=choice-{dict_id} data-key=\"{}\" data-class=\"{}\" data-level={} \
                 data-title=\"{}\" data-search-name=\"{}\">{}</div>",
                escape(&choice.item.name),
                escape(&text(lang, choice.group.name_key())),
                choice.params.equipment_level().number(),
                escape(&item_name(lang, dict_id)),
                escape(&choice.item.name),
                picture(dict_id),
            )
        })
        .collect();
    let select_options: Vec<String> = choices()
        .map(|choice| {
            let dict_id = choice.item.dict_id;
            format!(
                "<option value=choice-{dict_id}{}>{}</option>",
                if item == Some(dict_id) {
                    " selected"
                } else {
                    ""
                },
                escape(&item_name(lang, dict_id))
            )
        })
        .collect();
    let chooser = format!(
        "<div class=compare-field><label id=item-choice-label for=item-choice-btn>{}</label>\
         <div class=wpick id=item-choice-picker></div><select id=item-choice hidden>\
         <option value=\"\">{}</option>{}</select></div><div id=item-options hidden>{}</div>",
        lang.t("Item"),
        lang.t("Choose an item…"),
        select_options.concat(),
        options.concat(),
    );
    let Some(dict_id) = item else {
        return format!(
            "<section class=item-modifiers id=item><h2>{}</h2>{chooser}</section>",
            lang.t("By item")
        );
    };
    let params = item_params::item_params(dict_id).expect("an offered item has its parameters");
    format!(
        "<section class=item-modifiers id=item><h2>{}</h2>{chooser}\
         <div class=item-card><div class=item-head>{}<div><strong>{}</strong><span>{} · {}</span></div></div>{}</div></section>",
        lang.t("By item"),
        picture(dict_id),
        escape(&item_name(lang, dict_id)),
        group_label(
            lang,
            Group::of(
                Dictionary::shared()
                    .item(dict_id)
                    .expect("an item")
                    .category
            )
            .expect("an offered item has a group")
        ),
        lang.tf("level {0}", &[("0", &params.equipment_level().number())]),
        item_lists(lang, dict_id, ""),
    )
}

/// The kinds `dict_id` can roll (the server's candidates), in the game's
/// order.
/// Whether `dict_id` can roll the modification kind `kind` (not built in, its mask has it).
pub(crate) fn rolls_kind(dict_id: u16, kind: u8) -> bool {
    rolled_kinds(dict_id).any(|k| k.id == kind)
}

fn rolled_kinds(dict_id: u16) -> impl Iterator<Item = &'static Kind> {
    kinds()
        .iter()
        .filter(move |kind| kind.source == Source::Rolled && kind.takes(dict_id))
}

/// The names of the kinds `dict_id` can roll, as the lobby prints them: of any item, a gun the
/// wiki does not show too, since the item tables ([`crate::item_tables`]) list every one.
pub(crate) fn can_roll(lang: Lang, dict_id: u16) -> Vec<String> {
    let candidates = Modifications::shared().candidates(dict_id, &[]);
    kinds()
        .iter()
        .filter(|kind| candidates.iter().any(|row| row.kind == kind.id))
        .map(|kind| property_name(lang, kind.property))
        .collect()
}

/// The modifications `ids` (an item's built-in ones, a set's bonus), each
/// with the property the lobby prints for it.
pub(crate) fn shown(ids: &[u32]) -> Vec<(&'static Modification, &'static UiProperty)> {
    let properties = UiProperties::shared();
    ids.iter()
        .filter_map(|&id| Modifications::shared().modification(id))
        .filter_map(|modification| {
            Some((modification, properties.get(modification.shown.property)?))
        })
        .collect()
}

/// What `dict_id` comes with (its `default_modifications`): each one with
/// the property the lobby prints for it.
pub(crate) fn built_in(dict_id: u16) -> Vec<(&'static Modification, &'static UiProperty)> {
    item_params::item_params(dict_id).map_or_else(Vec::new, |params| shown(params.default_modifications))
}

/// What `dict_id` comes with, each its icon, name and strength
/// (Item slots, +2), in the game's order.
pub(crate) fn comes_with(lang: Lang, dict_id: u16) -> Vec<(String, String, String)> {
    lines(lang, &built_in(dict_id))
}

/// `shown` modifications, each its icon, name and strength, as a bonus line
/// prints them.
pub(crate) fn lines(lang: Lang, shown: &[(&Modification, &UiProperty)]) -> Vec<(String, String, String)> {
    shown
        .iter()
        .map(|&(modification, property)| line(lang, modification, property))
        .collect()
}

pub(crate) fn line(lang: Lang, modification: &Modification, property: &UiProperty) -> (String, String, String) {
    (
        glyph(IconSet::Modifier, &modification.shown.icon.to_string()),
        property_name(lang, property),
        strength(lang, property, modification.shown.value),
    )
}

/// What `dict_id` can roll, each kind linked to its row of this page
/// (`page` before the `#`: "" here, the page's address elsewhere): the
/// equipment's cards' list.
pub(crate) fn rolls_list(lang: Lang, dict_id: u16, page: &str) -> String {
    if item_params::item_params(dict_id).is_none() {
        return String::new();
    }
    let rolls: Vec<String> = rolled_kinds(dict_id)
        .map(|kind| {
            format!(
                "<li><a class=kind href=\"{page}#kind-{}\">{}</a>{}</li>",
                kind.id,
                kind_title(lang, kind),
                strengths_html(lang, kind)
            )
        })
        .collect();
    titled_list(lang.t("Can roll"), rolls)
}

fn titled_list(title: String, rows: Vec<String>) -> String {
    if rows.is_empty() {
        String::new()
    } else {
        format!(
            "<h3>{}</h3><ul class=item-kinds>{}</ul>",
            escape(&title),
            rows.concat()
        )
    }
}

/// What `dict_id` can roll and what it comes with: the "By item" view's
/// lists.
fn item_lists(lang: Lang, dict_id: u16, page: &str) -> String {
    if item_params::item_params(dict_id).is_none() {
        return String::new();
    }
    let built_in: Vec<String> = comes_with(lang, dict_id)
        .into_iter()
        .map(|(glyph, name, strength)| {
            format!(
                "<li><span class=kind>{glyph}<span>{}</span></span><ol class=strengths><li>{}</li></ol></li>",
                escape(&name),
                escape(&strength),
            )
        })
        .collect();
    format!(
        "{}{}",
        rolls_list(lang, dict_id, page),
        titled_list(lang.t("Comes with"), built_in),
    )
}

/// The page's body in `lang`, under the wiki's breadcrumb, with `item`'s
/// modifiers if one is chosen.
pub(crate) fn body(lang: Lang, item: Option<u16>) -> String {
    let code = lang.code();
    let section = |title: String, wanted: &dyn Fn(&Kind) -> bool| {
        let rows: Vec<String> = kinds()
            .iter()
            .filter(|kind| wanted(kind))
            .map(|kind| kind_html(lang, kind))
            .collect();
        format!(
            "<section class=modifiers><h2>{}</h2>{}</section>",
            escape(&title),
            rows.concat()
        )
    };
    format!(
        "<p class=breadcrumb><a href=\"/wiki?lang={code}\">{}</a> / {}</p>\
         <div class=wiki-heading><div><h1>{}</h1></div></div>\
         {}{}{}{}\
         <script type=application/json id=page-words>{}</script><script src=\"{}\"></script>",
        lang.t("Wiki"),
        lang.t("Modifiers"),
        lang.t("Modifiers"),
        item_html(lang, item),
        section(
            lang.t("Weapons"),
            &|kind| kind.source == Source::Rolled && kind.for_weapons(),
        ),
        section(
            lang.t("Equipment"),
            &|kind| kind.source == Source::Rolled && !kind.for_weapons(),
        ),
        section(
            lang.t("Built into some items"),
            &|kind| kind.source == Source::BuiltIn,
        ),
        SCRIPT.words(lang),
        script_url(),
    )
}

/// How the lobby colours a bonus line's value (`docs/notes/max-bonus.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tone {
    /// A loss: red.
    Loss,
    /// Green.
    Gain,
    /// The best the property gets: gold.
    Best,
}

impl Tone {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Loss => "loss",
            Self::Gain => "gain",
            Self::Best => "best",
        }
    }
}

/// Values the card prints that are one.
const SAME: f32 = 0.000_001;

/// What a piece holds (ammo bags, item slots, pocket capacity, the artefact
/// container): a size, gold only at the value that rolls.
const HOLDING: [u32; 4] = [20, 10, 117, 9];

/// By property, the values each kind that shows it rolls, weakest first, the
/// kinds in their order: the lobby's `RollKinds`, made by the same rule
/// (`survarium::v026g::modifications::lobby_rolls`): every kind of an item's
/// mask that has modifications a roll gives.
fn roll_kinds() -> &'static BTreeMap<u32, Vec<Vec<f32>>> {
    static KINDS: OnceLock<BTreeMap<u32, Vec<Vec<f32>>>> = OnceLock::new();
    KINDS.get_or_init(|| {
        let taken = survarium::v026g::modifications::all_item_mods()
            .iter()
            .fold(0_u64, |taken, item| taken | item.modifications);
        let mut by_property: BTreeMap<u32, Vec<Vec<f32>>> = BTreeMap::new();
        for kind in (0..64_u8).filter(|kind| taken & 1 << kind != 0) {
            let mut rows: Vec<&Modification> = Modifications::shared()
                .modifications
                .iter()
                .filter(|row| row.kind == kind && row.rolls())
                .collect();
            let Some(first) = rows.first() else {
                continue;
            };
            let property = first.shown.property;
            rows.sort_by(|a, b| b.drop_weight.total_cmp(&a.drop_weight).then(a.id.cmp(&b.id)));
            by_property
                .entry(property)
                .or_default()
                .push(rows.iter().map(|row| row.shown.value).collect());
        }
        by_property
    })
}

/// Where a bonus line of an item comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Its config's, which every copy has: no roll.
    BuiltIn,
    /// A modification it rolled.
    Rolled,
}

/// The tone of a bonus line of `property` at `value` on an item of `dict_id`:
/// the site's reading of the movie's `ModificationRolls.styleOn`, with gold
/// for rolls (the owner, 2026-12-07: a built-in line is no roll, so never the
/// best one) and a booster's bonuses (all built in: the most it gives; the
/// owner's of 2026-11-06). Red for a loss; gold for a rolled line at the
/// strongest value its property rolls (what a piece holds: only the value that
/// rolls), and, for a property that never rolls, at the most any modification
/// of the game gives it; green otherwise.
pub(crate) fn tone(dict_id: u16, origin: Origin, property: &UiProperty, value: f32) -> Tone {
    let gain = if property.more_is_better {
        value > 0.0
    } else {
        value < 0.0
    };
    let booster = || {
        item_params::item_params(dict_id)
            .is_some_and(|params| params.pocket_share == item_params::PocketShare::Whole)
    };
    match origin {
        _ if !gain => Tone::Loss,
        Origin::Rolled if is_best(property.id, value) => Tone::Best,
        Origin::BuiltIn if booster() => Tone::Best,
        Origin::BuiltIn | Origin::Rolled => Tone::Gain,
    }
}

/// `ModificationRolls.isBest`.
fn is_best(property: u32, value: f32) -> bool {
    // The values of the kind that has this one, else the first kind's.
    let rolls = roll_kinds().get(&property).and_then(|kinds| {
        kinds
            .iter()
            .find(|values| values.iter().any(|rolled| (rolled - value).abs() < SAME))
            .or(kinds.first())
    });
    let best = rolls.and_then(|values| values.last().copied());
    match best {
        Some(best) if HOLDING.contains(&property) => (value - best).abs() < SAME,
        Some(best) => value * best > 0.0 && value.abs() >= best.abs() - SAME,
        None if HOLDING.contains(&property) => false,
        None => is_most(property, value),
    }
}

/// `ModificationRolls.isMost`: no modification of the game gives the
/// property more of the same sign, and one gives it some.
fn is_most(property: u32, value: f32) -> bool {
    let given: Vec<f32> = Modifications::shared()
        .modifications
        .iter()
        .filter(|row| row.shown.property == property && row.shown.value * value > 0.0)
        .map(|row| row.shown.value)
        .collect();
    !given.is_empty() && given.iter().all(|given| given.abs() <= value.abs() + SAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strongest_roll_is_gold_and_a_weaker_one_green() {
        let ak = dict_id("ak_74m");
        let damage = kind_shown_as(1).property;
        let values = &roll_kinds()[&damage.id][0];
        let (weakest, strongest) = (values[0], *values.last().unwrap());
        assert!(weakest.abs() < strongest.abs());
        assert_eq!(tone(ak, Origin::Rolled, damage, strongest), Tone::Best);
        assert_eq!(tone(ak, Origin::Rolled, damage, weakest), Tone::Gain);
        assert_eq!(tone(ak, Origin::Rolled, damage, -strongest), Tone::Loss);
        // A built-in line is no roll: never gold.
        assert_eq!(tone(ak, Origin::BuiltIn, damage, strongest), Tone::Gain);
        assert_eq!(tone(ak, Origin::BuiltIn, damage, -strongest), Tone::Loss);
    }

    /// The kind the lobby prints as property `id`.
    fn kind_shown_as(id: u32) -> &'static Kind {
        kinds()
            .iter()
            .find(|kind| kind.property.id == id)
            .unwrap_or_else(|| panic!("property {id}"))
    }

    fn dict_id(name: &str) -> u16 {
        Dictionary::shared().item_named(name).unwrap().dict_id
    }

    #[test]
    fn a_kind_an_item_comes_with_is_not_one_it_can_roll() {
        let data = Modifications::shared();
        for choice in grouped() {
            let built_in: Vec<u8> = choice
                .params
                .default_modifications
                .iter()
                .filter_map(|&id| data.modification(id))
                .map(|modification| modification.kind)
                .collect();
            for kind in kinds().iter().filter(|kind| kind.source == Source::Rolled) {
                assert!(
                    !(kind.takes(choice.item.dict_id) && built_in.contains(&kind.id)),
                    "{} comes with kind {} and is listed as rolling it",
                    choice.item.name,
                    kind.id
                );
            }
        }
    }

    /// A gun that no shop sells is shown while matches drop it, and not once they do not; a gun
    /// the shop sells and a piece of armour are shown either way.
    #[test]
    fn a_gun_players_cannot_come_by_is_not_shown() {
        let shown = |name: &str, drop_weight: u32| {
            let item = Dictionary::shared().item_named(name).unwrap();
            shows(item, &ItemParams { drop_weight, ..*item_params::item_params(item.dict_id).unwrap() })
        };
        assert!(shown("socom16", 1) && !shown("socom16", 0));
        assert!(shown("ak_12", 0) && shown("ren_torso_6", 0));
    }

    /// The wiki's pages made from a release's data name none of the guns that data keeps from
    /// players, in any language, nor a round only those fire; the item tables still have the guns.
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's data of a release; run alone"]
    fn a_releases_hidden_guns_are_on_no_page() {
        survarium::v026g::game_data::init().unwrap();
        let dictionary = Dictionary::shared();
        // By the modes' own rule, not by what the pages ask.
        let guns = |obtainable: bool| {
            dictionary.items.iter().filter(move |item| {
                Group::of(item.category).is_some_and(Group::is_weapon)
                    && item.form_of.is_none()
                    && item_params::item_params(item.dict_id)
                        .is_some_and(|params| roulette::obtainable(item, params) == obtainable)
            })
        };
        let rounds = dictionary.items.iter().filter(|item| {
            let fires = |gun: &Item| dictionary.compatible(gun.dict_id, item.dict_id);
            item.name.starts_with("ammo_") && guns(false).any(fires) && !guns(true).any(fires)
        });
        let hidden: Vec<&Item> = guns(false).chain(rounds).collect();
        println!("{} guns to show; hidden: {:?}", guns(true).count(), hidden.iter().map(|item| &item.name).collect::<Vec<_>>());
        for lang in Lang::ALL {
            let pages = [body(lang, None), crate::formulas::body(lang, &[])];
            for item in &hidden {
                let (name, title) = (&item.name, escape(&item_name(lang, item.dict_id)));
                for page in &pages {
                    assert!(!page.contains(name.as_str()) && !page.contains(&title), "{name} ({title}) in {}", lang.code());
                }
                assert_eq!(chosen(&format!("item={name}")), None);
            }
        }
        let table = crate::item_tables::weapons().unwrap();
        assert!(guns(false).all(|gun| table.contains(&format!("\n{}\t", gun.name)) && !can_roll(Lang::En, gun.dict_id).is_empty()));
    }

    #[test]
    fn a_kind_some_items_of_a_group_take_lists_them() {
        // The rate of fire: automatic weapons only.
        let rate = kind_shown_as(4);
        let sniper = rate
            .fits
            .iter()
            .find(|fit| fit.group == Group::SniperRifle)
            .unwrap();
        assert!(sniper.items.len() < sniper.of);
        let page = kind_html(Lang::En, rate);
        assert!(page.contains(&format!("{} of {}", sniper.items.len(), sniper.of)));
        // Each listed item links to its own modifiers.
        let first = Dictionary::shared().item(sniper.items[0]).unwrap();
        assert!(page.contains(&format!("href=\"?lang=en&amp;item={}#item\"", first.name)));
    }

    #[test]
    fn what_never_rolls_is_built_in() {
        // Pocket and artefact slots come with some items only.
        assert!(
            kinds()
                .iter()
                .any(|kind| kind.source == Source::BuiltIn && !kind.for_weapons())
        );
        assert!(kinds().iter().all(|kind| !kind.fits.is_empty()));
    }

    #[test]
    fn the_strengths_print_as_the_lobby_does() {
        let weight_limit = kind_shown_as(106);
        let kg = text(Lang::En, weight_limit.property.postfix.as_deref().unwrap());
        assert_eq!(
            strength(Lang::En, weight_limit.property, 2.0),
            format!("+2\u{a0}{kg}")
        );
        let damage = kind_shown_as(1);
        assert_eq!(strength(Lang::En, damage.property, -0.15), "-15%");
        let rule = UiProperty {
            rule: Some(survarium::v026g::ui_properties::PropertyRule {
                value_text: "st_inv_damage".into(),
                formula: None,
            }),
            ..weight_limit.property.clone()
        };
        for lang in [Lang::En, Lang::Uk] {
            assert_eq!(strength(lang, &rule, 1.0), text(lang, "st_inv_damage"));
        }
    }

    #[test]
    fn an_item_is_chosen_by_its_dictionary_name_only() {
        let ak = dict_id("ak_74m");
        assert_eq!(chosen("lang=en&item=ak_74m"), Some(ak));
        assert_eq!(chosen("item=ak_74m"), Some(ak));
        assert_eq!(chosen("item=no_such_item"), None);
        assert_eq!(chosen("lang=uk"), None);
        // An item that takes nothing (ammunition) is not offered.
        let ammo = Dictionary::shared()
            .items
            .iter()
            .find(|item| item.name.starts_with("ammo_"))
            .unwrap();
        assert_eq!(chosen(&format!("item={}", ammo.name)), None);
    }

    #[test]
    fn a_chosen_weapon_lists_what_it_rolls() {
        let page = item_html(Lang::En, Some(dict_id("ak_74m")));
        assert!(page.contains("<div class=item-card>"));
        assert!(page.contains("Can roll"));
        // Damage rolls on it; chambering (bolt-action only) does not.
        assert!(page.contains(&format!("href=\"#kind-{}\"", kind_shown_as(1).id)));
        assert!(!page.contains(&format!("href=\"#kind-{}\"", kind_shown_as(119).id)));
        assert!(page.contains("<option value=choice-") && page.contains(" selected>"));
    }

    #[test]
    fn both_languages_have_the_chooser_and_the_three_sections() {
        for lang in [Lang::En, Lang::Uk] {
            let page = body(lang, None);
            assert_eq!(page.matches("<section class=modifiers>").count(), 3);
            assert!(page.contains("id=item-choice"));
            assert!(!page.contains("<div class=item-card>"));
            assert!(page.contains(&format!("href=\"/wiki?lang={}\"", lang.code())));
            assert!(page.contains(&format!("<script src=\"{}\"></script>", script_url())));
        }
    }
}
