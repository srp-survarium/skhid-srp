//! The wiki: its index, and a weapons catalogue and the simulators (recoil and
//! spread) generated from the same released dataset and images as the damage
//! calculator. No separately maintained stats. On each weapon's picture, how
//! many kits hold it, as on the equipment's, and in its stats how far its shot is
//! heard, the lobby card's figure ([`weapons`]).
//! The modifiers ([`crate::modifiers`]) and the equipment
//! ([`crate::equipment`]) come from the server's game data.
//! The calculator ([`crate::damage`]) and the maps ([`crate::maps`]) are its
//! sections too, each a page of its own look; the skills ([`crate::skills`])
//! are built like them, from the released game, into a page of the wiki's.
//! The supplies ([`crate::supplies`]) come from the server's game data and the players' kits.
//! The quests ([`crate::quests`]) come from the server's game data and pay rules;
//! the modes ([`crate::modes`]) from its game data, its rules and the lobby's pools.
//! The formulas ([`crate::formulas`]) are the game's rules with the numbers of its game data.

use session::v026g::Wearers;
use survarium::v026g::dictionary::{Dictionary, Item};
use survarium::v026g::sounds::{self, Reach, ShotReach};

use crate::built::{Built, Script};
use crate::cosmetics::{self, Page};
use crate::icons::{self, IconSet};
use crate::{
    ContentType, Lang, Response, artefacts, damage, equipment, escape, faction_wars, formulas, maps, modes,
    modifiers, quests, skills, supplies,
};

pub(crate) const PATH: &str = "/wiki";
pub(crate) const WEAPONS: &str = "/wiki/weapons";
pub(crate) const SIMULATORS: &str = "/wiki/simulators";
pub(crate) const MODIFIERS: &str = "/wiki/modifiers";
pub(crate) const EQUIPMENT: &str = "/wiki/equipment";
static SCRIPT: Script = Script::new(include_bytes!("../wiki/weapons.js"));
static SIMULATORS_SCRIPT: Script = Script::new(include_bytes!("../wiki/simulators.js"));
/// The weapons and the simulators, built in every language's places (`crate::built`).
static WEAPONS_PAGE: Built = Built::new(
    include_str!("../wiki/weapons.html"),
    include_str!("../wiki/weapons.texts.json"),
    &SCRIPT,
);
static SIMULATORS_PAGE: Built = Built::new(
    include_str!("../wiki/simulators.html"),
    include_str!("../wiki/simulators.texts.json"),
    &SIMULATORS_SCRIPT,
);
const STYLE: &str = include_str!("../wiki/style.css");

/// Where a page that moved into the wiki is now, for its old address.
pub(crate) fn moved(path: &str) -> Option<&'static str> {
    match path {
        "/damage" => Some(damage::PATH),
        "/maps" => Some(maps::PATH),
        _ => None,
    }
}

/// A section's picture on the wiki's index: the game's own, as the section
/// shows it.
enum Picture {
    /// A picture (its address with its version), whole: an item's, a
    /// skill's, a mode's icon, the factions' emblems.
    Image(Option<String>),
    /// A picture and its copy at twice the size (their addresses with their
    /// versions), for the browser to pick by the screen's density.
    Dense(Option<(String, String)>),
    /// Lobby glyphs (their addresses), in the accent colour.
    Glyphs(Vec<Option<String>>),
    /// Small pictures in their own colours (their addresses), two a row at
    /// about their files' size, so none is drawn larger than it is: the
    /// modes' loading-screen icons (64 px files of 61x55 bitmaps).
    Icons(Vec<Option<String>>),
    /// A drawing of the section's own (an SVG), in the page's colours.
    Drawing(Option<&'static str>),
    /// Small pictures side by side at their own size (their addresses): a
    /// camouflage's or decal's lobby icons, too small for a tile alone.
    Row(Vec<Option<String>>),
}

impl Picture {
    /// The picture's markup; nothing for a file or drawing the build did not
    /// make (the tests require each).
    fn html(&self) -> String {
        match self {
            Self::Image(url) => url.as_deref().map_or_else(String::new, |url| {
                format!(
                    "<img src=\"{}\" alt=\"\" loading=lazy decoding=async>",
                    escape(url)
                )
            }),
            Self::Dense(urls) => urls.as_ref().map_or_else(String::new, |(url, double)| {
                format!(
                    "<img src=\"{}\" srcset=\"{} 1x, {} 2x\" alt=\"\" loading=lazy decoding=async>",
                    escape(url),
                    escape(url),
                    escape(double)
                )
            }),
            Self::Glyphs(urls) => {
                let glyphs: String = urls
                    .iter()
                    .flatten()
                    .map(|url| {
                        format!(
                            "<span class=glyph style=\"--icon:url('{}')\"></span>",
                            escape(url)
                        )
                    })
                    .collect();
                format!("<span class=wiki-glyphs aria-hidden=true>{glyphs}</span>")
            }
            Self::Icons(urls) => {
                let icons: String = urls
                    .iter()
                    .flatten()
                    .map(|url| {
                        format!(
                            "<img src=\"{}\" alt=\"\" loading=lazy decoding=async>",
                            escape(url)
                        )
                    })
                    .collect();
                format!("<span class=wiki-icons aria-hidden=true>{icons}</span>")
            }
            Self::Drawing(svg) => svg.unwrap_or_default().to_owned(),
            Self::Row(urls) => {
                let pictures: String = urls
                    .iter()
                    .flatten()
                    .map(|url| {
                        format!(
                            "<img src=\"{}\" alt=\"\" loading=lazy decoding=async>",
                            escape(url)
                        )
                    })
                    .collect();
                format!("<span class=wiki-row>{pictures}</span>")
            }
        }
    }
}

/// The recoil and spread simulators' picture, in their plots' look: a burst
/// climbing inside its spread.
const BURST: &str = "<svg class=burst viewBox=\"0 0 100 100\" aria-hidden=true>\
    <circle class=\"sim-spread\" cx=\"50\" cy=\"38\" r=\"32\"/>\
    <path class=\"sim-curve\" d=\"M50 90C50 76 46 70 50 60S60 46 54 36 42 22 52 12\"/>\
    <circle class=\"sim-shot\" cx=\"50\" cy=\"90\" r=\"3.5\"/>\
    <circle class=\"sim-shot\" cx=\"48\" cy=\"73\" r=\"3.5\"/>\
    <circle class=\"sim-shot\" cx=\"50\" cy=\"60\" r=\"3.5\"/>\
    <circle class=\"sim-shot\" cx=\"54\" cy=\"36\" r=\"3.5\"/>\
    <circle class=\"sim-shot\" cx=\"52\" cy=\"12\" r=\"3.5\"/></svg>";

/// A section's tile on the wiki's index: its picture with its name on it, its
/// one line under them, a link to its address.
fn section(lang: Lang, path: &str, name: &str, line: &str, picture: &Picture) -> String {
    format!(
        "<a class=wiki-link href=\"{path}?lang={}\"><div class=wiki-pic>{}<h2>{}</h2></div><p>{}</p></a>",
        lang.code(),
        picture.html(),
        escape(name),
        escape(line),
    )
}

/// The wiki's sections in their index's order: what you play with (skills,
/// weapons, equipment and its modifiers, the supplies in the pockets, the
/// camouflages and decals that dress them), then where and how (modes, maps,
/// the artefacts found there, quests), then the tools. Each with its address,
/// name, line and picture.
fn sections(lang: Lang) -> [(&'static str, String, String, Picture); 15] {
    let item = |name: &str| Picture::Image(icons::url(IconSet::Item, name));
    let tile = |name: &str| {
        Picture::Dense(
            icons::url(IconSet::Tile, name).zip(icons::url(IconSet::Tile, &format!("{name}@2x"))),
        )
    };
    [
        (
            skills::PATH,
            lang.t("Skills"),
            lang.t("Levels and the experience they take; every skill tree: thresholds, ranks and what each rank gives."),
            Picture::Image(crate::versioned("/skills/icons/101.webp")),
        ),
        (
            WEAPONS,
            lang.t("Weapons"),
            lang.t("Browse weapons, compare base stats and explore their damage and handling."),
            item("ak_74m"),
        ),
        (
            EQUIPMENT,
            lang.t("Equipment"),
            lang.t("Every armour piece: protection, weight, built-in bonuses and what it can roll."),
            item("scav_resp_1"),
        ),
        (
            MODIFIERS,
            lang.t("Modifiers"),
            lang.t("Every modifier, its strengths and the items that can get it."),
            Picture::Glyphs(
                ["0", "16", "11", "7", "20", "33"]
                    .map(|icon| icons::url(IconSet::Modifier, icon))
                    .to_vec(),
            ),
        ),
        (
            supplies::PATH,
            lang.t("Supplies"),
            lang.t("Every medicine, booster, grenade and trap: what it does and how many kits carry it."),
            item("medkit"),
        ),
        (
            cosmetics::CAMOUFLAGES,
            lang.t("Camouflages"),
            lang.t("Every camouflage: how to get it."),
            Picture::Row(
                ["camo_multicam", "flecktarn_01_camo", "camo_black_leather"]
                    .map(|name| cosmetics::icon_of(Page::Camouflages, name))
                    .to_vec(),
            ),
        ),
        (
            cosmetics::DECALS,
            lang.t("Decals"),
            lang.t("Every decal: how to get it."),
            Picture::Row(
                ["decals_3_1", "decals_1_7", "decals_2_6"]
                    .map(|name| cosmetics::icon_of(Page::Decals, name))
                    .to_vec(),
            ),
        ),
        (
            modes::PATH,
            lang.t("Modes"),
            lang.t("Every mode: its rules, numbers and maps."),
            // Protective device, Team Deathmatch, Research, Artifact Hunt.
            Picture::Icons(
                ["1", "3", "2", "4"]
                    .map(|icon| icons::url(IconSet::Mode, icon))
                    .to_vec(),
            ),
        ),
        (
            faction_wars::PATH,
            lang.t("Faction Wars"),
            lang.t("Compare faction kits, item slots and artifact containers at each level."),
            Picture::Icons(Dictionary::shared().factions.iter().map(|faction| {
                icons::url(IconSet::Faction, &faction.id.to_string())
            }).collect()),
        ),
        (
            maps::PATH,
            lang.t("Maps"),
            lang.t("Spawns, batteries, chargers, containers and artefacts on every map."),
            tile("maps"),
        ),
        (
            artefacts::PATH,
            lang.t("Artefacts"),
            lang.t("Every artefact: what it gives carried and fired, how copies stack, where it is found."),
            item("artefact_spring"),
        ),
        (
            quests::PATH,
            lang.t("Quests"),
            lang.t("Every faction quest: its goal at each reputation level and what it pays."),
            Picture::Image(icons::url(IconSet::Tile, "quests")),
        ),
        (
            formulas::PATH,
            lang.t("Formulas"),
            lang.t("How a match counts damage, armour, walls, slowdown, stamina and healing."),
            Picture::Drawing(Some(formulas::DRAWING)),
        ),
        (
            damage::PATH,
            lang.t("Damage calculator"),
            lang.t("Shots to kill a target in any armour, at any distance."),
            Picture::Drawing(damage::doll()),
        ),
        (
            SIMULATORS,
            lang.t("Simulators"),
            lang.t("Recoil and spread of any weapon: aim, stance, skills, gear and injuries."),
            Picture::Drawing(Some(BURST)),
        ),
    ]
}

pub(crate) fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    const JS: &str = "text/javascript; charset=utf-8";
    match path {
        "/wiki/weapons.js" => Some((JS, SCRIPT.source())),
        "/wiki/simulators.js" => Some((JS, SIMULATORS_SCRIPT.source())),
        _ => None,
    }
    .or_else(|| modifiers::file(path))
    .or_else(|| equipment::file(path))
    .or_else(|| formulas::file(path))
}

/// The items of a weapons page's row (its text after `id="`): its id is the weapon's config
/// (`wpn_ak_74m`), which a golden copy has of its own (`wpn_sr3m_premium`).
fn config_items<'a>(dictionary: &'a Dictionary, row: &str) -> impl Iterator<Item = &'a Item> {
    let config = format!(
        "gameplay/items/weapons/{}.options",
        &row[..row.find('"').expect("a weapon row's id")]
    );
    dictionary
        .items
        .iter()
        .filter(move |item| item.cfg_name == config)
}

/// The weapons page's body in `lang`: its table's header row, each weapon's picture with how many
/// kits of the players' active presets hold it (`wearers`, a golden copy on its own row) under it,
/// as the equipment's ([`equipment::in_kits`], [`equipment::catalogue_head`]), and before its spread
/// how far its shot is heard ([`shot_section`]).
pub(crate) fn weapons(lang: Lang, wearers: &Wearers) -> String {
    const ROW: &str = "<details class=\"weapon\" id=\"";
    const PICTURE: &str = "<summary>\n";
    const TITLE: &str = "\n<span class=\"weapon-title\">";
    const LIST: &str = "<div id=\"weapon-list\">";
    const SPREAD: &str = "<section data-section=\"spread\">";
    let page = WEAPONS_PAGE.page(lang);
    let dictionary = Dictionary::shared();
    let mut rows = page.split(ROW);
    let mut out = String::with_capacity(page.len() + page.len() / 64);
    // The table's header row over the list (the page's own words).
    let head = equipment::catalogue_head(
        "",
        &lang.t("Weapon"),
        &[
            lang.t("Damage"),
            lang.t("Fire rate"),
            lang.t("Magazine"),
            lang.t("Weight"),
        ],
    );
    out.push_str(
        &rows
            .next()
            .unwrap_or_default()
            .replacen(LIST, &(head + LIST), 1),
    );
    for row in rows {
        let kits = config_items(dictionary, row)
            .map(|item| wearers.of(item.dict_id))
            .sum();
        let start = row.find(PICTURE).expect("a weapon row's summary") + PICTURE.len();
        let end = start + row[start..].find(TITLE).expect("a weapon row's title");
        let spread = end + row[end..].find(SPREAD).expect("a weapon row's spread");
        let reach = config_items(dictionary, row).find_map(|item| sounds::shot_reach(item.dict_id));
        out.push_str(ROW);
        out.push_str(&row[..start]);
        out.push_str(&equipment::in_kits(lang, &row[start..end], kits));
        out.push_str(&row[end..spread]);
        out.push_str(&shot_section(lang, reach));
        out.push_str(&row[spread..]);
    }
    out
}

/// A weapon's stats section of how far the others hear its shot outdoors ([`sounds::shot_reach`]):
/// clearly (the lobby card's figure, above [`sounds::CLEAR`]) and at all (above the game's
/// [`sounds::CUT`]), each label with its level; a gun whose factory silencer a muzzle device
/// replaces says both figures in each row. Quieter is better, by the silenced figure where there
/// are two. A weapon the game data lacks has dashes, as the page's other missing values.
fn shot_section(lang: Lang, reach: Option<ShotReach>) -> String {
    let metres = |m: u16| modifiers::with_unit(&m.to_string(), &lang.tc("unit", "m"));
    let level = |gain: f32| format!("\u{2212}{}\u{a0}{}", (-20.0 * gain.log10()).round(), lang.tc("unit", "dB"));
    let row = |stat: &str, label: String, figure: fn(Reach) -> u16| {
        let (values, text) = match reach {
            None => (String::new(), "\u{2014}".to_owned()),
            Some(ShotReach { own, muzzle: None }) => (figure(own).to_string(), metres(figure(own))),
            Some(ShotReach { own, muzzle: Some(bare) }) => (
                figure(own).to_string(),
                lang.tf(
                    "{own}, with a muzzle device {bare}",
                    &[("own", &metres(figure(own))), ("bare", &metres(figure(bare)))],
                ),
            ),
        };
        format!(
            "<div data-stat=\"{stat}\" data-values=\"[{values}]\" data-direction=\"lower\"><dt>{}</dt><dd>{}</dd></div>\n",
            escape(&label),
            escape(&text)
        )
    };
    format!(
        "<section data-section=\"sound\"><h2>{}</h2>\n<dl>\n{}{}</dl></section>\n",
        escape(&lang.t("Sound")),
        row(
            "shot_clear",
            lang.tf("Shot clearly heard up to ({level})", &[("level", &level(sounds::CLEAR))]),
            |r| r.clear_m
        ),
        row(
            "shot_reach",
            lang.tf("Shot heard at all up to ({level})", &[("level", &level(sounds::CUT))]),
            |r| r.heard_m
        ),
    )
}

/// The wiki's page at `path` in `lang` under `header`; `query`: the
/// request's text after `?` (the modifiers page's chosen item);
/// `now`: what the skills page shows of the running server.
pub(crate) fn page(
    path: &str,
    query: &str,
    lang: Lang,
    header: &str,
    now: &skills::Now,
) -> Response {
    let (title, body) = if path == SIMULATORS {
        (lang.t("Simulators"), SIMULATORS_PAGE.page(lang))
    } else if path == skills::PATH {
        (lang.t("Skills"), skills::body(lang, now))
    } else if path == faction_wars::PATH {
        (lang.t("Faction Wars"), faction_wars::body(lang, query))
    } else if path == quests::PATH {
        (lang.t("Quests"), quests::body(lang))
    } else if path == formulas::PATH {
        (lang.t("Formulas"), formulas::body(lang, &[]))
    } else if path == artefacts::PATH {
        (lang.t("Artefacts"), artefacts::body(lang))
    } else if let Some(page) = Page::at(path) {
        (page.title(lang), cosmetics::body(lang, page))
    } else if path == MODIFIERS {
        (
            lang.t("Modifiers"),
            modifiers::body(lang, modifiers::chosen(query)),
        )
    } else {
        (
            lang.t("Wiki"),
            format!(
                "<div class=wiki-heading><h1>{}</h1></div><div class=wiki-sections>{}</div>",
                lang.t("Wiki"),
                sections(lang)
                    .iter()
                    .map(|(path, name, line, picture)| section(lang, path, name, line, picture))
                    .collect::<String>(),
            ),
        )
    };
    framed(lang, &title, &lang.t("Skhid wiki"), header, &body)
}

/// A page in the wiki's look: `body` under `header`, titled `title · site`.
pub(crate) fn framed(lang: Lang, title: &str, site: &str, header: &str, body: &str) -> Response {
    Response {
        status: "200 OK",
        content_type: ContentType::Html,
        body: format!(
            "<!doctype html><html lang=\"{}\"><meta charset=utf-8>\
             <meta name=viewport content=\"width=device-width,initial-scale=1\">\
             <title>{} · {}</title><style>{}{}{STYLE}</style>{header}\
             <main class=wiki>{body}</main></html>",
            lang.code(),
            escape(title),
            escape(site),
            damage::font_faces(),
            crate::STYLE,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_weapon_stats_and_comparison() {
        for lang in Lang::ALL {
            let body = weapons(lang, &Wearers::default());
            assert!(body.contains("id=\"wpn_ak_74m\""));
            assert!(body.contains("class=\"weapon-details\""));
            assert!(body.contains("id=\"compare-a\""));
            assert!(body.contains(&format!("href=\"/wiki/simulators?lang={}", lang.code())));
            assert!(!body.contains('⟦'), "{lang:?}: a place left");
        }
    }

    #[test]
    fn each_weapon_shows_how_many_kits_hold_it() {
        let dictionary = Dictionary::shared();
        let ak = dictionary.item_named("ak_74m").unwrap().dict_id;
        let body = weapons(Lang::En, &[(ak, 1234)].into_iter().collect());
        let rows = body.matches("<details class=\"weapon\" id=\"").count();
        assert_eq!(
            body.matches("<span class=gear-picture><img class=\"weapon-image\"")
                .count(),
            rows,
            "an icon a weapon, the count on it"
        );
        assert_eq!(
            body.matches("<span class=gear-wearers title=\"In players' kits\">")
                .count(),
            rows
        );
        let count = |name: &str| {
            let row = body.split(&format!("id=\"{name}\"")).nth(1).unwrap();
            let badge = row.split_once("In players' kits\">").unwrap().1;
            badge[..badge.find('<').unwrap()].to_owned()
        };
        assert_eq!(count("wpn_ak_74m"), "1,234");
        assert_eq!(count("wpn_sr3m"), "0");
        // A row is one item's, none counted twice (the tests' archive lacks Skhid's new items).
        let unlike: Vec<(&str, usize)> = body
            .split("<details class=\"weapon\" id=\"")
            .skip(1)
            .map(|row| {
                (
                    &row[..row.find('"').unwrap()],
                    config_items(dictionary, row).count(),
                )
            })
            .filter(|&(_, items)| items > 1)
            .collect();
        assert!(unlike.is_empty(), "{unlike:?}");
    }

    #[test]
    fn every_language_has_the_simulators_and_name_only_files_they_serve() {
        for lang in Lang::ALL {
            let page = page(SIMULATORS, "", lang, "site header", &skills::Now::default());
            assert!(page.body.contains(&format!("lang=\"{}\"", lang.code())));
            assert!(page.body.contains("id=\"compare-a\""));
            assert!(page.body.contains("class=\"sim-vertical\""));
            assert!(page.body.contains("data-setup="));
            assert!(!page.body.contains('⟦'), "{lang:?}: a place left");
            let script = page.body.split_once("/wiki/simulators.js?v=").unwrap().1;
            assert!(script.starts_with(|c: char| c.is_ascii_hexdigit()));
            assert!(file("/wiki/simulators.js").is_some_and(|(_, bytes)| !bytes.is_empty()));
            let icons: Vec<&str> = page
                .body
                .match_indices("/skills/icons/")
                .map(|(at, _)| page.body[at..].split_once("?v=").unwrap().0)
                .collect();
            assert!(!icons.is_empty(), "the spread skills' icons");
            for icon in icons {
                assert!(skills::file(icon).is_some(), "{icon}");
            }
        }
    }

    #[test]
    fn the_skills_page_names_only_files_it_serves() {
        for lang in Lang::ALL {
            let page = page(
                skills::PATH,
                "",
                lang,
                "site header",
                &skills::Now::default(),
            );
            assert!(page.body.contains("site header"));
            assert!(page.body.contains(&format!("lang=\"{}\"", lang.code())));
            assert!(page.body.contains("class=\"skill-branch\""));
            assert!(page.body.contains("data-skill=\"101\""));
            assert!(!page.body.contains('⟦'), "{lang:?}: a place left");
            let files: Vec<&str> = page
                .body
                .match_indices("/skills/")
                .filter(|&(at, _)| page.body[..at].ends_with(['"', '\'']))
                .map(|(at, _)| page.body[at..].split_once("?v=").unwrap().0)
                .collect();
            assert!(files.iter().any(|file| file.starts_with("/skills/icons/")));
            assert!(files.contains(&"/skills/skills.js"));
            assert!(
                files
                    .iter()
                    .any(|file| file.starts_with("/skills/icons/branch-"))
            );
            for file in files {
                let (content_type, bytes) = skills::file(file).unwrap_or_else(|| panic!("{file}"));
                let kind = if file.ends_with(".js") {
                    "text/javascript; charset=utf-8"
                } else {
                    "image/webp"
                };
                assert_eq!(content_type, kind, "{file}");
                assert!(!bytes.is_empty(), "{file}");
            }
        }
    }
}
