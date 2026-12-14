//! The wiki's formulas, `/wiki/formulas` on the 0.26g site: how a match counts damage, armour,
//! walls, the slowdown from hits, stamina, modifications and medicine, as the client computes them
//! (`docs/notes/damage_model.md`, `pierce_line.md`, `stagger_and_legs.md`,
//! `stamina_and_modifiers.md`, `medicines.md`; the damage calculator's `engine.js`). The numbers
//! come from the server's game data: the body's pools and routes (`human_hit_params`), the
//! player's stamina and stagger (`default.player`), Spring's active, the Rattle's quiet steps and
//! active, how far the steps and shots are heard (the sounds' distance curves), the drugs'
//! protection and the overdose; the rules around them are the exe's and its patches'.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::OnceLock;

use serde_json::{Map, Value, json};
use session::v026g::level_stats::{self, LevelStats};
use session::v026g::rooms::{self, Party};
use session::v026g::{matchmaking, pay};

use binary_config_parser::tree::ConfigValue;
use survarium::v026g::armour_sets::ArmourSets;
use survarium::v026g::artefacts::{self as artefact_data, Effects, RattleActive};
use survarium::v026g::damage::{self, BodyPart};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::item_params;
use survarium::v026g::item_params::PLAYER_PATH;
use survarium::v026g::loadouts;
use survarium::v026g::localization;
use survarium::v026g::maps::{self, GameMode};
use survarium::v026g::modifications::{self, Modifications};
use survarium::v026g::skills::{self as skills_tree, SkillsTree};
use survarium::v026g::sounds::{self, Gait, Sound};
use survarium::v026g::twist::LobbyMode;
use survarium::v026g::{damage::HUMAN_HIT_PARAMS, game_data, weapons};

use crate::built::Script;
use crate::icons::{self, IconSet};
use crate::launcher::lobby_mode_name;
use crate::modifiers::{self, number};
use crate::{Lang, artefacts, escape, skills};

/// The page's address.
pub(crate) const PATH: &str = "/wiki/formulas";
/// The damage calculator's engine (pure functions) and the page's script, which uses it.
const ENGINE_PATH: &str = "/wiki/formulas-engine.js";
const SCRIPT_PATH: &str = "/wiki/formulas.js";
static ENGINE: &[u8] = include_bytes!("../../../scripts/damage-calc/engine.js");
/// The wiki's icon chooser (`scripts/wiki/picker.js`, the weapons and modifiers pages' own) first,
/// then the page's script.
static SCRIPT: Script = Script::new(
    concat!(
        include_str!("../../../scripts/wiki/picker.js"),
        "\n",
        include_str!("../wiki/formulas.js")
    )
    .as_bytes(),
);

/// The worked example the live cards start from: the Vychlop with VPS at 60 m on a Zubr vest.
const EXAMPLE_WEAPON: &str = "vssk";
const EXAMPLE_ROUND: &str = "ammo_12.7x54_vps";
const EXAMPLE_ARMOUR: &str = "ren_torso_6";
const EXAMPLE_DISTANCE: f32 = 60.0;
/// The gun the slowdown card starts from: an assault rifle of 0.15, whose stopping power roll moves
/// its hits to the cap.
const SLOW_WEAPON: &str = "ak_74m";
/// The grenade the blast card shows.
const GRENADE: &str = "rgd-5";
/// The kit modifiers whose sources (items, rolls, sets, skills) the live cards toggle.
const SOURCES: [&str; 22] = [
    "respawn_time",
    "fall_damage",
    "aim_time",
    "breath_holding_time",
    "breath_vibration",
    "health_regeneration_speed",
    "engineer_success_chance",
    "engineer_use_time",
    "stamina_spending_speed",
    "stamina_spending_speed_skill",
    "stamina_loss_on_hit",
    "reload_speed",
    "artefact_synergy",
    "max_carried_weight",
    "srp_blast_damage",
    "pain_health",
    "overweight_penalty",
    "can_sprint",
    "max_carried_weight_ultimate",
    "anomaly_damage",
    "toxic_damage",
    "srp_quiet_steps",
];

/// The kit modifier of quiet steps (exe patch 259; docs/notes/footsteps.md "Quiet steps"): a
/// walker whose kit's sum is q is heard 1 - q as far.
const QUIET_STEPS: &str = "srp_quiet_steps_modifier";
/// The Rattles whose quiet steps count: a carrier's first 4 (exe patch 259, as every artefact's
/// count: docs/notes/artefacts.md "At most 4 copies of a kind count").
const RATTLES_COUNTED: usize = 4;
/// The points of a sound's level the steps card draws, and how far past its reach they go.
const LEVEL_STEPS: usize = 120;
const LEVEL_PAST: f64 = 1.2;
/// The least level drawn: a gain of 0 is drawn there.
const LEVEL_FLOOR_DB: f32 = -60.0;

/// The skills the formulas name (their names are the game's).
const METABOLISM: u16 = 311;
const FULL_RECOVERY: u16 = 334;
const UNFLINCHING: u16 = 323;
const POTENT_PAINKILLER: u16 = 301;
const STRONG_BONES: u16 = 332;
/// Exe patch 94's skill steps, each a rank (`client-patches/rust/patches/src/medical_skills.rs`,
/// which the patch builds into the exe and no crate srp links: the test
/// `the_patch_numbers_are_the_patches` reads that source and fails on a difference): Strong Bones'
/// share of an arm's or a leg's maximum (`limb_health`), Unflinching's share off the slowdown
/// (`stopping_power`), Potent Painkiller's milliseconds onto the painkiller's active time by rank
/// (`PAIN_DURATION_MS`, `pain_duration_ms`; the painkiller's own factor at every rank).
/// Metabolism's step is survarium's [`damage::METABOLISM_MS`], held to the patch the same way.
const STRONG_BONES_STEP: f32 = 0.1;
const UNFLINCHING_STEP: f32 = 0.1;
const POTENT_PAINKILLER_MS: [f32; 4] = [0.0, 5000.0, 6000.0, 7000.0];
/// The stamina's regeneration starts this long after its last spending (0x3297C6): the exe's own
/// constant, in no data, no patch and no crate.
const STAMINA_PAUSE_S: f32 = 1.0;
/// A gait under its speed cap takes a new slow over this ramp of its clip's rate (the time-scale
/// transition `new_time_scale` 0x3A28D0, `stagger_and_legs.md`): the exe's own.
const SLOW_RAMP_S: f32 = 0.3;

/// A respawn's time goes up to the match's next tick (the respawn rule, 0x316AA0:
/// `docs/notes/rules_and_score.md`).
const RESPAWN_STEP_S: f32 = survarium::v026g::match_msgs::TICK_MS as f32 / 1000.0;

/// What selling an item pays of its price: the lobby's sale (`prices::sell_price`) of an item
/// whose price that share divides.
fn sell_share() -> f32 {
    let dictionary = Dictionary::shared();
    dictionary
        .items
        .iter()
        .filter(|item| item.base_cost >= 1000 && item.base_cost % 1000 == 0)
        .map(|item| {
            survarium::v026g::prices::sell_price(dictionary, item.dict_id, 1) as f32
                / item.base_cost as f32
        })
        .next()
        .expect("an item with a price")
}

/// A skill's ranks (its `levels_amount` in the skills tree); 0 for a tree without it.
fn ranks(id: u16) -> u8 {
    SkillsTree::shared()
        .skill(id)
        .map_or(0, |skill| skill.levels_amount)
}

/// How long the damage model's affect `name` lasts (`human_hit_params` `affect_duration_sec`):
/// a leg's `leg_damage`, an arm's `hand_damage`, from the hit that empties the pool.
fn affect_s(name: &str) -> f32 {
    ConfigValue::parse(game_data::file(HUMAN_HIT_PARAMS))
        .ok()
        .and_then(|config| config.get("affect_duration_sec")?.get(name)?.as_f32())
        .unwrap_or_else(|| panic!("human_hit_params has no affect_duration_sec.{name}"))
}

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
    /// The forward run's speed, m/s (`movement_speed/desired/walk_fwd`): the cap of a body's
    /// speed while it does not sprint (`base_player::max_speed` 0x2DC010).
    run: f32,
    /// The sideways run's speed, m/s (`movement_speed/desired/walk_side`): under that cap.
    strafe: f32,
    safe_fall: f32,
    fatal_fall: f32,
    fall_damage: f32,
    gravity: f32,
    breath_hold: f32,
    out_of_breath: f32,
}

impl Player {
    fn read() -> Self {
        let config =
            ConfigValue::parse(game_data::file(PLAYER_PATH)).expect("default.player reads");
        let player = config.req("player").expect("default.player's player");
        let stamina = player.req("stamina_params").expect("its stamina_params");
        let stagger = player.req("stagger_params").expect("its stagger_params");
        let fall = player.req("fall_params").expect("its fall_params");
        let desired = player
            .req("movement_speed")
            .and_then(|speeds| speeds.req("desired"))
            .expect("its movement_speed.desired");
        let breath = player
            .req("character_breath_vibration_params")
            .expect("its character_breath_vibration_params");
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
            run: f(desired, "walk_fwd"),
            strafe: f(desired, "walk_side"),
            safe_fall: f(fall, "harmless_height"),
            fatal_fall: f(fall, "fatal_height"),
            fall_damage: f(fall, "fatal_damage"),
            gravity: f(fall, "gravity"),
            breath_hold: f(breath, "max_breath_holding_time"),
            out_of_breath: f(breath, "time_to_get_penalty_for_shortbreathing")
                + f(breath, "time_to_recover_after_shortbreathing"),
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

/// A drug's protection (`data/damage_protection`): its pool, hit type, coefficient and threshold.
pub(crate) struct Protection {
    pool: String,
    hit_type: String,
    coefficient: f32,
    /// A hit under it is stopped; above it `coefficient x (damage - threshold)` (`reduce_damage` 0x33DB30).
    threshold: f32,
}

/// The drug item `name` of the dictionary: its id, its protections and its config.
pub(crate) fn drug(name: &str) -> Option<(u16, Vec<Protection>, ConfigValue)> {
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
                threshold: p
                    .get("threshold")
                    .and_then(ConfigValue::as_f32)
                    .unwrap_or(0.0),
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
        "right_hand" | "left_hand" => lang.t("Hands"),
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
        "right_hip" | "left_hip" => lang.t("Legs"),
        "right_foot" | "left_foot" => lang.t("Feet"),
        "right_arm" | "left_arm" => lang.t("Hands"),
        "right_forearm" | "left_forearm" => lang.t("Arms"),
        other => panic!("a hit box the formulas do not name: {other}"),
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

/// A card: its heading, its plain-words lines (text), an optional table or tiles (markup) and
/// its live box (`data-fx`, filled by formulas.js), if it has one.
fn card(title: &str, lines: &[String], extra: &str, fx: Option<&str>) -> String {
    let mut out = format!("<article class=formula><h3>{}</h3>", escape(title));
    for line in lines {
        let _ = write!(out, "<p class=f>{}</p>", escape(line));
    }
    out.push_str(extra);
    if let Some(fx) = fx {
        let _ = write!(out, "<div class=fx data-fx={fx}></div>");
    }
    out.push_str("</article>");
    out
}

/// A card's line (as [`card`] writes one) whose named things each get their icon before their
/// name: `named` the names as `line` has them and their icons.
fn line_with_icons(line: &str, named: &[(String, Option<String>)]) -> String {
    let mut out = escape(line);
    for (name, icon) in named {
        let (Some(icon), false) = (icon, name.is_empty()) else {
            continue;
        };
        let name = escape(name);
        out = out.replacen(
            &name,
            &format!(
                "<img class=fx-icon src=\"{}\" alt=\"\">{name}",
                escape(icon)
            ),
            1,
        );
    }
    format!("<p class=f>{out}</p>")
}

/// A section of cards.
fn section(id: &str, title: &str, cards: &[String]) -> String {
    format!(
        "<section class=formulas id={id}><h2>{}</h2><div class=formula-grid>{}</div></section>",
        escape(title),
        cards.concat()
    )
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
        // A match's regeneration with no kit (`BodyPart::regeneration`, the lobby's rule): health a
        // second, the same for every pool (body_part::regenerate 0x32A598).
        let regen = part.regeneration(0, 0.0, 0.0, 0.0);
        let regenerates = regen.rate > 0.0;
        let dash = || "—".to_owned();
        let _ = write!(
            out,
            "<tr><th>{}{}</th><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(name),
            if part.lethal { " †" } else { "" },
            hp(part.health),
            if regenerates {
                format!("+{}", hp(regen.rate))
            } else {
                dash()
            },
            if regenerates {
                hp(part.health * regen.limit)
            } else {
                dash()
            },
            if regenerates {
                escape(&modifiers::with_unit(&number(regen.delay_s), &s))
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
                        (
                            "2",
                            &modifiers::with_unit(&number(affect_s("leg_damage")), &s),
                        ),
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
    lines
}

/// A round's own wall penetration (`data/srp_wall_pierce`, exe patch 342: a wall's armour weighs
/// A / (1 + the weapon's + the round's)); 0 without the key.
fn round_wall_pierce(dict_id: u16) -> f32 {
    Dictionary::shared()
        .item(dict_id)
        .and_then(|item| game_data::shared().file(&item.cfg_name))
        .and_then(|bytes| ConfigValue::parse(bytes).ok())
        .and_then(|config| config.get("data")?.get("srp_wall_pierce")?.as_f32())
        .unwrap_or(0.0)
}

/// A skill's rank-by-rank sum of the kit modifier `name` (`SkillsTree::modifiers` adds the first
/// n levels), for every skill that has it: (its name, its value at ranks 1..).
fn skills_with(lang: Lang, name: &str) -> Vec<Value> {
    let Some(index) = skills_tree::modifier_index(name) else {
        return Vec::new();
    };
    SkillsTree::shared()
        .skills
        .iter()
        .filter(|skill| {
            skill
                .levels
                .iter()
                .flatten()
                .any(|&(m, v)| m == index && v != 0.0)
        })
        .map(|skill| {
            let mut sum = 0.0;
            let ranks: Vec<f32> = skill
                .levels
                .iter()
                .map(|level| {
                    sum += level
                        .iter()
                        .filter(|&&(m, _)| m == index)
                        .map(|&(_, v)| v)
                        .sum::<f32>();
                    sum
                })
                .collect();
            json!({ "name": skill_name(lang, skill), "icon": artefacts::skill_icon(skill.id), "ranks": ranks })
        })
        .collect()
}

fn skill_name(lang: Lang, skill: &survarium::v026g::skills::Skill) -> String {
    localization::text(modifiers::language(lang), &skill.name).map_or_else(
        || format!("{} {}", lang.t("Skill"), skill.id),
        |name| name.trim().to_owned(),
    )
}

/// The respawn card's data: each mode's respawn time, the modes that share it. What changes it is
/// kit modifier 60 ([`sources`]: the radios), added, then `time × max(0, 1 + sum)` rounded up
/// to 50 ms (docs/notes/rules_and_score.md).
fn respawn(lang: Lang) -> Value {
    let mut bases: Vec<(u32, Vec<String>)> = Vec::new();
    for mode in GameMode::ALL {
        // Artifact Hunt respawns in waves on the match clock; the radios do nothing there.
        if mode == GameMode::ArtefactHunt {
            continue;
        }
        let Some(first) = maps::playable_in(mode).next() else {
            continue;
        };
        let name = lobby_mode_name(lang, LobbyMode::Plain(mode));
        match bases.iter_mut().find(|(s, _)| *s == first.respawn_time) {
            Some((_, names)) => names.push(name),
            None => bases.push((first.respawn_time, vec![name])),
        }
    }
    bases.sort();
    json!({
        "step": RESPAWN_STEP_S,
        "bases": bases.iter().map(|(s, names)| json!({ "s": s, "modes": names.join(", ") })).collect::<Vec<_>>(),
    })
}

/// The fall card's data: the heights and the most damage (`default.player` `fall_params`), each
/// foot's routes, the leg's and the pain's health, and the skills on kit modifier 30.
fn falls(lang: Lang, player: &Player) -> Value {
    let body = damage::human();
    let foot = body.part("right_foot").expect("the right foot");
    let share = |pool: &str| {
        foot.routes
            .iter()
            .find(|(t, _)| t == "blunt")
            .and_then(|(_, pools)| {
                pools
                    .iter()
                    .find(|(p, _)| p == pool || p.ends_with("_leg") && pool == "leg")
            })
            .map_or(0.0, |(_, k)| *k)
    };
    json!({
        "safe": player.safe_fall,
        "fatal": player.fatal_fall,
        "damage": player.fall_damage,
        "gravity": player.gravity,
        "leg_share": share("leg"),
        "pain_share": share("pain"),
        "leg": body.part("right_leg").map_or(0.5, |p| p.health),
        "pain": body.part("pain").map_or(1.0, |p| p.health),
        "skills": skills_with(lang, "fall_damage"),
        "wound": affect_s("leg_damage"),
    })
}

/// A kit slot of [`sources`]: its category, name and icon, the values its pieces come with, and
/// whether a piece of it can roll the modifier.
struct SourceSlot {
    category: u8,
    name: String,
    icon: Option<String>,
    built: Vec<BuiltIn>,
    rolls: bool,
}

/// A value pieces of a slot come with: the pieces' names, the first one's icon.
struct BuiltIn {
    value: f32,
    names: Vec<String>,
    icon: Option<String>,
}

/// Everything that changes the kit modifier `param` (`<param>_modifier`), from the game data:
/// the items with it built in (their icon, name, value, and the slot they share: a kit wears one
/// piece a slot and carries one booster of a type), the grades a piece can roll, the armour sets
/// whose bonus has it, and the skills with it by rank. The game adds them all into one sum.
fn sources(lang: Lang, param: &str) -> Value {
    let key = format!("{param}_modifier");
    let path = format!("parameters/{key}");
    let dictionary = Dictionary::shared();
    let all = Modifications::shared();
    let icon = |dict_id: u16| {
        dictionary
            .item(dict_id)
            .and_then(|i| icons::url(IconSet::Item, &i.name))
    };
    // The grades a piece can roll, and their kind.
    let mut rolls: Vec<f32> = Vec::new();
    let mut kind = None;
    for m in all.modifications.iter().filter(|m| m.rolls()) {
        if let Some(x) = m.modifiers.first().filter(|x| x.path == path) {
            rolls.push(x.value);
            kind = Some(m.kind);
        }
    }
    rolls.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
    // A kit wears one piece a slot: each slot is one choice, a piece's built-in value or the roll a
    // piece of it can have, never both (an item rolls no kind it comes with: `Places::has`). The
    // boosters (one of a type in the pockets) are toggles of their own.
    let mut slots: Vec<SourceSlot> = Vec::new();
    let mut boosters: Vec<Value> = Vec::new();
    for it in dictionary.items.iter().filter(|it| in_game(it.dict_id)) {
        let value = loadouts::default_modifier(it.dict_id, &key);
        let Some(group) = modifiers::Group::of(it.category) else {
            if value != 0.0 {
                boosters.push(json!({ "name": modifiers::item_name(lang, it.dict_id), "icon": icon(it.dict_id), "value": value }));
            }
            continue;
        };
        let rolls_here = kind.is_some_and(|k| modifiers::rolls_kind(it.dict_id, k));
        if value == 0.0 && !rolls_here {
            continue;
        }
        let category = group.category();
        let at = match slots.iter().position(|s| s.category == category) {
            Some(at) => at,
            None => {
                slots.push(SourceSlot {
                    category,
                    name: modifiers::text(lang, group.name_key()),
                    icon: icons::url(IconSet::Group, &category.to_string()),
                    built: Vec::new(),
                    rolls: false,
                });
                slots.len() - 1
            }
        };
        let slot = &mut slots[at];
        slot.rolls |= rolls_here;
        if value != 0.0 {
            let name = modifiers::item_name(lang, it.dict_id);
            match slot.built.iter_mut().find(|b| b.value == value) {
                Some(b) => b.names.push(name),
                None => slot.built.push(BuiltIn {
                    value,
                    names: vec![name],
                    icon: icon(it.dict_id),
                }),
            }
        }
    }
    let sets: Vec<Value> = ArmourSets::shared()
        .sets()
        .iter()
        .filter_map(|set| {
            let value: f32 = set
                .bonus()?
                .modifications()
                .iter()
                .filter_map(|id| all.modification(*id))
                .flat_map(|m| m.modifiers.iter())
                .filter(|x| x.path == path)
                .map(|x| x.value)
                .sum();
            let piece = set.pieces().iter().find(|p| in_game(p.dict_id))?;
            (value != 0.0).then(|| {
                json!({ "name": modifiers::text(lang, set.name_key()), "icon": icon(piece.dict_id), "value": value })
            })
        })
        .collect();
    json!({
        "slots": slots.iter().map(|slot| json!({
            "name": slot.name,
            "icon": slot.icon,
            "built": slot.built.iter().map(|b| json!({ "value": b.value, "names": b.names, "icon": b.icon })).collect::<Vec<_>>(),
            "rolls": if slot.rolls { rolls.clone() } else { Vec::new() },
        })).collect::<Vec<_>>(),
        "roll_icon": roll_glyph(&path),
        "boosters": boosters,
        "sets": sets,
        "skills": skills_with(lang, param),
    })
}

/// The spawn protection of the modes' respawn points, by length: `6 s` alone, or each length with
/// the modes that give it.
fn protection(lang: Lang) -> String {
    let mut groups: Vec<(u32, Vec<String>)> = Vec::new();
    for mode in GameMode::ALL {
        let Some(ms) = maps::playable_in(mode)
            .flat_map(|map| map.spawn_protection_ms)
            .flatten()
            .max()
        else {
            continue;
        };
        let name = lobby_mode_name(lang, LobbyMode::Plain(mode));
        match groups.iter_mut().find(|(v, _)| *v == ms) {
            Some((_, names)) => names.push(name),
            None => groups.push((ms, vec![name])),
        }
    }
    groups.sort_by_key(|(_, names)| std::cmp::Reverse(names.len()));
    let s = lang.tc("unit", "s");
    groups
        .iter()
        .enumerate()
        .map(|(i, (ms, names))| {
            let time = modifiers::with_unit(&number(*ms as f32 / 1000.0), &s);
            if i == 0 {
                time
            } else {
                format!("{} {time}", names.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The hit boxes as the body-part card picks them, boxes of one name once: the pool a hit lands
/// in and its share, the pain share, and the pool's health (`human_hit_params` `ranged` routes).
fn parts(lang: Lang) -> Vec<Value> {
    let body = damage::human();
    let mut out: Vec<Value> = Vec::new();
    for part in body
        .parts
        .iter()
        .filter(|p| p.hit_box && !p.feeds.is_empty())
    {
        let name = box_name(lang, &part.name);
        if out.iter().any(|p| p["name"] == name) {
            continue;
        }
        let Some((pool, share)) = part.feeds.iter().find(|(pool, _)| pool != "pain") else {
            continue;
        };
        let pain = part
            .feeds
            .iter()
            .find(|(pool, _)| pool == "pain")
            .map_or(0.0, |(_, k)| *k);
        out.push(json!({
            "name": name,
            "pool": pool_name(lang, pool),
            "key": pool,
            "limb": pool.ends_with("_leg") || pool.ends_with("_hand"),
            "share": share,
            "pain": pain,
            "health": body.part(pool).map_or(0.0, |p| p.health),
            "pain_health": body.part("pain").map_or(1.0, |p| p.health),
        }));
    }
    out
}

/// The pairs of hit boxes the card on one bullet offers, the box it meets first, then the one
/// behind it: an arm or the head before the chest, an arm before the face (aiming), the chest
/// through to the back, one thigh through to the other.
const THROUGH: [(&str, &str); 7] = [
    ("right_forearm", "front"),
    ("right_arm", "front"),
    ("brain", "front"),
    ("face", "front"),
    ("right_forearm", "face"),
    ("front", "back"),
    ("right_hip", "left_hip"),
];

/// A pool as the cards colour it: an arm's or a leg's, the body's or the head's, or the pain.
fn pool_kind(pool: &str) -> &'static str {
    if pool == "pain" {
        "pain"
    } else if pool.ends_with("_leg") || pool.ends_with("_hand") {
        "limb"
    } else {
        "core"
    }
}

/// The one-bullet card's data: each pair of [`THROUGH`] the body has, each box with the pools its
/// `ranged` hits feed (name, colour, share, health), and the calculator's doll from the front.
fn through(lang: Lang) -> Value {
    let body = damage::human();
    let side = |name: &str| {
        let part = body.part(name).filter(|part| part.hit_box)?;
        let pools: Vec<Value> = part
            .feeds
            .iter()
            .map(|(pool, share)| {
                json!({
                    "key": pool,
                    "name": pool_name(lang, pool),
                    "kind": pool_kind(pool),
                    "share": share,
                    "health": body.part(pool).map_or(0.0, |p| p.health),
                })
            })
            .collect();
        (!pools.is_empty())
            .then(|| json!({ "box": name, "name": box_name(lang, name), "pools": pools }))
    };
    json!({
        "pairs": THROUGH
            .iter()
            .filter_map(|(a, b)| Some([side(a)?, side(b)?]))
            .collect::<Vec<_>>(),
        "doll": crate::damage::doll_zones(),
    })
}

/// A damage zone's hit type: the four anomalous ones (isolation and Resistance count against
/// them) and `blunt` (a map's machinery); a zone of another type (v0.21 School's fruit blast,
/// `explosive`) is not on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum ZoneHit {
    Toxic,
    Radiation,
    Fire,
    Shock,
    Blunt,
}

impl ZoneHit {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "toxic" => Self::Toxic,
            "radiation" => Self::Radiation,
            "fire" => Self::Fire,
            "shock" => Self::Shock,
            "blunt" => Self::Blunt,
            _ => return None,
        })
    }

    /// Its name in `hit_params` and `human_hit_params`.
    fn key(self) -> &'static str {
        match self {
            Self::Toxic => "toxic",
            Self::Radiation => "radiation",
            Self::Fire => "fire",
            Self::Shock => "shock",
            Self::Blunt => "blunt",
        }
    }

    /// The equipment pages' name of it.
    fn name(self, lang: Lang) -> String {
        match self {
            Self::Toxic => lang.t("Toxins"),
            Self::Radiation => lang.t("Radiation"),
            Self::Fire => lang.t("Fire"),
            Self::Shock => lang.t("Electricity"),
            Self::Blunt => lang.t("Blunt"),
        }
    }

    /// Isolation counts against it (table 0x92075C; `artefact_skills.rs` `HitKind::anomalous`).
    fn anomalous(self) -> bool {
        self != Self::Blunt
    }
}

/// The anomalous hit types in the order the card's isolation lists them.
const ISOLATED: [ZoneHit; 4] = [
    ZoneHit::Toxic,
    ZoneHit::Radiation,
    ZoneHit::Fire,
    ZoneHit::Shock,
];

/// A kind of damage zone as players know it, by its object's name in the maps' projects; a zone
/// none of the names matches is its hit type's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Hazard {
    Electra,
    Burner,
    Fire,
    Gas,
    Rust,
    Acid,
    Fruit,
    Moss,
    Swamp,
    Frogs,
    Stalactites,
    Radiation,
    Windmill,
    Bridge,
    Blunt,
}

impl Hazard {
    fn of(name: &str, hit: ZoneHit) -> Self {
        const NAMED: [(&str, Hazard); 12] = [
            ("elctro", Hazard::Electra),
            ("electr", Hazard::Electra),
            ("anomaly_fire", Hazard::Burner),
            ("rust", Hazard::Rust),
            ("acid", Hazard::Acid),
            ("fruit", Hazard::Fruit),
            ("moss", Hazard::Moss),
            ("swamp", Hazard::Swamp),
            ("frogs", Hazard::Frogs),
            ("stalactite", Hazard::Stalactites),
            ("windmill", Hazard::Windmill),
            ("underbridge", Hazard::Bridge),
        ];
        NAMED.iter().find(|(stem, _)| name.contains(stem)).map_or(
            match hit {
                ZoneHit::Toxic => Self::Gas,
                ZoneHit::Radiation => Self::Radiation,
                ZoneHit::Fire => Self::Fire,
                ZoneHit::Shock => Self::Electra,
                ZoneHit::Blunt => Self::Blunt,
            },
            |&(_, hazard)| hazard,
        )
    }

    fn name(self, lang: Lang) -> String {
        match self {
            Self::Electra => lang.t("Electra"),
            Self::Burner => lang.t("Burner"),
            Self::Fire => lang.t("Fire"),
            Self::Gas => lang.t("Gas"),
            Self::Rust => lang.t("Rust"),
            Self::Acid => lang.t("Acid"),
            Self::Fruit => lang.t("Fruit"),
            Self::Moss => lang.t("Toxic moss"),
            Self::Swamp => lang.t("Swamp"),
            Self::Frogs => lang.t("Frogs"),
            Self::Stalactites => lang.t("Stalactites"),
            Self::Radiation => lang.t("Radiation"),
            Self::Windmill => lang.t("Windmill"),
            Self::Bridge => lang.t("Under the bridge"),
            Self::Blunt => lang.t("Blunt"),
        }
    }
}

/// One hit the maps' damage zones give, the zones alike in it one row: its kind, type, the hit
/// boxes it hits (the body's order), the damage each box takes at the zone's centre (a second, or
/// a hit for a zone that hits once an interval: `every`), its piercing, and the maps with it.
struct ZoneHits {
    hazard: Hazard,
    hit: ZoneHit,
    boxes: Vec<&'static str>,
    dose: f32,
    every_ms: Option<u32>,
    pierce: f32,
    maps: Vec<&'static maps::MapMode>,
}

/// Every hit of every playable map's damage zones (`mapdata::project` `Damage`, the client's
/// `damage_zone_core::hit_objects` 0x319AF0): a continuous zone gives each box of its filter
/// `max_hit x intensity` a second, another `max_hit x intensity` once an interval, with no hit
/// record (so every box's hit counts, none is the largest of the others). A filter's name that is
/// no hit box of the body (the v0.11 and v0.21 ports' `body` and `head`) is left out, as the maps'
/// page leaves it (`docs/notes/maps_tab.md`); a zone that hurts no box is not listed. Read once.
fn zone_hits() -> &'static [ZoneHits] {
    static HITS: std::sync::OnceLock<Vec<ZoneHits>> = std::sync::OnceLock::new();
    HITS.get_or_init(|| {
        let body = damage::human();
        let boxes: Vec<&'static str> = body
            .parts
            .iter()
            .filter(|part| part.hit_box)
            .map(|part| part.name.as_str())
            .collect();
        let mut out: Vec<ZoneHits> = Vec::new();
        let mut projects = std::collections::BTreeSet::new();
        for map in maps::playable() {
            if !projects.insert(map.project) {
                continue;
            }
            let Some(root) = game_data::shared()
                .project(map.project)
                .and_then(|bytes| ConfigValue::parse(bytes).ok())
            else {
                continue;
            };
            let Ok(data) = mapdata::MapData::from_config(map.project, &root) else {
                continue;
            };
            for zone in &data.zones {
                let (Some(damage), Some(hit)) = (&zone.damage, ZoneHit::parse(&zone.damage_type))
                else {
                    continue;
                };
                let hit_boxes: Vec<&'static str> = boxes
                    .iter()
                    .copied()
                    .filter(|b| damage.part_names.iter().any(|name| name == b))
                    .collect();
                let dose = if damage.continuous {
                    damage.part_rate_at(0.0)
                } else {
                    damage.max_hit * damage.intensity(0.0)
                };
                if hit_boxes.is_empty() || dose <= 0.0 {
                    continue;
                }
                let hazard = Hazard::of(&zone.name, hit);
                let every_ms = (!damage.continuous).then_some(damage.interval_ms.max(1));
                let same = |row: &&mut ZoneHits| {
                    row.hazard == hazard
                        && row.hit == hit
                        && row.boxes == hit_boxes
                        && row.dose == dose
                        && row.every_ms == every_ms
                        && row.pierce == damage.armor_piercing
                };
                let row = match out.iter_mut().find(same) {
                    Some(row) => row,
                    None => {
                        out.push(ZoneHits {
                            hazard,
                            hit,
                            boxes: hit_boxes,
                            dose,
                            every_ms,
                            pierce: damage.armor_piercing,
                            maps: Vec::new(),
                        });
                        out.last_mut().expect("just pushed")
                    }
                };
                if !row.maps.iter().any(|m| m.map_name_key == map.map_name_key) {
                    row.maps.push(map);
                }
            }
        }
        out.sort_by(|a, b| {
            (a.hazard, a.hit, a.every_ms.is_some())
                .cmp(&(b.hazard, b.hit, b.every_ms.is_some()))
                .then(a.dose.total_cmp(&b.dose))
        });
        out
    })
}

/// Resistance (skill 502, exe patch 109 `artefact_skills.rs` `Resistance::ARMOUR`, held to it by
/// `the_patch_numbers_are_the_patches`): isolation a rank against the anomalous types on every
/// part, before the piercing's subtraction (0x32A083); its ranks are the tree's.
const RESISTANCE: u16 = 502;
const RESISTANCE_STEP: f32 = 0.05;
/// Forest Protection (skill 523, modifier 41): a hit with an attacker inside a zone (0x332810).
const FOREST_PROTECTION: u16 = 523;

/// The anomalies card's data: the zones' hits by kind ([`zone_hits`]), each hit box's routes for
/// the zones' types and the pools they feed, the worn items' isolation by slot ([`isolation`]),
/// Resistance, the drugs' protections against them, the oxygen tank's filter, and the skills on
/// kit modifiers 8 (`anomaly_damage`, an anomalous hit before armour, 0x332890) and 51
/// (`toxic_damage`, a toxic one into infection, 0x3328F0).
fn hazards(lang: Lang) -> Value {
    let body = damage::human();
    let mut kinds: Vec<(Hazard, Vec<Value>)> = Vec::new();
    for row in zone_hits() {
        let mut names: Vec<String> = Vec::new();
        for map in &row.maps {
            let name = crate::launcher::map_name(lang, map);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let mut parts: Vec<String> = Vec::new();
        for b in &row.boxes {
            let name = box_name(lang, b);
            if !parts.contains(&name) {
                parts.push(name);
            }
        }
        let variant = json!({
            "hit": row.hit.key(),
            "hit_name": row.hit.name(lang),
            "anomalous": row.hit.anomalous(),
            "boxes": row.boxes,
            "parts": parts.join(", "),
            "dose": row.dose,
            "every": row.every_ms.map(|ms| ms as f32 / 1000.0),
            "pierce": row.pierce,
            "maps": names.join(", "),
        });
        match kinds.iter_mut().find(|(hazard, _)| *hazard == row.hazard) {
            Some((_, variants)) => variants.push(variant),
            None => kinds.push((row.hazard, vec![variant])),
        }
    }
    let mut routes = Map::new();
    let mut pools = Map::new();
    let mut boxes = Map::new();
    for part in body.parts.iter().filter(|part| part.hit_box) {
        let mut by_type = Map::new();
        for (hit, feeds) in &part.routes {
            if ZoneHit::parse(hit).is_none() {
                continue;
            }
            by_type.insert(hit.clone(), json!(feeds));
            for (pool, _) in feeds {
                let Some(pool_part) = body.part(pool) else {
                    continue;
                };
                pools.entry(pool.clone()).or_insert_with(|| {
                    json!({
                        "name": pool_name(lang, pool),
                        "health": pool_part.health,
                        "lethal": pool_part.lethal,
                        "kind": pool_kind(pool),
                    })
                });
            }
        }
        routes.insert(part.name.clone(), Value::Object(by_type));
        boxes.insert(part.name.clone(), json!(box_name(lang, &part.name)));
    }
    let antitoxin = drug("antitoxin").map(|(id, protections, _)| {
        json!({
            "name": modifiers::item_name(lang, id),
            "icon": item_icon(id),
            "protections": protections
                .iter()
                .filter(|p| ZoneHit::parse(&p.hit_type).is_some())
                .map(|p| json!({ "pool": p.pool, "hit": p.hit_type, "k": p.coefficient, "threshold": p.threshold }))
                .collect::<Vec<_>>(),
        })
    });
    let tank = survarium::v026g::armour::all()
        .iter()
        .filter(|row| row.oxygen.is_some() && !row.gas.is_empty() && in_game(row.dict_id))
        .min_by(|a, b| {
            let least = |row: &survarium::v026g::armour::Armour| {
                row.gas
                    .iter()
                    .map(|f| f.threshold)
                    .fold(f32::INFINITY, f32::min)
            };
            least(a).total_cmp(&least(b))
        })
        .map(|row| {
            json!({
                "name": modifiers::item_name(lang, row.dict_id),
                "icon": item_icon(row.dict_id),
                "filters": row.gas.iter().map(|f| json!({
                    "box": armour_box(f.part),
                    "hit": armour_hit(f.hit),
                    "threshold": f.threshold,
                    "k": f.hit_coeff,
                })).collect::<Vec<_>>(),
            })
        });
    json!({
        "kinds": kinds
            .into_iter()
            .map(|(hazard, variants)| json!({ "name": hazard.name(lang), "variants": variants }))
            .collect::<Vec<_>>(),
        "routes": routes,
        "boxes": boxes,
        "pools": pools,
        "slots": isolation(lang),
        "resistance": { "name": skill(lang, RESISTANCE), "icon": artefacts::skill_icon(RESISTANCE), "step": RESISTANCE_STEP, "ranks": ranks(RESISTANCE) },
        "forest": skill(lang, FOREST_PROTECTION),
        "forest_icon": artefacts::skill_icon(FOREST_PROTECTION),
        "antitoxin": antitoxin,
        "tank": tank,
    })
}

/// An armour piece's body part by its `hit_params` name.
fn armour_box(part: survarium::v026g::armour::BodyPart) -> &'static str {
    use survarium::v026g::armour::BodyPart as B;
    match part {
        B::Brain => "brain",
        B::Face => "face",
        B::Front => "front",
        B::Back => "back",
        B::LeftForearm => "left_forearm",
        B::RightForearm => "right_forearm",
        B::LeftArm => "left_arm",
        B::RightArm => "right_arm",
        B::LeftHip => "left_hip",
        B::RightHip => "right_hip",
        B::LeftFoot => "left_foot",
        B::RightFoot => "right_foot",
    }
}

/// An armour piece's hit type by its `hit_params` name.
fn armour_hit(hit: survarium::v026g::armour::HitType) -> &'static str {
    use survarium::v026g::armour::HitType as H;
    match hit {
        H::Ranged => "ranged",
        H::Slash => "slash",
        H::Explosive => "explosive",
        H::Fire => "fire",
        H::Radiation => "radiation",
        H::Shock => "shock",
        H::Toxic => "toxic",
    }
}

/// The worn items' isolation by slot (`hit_params/<box>/hit_types/<type>/armor`, the worn items'
/// added up, 0x33F2DD): each slot's pieces, alike pieces one button (their names, the first's
/// icon, each box's isolation against [`ISOLATED`] in its order, a box the piece has keys for
/// listed even at 0), and the isolation rolls its pieces can have: each grade's value and the
/// boxes its keys name. A roll adds to a key the piece has, never one it lacks
/// (`find_modifier_target` 0x2F1462).
fn isolation(lang: Lang) -> Vec<Value> {
    let dictionary = Dictionary::shared();
    let all = Modifications::shared();
    let boxes: Vec<&str> = damage::human()
        .parts
        .iter()
        .filter(|part| part.hit_box)
        .map(|part| part.name.as_str())
        .collect();
    // The rolls that add isolation: kind, value, the boxes they name, its glyph.
    let mut grades: Vec<(u8, f32, Vec<&str>, u32)> = Vec::new();
    for m in all.modifications.iter().filter(|m| m.rolls()) {
        let named: Vec<&str> = boxes
            .iter()
            .copied()
            .filter(|b| {
                m.modifiers.iter().any(|x| {
                    ISOLATED.iter().any(|hit| {
                        x.path == format!("hit_params/{b}/hit_types/{}/armor", hit.key())
                    })
                })
            })
            .collect();
        if !named.is_empty() {
            grades.push((m.kind, m.modifiers[0].value, named, m.shown.icon));
        }
    }
    grades.sort_by(|a, b| a.1.total_cmp(&b.1));
    survarium::v026g::armour::CATEGORIES
        .filter_map(|category| {
            let group = modifiers::Group::of(category)?;
            let mut pieces: Vec<Value> = Vec::new();
            let mut kinds = std::collections::BTreeSet::new();
            for piece in damage::armour().iter().filter(|piece| {
                in_game(piece.dict_id)
                    && dictionary
                        .item(piece.dict_id)
                        .is_some_and(|item| item.category == category)
            }) {
                kinds.extend(
                    grades
                        .iter()
                        .map(|g| g.0)
                        .filter(|&kind| modifiers::rolls_kind(piece.dict_id, kind)),
                );
                let mut iso = Map::new();
                for b in &boxes {
                    if ISOLATED.iter().any(|hit| {
                        piece
                            .typed
                            .iter()
                            .any(|(pb, t, _)| pb == b && t == hit.key())
                    }) {
                        iso.insert(
                            (*b).to_owned(),
                            json!(ISOLATED.map(|hit| piece.of_type(b, hit.key()))),
                        );
                    }
                }
                let any = piece.typed.iter().any(|(_, t, v)| {
                    *v != 0.0 && ZoneHit::parse(t).is_some_and(ZoneHit::anomalous)
                });
                if !any {
                    continue;
                }
                let name = modifiers::item_name(lang, piece.dict_id);
                let iso = Value::Object(iso);
                match pieces.iter_mut().find(|p| p["iso"] == iso) {
                    Some(p) => {
                        if let Some(names) = p["names"].as_array_mut() {
                            names.push(json!(name));
                        }
                    }
                    None => pieces.push(json!({
                        "iso": iso,
                        "names": [name],
                        "icon": dictionary
                            .item(piece.dict_id)
                            .and_then(|i| icons::url(IconSet::Item, &i.name)),
                    })),
                }
            }
            let rolls: Vec<Value> = grades
                .iter()
                .filter(|g| kinds.contains(&g.0))
                .map(|(_, value, named, icon)| json!({ "value": value, "boxes": named, "icon": icons::url(IconSet::Modifier, &icon.to_string()) }))
                .collect();
            (!pieces.is_empty() || !rolls.is_empty()).then(|| {
                json!({
                    "name": modifiers::text(lang, group.name_key()),
                    "icon": icons::url(IconSet::Group, &category.to_string()),
                    "pieces": pieces,
                    "rolls": rolls,
                })
            })
        })
        .collect()
}

/// What emptying each pool does, from its threshold at 0 (as the calculator tags its pools): a
/// lethal pool kills (affect 0, death); a leg's or an arm's breaks, with what its wound does (affects
/// 4 and 3, `leg_damage` for its seconds). A pool whose 0 does neither is not listed.
fn outcomes(lang: Lang) -> Map<String, Value> {
    let s = lang.tc("unit", "s");
    damage::human()
        .parts
        .iter()
        .filter(|part| !part.hit_box && part.health > 0.0)
        .filter_map(|part| {
            let zero = thresholds(&part.name).into_iter().find(|t| t.value == 0.0)?;
            let outcome = if zero.affects.contains(&0) {
                json!({ "kills": true })
            } else if zero.affects.contains(&4) {
                json!({ "kills": false, "note": lang.tf(
                    "no sprint, no jump for {time}",
                    &[("time", &modifiers::with_unit(&number(affect_s("leg_damage")), &s))],
                ) })
            } else if zero.affects.contains(&3) {
                json!({ "kills": false, "note": lang.t("wider spread; both: no aim, no grenades, no two-handed weapons") })
            } else {
                return None;
            };
            Some((part.name.clone(), outcome))
        })
        .collect()
}

/// The HUD doll's parts by pool (`flash/hud` `CriticalIndicator._bodyParts`: the exe feeds each
/// pool's health share at 0x2370E0, both hands and both legs alike).
const DOLL_POOLS: [(&str, &[&str]); 4] = [
    ("body", &["body"]),
    ("head", &["head"]),
    ("right_hand", &["lHand", "rHand"]),
    ("right_leg", &["lLeg", "rLeg"]),
];

/// The doll card's data: the HUD doll's figure, and for each pool on it its parts, its break point
/// (the HUD's yellow-to-red turn: the pool's `regeneration_threshold`, as the exe hands it to
/// `set_body_part_hp`), how far it regenerates, Full Recovery's reach, and what its thresholds do
/// (the Wounds card's lines: each with the share of health under which it holds, 0 at 0).
fn doll(lang: Lang) -> Value {
    let body = damage::human();
    let s = lang.tc("unit", "s");
    let raise: f32 = SkillsTree::shared()
        .skill(FULL_RECOVERY)
        .zip(skills_tree::modifier_index("engineer_use_time"))
        .map_or(0.0, |(skill, index)| {
            skill
                .levels
                .iter()
                .flatten()
                .filter(|&&(m, _)| m == index)
                .map(|&(_, v)| v)
                .sum()
        });
    let pools: Vec<Value> = DOLL_POOLS
        .iter()
        .filter_map(|(key, hud)| {
            let part = body.part(key)?;
            let name = pool_name(lang, key);
            let regen = part.regeneration(0, 0.0, 0.0, 0.0);
            let effects: Vec<Value> = thresholds(key)
                .iter()
                .filter_map(|t| {
                    let text = if t.value == 0.0 && t.affects.contains(&0) {
                        lang.tf("{0} at 0: death", &[("0", &name)])
                    } else if t.affects.contains(&4) {
                        lang.tf(
                            "{0} at 0: speed {1}; no sprint, no jump for {2}",
                            &[
                                ("0", &name),
                                ("1", &signed_percent(t.movement)),
                                ("2", &modifiers::with_unit(&number(affect_s("leg_damage")), &s)),
                            ],
                        )
                    } else if t.affects.contains(&3) {
                        lang.tf(
                            "{0} at 0: wider spread; both: no aim, no grenades, no two-handed weapons",
                            &[("0", &name)],
                        )
                    } else if t.movement != 0.0 && t.value > 0.0 {
                        lang.tf(
                            "{0} under {1}: speed {2}",
                            &[
                                ("0", &name),
                                ("1", &hp(part.health * t.value)),
                                ("2", &signed_percent(t.movement)),
                            ],
                        )
                    } else {
                        return None;
                    };
                    Some(json!({ "at": t.value, "text": text }))
                })
                .collect();
            Some(json!({
                "name": name,
                "hud": hud,
                "break": part.regeneration_threshold,
                "limit": regen.limit,
                "full": (regen.limit + raise).min(1.0),
                "effects": effects,
            }))
        })
        .collect();
    json!({
        "figure": crate::damage::doll_figure(),
        "pools": pools,
        "full_recovery": skill(lang, FULL_RECOVERY),
        "full_recovery_icon": artefacts::skill_icon(FULL_RECOVERY),
    })
}

/// A player the stats pages show (not banned, not a test bot, played): its account, name and
/// kills and deaths by match level.
pub(crate) struct Shown {
    pub id: u32,
    pub name: String,
    pub stats: LevelStats,
}

/// The players a room of each match level would hold in the team card: up to [`ROOM`] of the
/// players with the most kills and deaths at that level, each with its K/D there
/// (`LevelStats::kd_at`, what the lobby splits by), whether it is strong, and the sides the
/// lobby's own split ([`rooms::sides`], seed 0) deals them to.
fn teams(players: &[Shown]) -> Vec<Value> {
    const ROOM: usize = 8;
    (0..=matchmaking::highest_match_level())
        .filter_map(|level| {
            let level = level as u8;
            let mut here: Vec<&Shown> =
                players.iter().filter(|p| { let kd = p.stats.at(level); kd.kills + kd.deaths > 0 }).collect();
            here.sort_by_key(|p| { let kd = p.stats.at(level); std::cmp::Reverse(kd.kills + kd.deaths) });
            here.truncate(ROOM);
            (here.len() >= 2).then(|| {
                let parties: Vec<Party> =
                    here.iter().map(|p| Party::new(vec![(p.id, p.stats.kd_at(level))])).collect();
                let [a, b] = rooms::sides(&parties, ROOM / 2, level_stats::DEFAULT_KD, 0);
                json!({
                    "level": level,
                    "players": here.iter().map(|p| {
                        let kd = p.stats.kd_at(level);
                        json!({
                            "id": p.id,
                            "name": p.name,
                            "kd": kd.milli() as f64 / 1000.0,
                            "strong": kd >= level_stats::STRONG,
                            "side": if a.contains(&p.id) { 0 } else if b.contains(&p.id) { 1 } else { -1 },
                        })
                    }).collect::<Vec<_>>(),
                })
            })
        })
        .collect()
}

/// What a kill pays at each match level a match can have (`session` `pay`, `rewards`): silver
/// (the level's `money_k` × the server's money rate) and experience (`experience_k` × the
/// experience rate), as a match against players pays it.
fn pay_levels() -> Vec<[f64; 2]> {
    let rate = pay::money_rate();
    let experience = f64::from(pay::experience_rate());
    Dictionary::shared()
        .match_levels
        .iter()
        .enumerate()
        .take(usize::from(matchmaking::highest_match_level()) + 1)
        .map(|(level, row)| {
            let money = pay::multiplier(row.money_k) * f64::from(rate.at(level as u16)) / 100.0;
            [
                pay::cell(pay::SRP_KILL.money, money),
                pay::cell(
                    pay::SRP_KILL.experience,
                    pay::multiplier(row.experience_k) * experience,
                ),
            ]
        })
        .collect()
}

/// Whether a player can still have the item: no retired copy (`srp_retired`), as the other wiki
/// pages list them.
fn in_game(dict_id: u16) -> bool {
    Dictionary::shared()
        .item(dict_id)
        .is_some_and(|item| item.retired_for.is_none())
}

/// An item's lobby picture (`icons::url`, the wiki's item pages' own).
fn item_icon(dict_id: u16) -> Option<String> {
    Dictionary::shared()
        .item(dict_id)
        .and_then(|item| icons::url(IconSet::Item, &item.name))
}

/// The lobby's glyph of the modification kind whose rolls change `path` (the modifier atlas, as
/// the Modifiers page draws it).
fn roll_glyph(path: &str) -> Option<String> {
    Modifications::shared()
        .modifications
        .iter()
        .filter(|m| m.rolls())
        .find(|m| m.modifiers.first().is_some_and(|x| x.path == path))
        .and_then(|m| icons::url(IconSet::Modifier, &m.shown.icon.to_string()))
}

/// The Rattle of the game data, if it has one: its config, what a carried copy adds to its
/// carrier's quiet steps (`data/passive/srp_quiet_steps_modifier`), and its active's factors.
fn rattle() -> Option<(&'static artefact_data::ArtefactConfig, f32, RattleActive)> {
    artefact_data::all().iter().find_map(|a| match &a.effects {
        Effects::Rattle {
            quiet_steps,
            active,
        } => Some((a, *quiet_steps, *active)),
        _ => None,
    })
}

/// The quiet steps card's worked example: the item with the most quiet steps built in, and that
/// value.
fn quietest() -> Option<(u16, f32)> {
    Dictionary::shared()
        .items
        .iter()
        .filter(|item| in_game(item.dict_id))
        .map(|item| {
            (
                item.dict_id,
                loadouts::default_modifier(item.dict_id, QUIET_STEPS),
            )
        })
        .filter(|(_, value)| *value > 0.0 && *value < 1.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// The page's data for formulas.js: the weapons and their rounds (the engine's fields), the rolls
/// the cards toggle, the stagger, the player's stamina and weight, the regenerating pools, the
/// drugs, and the names of the skills and items the controls name.
fn data(lang: Lang, player: &Player, players: &[Shown]) -> String {
    let dictionary = Dictionary::shared();
    let ammo = damage::ammo();
    let mut weapons: Vec<Value> = Vec::new();
    for w in weapons::all() {
        if !in_game(w.dict_id) {
            continue;
        }
        let rounds: Vec<&str> = ammo
            .iter()
            .filter(|a| dictionary.compatible(w.dict_id, a.dict_id))
            .filter(|a| in_game(a.dict_id))
            .map(|a| a.name)
            .collect();
        if rounds.is_empty() {
            continue;
        }
        weapons.push(json!({
            "key": w.name,
            "name": modifiers::item_name(lang, w.dict_id),
            "icon": dictionary.item(w.dict_id).and_then(|i| icons::url(IconSet::Item, &i.name)),
            "class": dictionary
                .item(w.dict_id)
                .and_then(|i| modifiers::Group::of(i.category))
                .map_or_else(String::new, |g| modifiers::text(lang, g.name_key())),
            "level": item_params::item_params(w.dict_id).map_or(0, |p| p.item_level),
            "w": {
                "bullet_damage": w.bullet_damage,
                "bullet_pierce": w.bullet_pierce,
                "min_damage_amount": w.min_damage_amount,
                "max_damage_distance": w.max_damage_distance,
                "min_damage_distance": w.min_damage_distance,
                "srp_wall_pierce": 0.0,
            },
            "stopping_power": w.stopping_power,
            "rpm": w.rounds_per_minute,
            "stamina_damage": w.stamina_damage,
            "aim_time": w.aim_time,
            "chamber": if w.has_chamber { w.chamber_a_round_time } else { 0.0 },
            "reload": if w.reload_state == weapons::STATE_RELOAD_ROUNDS {
                w.reload_start_time + w.reload_time + w.reload_end_time
            } else {
                w.reload_time
            },
            "rounds": rounds,
            "shot": levels().shot_of.get(&w.dict_id),
        }));
    }
    weapons.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    let rounds: Map<String, Value> = ammo
        .iter()
        .map(|a| {
            (
                a.name.to_owned(),
                json!({
                    "name": modifiers::item_name(lang, a.dict_id),
                    "icon": dictionary.item(a.dict_id).and_then(|i| icons::url(IconSet::Item, &i.name)),
                    "level": item_params::item_params(a.dict_id).map_or(0, |p| p.item_level),
                    "k_damage": a.k_damage,
                    "k_arp": a.k_arp,
                    "k_min_damage_amount": a.k_min_damage_amount,
                    "k_max_damage_distance": a.k_max_damage_distance,
                    "k_min_damage_distance": a.k_min_damage_distance,
                    "k_power": a.k_power,
                    "k_stamina_damage": a.k_stamina_damage,
                    "chamber_k": a.chamber_time_k,
                    "srp_wall_pierce": round_wall_pierce(a.dict_id),
                    "muzzle_speed": a.muzzle_speed,
                    "air_resistance": a.air_resistance,
                    "buck_shot": a.buck_shot,
                    "distance": a.distance,
                }),
            )
        })
        .collect();
    // The worked example: the Vychlop with VPS at 60 m on a Zubr vest's chest, if the data has them.
    let example_gun = weapons::weapon_named(EXAMPLE_WEAPON)
        .filter(|w| {
            damage::ammo_named(EXAMPLE_ROUND)
                .is_some_and(|a| dictionary.compatible(w.dict_id, a.dict_id))
        })
        .map(|_| (EXAMPLE_WEAPON.to_owned(), EXAMPLE_ROUND.to_owned()))
        .unwrap_or_else(|| {
            let first = &weapons[0];
            (
                first["key"].as_str().unwrap_or_default().to_owned(),
                first["rounds"][0].as_str().unwrap_or_default().to_owned(),
            )
        });
    // The slowdown card's gun, if the data has it.
    let slow_gun = weapons
        .iter()
        .find(|w| w["key"] == SLOW_WEAPON)
        .map_or_else(
            || json!({ "weapon": example_gun.0, "round": example_gun.1 }),
            |w| json!({ "weapon": w["key"], "round": w["rounds"][0] }),
        );
    let example_armour = damage::armour_named(EXAMPLE_ARMOUR).map_or(0.3, |a| a.of("front"));
    let rolls = |path: &str| -> Vec<f32> {
        let mut values: Vec<f32> = Modifications::shared()
            .modifications
            .iter()
            .filter(|m| m.rolls())
            .filter_map(|m| {
                m.modifiers
                    .first()
                    .filter(|x| x.path == path)
                    .map(|x| x.value)
            })
            .collect();
        values.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        values
    };
    let spring = artefact_data::all().iter().find_map(|a| match &a.effects {
        Effects::Spring {
            active, aim_time, ..
        } => Some((
            a,
            active.stopping_power?.0,
            [
                aim_time.map_or(0.0, |m| m.0),
                active.aim_time.map_or(0.0, |m| m.0),
            ],
        )),
        _ => None,
    });
    let rattle = rattle();
    let body = damage::human();
    let mut pools: Vec<Value> = Vec::new();
    for part in body
        .parts
        .iter()
        .filter(|p| !p.hit_box && p.regeneration_speed > 0.0)
    {
        let name = pool_name(lang, &part.name);
        if pools.iter().any(|p| p["name"] == name) {
            continue;
        }
        let regen = part.regeneration(0, 0.0, 0.0, 0.0);
        pools.push(json!({
            "name": name,
            "health": part.health,
            "rate": regen.rate,
            "delay": regen.delay_s,
            "limit": regen.limit,
        }));
    }
    let pain_of = |name: &str| {
        drug(name).and_then(|(id, protections, config)| {
            let c = protections
                .iter()
                .find(|p| p.pool == "pain" && p.hit_type == "ranged")?
                .coefficient;
            Some((modifiers::item_name(lang, id), c, config, id))
        })
    };
    let painkiller = pain_of("painkiller");
    let relief = pain_of("blackmarket_medkit");
    let overdose = painkiller.as_ref().and_then(|(_, _, config, _)| {
        config
            .get("data")?
            .get("srp_overdose")?
            .get("toxic_per_sec")?
            .as_f32()
    });
    let value = json!({
        "weapons": weapons,
        "ammo": rounds,
        "example": {
            "weapon": example_gun.0,
            "round": example_gun.1,
            "distance": EXAMPLE_DISTANCE,
            "armour": example_armour,
            "slow": slow_gun,
        },
        "rolls": {
            "stopping": rolls("parameters/stopping_power"),
            "wall": rolls("parameters/srp_wall_pierce"),
            "spend": rolls("parameters/stamina_spending_speed_modifier"),
            "regen": rolls("parameters/health_regeneration_speed_modifier"),
            "reload": rolls("parameters/reload_time"),
            "reload_speed": rolls("parameters/reload_speed_modifier"),
            "blast": rolls("parameters/srp_blast_damage_modifier"),
            "stamina_hit": rolls("parameters/stamina_loss_on_hit_modifier"),
            "aim": rolls("parameters/aim_time"),
        },
        "roll_icons": {
            "stopping": roll_glyph("parameters/stopping_power"),
            "wall": roll_glyph("parameters/srp_wall_pierce"),
            "reload": roll_glyph("parameters/reload_time"),
            "aim": roll_glyph("parameters/aim_time"),
        },
        "stagger": { "cap": player.max_stagger, "window": player.stagger_s, "ramp": SLOW_RAMP_S },
        "spring": {
            "mod": spring.map_or(0.0, |s| s.1),
            "aim": spring.map_or([0.0, 0.0], |s| s.2),
        },
        // The Rattle: each carried copy's quiet steps, of the first `most`; its active's factors of
        // its carrier's steps and shots.
        "rattle": rattle.map(|(a, quiet, active)| json!({
            "name": artefacts::name(lang, a),
            "icon": item_icon(a.dict_id),
            "quiet": quiet,
            "most": RATTLES_COUNTED,
            "steps": active.steps.0,
            "shots": active.shots.0,
        })),
        // How far the steps of each gait and the shots are heard, and their levels.
        "sounds": {
            "cut": level_db(sounds::CUT),
            "steps": levels().steps.iter().map(|(_, heard)| heard.json()).collect::<Vec<_>>(),
            "shots": levels().shots.iter().map(Heard::json).collect::<Vec<_>>(),
        },
        "unflinching": UNFLINCHING_STEP,
        "metabolism": damage::METABOLISM_MS as f32 / 1000.0,
        "ranks": {
            "metabolism": ranks(METABOLISM),
            "unflinching": ranks(UNFLINCHING),
            "potent_painkiller": ranks(POTENT_PAINKILLER),
            "strong_bones": ranks(STRONG_BONES),
        },
        "strong_kd": level_stats::STRONG.milli() as f64 / 1000.0,
        "strong_bones": STRONG_BONES_STEP,
        "player": {
            "sprint": player.sprint,
            "run": player.run,
            "strafe": player.strafe,
            "breath_hold": player.breath_hold,
            "min_weight": player.min_weight,
            "max_weight": player.max_weight,
            "weight_speed": player.weight_speed,
            "weight_spend": player.weight_spend,
        },
        "pools": pools,
        "parts": parts(lang),
        "through": through(lang),
        "outcomes": outcomes(lang),
        "doll": doll(lang),
        "hazards": hazards(lang),
        "walls": crate::damage::walls()
            .iter()
            .map(|(name, armour)| json!({ "name": lang.t(name), "armour": armour }))
            .collect::<Vec<_>>(),
        "teams": teams(players),
        "grenade": damage::splash_named(GRENADE).map(|g| json!({
            "name": modifiers::item_name(lang, dictionary.item_named(GRENADE).map_or(0, |i| i.dict_id)),
            "radius": g.radius,
            "max": g.max_damage,
            "min": g.min_damage,
            // The pools its blast takes from (`splash_affected_bodies`), each once.
            "pools": g.affected.iter().filter_map(|&i| damage::human().parts.get(i)).filter(|p| p.health > 0.0)
                .map(|p| json!({ "key": p.name, "name": pool_name(lang, &p.name), "health": p.health })).collect::<Vec<_>>(),
        })),
        "pay": pay_levels(),
        "respawn": respawn(lang),
        "src": SOURCES.iter().map(|p| ((*p).to_owned(), sources(lang, p))).collect::<Map<String, Value>>(),
        "falls": falls(lang, player),
        "prices": (0..=15u8)
            .map(|level| {
                let all = Modifications::shared();
                [all.reroll.price(level), all.craft.price(level)]
            })
            .collect::<Vec<_>>(),
        "drugs": {
            "painkiller": painkiller.as_ref().map_or(1.0, |p| p.1),
            "painkiller_name": painkiller.as_ref().map_or_else(String::new, |p| p.0.clone()),
            "relief": relief.as_ref().map_or(1.0, |p| p.1),
            "relief_name": relief.as_ref().map_or_else(String::new, |p| p.0.clone()),
            // The painkiller's active time, and Potent Painkiller's by rank (`pain_duration_ms`).
            "painkiller_s": painkiller.as_ref().and_then(|p| p.2.get("data")?.get("activity_time_sec")?.as_f32()),
            "potent_s": POTENT_PAINKILLER_MS.iter().take(usize::from(ranks(POTENT_PAINKILLER)) + 1).map(|ms| ms / 1000.0).collect::<Vec<_>>(),
            "overdose": overdose.unwrap_or(0.0),
        },
        "names": {
            "unflinching": skill(lang, UNFLINCHING),
            "metabolism": skill(lang, METABOLISM),
            "full_recovery": skill(lang, FULL_RECOVERY),
            "potent_painkiller": skill(lang, POTENT_PAINKILLER),
            "strong_bones": skill(lang, STRONG_BONES),
            "painkiller": painkiller.as_ref().map_or_else(String::new, |p| p.0.clone()),
            "spring": spring.map_or_else(String::new, |s| artefacts::name(lang, s.0)),
        },
        "icons": {
            "unflinching": artefacts::skill_icon(UNFLINCHING),
            "metabolism": artefacts::skill_icon(METABOLISM),
            "potent_painkiller": artefacts::skill_icon(POTENT_PAINKILLER),
            "strong_bones": artefacts::skill_icon(STRONG_BONES),
            "painkiller": painkiller.as_ref().and_then(|p| item_icon(p.3)),
            "relief": relief.as_ref().and_then(|p| item_icon(p.3)),
            "spring": spring.and_then(|s| item_icon(s.0.dict_id)),
        },
    });
    // Data, not markup: no `<` of a name ends the element.
    value.to_string().replace('<', "\\u003c")
}

/// A sound's level in dB: 20 log10 of its gain, [`LEVEL_FLOOR_DB`] at the least.
fn level_db(gain: f32) -> f32 {
    if gain > 0.0 {
        (20.0 * gain.log10()).max(LEVEL_FLOOR_DB)
    } else {
        LEVEL_FLOOR_DB
    }
}

/// A sound on the steps card: how far it is heard outdoors ([`sounds::OUTDOORS`]), to a tenth of a
/// metre, and its level to a tenth of a dB every `step_m` metres from 0 to [`LEVEL_PAST`] times
/// that.
#[derive(Clone, Debug, PartialEq)]
struct Heard {
    reach_m: f64,
    step_m: f64,
    db: Vec<f64>,
}

impl Heard {
    fn of(sound: &Sound) -> Self {
        let reach_m = sound.reach_m(sounds::OUTDOORS);
        assert!(reach_m.is_finite(), "a sound heard at any distance, which no graph ends");
        let tenth = |x: f64| (x * 10.0).round() / 10.0 + 0.0;
        let reach_m = tenth(f64::from(reach_m));
        let step_m = (reach_m.max(1.0) * LEVEL_PAST / LEVEL_STEPS as f64 * 1e4).round() / 1e4;
        let db = (0..=LEVEL_STEPS)
            .map(|i| tenth(f64::from(level_db(sound.gain((i as f64 * step_m) as f32, sounds::OUTDOORS)))))
            .collect();
        Self { reach_m, step_m, db }
    }

    fn json(&self) -> Value {
        json!({ "reach": self.reach_m, "step": self.step_m, "db": self.db })
    }
}

/// The steps card's sounds, of the server's game data: each gait's step ([`sounds::steps`]), each
/// weapon's shot (its third view's), the weapons with one shot sharing it.
struct Levels {
    steps: Vec<(Gait, Heard)>,
    shots: Vec<Heard>,
    /// A weapon's shot in `shots`, by its dictionary id.
    shot_of: BTreeMap<u16, usize>,
}

impl Levels {
    fn step(&self, gait: Gait) -> &Heard {
        &self.steps.iter().find(|(g, _)| *g == gait).expect("every gait's step").1
    }
}

fn levels() -> &'static Levels {
    static SHARED: OnceLock<Levels> = OnceLock::new();
    SHARED.get_or_init(|| {
        let data = game_data::shared();
        let mut reader = sounds::Reader::new(data);
        let mut shots: Vec<Heard> = Vec::new();
        let mut shot_of = BTreeMap::new();
        for w in weapons::all().iter().filter(|w| in_game(w.dict_id)) {
            let path = &Dictionary::shared().item(w.dict_id).expect("a weapon of the dictionary").cfg_name;
            let config = game_data::config(data, path)
                .and_then(|c| c.ok_or_else(|| game_data::GameDataError(format!("no {path}"))))
                .expect("a weapon's config");
            let heard = Heard::of(&reader.shot(&config).expect("a weapon's shot reads"));
            let at = shots.iter().position(|h| *h == heard).unwrap_or_else(|| {
                shots.push(heard);
                shots.len() - 1
            });
            shot_of.insert(w.dict_id, at);
        }
        Levels {
            steps: sounds::steps().iter().map(|(gait, sound)| (*gait, Heard::of(sound))).collect(),
            shots,
            shot_of,
        }
    })
}

/// Metres to a tenth.
fn metres(lang: Lang, value: f32) -> String {
    let text = format!("{value:.1}");
    modifiers::with_unit(text.trim_end_matches('0').trim_end_matches('.'), &lang.tc("unit", "m"))
}

/// How far the others hear a player: each gait's step outdoors (the game's distance curves:
/// `survarium::v026g::sounds`); quiet steps play a step 1 / (1 - q) times as far from each
/// listener (exe patch 259), q the kit's sum and each carried Rattle's (of his first
/// [`RATTLES_COUNTED`]); an active Rattle's factors of his steps and shots (exe patch 59); one
/// worked example.
fn quiet_steps_card(lang: Lang) -> String {
    let reach = |gait| levels().step(gait).reach_m as f32;
    let mut lines = vec![
        lang.tf(
            "Others hear your steps up to {walk} walking, {sprint} sprinting, {crouch} crouching",
            &[
                ("walk", &metres(lang, reach(Gait::Walk))),
                ("sprint", &metres(lang, reach(Gait::Sprint))),
                ("crouch", &metres(lang, reach(Gait::Crouch))),
            ],
        ),
        lang.t("Quiet steps (the sum below): heard up to (1 − the sum) × that; the curve below shrinks the same way"),
    ];
    let rattle = rattle();
    if let Some((a, quiet, active)) = rattle {
        let factor = |f: f32| if f > 0.0 { format!("× {}", number(f)) } else { lang.t("not heard") };
        lines.push(lang.tf(
            "{rattle}: {quiet} quiet steps for each carried, at most {most}; active: steps {steps}, shots {shots}",
            &[
                ("rattle", &artefacts::name(lang, a)),
                ("quiet", &signed_percent(quiet)),
                ("most", &RATTLES_COUNTED.to_string()),
                ("steps", &factor(active.steps.0)),
                ("shots", &factor(active.shots.0)),
            ],
        ));
    }
    if let (Some((id, quiet)), Some((a, rattle_quiet, _))) = (quietest(), rattle) {
        lines.push(lang.tf(
            "Example: {item} ({quiet}) and a carried {rattle} ({rattle_quiet}): walking heard up to {reach} instead of {normal}",
            &[
                ("item", &modifiers::item_name(lang, id)),
                ("quiet", &signed_percent(quiet)),
                ("rattle", &artefacts::name(lang, a)),
                ("rattle_quiet", &signed_percent(rattle_quiet)),
                ("reach", &metres(lang, reach(Gait::Walk) * (1.0 - quiet - rattle_quiet))),
                ("normal", &metres(lang, reach(Gait::Walk))),
            ],
        ));
    }
    card(
        &modifiers::text(lang, "st_srp_quiet_steps"),
        &lines,
        "",
        Some("steps"),
    )
}

/// The page's body in `lang`.
pub(crate) fn body(lang: Lang, players: &[Shown]) -> String {
    let code = lang.code();
    let player = Player::read();
    let s = lang.tc("unit", "s");
    let secs = |value: f32| modifiers::with_unit(&number(value), &s);
    let body = damage::human();
    let regenerating = body.part("body").expect("the body pool");
    let body_regen = regenerating.regeneration(0, 0.0, 0.0, 0.0);

    let damage_cards = [
        card(
            &lang.t("Damage"),
            &[
                lang.t("Full damage up to the weapon's range, then down with the bullet's speed to its minimum"),
                lang.t("After armour = damage × (1 − (armour − penetration))"),
                lang.t("Armour: every worn item on the part hit, added; penetration: the same at any distance"),
            ],
            "",
            Some("bullet"),
        ),
        card(
            &lang.t("Walls"),
            &[
                lang.t("Through a wall: damage, penetration and speed × the share it keeps"),
                lang.t("Stopped when penetration is not above the wall's armour ÷ (1 + the weapon's and the round's wall penetration)"),
            ],
            "",
            Some("walls"),
        ),
        card(
            &lang.t("Body parts"),
            &[lang.t("A hit: damage after armour × the part's share into its pool, and × its pain share into pain; the painkillers cut the pain share")],
            &routes(lang),
            Some("parts"),
        ),
        card(&lang.t("One bullet, two parts"), &[], "", Some("through")),
    ];

    let (pool_table, shown) = pools(lang);
    let health_cards = [
        card(
            &lang.t("Pools"),
            &[],
            &format!(
                "{pool_table}<small>{}</small>",
                escape(&lang.t("†: lethal at 0"))
            ),
            None,
        ),
        card(&lang.t("Wounds"), &wounds(lang, &shown), "", None),
        card(
            &lang.t("Body doll colours"),
            &[lang.t("The HUD colours a part by its pool's health: none when full, orange down to its regeneration limit, then to red at 0")],
            "",
            Some("doll"),
        ),
        card(
            &lang.t("Regeneration"),
            &[lang.tf(
                "+{rate} HP/s × (1 + the sum below), from {delay} after the last hit",
                &[
                    ("rate", &hp(body_regen.rate)),
                    ("delay", &secs(body_regen.delay_s)),
                ],
            )],
            "",
            Some("regeneration"),
        ),
    ];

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
            &lang.t("after the last hit that hurt")
        ),
        sprint(
            &lang.t("Stamina 0"),
            &format!("→ {}", number(player.low_until)),
            &lang.t("no jump, no breath hold"),
        ),
        sprint(
            &lang.t("Leg 0"),
            &secs(affect_s("leg_damage")),
            &lang.t("no jump")
        ),
    );
    let movement_cards = [
        card(
            &lang.t("Slowdown from hits"),
            &[
                lang.tf(
                    "Each hit that hurts through armour adds the weapon's stopping power × the round's factor; the hits of the last {window} add up, at most {cap}",
                    &[("window", &secs(player.stagger_s)), ("cap", &percent(player.max_stagger))],
                ),
                lang.tf(
                    "Any slow ends a sprint; running forward slows at once, strafing, backwards, aimed or crouched over {ramp}",
                    &[("ramp", &secs(SLOW_RAMP_S))],
                ),
                // Counted on one replayed match (stagger_and_legs.md, "Counted"): single hits
                // of any size, the other gaits' a median.
                lang.tf(
                    "Measured: running forward drops to {forward} of its speed at once; the other gaits slide to {under} by +{slide}; all back to full by +{back}",
                    &[
                        ("forward", &percent(0.664)),
                        ("under", &percent(0.815)),
                        ("slide", &secs(0.35)),
                        ("back", &secs(0.85)),
                    ],
                ),
            ],
            "",
            Some("slow"),
        ),
        card(
            &lang.t("No sprint"),
            &[],
            &format!(
                "{no_sprint}<p class=f>{}</p>",
                escape(&lang.t("Also: at your carry limit, a battery or the hunt's artefact in hand, aiming, firing, crouching or walking back"))
            ),
            None,
        ),
        quiet_steps_card(lang),
        card(
            &lang.t("Weight"),
            &[
                lang.t("Weight = each item's weight × (1 + its weight rolls) × how many; a round weighs its clip's weight ÷ the clip's size, in the weapon too"),
                lang.tf(
                    "Limit = {max} kg + the picks below; t = (weight − {min}) ÷ (limit − {min}), from 0 to 1",
                    &[
                        ("min", &number(player.min_weight)),
                        ("max", &number(player.max_weight)),
                    ],
                ),
                lang.tf(
                    "Speed {speed} × (1 + the cuts below) × t; sprint stamina × (1 + {spend} × t); at the limit no sprint",
                    &[
                        ("speed", &signed_percent(player.weight_speed)),
                        ("spend", &number(player.weight_spend)),
                    ],
                ),
            ],
            "",
            Some("weight"),
        ),
    ];

    let stamina_cards = [
        card(
            &lang.t("Stamina"),
            &[lang.tf(
                "Sprint −{sprint} a second, jump −{jump}; back +{regen} a second, {pause} after the last use",
                &[
                    ("sprint", &number(player.sprint)),
                    ("jump", &number(player.jump)),
                    ("regen", &number(player.regeneration)),
                    ("pause", &secs(STAMINA_PAUSE_S)),
                ],
            )],
            "",
            Some("stamina"),
        ),
        card(
            &lang.t("Stamina damage"),
            &[lang.t("A hit: the weapon's stamina damage × the round's factor × (1 − your protection), once a bullet")],
            "",
            Some("stamina_hit"),
        ),
    ];

    let modification_cards = [card(
        &lang.t("Stacking"),
        &[
            lang.t(
                "Everything on one stat adds up first, then applies once: value × (1 + the sum)",
            ),
            lang.t("A weapon's own rolls first, then gear, skills and artefacts"),
        ],
        &format!(
            "<p class=f><a href=\"{}?lang={code}\">{}</a></p>",
            crate::wiki::MODIFIERS,
            escape(&lang.t("Modifiers"))
        ),
        None,
    )];

    let antitoxin = drug("antitoxin").map_or_else(
        || (String::new(), None),
        |(id, _, _)| (modifiers::item_name(lang, id), item_icon(id)),
    );
    let mut medicine_cards = vec![
        card(
            &lang.t("Healing"),
            &[lang.t("Its total over its active time, after its use time")],
            &line_with_icons(
                &lang.tf(
                    "A bullet that takes health ends the heal; not {0}'s",
                    &[("0", &antitoxin.0)],
                ),
                &[antitoxin],
            ),
            None,
        ),
        card(
            &lang.t("Pain protection"),
            &[lang.t("Pain taken × each drug's factor")],
            "",
            Some("pain"),
        ),
    ];
    let painkiller = drug("painkiller");
    let overdose = painkiller.as_ref().and_then(|(_, _, config)| {
        config
            .get("data")?
            .get("srp_overdose")?
            .get("toxic_per_sec")?
            .as_f32()
    });
    if let (Some(rate), Some((painkiller_id, _, _)), Some((relief_id, _, _))) =
        (overdose, &painkiller, drug("blackmarket_medkit"))
    {
        medicine_cards.push(card(
            &lang.t("Overdose"),
            &[],
            &line_with_icons(
                &lang.tf(
                    "{painkiller} and {relief}'s relief at once: −{rate} infection a second",
                    &[
                        ("painkiller", &modifiers::item_name(lang, *painkiller_id)),
                        ("relief", &modifiers::item_name(lang, relief_id)),
                        ("rate", &hp(rate)),
                    ],
                ),
                &[
                    (
                        modifiers::item_name(lang, *painkiller_id),
                        item_icon(*painkiller_id),
                    ),
                    (modifiers::item_name(lang, relief_id), item_icon(relief_id)),
                ],
            ),
            Some("overdose"),
        ));
    }

    let link = |path: &str, text: &str| {
        format!(
            "<p class=f><a href=\"{path}?lang={code}\">{}</a></p>",
            escape(text)
        )
    };
    let weapon_cards = [
        card(
            &lang.t("Spread and recoil"),
            &[
                lang.t("Spread = the weapon's + your stance's + the shots' bloom; fully aimed, the weapon's only"),
                lang.t("Each shot kicks the view; held fire stacks the kicks before the gun pulls back"),
            ],
            &link(crate::wiki::SIMULATORS, &lang.t("Simulators")),
            None,
        ),
        card(
            &lang.t("Reload"),
            &[
                lang.t("Reload = reload time × (1 + the weapon's roll) ÷ (1 + the sum below)"),
                lang.t("Chambering × the round's factor"),
            ],
            "",
            Some("reload"),
        ),
        card(
            &lang.t("Aim time"),
            &[lang.t("Aim time = the weapon's × (1 + its roll) × (1 + the sum below)")],
            "",
            Some("aim"),
        ),
        card(
            &lang.t("Breath hold"),
            &[lang.tf(
                "Breath hold {hold} × (1 + the sum below); held to the end or hurt: out of breath, no new hold for {wait}",
                &[("hold", &secs(player.breath_hold)), ("wait", &secs(player.out_of_breath))],
            )],
            "",
            Some("breath"),
        ),
        card(
            &lang.t("Sway"),
            &[lang.t("Sway × (1 + the sum below)")],
            "",
            Some("sway"),
        ),
    ];

    let grenade = damage::splash_named(GRENADE);
    let mut blast_cards = Vec::new();
    if let Some(g) = grenade {
        blast_cards.push(card(
            &lang.t("Grenade"),
            &[lang.tf(
                "Damage falls evenly from {max} at the centre to {min} at {radius}; armour does not stop it",
                &[
                    ("max", &hp(g.max_damage)),
                    ("min", &hp(g.min_damage)),
                    ("radius", &modifiers::with_unit(&number(g.radius), &lang.tc("unit", "m"))),
                ],
            )],
            "",
            Some("grenade"),
        ));
    }
    blast_cards.push(card(
        &lang.t("Anomalies"),
        &[
            lang.t(
                "Damage a second × (1 − (isolation − the zone's piercing)), on each part it hits",
            ),
            lang.t("Toxins and radiation go to infection; the rest to the part's pools and pain"),
        ],
        "",
        Some("zones"),
    ));
    blast_cards.push(card(
        &lang.t("Falls"),
        &[lang.tf(
            "From {safe}: damage to both feet, up to {most} each from {fatal}",
            &[
                (
                    "safe",
                    &modifiers::with_unit(&number(player.safe_fall), &lang.tc("unit", "m")),
                ),
                (
                    "fatal",
                    &modifiers::with_unit(&number(player.fatal_fall), &lang.tc("unit", "m")),
                ),
                ("most", &hp(player.fall_damage)),
            ],
        )],
        "",
        Some("fall"),
    ));

    let match_cards = [
        card(
            &lang.t("Teams"),
            &[lang.tf(
                "Strength = kills ÷ deaths at the match's level; strong players ({kd} and more) split evenly",
                &[("kd", &number(level_stats::STRONG.milli() as f32 / 1000.0))],
            )],
            "",
            Some("teams"),
        ),
        card(
            &lang.t("Respawn"),
            &[
                lang.tf(
                    "Respawn = the mode's time × (1 + the sum below), up to the next {step}",
                    &[("step", &secs(RESPAWN_STEP_S))],
                ),
                lang.tf(
                    "Spawn protection {time}; firing ends it",
                    &[("time", &protection(lang))],
                ),
            ],
            &link(crate::modes::PATH, &lang.t("Modes")),
            Some("respawn"),
        ),
        card(
            &lang.t("Pay"),
            &[lang.tf(
                "A kill: silver × the match level's factor; staying to the end: +{finish}",
                &[("finish", &skills::thousands(lang, pay::FINISH_SILVER))],
            )],
            "",
            Some("pay"),
        ),
    ];

    // A kind's grades' chances, from the drop weights of the stopping power rolls (every
    // three-grade kind has the same).
    let mut weights: Vec<(f32, f32)> = Modifications::shared()
        .modifications
        .iter()
        .filter(|m| {
            m.rolls()
                && m.modifiers
                    .first()
                    .is_some_and(|x| x.path == "parameters/stopping_power")
        })
        .map(|m| (m.modifiers[0].value, m.drop_weight))
        .collect();
    weights.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f32 = weights.iter().map(|w| w.1).sum();
    let chances: Vec<String> = weights
        .iter()
        .map(|w| percent((w.1 / total * 100.0).round() / 100.0))
        .collect();
    let item_cards = [
        card(
            &lang.t("Rolls"),
            &[
                lang.tf(
                    "At most {n} an item, one of a kind",
                    &[("n", &modifications::MAX_RANK)],
                ),
                lang.tf(
                    "{n} grades a kind, weakest first: {chances}",
                    &[("n", &chances.len()), ("chances", &chances.join(" · "))],
                ),
            ],
            &link(crate::wiki::MODIFIERS, &lang.t("Modifiers")),
            None,
        ),
        card(
            &lang.t("Prices"),
            &[lang.tf(
                "Selling pays {share} of the price",
                &[("share", &percent(sell_share()))],
            )],
            "",
            Some("prices"),
        ),
        card(
            &lang.t("Sets"),
            &[lang.t("Every piece of a set worn: the set's bonus, on top of the rolls")],
            &link(
                &format!("{}#armour-sets", crate::wiki::EQUIPMENT),
                &lang.t("Equipment"),
            ),
            None,
        ),
    ];

    let sections = [
        ("damage", lang.t("Damage"), &damage_cards[..]),
        ("weapons", lang.t("Weapons"), &weapon_cards[..]),
        ("health", lang.t("Health"), &health_cards[..]),
        ("movement", lang.t("Movement"), &movement_cards[..]),
        ("stamina", lang.t("Stamina"), &stamina_cards[..]),
        ("medicine", lang.t("Medicine"), &medicine_cards[..]),
        ("blasts", lang.t("Grenades and zones"), &blast_cards[..]),
        (
            "modifications",
            lang.t("Modifications"),
            &modification_cards[..],
        ),
        ("match", lang.t("Match"), &match_cards[..]),
        ("items", lang.t("Items"), &item_cards[..]),
    ];
    let index: String = sections
        .iter()
        .map(|(id, title, _)| format!("<a href=\"#{id}\">{}</a>", escape(title)))
        .collect();
    let cards: String = sections
        .iter()
        .map(|(id, title, cards)| section(id, title, cards))
        .collect();
    format!(
        "<p class=breadcrumb><a href=\"/wiki?lang={code}\">{}</a> / {}</p>\
         <div class=wiki-heading><div><h1>{}</h1></div></div>\
         <div class=formula-index>{index}</div>{cards}\
         <script type=\"application/json\" id=\"page-words\">{}</script>\
         <script type=\"application/json\" id=\"formulas-data\">{}</script>\
         <script src=\"{}\" defer></script><script src=\"{}\" defer></script>",
        escape(&lang.t("Wiki")),
        escape(&lang.t("Formulas")),
        escape(&lang.t("Formulas")),
        SCRIPT.words(lang),
        data(lang, &player, players),
        crate::versioned(ENGINE_PATH).expect("the engine is served"),
        crate::versioned(SCRIPT_PATH).expect("the page's script is served"),
    )
}

/// The page's files: the damage calculator's engine and the page's script.
pub(crate) fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    const JS: &str = "text/javascript; charset=utf-8";
    match path {
        ENGINE_PATH => Some((JS, ENGINE)),
        SCRIPT_PATH => Some((JS, SCRIPT.source())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_has_every_card() {
        for lang in Lang::ALL {
            let page = body(lang, &[]);
            for id in [
                "damage",
                "weapons",
                "health",
                "movement",
                "stamina",
                "medicine",
                "blasts",
                "modifications",
                "match",
                "items",
            ] {
                assert!(
                    page.contains(&format!("<section class=formulas id={id}>")),
                    "{lang:?}: {id}"
                );
            }
            for fx in [
                "teams",
                "parts",
                "respawn",
                "fall",
                "aim",
                "breath",
                "sway",
                "doll",
                "bullet",
                "walls",
                "regeneration",
                "slow",
                "weight",
                "stamina",
                "stamina_hit",
                "pain",
                "reload",
                "pay",
                "prices",
                "through",
                "zones",
            ] {
                assert!(page.contains(&format!("data-fx={fx}>")), "{lang:?}: {fx}");
            }
            assert!(page.contains("class=formula-trio"));
            let shown = page.split("<script").next().unwrap();
            let key = shown
                .find("st_")
                .map(|at| &shown[at..(at + 60).min(shown.len())]);
            assert!(
                key.is_none(),
                "{lang:?}: a game text left as its key: {key:?}"
            );
        }
    }

    #[test]
    fn the_data_is_the_game_datas_and_the_files_are_served() {
        let page = body(Lang::En, &[]);
        let json = page
            .split_once("id=\"formulas-data\">")
            .and_then(|(_, rest)| rest.split_once("</script>"))
            .unwrap()
            .0;
        let data: Value = serde_json::from_str(json).unwrap();
        let player = Player::read();
        assert_eq!(
            data["stagger"]["cap"].as_f64().unwrap() as f32,
            player.max_stagger
        );
        let weapons = data["weapons"].as_array().unwrap().len();
        assert!(weapons > 20, "{weapons}");
        let example = &data["example"];
        let weapon = data["weapons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["key"] == example["weapon"])
            .unwrap();
        assert!(
            weapon["rounds"]
                .as_array()
                .unwrap()
                .contains(&example["round"])
        );
        assert!(
            data["ammo"]
                .get(example["round"].as_str().unwrap())
                .is_some()
        );
        assert!(data["rolls"]["wall"].is_array() && data["rolls"]["regen"].is_array());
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
        for path in [ENGINE_PATH, SCRIPT_PATH] {
            let (_, bytes) = file(path).unwrap();
            assert!(!bytes.is_empty());
            assert!(page.contains(&format!("{path}?v=")), "{path}");
        }
    }

    /// The exe patches' numbers the page shows are the patches' own. Their sources build into the
    /// exe, which no crate of srp links, so this reads them: a retune there fails here until the
    /// page's number follows.
    #[test]
    fn the_patch_numbers_are_the_patches() {
        const MEDICAL: &str =
            include_str!("../../../client-patches/rust/patches/src/medical_skills.rs");
        const ARTEFACT: &str =
            include_str!("../../../client-patches/rust/patches/src/artefact_skills.rs");
        for (source, needle) in [
            (
                MEDICAL,
                format!("native * (1.0 + f32::from(self.bones) * {STRONG_BONES_STEP})"),
            ),
            (
                MEDICAL,
                format!("native * (1.0 - f32::from(self.unflinching) * {UNFLINCHING_STEP})"),
            ),
            (
                MEDICAL,
                format!(
                    "const PAIN_DURATION_MS: [f32; {}] = {POTENT_PAINKILLER_MS:?};",
                    POTENT_PAINKILLER_MS.len()
                ),
            ),
            (
                MEDICAL,
                format!(
                    "native.saturating_sub(u32::from(self.metabolism) * {})",
                    damage::METABOLISM_MS
                ),
            ),
            (
                ARTEFACT,
                format!("pub const ARMOUR: f32 = {RESISTANCE_STEP};"),
            ),
        ] {
            assert!(
                source.contains(&needle),
                "the patch no longer has `{needle}`: the page's number must follow"
            );
        }
    }

    /// Regeneration is health a second, the same for a pool of any maximum (`body_part::regenerate`
    /// 0x32A4B0: elapsed ms x rate x 0.001 at 0x32A598, up to the maximum x the limit;
    /// `BodyPart::regeneration`, the lobby's rule): the pools' table shows the rate itself.
    #[test]
    fn regeneration_is_health_a_second() {
        let page = body(Lang::En, &[]);
        for name in ["body", "head"] {
            let part = damage::human().part(name).unwrap();
            let regen = part.regeneration(0, 0.0, 0.0, 0.0);
            let row = format!(
                "<th>{} †</th><td>{}</td><td>+{}</td>",
                pool_name(Lang::En, name),
                hp(part.health),
                hp(regen.rate)
            );
            assert!(page.contains(&row), "{row}");
        }
    }
}
