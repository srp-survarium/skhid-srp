//! The wiki's formulas, `/wiki/formulas` on the 0.26g site: how a match counts damage, armour,
//! walls, the slowdown from hits, stamina, modifications and medicine, as the client computes them
//! (`docs/notes/damage_model.md`, `pierce_line.md`, `stagger_and_legs.md`,
//! `stamina_and_modifiers.md`, `medicines.md`; the damage calculator's `engine.js`). The numbers
//! come from the server's game data: the body's pools and routes (`human_hit_params`), the
//! player's stamina and stagger (`default.player`), Spring's active, the drugs' protection and the
//! overdose; the rules around them are the exe's and its patches'.

use std::fmt::Write;

use binary_config_parser::tree::ConfigValue;
use survarium::v026g::artefacts::{self as artefact_data, Effects};
use survarium::v026g::damage::{self, BodyPart};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::item_params::PLAYER_PATH;
use survarium::v026g::localization;
use survarium::v026g::skills::SkillsTree;
use survarium::v026g::{damage::HUMAN_HIT_PARAMS, game_data};

use crate::modifiers::{self, number};
use crate::{Lang, artefacts, escape};

/// The page's address.
pub(crate) const PATH: &str = "/wiki/formulas";

/// The skills the formulas name (their names are the game's).
const METABOLISM: u16 = 311;
const FULL_RECOVERY: u16 = 334;
const UNFLINCHING: u16 = 323;
const POTENT_PAINKILLER: u16 = 301;
const FAST_BANDAGING: u16 = 302;
const MEDICAL_TRAINING: u16 = 312;

/// Exe patch 94's skill steps (`client-patches/rust/patches/src/medical_skills.rs`): Metabolism's
/// seconds off the delay, Unflinching's share off the slowdown, Potent Painkiller's points off the
/// pain coefficient, Fast Bandaging's share off the use time, each a rank.
const METABOLISM_S: f32 = 0.5;
const UNFLINCHING_STEP: f32 = 0.1;
const POTENT_PAINKILLER_STEP: f32 = 0.01;
const FAST_BANDAGING_STEP: f32 = 0.05;
/// A leg's and an arm's wound (`leg_damage`, `hand_damage`): seconds from the hit that empties
/// the pool (the damage model's affects, 0x32AB90).
const WOUND_S: f32 = 8.0;
/// The stamina's regeneration starts this long after its last spending (0x3297C6).
const STAMINA_PAUSE_S: f32 = 1.0;

/// The index tile's drawing: a bullet's damage over distance, flat, falling, flat.
pub(crate) const DRAWING: &str = "<svg class=burst viewBox=\"0 0 100 100\" aria-hidden=true>\
    <path class=\"sim-grid\" d=\"M10 90H92M10 12V90\"/>\
    <path class=\"sim-curve\" d=\"M10 26H38L70 66H92\"/>\
    <circle class=\"sim-shot\" cx=\"38\" cy=\"26\" r=\"3.5\"/>\
    <circle class=\"sim-shot\" cx=\"70\" cy=\"66\" r=\"3.5\"/></svg>";

/// The player's numbers of `default.player`.
struct Player {
    sprint: f32,
    regeneration: f32,
    jump: f32,
    low_until: f32,
    min_weight: f32,
    max_weight: f32,
    weight_speed: f32,
    weight_spend: f32,
    max_stagger: f32,
    stagger_s: f32,
}

impl Player {
    fn read() -> Self {
        let config =
            ConfigValue::parse(game_data::file(PLAYER_PATH)).expect("default.player reads");
        let player = config.req("player").expect("default.player's player");
        let stamina = player.req("stamina_params").expect("its stamina_params");
        let stagger = player.req("stagger_params").expect("its stagger_params");
        let f = |table: &ConfigValue, key: &str| {
            table
                .f32_at(key)
                .unwrap_or_else(|e| panic!("default.player {key}: {e}"))
        };
        Self {
            sprint: f(stamina, "sprint_spending_speed"),
            regeneration: f(stamina, "regeneration_speed"),
            jump: f(stamina, "amount_to_jump"),
            low_until: f(stamina, "stop_low_stamina_value"),
            min_weight: f(stamina, "min_carried_weight"),
            max_weight: f(stamina, "max_carried_weight"),
            weight_speed: f(stamina, "max_carried_weight_movement_speed_modifier"),
            weight_spend: f(stamina, "max_carried_weight_spending_speed_modifier"),
            max_stagger: f(stagger, "max_stagger"),
            stagger_s: f(stagger, "stagger_duration"),
        }
    }
}

/// One threshold of a pool (`hit_params[].thresholds`): its share of the pool, the movement
/// term it gives, and its affects.
struct Threshold {
    value: f32,
    movement: f32,
    affects: Vec<i32>,
}

/// The thresholds of the pool named `name`.
fn thresholds(name: &str) -> Vec<Threshold> {
    let config = ConfigValue::parse(game_data::file(HUMAN_HIT_PARAMS)).expect("the body reads");
    let parts = config.req("hit_params").expect("its hit_params");
    let Some(part) = parts
        .children()
        .into_iter()
        .find(|part| part.get("name").and_then(ConfigValue::as_str) == Some(name))
    else {
        return Vec::new();
    };
    part.get("thresholds")
        .map(ConfigValue::children)
        .unwrap_or_default()
        .into_iter()
        .map(|t| Threshold {
            value: t.get("value").and_then(ConfigValue::as_f32).unwrap_or(0.0),
            movement: t
                .get("movement_speed_modifier")
                .and_then(ConfigValue::as_f32)
                .unwrap_or(0.0),
            affects: t
                .get("affects")
                .map(|a| a.children().iter().filter_map(|v| v.as_i32()).collect())
                .unwrap_or_default(),
        })
        .collect()
}

/// A drug's protection (`data/damage_protection`): its pool, hit type, threshold and coefficient.
struct Protection {
    pool: String,
    hit_type: String,
    coefficient: f32,
}

/// The drug item `name` of the dictionary: its id, its protections and its config.
fn drug(name: &str) -> Option<(u16, Vec<Protection>, ConfigValue)> {
    let item = Dictionary::shared().item_named(name)?;
    let config = ConfigValue::parse(game_data::shared().file(&item.cfg_name)?).ok()?;
    let protections = config
        .get("data")
        .and_then(|data| data.get("damage_protection"))
        .map(ConfigValue::children)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            Some(Protection {
                pool: p.get("body_part")?.as_str()?.to_owned(),
                hit_type: p.get("hit_type")?.as_str()?.to_owned(),
                coefficient: p.get("hit_coeff")?.as_f32()?,
            })
        })
        .collect();
    Some((item.dict_id, protections, config))
}

/// A pool's name on the page; a pool of the body the page does not name stops it (the tests
/// read every pool).
fn pool_name(lang: Lang, pool: &str) -> String {
    match pool {
        "body" => lang.t("Body"),
        "head" => lang.t("Head"),
        "right_leg" | "left_leg" => lang.t("Legs"),
        "right_hand" | "left_hand" => lang.t("Arms"),
        "pain" => lang.t("Pain"),
        "infection" => lang.t("Infection"),
        other => panic!("a pool the formulas do not name: {other}"),
    }
}

/// A hit box's name on the page.
fn box_name(lang: Lang, part: &str) -> String {
    match part {
        "brain" => lang.t("Head"),
        "face" => lang.t("Face"),
        "front" => lang.t("Chest"),
        "back" => lang.t("Back"),
        "right_hip" | "left_hip" => lang.t("Thighs"),
        "right_foot" | "left_foot" => lang.t("Feet"),
        "right_arm" | "left_arm" => lang.t("Upper arms"),
        "right_forearm" | "left_forearm" => lang.t("Forearms"),
        other => panic!("a hit box the formulas do not name: {other}"),
    }
}

/// A hit type's name on the page.
fn hit_name(lang: Lang, hit_type: &str) -> String {
    match hit_type {
        "ranged" => lang.t("Bullets"),
        "toxic" => lang.t("Toxins"),
        "radiation" => lang.t("Radiation"),
        other => panic!("a hit type the formulas do not name: {other}"),
    }
}

/// A skill's name, the game's; "Skill <id>" for a tree without it (the tests' data has the
/// stock tree, without srp's medical skills).
fn skill(lang: Lang, id: u16) -> String {
    SkillsTree::shared()
        .skill(id)
        .and_then(|skill| localization::text(modifiers::language(lang), &skill.name))
        .map_or_else(
            || format!("{} {id}", lang.t("Skill")),
            |name| name.trim().to_owned(),
        )
}

/// Health as the page shows it (the game's 1.0 is 100).
fn hp(value: f32) -> String {
    number(value * 100.0)
}

fn percent(value: f32) -> String {
    format!("{}%", number(value * 100.0))
}

/// A signed share as a percentage, the minus a real one.
fn signed_percent(value: f32) -> String {
    let text = percent(value.abs());
    if value < 0.0 {
        format!("−{text}")
    } else {
        format!("+{text}")
    }
}

/// A formula's card: its heading, a drawing, its lines (markup) and its notes (text).
fn card(title: &str, drawing: &str, lines: &[String], notes: &[String]) -> String {
    let mut out = format!("<article class=formula><h3>{}</h3>{drawing}", escape(title));
    for line in lines {
        let _ = write!(out, "<p class=f>{line}</p>");
    }
    for note in notes {
        let _ = write!(out, "<small>{}</small>", escape(note));
    }
    out.push_str("</article>");
    out
}

/// A section of cards.
fn section(id: &str, title: &str, cards: &[String]) -> String {
    format!(
        "<section class=formulas id={id}><h2>{}</h2><div class=formula-grid>{}</div></section>",
        escape(title),
        cards.concat()
    )
}

/// A line of a formula: its text escaped, the symbols as they are.
fn f(text: &str) -> String {
    escape(text)
}

/// The falloff: flat to the full damage's distance, down to the minimum's, flat after.
fn falloff_drawing() -> String {
    "<svg viewBox=\"0 0 240 100\" aria-hidden=true>\
     <path class=sim-grid d=\"M34 84H232M34 8V84M80 20V84M170 66V84\"/>\
     <path class=sim-curve d=\"M34 20H80L170 66H232\"/>\
     <text x=\"30\" y=\"23\" text-anchor=end>Dmax</text>\
     <text x=\"30\" y=\"69\" text-anchor=end>Dmin</text>\
     <text x=\"80\" y=\"96\" text-anchor=middle>vmax</text>\
     <text x=\"170\" y=\"96\" text-anchor=middle>vmin</text></svg>"
        .to_owned()
}

/// What a wall keeps (`damage::wall_share`) by the bullet's penetration over the wall's armour.
fn wall_drawing() -> String {
    let (x0, x1, y0, y1) = (34.0, 232.0, 84.0, 10.0);
    let x = |ratio: f32| x0 + (ratio - 1.0) / 3.0 * (x1 - x0);
    let y = |k: f32| y0 + k * (y1 - y0);
    let mut path = String::new();
    for step in 0..=60 {
        let ratio = 1.0 + step as f32 * 0.05;
        let k = damage::wall_share(ratio, 1.0);
        let _ = write!(
            path,
            "{}{:.1} {:.1}",
            if step == 0 { "M" } else { "L" },
            x(ratio),
            y(k)
        );
    }
    let mut out = format!(
        "<svg viewBox=\"0 0 240 100\" aria-hidden=true>\
         <path class=sim-grid d=\"M{x0} {y0}H{x1}M{x0} {y0}V{y1}M{x0} {mid:.1}H{x1}M{x0} {y1}H{x1}\"/>\
         <path class=sim-curve d=\"{path}\"/>\
         <text x=\"30\" y=\"{t1:.1}\" text-anchor=end>1</text>\
         <text x=\"30\" y=\"{tm:.1}\" text-anchor=end>0.5</text>\
         <text x=\"30\" y=\"{t0:.1}\" text-anchor=end>0</text>",
        mid = y(0.5),
        t1 = y(1.0) + 3.0,
        tm = y(0.5) + 3.0,
        t0 = y(0.0) + 3.0,
    );
    for ratio in [1, 2, 3, 4] {
        let _ = write!(
            out,
            "<text x=\"{:.1}\" y=\"96\" text-anchor=middle>{ratio}</text>",
            x(ratio as f32)
        );
    }
    let _ = write!(
        out,
        "<text x=\"{x1}\" y=\"{:.1}\" text-anchor=end>P / A</text></svg>",
        y0 - 4.0
    );
    out
}

/// The slowdown over time: three hits a little apart, each counted for `window` seconds, the sum
/// held at `cap`.
fn slow_drawing(cap: f32, window: f32) -> String {
    let hits = [0.0, 0.3 * window, 0.6 * window];
    let each = 0.4 * cap;
    let end = 0.6 * window + window + 0.3;
    let (x0, x1, y0, y1) = (34.0, 232.0, 84.0, 14.0);
    let x = |t: f32| x0 + t / end * (x1 - x0);
    let y = |s: f32| y0 + s / cap * (y1 - y0);
    let at = |t: f32| {
        let sum: f32 = hits
            .iter()
            .filter(|&&h| h <= t && t < h + window)
            .map(|_| each)
            .sum();
        sum.min(cap)
    };
    let mut times: Vec<f32> = hits.iter().flat_map(|&h| [h, h + window]).collect();
    times.push(end);
    times.sort_by(f32::total_cmp);
    let mut path = format!("M{x0} {y0}");
    let mut last = 0.0;
    for &t in &times {
        let _ = write!(path, "H{:.1}", x(t));
        let now = at(t);
        if now != last {
            let _ = write!(path, "V{:.1}", y(now));
            last = now;
        }
    }
    let mut out = format!(
        "<svg viewBox=\"0 0 240 100\" aria-hidden=true>\
         <path class=sim-grid d=\"M{x0} {y0}H{x1}M{x0} {y0}V{y1}\"/>\
         <path class=sim-cursor d=\"M{x0} {y1}H{x1}\"/>\
         <path class=sim-curve d=\"{path}\"/>\
         <text x=\"30\" y=\"{:.1}\" text-anchor=end>{}</text>\
         <text x=\"30\" y=\"{:.1}\" text-anchor=end>0</text>",
        y1 + 3.0,
        number(cap),
        y0 + 3.0,
    );
    for &h in &hits {
        let _ = write!(
            out,
            "<circle class=sim-shot cx=\"{:.1}\" cy=\"{y0}\" r=\"3.5\"/>",
            x(h)
        );
    }
    let _ = write!(
        out,
        "<path class=sim-grid d=\"M{a:.1} 90H{b:.1}M{a:.1} 87V93M{b:.1} 87V93\"/>\
         <text x=\"{c:.1}\" y=\"99\" text-anchor=middle>{} s</text></svg>",
        number(window),
        a = x(hits[2]),
        b = x(hits[2] + window),
        c = x(hits[2] + window / 2.0),
    );
    out
}

/// The hit boxes' routes: rows of (boxes, pool and its share, pain's share), boxes with the same
/// routes on one row.
fn routes(lang: Lang) -> String {
    let body = damage::human();
    let mut rows: Vec<(Vec<String>, String, String)> = Vec::new();
    for part in body
        .parts
        .iter()
        .filter(|part| part.hit_box && !part.feeds.is_empty())
    {
        let pool: Vec<String> = part
            .feeds
            .iter()
            .filter(|(pool, _)| pool != "pain")
            .map(|(pool, k)| format!("{} ×{}", pool_name(lang, pool), number(*k)))
            .collect();
        let pain = part
            .feeds
            .iter()
            .find(|(pool, _)| pool == "pain")
            .map_or_else(|| "—".to_owned(), |(_, k)| format!("×{}", number(*k)));
        let (pool, name) = (pool.join(", "), box_name(lang, &part.name));
        match rows.iter_mut().find(|row| row.1 == pool && row.2 == pain) {
            Some(row) if !row.0.contains(&name) => row.0.push(name),
            Some(_) => {}
            None => rows.push((vec![name], pool, pain)),
        }
    }
    let mut out = format!(
        "<div class=table-scroll><table class=protection><thead><tr><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        escape(&lang.t("Hit box")),
        escape(&lang.t("Pool")),
        escape(&lang.t("Pain")),
    );
    for (names, pool, pain) in rows {
        let _ = write!(
            out,
            "<tr><th>{}</th><td>{}</td><td>{}</td></tr>",
            escape(&names.join(" · ")),
            escape(&pool),
            escape(&pain)
        );
    }
    out.push_str("</tbody></table></div>");
    out
}

/// The pools (a part with health), legs and arms once: health, regeneration a second, the
/// health it stops at, and the seconds after a hit it starts.
fn pools(lang: Lang) -> (String, Vec<&'static BodyPart>) {
    let body = damage::human();
    let mut shown: Vec<(String, &BodyPart)> = Vec::new();
    for part in body
        .parts
        .iter()
        .filter(|part| !part.hit_box && part.health > 0.0)
    {
        let name = pool_name(lang, &part.name);
        if !shown.iter().any(|(shown, _)| *shown == name) {
            shown.push((name, part));
        }
    }
    let s = lang.tc("unit", "s");
    let mut out = format!(
        "<div class=table-scroll><table class=protection><thead><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>",
        escape(&lang.t("Pool")),
        escape(&lang.tc("unit", "HP")),
        escape(&lang.tc("unit", "HP/s")),
        escape(&lang.t("Up to")),
        escape(&lang.t("After")),
    );
    for (name, part) in &shown {
        let regenerates = part.regeneration_speed > 0.0;
        let dash = || "—".to_owned();
        let _ = write!(
            out,
            "<tr><th>{}{}</th><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(name),
            if part.lethal { " †" } else { "" },
            hp(part.health),
            if regenerates {
                format!("+{}", hp(part.regeneration_speed))
            } else {
                dash()
            },
            if regenerates {
                hp(part.health * part.regeneration_threshold)
            } else {
                dash()
            },
            if regenerates {
                escape(&modifiers::with_unit(
                    &number(part.regeneration_timeout),
                    &s,
                ))
            } else {
                dash()
            },
        );
    }
    out.push_str("</tbody></table></div>");
    (out, shown.into_iter().map(|(_, part)| part).collect())
}

/// What the pools' thresholds do, a line each: the lethal pools at 0, a leg's speed and wound,
/// an arm's wound. Concussion, poisoning and pain's steps gate nothing (`damage_model.md`).
fn wounds(lang: Lang, shown: &[&BodyPart]) -> Vec<String> {
    let s = lang.tc("unit", "s");
    let lethal: Vec<String> = shown
        .iter()
        .filter(|part| part.lethal)
        .map(|part| pool_name(lang, &part.name))
        .collect();
    let mut lines = vec![lang.tf("{0} at 0: death", &[("0", &lethal.join(", "))])];
    for part in shown {
        let name = pool_name(lang, &part.name);
        for threshold in thresholds(&part.name) {
            let at_zero = threshold.value == 0.0;
            if threshold.affects.contains(&4) {
                lines.push(lang.tf(
                    "{0} at 0: speed {1}; no sprint, no jump for {2}",
                    &[
                        ("0", &name),
                        ("1", &signed_percent(threshold.movement)),
                        ("2", &modifiers::with_unit(&number(WOUND_S), &s)),
                    ],
                ));
            } else if threshold.affects.contains(&3) {
                lines.push(lang.tf(
                    "{0} at 0: wider spread; both: no aim, no grenades, no two-handed weapons",
                    &[("0", &name)],
                ));
            } else if threshold.movement != 0.0 && !at_zero {
                lines.push(lang.tf(
                    "{0} under {1}: speed {2}",
                    &[
                        ("0", &name),
                        ("1", &hp(part.health * threshold.value)),
                        ("2", &signed_percent(threshold.movement)),
                    ],
                ));
            }
        }
    }
    lines.iter().map(|line| escape(line)).collect()
}

/// The page's body in `lang`.
pub(crate) fn body(lang: Lang) -> String {
    let code = lang.code();
    let player = Player::read();
    let s = lang.tc("unit", "s");
    let secs = |value: f32| modifiers::with_unit(&number(value), &s);

    // Walls: a damage card.
    let wall_card = card(
        &lang.t("Walls"),
        &wall_drawing(),
        &[
            f("A′ = A / (1 + w)"),
            f("q = A′ / P"),
            f("k = 1 − q³ · (2 − q)"),
            f("D, P, v × k"),
        ],
        &[
            lang.t("A: the wall's armour; w: the weapon's wall penetration"),
            lang.t("q ≥ 1: the bullet stops"),
        ],
    );

    // Damage.
    let damage_cards = [
        card(
            &lang.t("Distance"),
            &falloff_drawing(),
            &[
                f("Dmax = W · k"),
                f("Dmin = Dmax · m · kₘ"),
                f("u = clamp((v − vmin) / (vmax − vmin), 0, 1)"),
                f("D = Dmin + (Dmax − Dmin) · u"),
            ],
            &[
                lang.t("W: weapon damage; m: its minimum damage; k, kₘ: the round's"),
                lang.t("v: bullet speed; vmax, vmin: at the full and the minimum damage distance"),
            ],
        ),
        card(
            &lang.t("Penetration"),
            "",
            &[f("P = Q · kₚ")],
            &[lang.t("Q: weapon penetration; kₚ: the round's. The same at any distance")],
        ),
        card(
            &lang.t("Armour"),
            "",
            &[f("D′ = D · (1 − clamp(A − P, 0, 1))")],
            &[lang.t("A: the armour of every worn item on the hit box, summed")],
        ),
        wall_card,
        card(
            &lang.t("Pools"),
            &routes(lang),
            &[f("pool −= D′ · c")],
            &[lang.t("A bullet counts once a pool: its largest share")],
        ),
    ];

    // Health.
    let (pool_table, shown) = pools(lang);
    let health_cards = [
        card(
            &lang.t("Pools"),
            &pool_table,
            &[],
            &[lang.t("†: lethal at 0")],
        ),
        card(&lang.t("Wounds"), "", &wounds(lang, &shown), &[]),
        card(
            &lang.t("Regeneration"),
            "",
            &[
                f(&format!("T = T₀ − {} · M − t", secs(METABOLISM_S))),
                f(&format!("+r · max(0, 1 + S) /{s}")),
            ],
            &[
                lang.tf(
                    "M: {0} rank; t: delay bonuses; S: regeneration bonuses",
                    &[("0", &skill(lang, METABOLISM))],
                ),
                lang.tf("{0}: up to full", &[("0", &skill(lang, FULL_RECOVERY))]),
            ],
        ),
    ];

    // Movement: the slowdown from hits, what stops a sprint, the weight.
    let spring = artefact_data::all().iter().find_map(|a| match &a.effects {
        Effects::Spring { active, .. } => Some((a, active.stopping_power?.0)),
        _ => None,
    });
    let mut slow_notes = vec![
        lang.tf(
            "p: weapon stopping power; kₚ: the round's; Σ: hits that hurt, of the last {0}",
            &[("0", &secs(player.stagger_s))],
        ),
        lang.tf(
            "U: {0} rank, with a painkiller",
            &[("0", &skill(lang, UNFLINCHING))],
        ),
    ];
    if let Some((artefact, k)) = spring {
        slow_notes.push(lang.tf(
            "{0} active: × {1}",
            &[
                ("0", &artefacts::name(lang, artefact)),
                ("1", &number((1.0 + k).max(0.0))),
            ],
        ));
    }
    let sprint = |head: &str, value: &str, note: &str| {
        format!(
            "<div><span>{}</span><b>{}</b><small>{}</small></div>",
            escape(head),
            escape(value),
            escape(note)
        )
    };
    let no_sprint = format!(
        "<div class=formula-trio>{}{}{}</div>",
        sprint(
            &lang.t("Hit"),
            &secs(player.stagger_s),
            &lang.t("after the last hit that hurt"),
        ),
        sprint(
            &lang.t("Stamina 0"),
            &format!("→ {}", number(player.low_until)),
            &lang.t("no jump, no breath hold"),
        ),
        sprint(&lang.t("Leg 0"), &secs(WOUND_S), &lang.t("no jump")),
    );
    let movement_cards = [
        card(
            &lang.t("Slowdown from hits"),
            &slow_drawing(player.max_stagger, player.stagger_s),
            &[
                f(&format!(
                    "s = min(Σ p · kₚ · (1 − {} · U), {})",
                    number(UNFLINCHING_STEP),
                    number(player.max_stagger)
                )),
                f("v · max(0, 1 + S − s)"),
            ],
            &slow_notes,
        ),
        card(&lang.t("No sprint"), &no_sprint, &[], &[]),
        card(
            &lang.t("Movement speed"),
            "",
            &[f("v = v₀ · max(0, 1 + S)")],
            &[lang.t("S: gear, skills, artefacts, weight, legs, slowdown, the weapon in hand")],
        ),
        card(
            &lang.t("Weight"),
            "",
            &[
                f(&format!(
                    "q = clamp((W − {min}) / (M − {min}), 0, 1)",
                    min = number(player.min_weight)
                )),
                f(&format!("M = {} + B", number(player.max_weight))),
                f(&format!("S −= {} · q", number(-player.weight_speed))),
                f(&format!("f += {} · q", number(player.weight_spend))),
                f("W ≥ M: ✗ sprint"),
            ],
            &[lang.t("W: carried kg; B: capacity bonuses; f: stamina use")],
        ),
    ];

    // Stamina.
    let stamina_cards = [
        card(
            &lang.t("Stamina use"),
            "",
            &[
                f(&format!(
                    "{}: −{} · f /{s}",
                    lang.t("Sprinting"),
                    number(player.sprint)
                )),
                f(&format!(
                    "{}: −{} · f",
                    lang.t("Jumping"),
                    number(player.jump)
                )),
                f("f = max(0, 1 + S) · max(0, 1 + S′)"),
            ],
            &[lang.t("S: gear and weight; S′: skills")],
        ),
        card(
            &lang.t("Stamina regeneration"),
            "",
            &[f(&format!(
                "+{} · max(0, 1 + S) /{s}",
                number(player.regeneration)
            ))],
            &[lang.tf(
                "{0} after the last use; at once from 0",
                &[("0", &secs(STAMINA_PAUSE_S))],
            )],
        ),
        card(
            &lang.t("Stamina damage"),
            "",
            &[f("−d · k_d · max(0, 1 + S)")],
            &[lang.t("d: weapon stamina damage; k_d: the round's; once a bullet")],
        ),
    ];

    // Modifications.
    let modification_cards = [card(
        &lang.t("Stacking"),
        "",
        &[
            f(&format!("{}: B · max(0, 1 + Σ)", lang.t("Weapon"))),
            f(&format!("{}: × max(0, 1 + Σ)", lang.t("Player"))),
            f("+ : B + Σ"),
        ],
        &[
            lang.t("B: the base; Σ: every bonus on one stat, added first"),
            lang.t("Weapon: its own rolls; Player: gear, skills, artefacts"),
            lang.t("+ : flat ones (kg, slots, wall penetration)"),
        ],
    )];

    // Medicine.
    let mut protection_lines = vec![f("D′ = D < h ? 0 : (D − h) · c")];
    let painkiller = drug("painkiller");
    let relief = drug("blackmarket_medkit");
    let antitoxin = drug("antitoxin");
    let antitoxin_name = antitoxin
        .as_ref()
        .map_or_else(String::new, |(id, _, _)| modifiers::item_name(lang, *id));
    let pain_coefficient = |drug: &Option<(u16, Vec<Protection>, ConfigValue)>| {
        drug.as_ref().and_then(|(id, protections, _)| {
            protections
                .iter()
                .find(|p| p.pool == "pain" && p.hit_type == "ranged")
                .map(|p| (*id, p.coefficient))
        })
    };
    let pain = lang.t("Pain");
    if let Some((id, c)) = pain_coefficient(&painkiller) {
        protection_lines.push(f(&format!(
            "{}: {pain} × ({} − {} · R)",
            modifiers::item_name(lang, id),
            number(c),
            number(POTENT_PAINKILLER_STEP)
        )));
    }
    if let Some((id, c)) = pain_coefficient(&relief) {
        protection_lines.push(f(&format!(
            "{}: {pain} × {}",
            modifiers::item_name(lang, id),
            number(c)
        )));
    }
    if let Some((id, protections, _)) = &antitoxin {
        for p in protections.iter().filter(|p| p.pool == "infection") {
            protection_lines.push(f(&format!(
                "{}: {} × {}",
                modifiers::item_name(lang, *id),
                hit_name(lang, &p.hit_type),
                number(p.coefficient)
            )));
        }
    }
    let mut medicine_cards = vec![
        card(
            &lang.t("Healing"),
            "",
            &[
                f(&format!("a / t · max(0, 1 + S) /{s}")),
                f(&format!("t₀ · (1 − {} · F)", number(FAST_BANDAGING_STEP))),
            ],
            &[
                lang.tf(
                    "a: total; t: active time; S: {0}; t₀: use time; F: {1} rank",
                    &[
                        ("0", &skill(lang, MEDICAL_TRAINING)),
                        ("1", &skill(lang, FAST_BANDAGING)),
                    ],
                ),
                lang.tf(
                    "A bullet that takes health ends the heal; not {0}'s",
                    &[("0", &antitoxin_name)],
                ),
            ],
        ),
        card(
            &lang.t("Drug protection"),
            "",
            &protection_lines,
            &[lang.tf(
                "h: threshold; c: coefficient; R: {0} rank; several drugs multiply",
                &[("0", &skill(lang, POTENT_PAINKILLER))],
            )],
        ),
    ];
    let overdose = painkiller.as_ref().and_then(|(_, _, config)| {
        config
            .get("data")?
            .get("srp_overdose")?
            .get("toxic_per_sec")?
            .as_f32()
    });
    if let (Some(rate), Some((relief_id, _, _)), Some((painkiller_id, _, _))) =
        (overdose, &relief, &painkiller)
    {
        medicine_cards.push(card(
            &lang.t("Overdose"),
            "",
            &[f(&format!("{}: −{} /{s}", lang.t("Infection"), hp(rate)))],
            &[lang.tf(
                "While {0} and {1}'s relief both run; nothing reduces it",
                &[
                    ("0", &modifiers::item_name(lang, *painkiller_id)),
                    ("1", &modifiers::item_name(lang, *relief_id)),
                ],
            )],
        ));
    }

    let sections = [
        ("damage", lang.t("Damage"), &damage_cards[..]),
        ("health", lang.t("Health"), &health_cards[..]),
        ("movement", lang.t("Movement"), &movement_cards[..]),
        ("stamina", lang.t("Stamina"), &stamina_cards[..]),
        (
            "modifications",
            lang.t("Modifications"),
            &modification_cards[..],
        ),
        ("medicine", lang.t("Medicine"), &medicine_cards[..]),
    ];
    let index: String = sections
        .iter()
        .map(|(id, title, _)| format!("<a href=\"#{id}\">{}</a>", escape(title)))
        .collect();
    let body: String = sections
        .iter()
        .map(|(id, title, cards)| section(id, title, cards))
        .collect();
    format!(
        "<p class=breadcrumb><a href=\"/wiki?lang={code}\">{}</a> / {}</p>\
         <div class=wiki-heading><div><h1>{}</h1></div></div>\
         <nav class=mode-index>{index}</nav>{body}",
        escape(&lang.t("Wiki")),
        escape(&lang.t("Formulas")),
        escape(&lang.t("Formulas")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_formula() {
        for lang in Lang::ALL {
            let page = body(lang);
            for id in [
                "damage",
                "health",
                "movement",
                "stamina",
                "modifications",
                "medicine",
            ] {
                assert!(
                    page.contains(&format!("<section class=formulas id={id}>")),
                    "{lang:?}: {id}"
                );
            }
            assert!(page.contains("D′ = D · (1 − clamp(A − P, 0, 1))"));
            assert!(page.contains("k = 1 − q³ · (2 − q)"));
            assert!(page.contains("class=formula-trio"));
            assert!(
                !page.contains("st_"),
                "{lang:?}: a game text left as its key"
            );
        }
    }

    #[test]
    fn the_numbers_are_the_game_datas() {
        let page = body(Lang::En);
        let player = Player::read();
        // The slowdown's cap and window, the stamina's rates.
        assert!(
            page.contains(&format!("{})", number(player.max_stagger))),
            "{page}"
        );
        assert!(page.contains(&format!("Sprinting: −{} · f /s", number(player.sprint))));
        // Every pool and hit box of the body is named, the head's pain share the data's.
        let brain = damage::human().part("brain").unwrap();
        let pain = brain
            .feeds
            .iter()
            .find(|(pool, _)| pool == "pain")
            .unwrap()
            .1;
        assert!(
            page.contains(&format!(
                "<th>Head · Face</th><td>Head ×1</td><td>×{}</td>",
                number(pain)
            )),
            "{page}"
        );
        assert!(page.contains("<th>Body †</th><td>100</td>"));
    }
}
