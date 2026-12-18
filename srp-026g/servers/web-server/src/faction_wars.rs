//! The Faction Wars wiki shows the server's actual draws before players'
//! skills. Use the same six quick places as the player equipment page.
#![forbid(unsafe_code)]

use std::fmt::Write;

use survarium::v026g::armour_sets::ArmourSets;
use survarium::v026g::bot_skills;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::faction_wars::previews;
use survarium::v026g::loadouts::{KitLayout, POCKET_SLOTS};
use survarium::v026g::lobby::Upgrade;
use survarium::v026g::match_msgs::static_info::{MatchKit, MatchProfile};
use survarium::v026g::skills::slot_modifier;
use survarium::v026g::weapon_kit;

use crate::icons::{self, IconSet};
use crate::kits::{QuickPlace, quick_places};
use crate::{Lang, equipment, escape, modifiers, supplies, wiki};

pub(crate) const PATH: &str = "/wiki/faction-wars";

fn image(set: IconSet, key: &str, name: &str) -> String {
    icons::url(set, key).map_or_else(
        || format!("<span>{name}</span>"),
        |url| format!("<img src=\"{}\" alt=\"{name}\" loading=lazy decoding=async>", escape(&url)),
    )
}

fn item(lang: Lang, page: &str, id: u16, count: u16) -> String {
    let Some(item) = Dictionary::shared().item(id) else { return String::new() };
    let name = escape(&modifiers::item_name(lang, id));
    let icon = image(IconSet::Item, &item.name, &name);
    let qty = if count > 1 { format!("<b>×{count}</b>") } else { String::new() };
    format!("<a class=fw-item href=\"{page}?lang={}#{}\" title=\"{name}\">{icon}{qty}</a>",
        lang.code(), escape(&item.name))
}

fn set_name(lang: Lang, profile: &MatchProfile, kit: &MatchKit) -> String {
    let id = |slot: usize| kit.slots[slot].map(|(i, _)| profile.items[usize::from(i)].dict_id);
    let Some(body) = id(2) else { return String::new() };
    let sets = ArmourSets::shared();
    let name = sets.piece(body).map_or_else(
        || modifiers::item_name(lang, body),
        |(set, _)| modifiers::text(lang, set.name_key()),
    );
    escape(&name)
}

/// What the kit's armour pieces carry (the mode's bonuses, its pocket depth and containers), each
/// modification once with the number of pieces that carry it, as the item cards print them.
fn bonuses(lang: Lang, profile: &MatchProfile, kit: &MatchKit) -> String {
    let mut held: Vec<(u32, usize)> = Vec::new();
    for &(index, _) in kit.slots[..7].iter().flatten() {
        for &(id, _) in profile.items[usize::from(index)].modifications.iter().filter(|(_, defect)| !defect) {
            match held.iter_mut().find(|(each, _)| *each == id) {
                Some((_, pieces)) => *pieces += 1,
                None => held.push((id, 1)),
            }
        }
    }
    let lines: String = held.into_iter().flat_map(|(id, pieces)| {
        modifiers::lines(lang, &modifiers::shown(&[id])).into_iter().map(move |(glyph, name, strength)| {
            let times = if pieces > 1 { format!(" ×{pieces}") } else { String::new() };
            format!("<li>{glyph}<span>{}</span> <b>{}{times}</b></li>", escape(&name), escape(&strength))
        })
    }).collect();
    if lines.is_empty() { String::new() } else { format!("<ul class=gear-bonuses>{lines}</ul>") }
}

fn card(lang: Lang, profile: &MatchProfile, kit: &MatchKit, role: &str, out: &mut String) {
    let held = |slot: usize| kit.slots[slot].map(|(i, count)| (profile.items[usize::from(i)].dict_id, count));
    let layout = KitLayout::of_match_kit(kit, &profile.items);
    let containers = bot_skills::kit_modifier(
        &profile.items, &kit.slots, &kit.modifiers, slot_modifier::ARTEFACT_SLOTS,
    ).round().max(0.0) as usize;
    let pocket = |place: usize| held(usize::from(POCKET_SLOTS[place]));
    let places = quick_places(layout.pockets() as usize, containers, |place| pocket(place).is_some());
    let artifacts = places.iter().filter(|(_, place)| *place == QuickPlace::Container).count();
    let armor: String = (0..7).filter_map(held)
        .map(|(id, count)| item(lang, wiki::EQUIPMENT, id, count)).collect();
    let artifact = escape(&modifiers::text(lang, "st_inv_artefact_slots"));
    let slots = escape(&modifiers::text(lang, "st_inv_device_slots"));
    let mut quick = String::new();
    for (_, place) in &places {
        match place {
            QuickPlace::Pocket(Some(n)) => {
                if let Some((id, count)) = pocket(*n) {
                    quick.push_str(&item(lang, supplies::PATH, id, count));
                }
            }
            QuickPlace::Pocket(None) => quick.push_str("<span class=fw-empty></span>"),
            QuickPlace::Container => {
                let _ = write!(quick, "<span class=fw-art role=img aria-label=\"{artifact}\" title=\"{artifact}\"></span>");
            }
        }
    }
    let name = |id| escape(&modifiers::item_name(lang, id));
    let mut main = String::new();
    if let Some((index, _)) = kit.slots[7] {
        let gun = &profile.items[usize::from(index)];
        let _ = write!(main, "<div class=fw-main>{}<span>{}</span></div>",
            item(lang, wiki::WEAPONS, gun.dict_id, 1), name(gun.dict_id));
        let records = gun.upgrades.iter().map(|record| Upgrade {
            id: record.id, a: record.unknown_4, value: record.unknown_8, param: record.param,
        }).collect::<Vec<_>>();
        let modules = weapon_kit::unpack(&records).unwrap_or_default().into_iter()
            .filter_map(|record| u16::try_from(record.a).ok()).map(name).collect::<Vec<_>>();
        if !modules.is_empty() {
            let _ = write!(main, "<div class=fw-pack>{}</div>", modules.join(" · "));
        }
    }
    let mut details: Vec<String> = held(3).map(|(id, _)| name(id)).into_iter().collect();
    // The same colours on the helmet, vest and trousers are listed once.
    let mut markings = Vec::new();
    for &(index, _) in kit.slots[..7].iter().flatten() {
        for record in &profile.items[usize::from(index)].upgrades {
            if let Ok(id) = u16::try_from(record.unknown_4)
                && !markings.contains(&id)
            {
                markings.push(id);
                details.push(name(id));
            }
        }
    }
    let pack = details.join(" · ");
    let _ = write!(out,
        "<article class=fw-kit><h3><span>{role}</span>{}</h3><div class=fw-pack>{pack}</div>\
         <div class=fw-gear>{armor}</div>{}{main}<div class=fw-capacity>\
         <span>{slots} <b>{}</b></span><span>{artifact} <b>{artifacts}</b></span></div>\
         <div class=fw-pockets>{quick}</div></article>",
        set_name(lang, profile, kit), bonuses(lang, profile, kit), places.len() - artifacts);
}

pub(crate) fn body(lang: Lang, query: &str) -> String {
    let number = query.split('&').find_map(|field| field.strip_prefix("level=")?.parse::<u8>().ok());
    let level = EquipmentLevel::ALL.into_iter()
        .find(|l| Some(l.number()) == number).unwrap_or(EquipmentLevel::One);
    let code = lang.code();
    let title = lang.t("Faction Wars");
    let mut out = format!(
        "<p class=breadcrumb><a href=\"/wiki?lang={code}\">{}</a> / \
         <a href=\"/wiki/modes?lang={code}#faction-wars\">{}</a> / {title}</p>\
         <div class=wiki-heading><h1>{title}</h1></div><p class=wiki-intro>{}</p>\
         <nav class=fw-levels aria-label=\"{}\">",
        lang.t("Wiki"), lang.t("Modes"), lang.t("Both teams get two kits. These previews exclude personal skills."),
        lang.t("Equipment level"));
    for tier in EquipmentLevel::ALL {
        let active = if tier == level { " aria-current=page" } else { "" };
        let n = tier.number();
        let _ = write!(out, "<a href=\"{PATH}?lang={code}&amp;level={n}\"{active}>{} {n}</a>", lang.t("Level"));
    }
    out.push_str("</nav>");
    let mut draws: Vec<_> = previews(level).collect();
    for draw in &mut draws {
        draw.sort_by_key(|(id, _)| *id);
    }
    draws.sort_by_key(|[(left, _), (right, _)]| (*left, *right));
    if draws.is_empty() {
        let _ = write!(out, "<p class=wiki-note>{}</p>", lang.t("Not offered now"));
    }
    for (n, draw) in draws.iter().enumerate() {
        out.push_str(if n == 0 { "<details class=fw-draw open>" } else { "<details class=fw-draw>" });
        out.push_str("<summary>");
        for (faction, profile) in draw {
            let name = escape(&equipment::faction_name(lang, *faction));
            let emblem = image(IconSet::Faction, &faction.to_string(), "");
            let uniform = set_name(lang, profile, &profile.kits[0]);
            let _ = write!(out, "<span class=fw-team>{emblem}<span><strong>{name}</strong><small>{uniform}</small></span></span>");
        }
        out.push_str("</summary><div class=fw-compare>");
        for (faction, profile) in draw {
            let _ = write!(out, "<section class=fw-side aria-label=\"{}\">", escape(&equipment::faction_name(lang, *faction)));
            for (kit, label) in profile.kits.iter().zip([lang.t("Attack"), lang.t("Support")]) {
                card(lang, profile, kit, &label, &mut out);
            }
            out.push_str("</section>");
        }
        out.push_str("</div></details>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_tabs_show_both_kits_of_both_sides_and_real_pockets() {
        for level in EquipmentLevel::ALL {
            let draws = previews(level).count();
            let page = body(Lang::En, &format!("lang=en&level={}", level.number()));
            assert!(page.contains(&format!("level={}\" aria-current=page", level.number())));
            assert_eq!(page.matches("<details class=fw-draw").count(), draws);
            assert_eq!(page.matches("<article class=fw-kit>").count(), 4 * draws);
            if draws > 0 {
                assert!(page.contains("/wiki/icons/items/"));
                assert!(page.contains("/wiki/supplies?lang=en#medkit"));
                assert!(page.contains("<span>Attack</span>"));
                assert!(page.contains("<span>Support</span>"));
            }
        }
        assert_eq!(body(Lang::En, "level=4"), body(Lang::En, "level=1"));
    }

    #[test]
    #[ignore = "requires SRP_GAME_DATA with Faction Wars maps, run alone"]
    fn faction_wars_pages_on_the_mounted_data() {
        survarium::v026g::game_data::init().unwrap();
        for level in EquipmentLevel::ALL {
            let n = level.number();
            let count = previews(level).count();
            assert!(count > 0);
            for lang in Lang::ALL {
                let html = body(lang, &format!("level={n}"));
                assert_eq!(html.matches("class=fw-kit").count(), count * 4);
                for (id, profile) in previews(level).flatten() {
                    let uniform = set_name(lang, &profile, &profile.kits[0]);
                    assert!(html.contains(&format!("<small>{uniform}</small>")), "missing uniform for {id}");
                    for kit in &profile.kits {
                        let weapon = &profile.items[usize::from(kit.slots[7].unwrap().0)];
                        for record in &weapon.upgrades {
                            let module = u16::try_from(record.unknown_4).unwrap();
                            assert!(html.contains(&escape(&modifiers::item_name(lang, module))));
                        }
                    }
                }
                assert!(html.contains("class=fw-art"), "level {n} has no artifact slots");
                assert!(!html.contains("st_srp_"), "untranslated kit at level {n} in {}", lang.code());
                if let Some(dir) = std::env::var_os("SRP_WIKI_PREVIEW") {
                    let page = wiki::framed(lang, &lang.t("Faction Wars"), &lang.t("Skhid wiki"), "", &html);
                    let path = std::path::Path::new(&dir).join(format!("faction-wars-{}-{n}.html", lang.code()));
                    std::fs::write(path, page.body).unwrap();
                }
            }
        }
    }
}
