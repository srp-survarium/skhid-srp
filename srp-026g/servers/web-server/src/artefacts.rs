//! The wiki's artefacts, `/wiki/artefacts` on the 0.26g site: every artefact of the game data
//! with what it gives carried (its passive) and fired (its active), its active time, cooldown and
//! weight, its skill of the artefact tree, the rules of carrying several (docs/notes/artefacts.md,
//! exe patches 54 and 109), and what each activation leaves of its power (the wear rule,
//! [`ArtefactWear`]; docs/notes/artefacts.md "Wear from activation"): each kind's numbers after
//! 0 to [`ACTIVATIONS`] activations, and how fast the Pilgrim container gives it back. Each rate
//! is shown with how long it takes: a heal to full, a cloud to kill, a cooldown to the next press.
//! Made from the server's own game data ([`survarium::v026g::artefacts`], the body, the drugs,
//! the items' built-in modifiers, the skills tree), so it is the release's. The names are the
//! game's: its pickup hint names each artefact.

use std::fmt::Write;

use binary_config_parser::tree::ConfigValue;
use mapdata::project::Damage as ZoneDamage;
use srp_validate::world::{Artefact as Kind, ArtefactWear, WearRate};
use survarium::v026g::armour::BodyPart;
use survarium::v026g::artefacts::{
    self, Affine, ArtefactConfig, Cloud, Effects, Modifier, Pool, Reduction, Regeneration, Volume,
};
use survarium::v026g::damage;
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts;
use survarium::v026g::localization;
use survarium::v026g::skills::SkillsTree;

use crate::icons::IconSet;
use crate::modifiers::{self, number};
use crate::{Lang, equipment, escape, formulas, skills};

/// The page's address.
pub(crate) const PATH: &str = "/wiki/artefacts";

/// Each kind's skill of the artefact tree (exe patch 109: Spring II, Onyx II, Larkspur II, Coil II, Sponge II, Rattle II).
fn own_skill(kind: Kind) -> u16 {
    match kind {
        Kind::Rattle => 543,
        Kind::Sponge => 536,
        Kind::Coil => 535,
        Kind::Spring => 531,
        Kind::Onyx => 532,
        Kind::Lifebone => 533,
    }
}

/// The artefact tree's other skills that change how artefacts are found, carried or fired
/// (docs/notes/artefact-skills.md): Quick Hands, Sense of Nature, Knowledge of Artifacts,
/// Artifact Sight, Gifts of Nature, Keeper of the Artifacts, Artifact Container, Courier,
/// Resonance, Cascade.
const SKILLS: [u16; 10] = [501, 503, 512, 513, 514, 521, 522, 534, 541, 542];

/// An artefact's name in `lang`: its pickup hint's first sentence without the language's word
/// for an artefact ("Onyx artifact.", "Артефакт Оникс."); a language without the text has the
/// English one. The dictionary's name if neither says it.
pub(crate) fn name(lang: Lang, artefact: &ArtefactConfig) -> String {
    match artefact.kind {
        Kind::Sponge => return modifiers::text(lang, "st_artefact_sponge_name"),
        Kind::Rattle => return modifiers::text(lang, "st_artefact_rattle_name"),
        Kind::Coil => return modifiers::text(lang, "st_artefact_coil_name"),
        _ => {}
    }
    let said = |lang: Lang| {
        let hint = localization::text(modifiers::language(lang), &artefact.pickup_hint)?;
        let first = hint.trim().split('.').next()?.trim();
        let name = match lang {
            Lang::En => first.strip_suffix(" artifact"),
            Lang::Hu => first.strip_suffix(" artefaktum"),
            Lang::Fi => first.strip_suffix("-artefakti"),
            Lang::Uk | Lang::Ru => first.strip_prefix("Артефакт "),
            Lang::Be => first.strip_prefix("Артэфакт "),
            Lang::Pt => first.strip_prefix("Artefato "),
            Lang::Pl | Lang::Sr | Lang::Cs | Lang::Hr => first.strip_prefix("Artefakt "),
            Lang::De => {
                let rest = first.strip_prefix("Das ").unwrap_or(first);
                rest.strip_prefix("Artefakt ")
                    .map(|rest| rest.strip_prefix("der ").unwrap_or(rest))
            }
        }?;
        Some(name.trim().to_owned()).filter(|name| !name.is_empty())
    };
    said(lang).or_else(|| said(Lang::En)).unwrap_or_else(|| {
        Dictionary::shared()
            .item(artefact.dict_id)
            .map_or_else(String::new, |item| item.name.clone())
    })
}

/// The activations the power tables go to: 0 to 10 (10.7 % left after the tenth).
const ACTIVATIONS: u16 = 10;

/// The Artifact-master's name key (`artefact_booster`, item 344): its holder's copies keep 90 %.
const ARTEFACT_MASTER: &str = "st_artefact_booster_name";

/// The kit modifier of the Pilgrim container's restoration (exe patch 109; artefacts.md
/// "Restoration"): the share of full power a holder's resting copies get back a second.
const RESTORE: &str = "srp_artefact_restore_modifier";

/// The drug the Sponge's toxin heal is measured against.
const ANTITOXIN: &str = "antitoxin";

/// Health as the page shows it (the game's 1.0 is 100 HP).
fn health(lang: Lang, value: f32) -> String {
    modifiers::with_unit(&number(value * 100.0), &lang.tc("unit", "HP"))
}

/// Health a second (the game's 1.0 is 100 HP).
fn health_rate(lang: Lang, value: f32) -> String {
    modifiers::with_unit(&number(value * 100.0), &lang.tc("unit", "HP/s"))
}

fn metres(lang: Lang, value: f32) -> String {
    modifiers::with_unit(&number(value), &lang.tc("unit", "m"))
}

/// A time: seconds, or whole minutes and seconds from a minute on.
fn time(lang: Lang, seconds: f32) -> String {
    let s = lang.tc("unit", "s");
    if seconds < 60.0 {
        return modifiers::with_unit(&number(seconds), &s);
    }
    let whole = seconds.round() as u32;
    let minutes = modifiers::with_unit(&(whole / 60).to_string(), &lang.tc("unit", "min"));
    match whole % 60 {
        0 => minutes,
        rest => format!("{minutes} {}", modifiers::with_unit(&rest.to_string(), &s)),
    }
}

/// The Sponge's toxin heal as its pool runs it: the pool's own speed, delay and limit
/// (`human_hit_params`), each `(x + add) x mul` of the Sponge's (exe patch 59 links its passive
/// as a Lifebone's, callback 0x312590): health a second, the delay after a hit, and the seconds
/// from empty to its limit. None for a body without the pool or a pool it does not heal.
fn toxin_heal(toxins: &Regeneration, charge: f32) -> Option<(f32, f32, f32)> {
    let pool = damage::human().part(toxins.pool.key())?;
    let at = |own: f32, Affine { add, mul }: Affine| (own + add) * mul;
    let rate = at(pool.regeneration_speed, Affine { add: toxins.speed.add * charge, ..toxins.speed });
    let delay = at(pool.regeneration_timeout, toxins.delay).max(0.0);
    let limit = at(pool.regeneration_threshold, toxins.limit).min(1.0);
    (rate > 0.0 && limit > 0.0).then(|| (rate, delay, pool.health * limit / rate))
}

/// The antitoxin's heal of `pool` a second (its `influences` over its active time,
/// docs/notes/medicines.md) and its name.
fn antitoxin(lang: Lang, pool: Pool) -> Option<(String, f32)> {
    let (id, _, config) = formulas::drug(ANTITOXIN)?;
    let data = config.get("data")?;
    let seconds = data.get("activity_time_sec")?.as_f32()?;
    let amount: f32 = data
        .get("influences")?
        .children()
        .into_iter()
        .filter(|row| row.get("body_part").and_then(ConfigValue::as_str) == Some(pool.key()))
        .filter_map(|row| row.get("amount")?.as_f32())
        .sum();
    (seconds > 0.0 && amount > 0.0).then(|| (modifiers::item_name(lang, id), amount / seconds))
}

/// The cloud as a map's damage zone of the same keys, whose rule its rate is
/// (`damage_zone_core::hit_objects` 0x319AF0).
fn zone(cloud: &Cloud) -> ZoneDamage {
    ZoneDamage {
        max_hit: cloud.max_hit,
        armor_piercing: cloud.armor_piercing,
        interval_ms: cloud.interval_ms,
        continuous: cloud.continuous,
        parts: u8::try_from(cloud.pools.len()).unwrap_or(u8::MAX),
        part_names: cloud
            .pools
            .iter()
            .map(|pool| pool.key().to_owned())
            .collect(),
        hit_curve: cloud.hit_curve.clone(),
    }
}

/// The Pilgrim container's restoration: the first item in the game whose built-in [`RESTORE`]
/// gives power back, and that share of full power a second.
fn restoration() -> Option<(u16, f32)> {
    Dictionary::shared()
        .items
        .iter()
        .find_map(|item| {
            let share = loadouts::default_modifier(item.dict_id, RESTORE);
            (share > 0.0).then_some((item.dict_id, share))
        })
}

/// What a kind's effect lines are for.
#[derive(Clone, Copy, PartialEq)]
enum View {
    /// The artefact table: everything a fresh copy does, at most two decimals.
    Card,
    /// A row of a power table: only what wears, at a copy's power (`0..=1`), one decimal.
    Wear(f32),
}

impl View {
    fn power(self) -> f32 {
        match self {
            Self::Card => 1.0,
            Self::Wear(power) => power,
        }
    }

    fn number(self, value: f32) -> String {
        match self {
            Self::Card => number(value),
            Self::Wear(_) => {
                let text = format!("{value:.1}");
                text.trim_end_matches('0').trim_end_matches('.').to_owned()
            }
        }
    }

    /// A signed percentage of `fraction`.
    fn percent(self, fraction: f32) -> String {
        let sign = if fraction > 0.0 { "+" } else { "" };
        format!("{sign}{}%", self.number(fraction * 100.0))
    }

    /// A player modifier's change at this power (a worn Spring's node is its value times the
    /// power, the patch's `spring_value`): a percentage, or the factor `max(0, 1 + v)` when the
    /// fresh copy's is no share (stamina regeneration ×6), so a column keeps one form.
    fn modifier(self, Modifier(full): Modifier) -> String {
        let value = full * self.power();
        if full.abs() < 1.0 {
            self.percent(value)
        } else {
            format!("×{}", number((1.0 + value).max(0.0)))
        }
    }

    /// Stamina use at this power: the game floors spending at none, so a worn copy saves its
    /// power's share of all of it (the patch's `spring_value` of index 19: the config's -5
    /// counts as -1).
    fn spending(self, Modifier(full): Modifier) -> String {
        let value = match self {
            Self::Card => full,
            Self::Wear(power) => full.max(-1.0) * power,
        };
        format!("×{}", number((1.0 + value).max(0.0)))
    }

    /// `(x + add) × mul` at this power: `x + ((x + add) × mul - x) × power` (the patch's
    /// `at_power` of an Onyx's damage and piercing and a Lifebone's regeneration), written again
    /// as `(x + add') × mul'`.
    fn affine(self, Affine { add, mul }: Affine) -> Affine {
        let power = self.power();
        let worn = 1.0 + (mul - 1.0) * power;
        if power == 1.0 || worn == 0.0 {
            return Affine { add, mul };
        }
        Affine {
            add: add * mul * power / worn,
            mul: worn,
        }
    }
}

/// `(x + add) × mul` of health at `view`'s power: its terms that change something.
fn affine(lang: Lang, view: View, full: Affine) -> String {
    let Affine { add, mul } = view.affine(full);
    let mut terms = Vec::new();
    if add != 0.0 {
        let sign = if add > 0.0 { "+" } else { "" };
        terms.push(format!(
            "{sign}{} {}",
            view.number(add * 100.0),
            lang.tc("unit", "HP")
        ));
    }
    if mul != 1.0 {
        terms.push(view.percent(mul - 1.0));
    }
    terms.join(" ")
}

fn pool_name(lang: Lang, pool: Pool) -> String {
    match pool {
        Pool::Body => lang.t("Body"),
        Pool::Head => lang.t("Head"),
        Pool::Pain => lang.t("Pain"),
        Pool::LeftHand | Pool::RightHand => lang.t("Hands"),
        Pool::LeftLeg | Pool::RightLeg => lang.t("Legs"),
        Pool::Infection => lang.t("Infection"),
    }
}

/// Names of `pools`, each once, both sides as one.
fn pool_names(lang: Lang, pools: &[Pool]) -> String {
    let mut names: Vec<String> = Vec::new();
    for &pool in pools {
        let name = pool_name(lang, pool);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(", ")
}

/// A line of an effect: its name and value.
type Line = (String, String);

fn onyx_lines(lang: Lang, view: View, reduction: Reduction) -> Vec<Line> {
    vec![
        (lang.t("Damage"), affine(lang, view, reduction.damage)),
        (
            lang.t("Penetration"),
            affine(lang, view, reduction.piercing),
        ),
    ]
}

/// What a kind gives carried, and fired (on top of it): all of it on the card; in a power
/// table only what wears, at that power (what it is against and the injuries cured stay).
fn lines(lang: Lang, artefact: &ArtefactConfig, view: View) -> (Vec<Line>, Vec<Line>) {
    match &artefact.effects {
        // Only the passive rate and cloud duration follow charge.
        Effects::Sponge {
            toxins,
            burst,
            cloud,
        } => {
            let mut carried = Vec::new();
            if let Some((rate, delay, full)) = toxin_heal(toxins, view.power()) {
                carried.push((
                    format!(
                        "{} ({})",
                        lang.t("Regeneration"),
                        pool_name(lang, toxins.pool)
                    ),
                    format!("+{}", health_rate(lang, rate)),
                ));
                if delay > 0.0 {
                    carried.push((lang.t("Regeneration delay"), time(lang, delay)));
                }
                carried.push((lang.t("Full in"), time(lang, full)));
                if let Some((name, drug)) = antitoxin(lang, toxins.pool) {
                    carried.push((
                        lang.tf("{item} speed", &[("item", &name)]),
                        format!("×{}", number(rate / drug)),
                    ));
                }
            }
            let rate = zone(cloud).part_rate_at(0.0) * view.power();
            let gas = (
                format!("{} ({})", lang.t("Cloud"), pool_names(lang, &cloud.pools)),
                health_rate(lang, rate),
            );
            if let View::Wear(charge) = view {
                let duration = (lang.t("Active time"), time(lang, artefact.active_s * charge));
                return (carried, vec![duration, gas]);
            }
            let body = damage::human();
            let mut fired = Vec::new();
            // The pools its blast takes from (`splash_affected_bodies`), as the grenade's card.
            let hit: Vec<Pool> = burst
                .affected
                .iter()
                .filter_map(|&index| Pool::parse(&body.parts.get(index)?.name))
                .collect();
            let amount = if burst.max_damage == burst.min_damage {
                health(lang, burst.max_damage)
            } else {
                format!(
                    "{}–{}",
                    number(burst.max_damage * 100.0),
                    health(lang, burst.min_damage)
                )
            };
            fired.push((
                format!("{} ({})", lang.t("Burst"), pool_names(lang, &hit)),
                format!("{amount} · {}", metres(lang, burst.radius)),
            ));
            fired.push(gas);
            // Standing in its middle: the first pool it empties that kills.
            let kills = cloud
                .pools
                .iter()
                .filter_map(|pool| body.part(pool.key()))
                .filter(|part| part.lethal && rate > 0.0)
                .map(|part| part.health / rate)
                .min_by(f32::total_cmp);
            if let Some(seconds) = kills {
                fired.push((lang.t("Kills in"), time(lang, seconds)));
            }
            fired.push((lang.t("Cloud radius"), metres(lang, cloud.radius)));
            fired.push((lang.t("Cloud height"), metres(lang, cloud.height)));
            let uses = skill_name(lang, own_skill(Kind::Sponge))
                .map_or_else(|| "1".to_owned(), |name| format!("1 · ∞ ({name})"));
            fired.push((lang.t("Uses"), uses));
            (carried, fired)
        }
        // Carried, its Interference (what it takes off other players' artefacts' power, its power's
        // share); fired, the disabling. The reaches stay, the share and the time wear (exe patch 109).
        Effects::Coil { passive_reach, interference, reach, seconds } => {
            let mut carried = vec![(lang.t("Others' artefact power"), view.percent(-interference * view.power()))];
            let mut fired = Vec::new();
            if view == View::Card {
                carried.push((lang.t("Interference reach"), metres(lang, *passive_reach)));
                fired.push((lang.t("Disabling reach"), metres(lang, *reach)));
            }
            fired.push((lang.t("Disabling time"), time(lang, seconds * view.power())));
            (carried, fired)
        }
        // Carried, how much less far its carrier's steps are heard: its quiet steps x its power
        // (exe patch 259, added to the kit's). Active, what a copy takes off a sound: (1 - its
        // factor) x its power (patch 109, RattleGains::apply).
        Effects::Rattle {
            quiet_steps,
            active,
        } => {
            let cut = |Volume(factor): Volume| {
                view.percent(-(1.0 - factor.clamp(0.0, 1.0)) * view.power())
            };
            (
                vec![(
                    lang.t("Step distance"),
                    view.percent(-quiet_steps * view.power()),
                )],
                vec![
                    (lang.t("Step volume"), cut(active.steps)),
                    (lang.t("Shot volume"), cut(active.shots)),
                ],
            )
        }
        Effects::Spring {
            speed,
            aim_time,
            active,
        } => {
            let mut passive = vec![(lang.t("Movement speed"), view.modifier(*speed))];
            passive.extend(aim_time.map(|aim| (lang.t("Aim time"), view.modifier(aim))));
            let mut fired = vec![(lang.t("Movement speed"), view.modifier(active.speed))];
            fired.extend(
                active
                    .aim_time
                    .map(|aim| (lang.t("Aim time"), view.modifier(aim))),
            );
            fired.push((
                lang.t("Stamina regeneration"),
                view.modifier(active.stamina_regeneration),
            ));
            fired.push((lang.t("Stamina use"), view.spending(active.stamina_use)));
            fired.extend(
                active
                    .stopping_power
                    .map(|stop| (lang.t("Slowdown from hits"), view.modifier(stop))),
            );
            (passive, fired)
        }
        Effects::Onyx {
            hit,
            parts,
            passive,
            active,
        } => {
            let mut carried = Vec::new();
            if view == View::Card {
                // Only parts it leaves out are worth a line.
                carried.push((lang.t("Against"), equipment::hit_name(lang, *hit)));
                if BodyPart::ALL.iter().any(|part| !parts.contains(part)) {
                    let mut names: Vec<String> = Vec::new();
                    for &part in parts {
                        let name = equipment::part_name(lang, part);
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                    carried.push((lang.t("Body parts"), names.join(", ")));
                }
            }
            // The active protects the same hits: said once, in the passive.
            carried.extend(onyx_lines(lang, view, *passive));
            (carried, onyx_lines(lang, view, *active))
        }
        Effects::Lifebone {
            regeneration,
            cures,
        } => {
            // The pools with the same terms together.
            let mut groups: Vec<(Vec<Pool>, (Affine, Affine, Affine))> = Vec::new();
            for row in regeneration {
                let terms = (row.speed, row.delay, row.limit);
                match groups.iter_mut().find(|(_, same)| *same == terms) {
                    Some((pools, _)) => pools.push(row.pool),
                    None => groups.push((vec![row.pool], terms)),
                }
            }
            let one = groups.len() == 1;
            let mut carried = Vec::new();
            for (pools, (speed, delay, limit)) in groups {
                let of = |label: String| {
                    if one {
                        label
                    } else {
                        format!("{label} ({})", pool_names(lang, &pools))
                    }
                };
                let (speed, delay, worn_limit) =
                    (view.affine(speed), view.affine(delay), view.affine(limit));
                if speed.add != 0.0 || speed.mul != 1.0 {
                    let mut terms = Vec::new();
                    if speed.add != 0.0 {
                        let sign = if speed.add > 0.0 { "+" } else { "" };
                        let per_second = lang.tc("unit", "HP/s");
                        terms.push(format!(
                            "{sign}{} {per_second}",
                            view.number(speed.add * 100.0)
                        ));
                    }
                    if speed.mul != 1.0 {
                        terms.push(view.percent(speed.mul - 1.0));
                    }
                    carried.push((of(lang.t("Regeneration")), terms.join(" ")));
                }
                if delay.add != 0.0 || delay.mul != 1.0 {
                    let mut terms = Vec::new();
                    if delay.add != 0.0 {
                        let sign = if delay.add > 0.0 { "+" } else { "" };
                        terms.push(format!(
                            "{sign}{} {}",
                            view.number(delay.add),
                            lang.tc("unit", "s")
                        ));
                    }
                    if delay.mul != 1.0 {
                        terms.push(view.percent(delay.mul - 1.0));
                    }
                    carried.push((of(lang.t("Regeneration delay")), terms.join(" ")));
                }
                // The limit is a share of the pool's maximum, at most all of it. A worn copy
                // raises the pool's own limit by its power's share of what a fresh one adds.
                let limit_terms = |Affine { add, mul }: Affine| {
                    let mut terms = Vec::new();
                    if add != 0.0 {
                        terms.push(view.percent(add));
                    }
                    if mul != 1.0 {
                        terms.push(format!("×{}", number(mul)));
                    }
                    terms.join(" ")
                };
                match view {
                    View::Card if limit.add >= 1.0 && limit.mul >= 1.0 => {
                        carried.push((of(lang.t("Regenerates up to")), "100%".to_owned()));
                    }
                    _ if limit.add == 0.0 && limit.mul == 1.0 => {}
                    View::Card => {
                        carried.push((of(lang.t("Regenerates up to")), limit_terms(limit)));
                    }
                    View::Wear(_) => {
                        carried.push((of(lang.t("Regeneration limit")), limit_terms(worn_limit)));
                    }
                }
            }
            let fired = match view {
                // Exe patch 54: the active fills every pool to its maximum.
                View::Card => {
                    let mut fired = vec![(lang.t("Health"), "100%".to_owned())];
                    if !cures.is_empty() {
                        fired.push((lang.t("Cures injuries"), pool_names(lang, cures)));
                    }
                    fired
                }
                // A worn copy restores its power's share of each pool's missing health (the
                // patch's `heal_amount`); it cures the same injuries.
                View::Wear(power) => vec![(
                    lang.t("Missing health restored"),
                    format!("{}%", view.number(power * 100.0)),
                )],
            };
            (carried, fired)
        }
    }
}

fn list(lines: &[Line]) -> String {
    let items: String = lines
        .iter()
        .map(|(label, value)| format!("<li>{} <b>{}</b></li>", escape(label), escape(value)))
        .collect();
    format!("<ul>{items}</ul>")
}

/// A file of the skills page with its version, as its own pages name it.
pub(crate) fn skill_icon(id: u16) -> Option<String> {
    crate::versioned(&format!("/skills/icons/{id}.webp"))
}

fn skill_link(lang: Lang, id: u16) -> Option<String> {
    let skill = SkillsTree::shared().skill(id)?;
    let icon = skill_icon(id).map_or_else(String::new, |url| {
        format!(
            "<img src=\"{}\" alt=\"\" width=28 height=28 loading=lazy>",
            escape(&url)
        )
    });
    Some(format!(
        "<a href=\"{}?lang={}\">{icon}<span>{}</span></a>",
        skills::PATH,
        lang.code(),
        escape(&modifiers::text(lang, &skill.name))
    ))
}

/// An artefact's lobby icon, as its row shows it.
fn picture(artefact: &ArtefactConfig) -> String {
    crate::icons::url(
        IconSet::Item,
        &Dictionary::shared()
            .item(artefact.dict_id)
            .map_or_else(String::new, |item| item.name.clone()),
    )
    .map_or_else(String::new, |url| {
        format!(
            "<img src=\"{}\" alt=\"\" width=86 height=42 loading=lazy>",
            escape(&url)
        )
    })
}

const RESONANCE: u16 = 541;
const CASCADE: u16 = 542;

/// Skills whose effects follow the copy's power in the wear table. Cascade
/// carries Rattle's sound reduction and Coil's disable time. Rattle II
/// still bypasses traps at any power and Coil II only changes who is weakened.
fn power_skills(kind: Kind) -> Vec<u16> {
    match kind {
        Kind::Spring | Kind::Onyx | Kind::Lifebone => vec![own_skill(kind), RESONANCE, CASCADE],
        Kind::Rattle | Kind::Coil => vec![CASCADE],
        Kind::Sponge => Vec::new(),
    }
}

/// A skill's name in `lang`, none without the skill.
fn skill_name(lang: Lang, id: u16) -> Option<String> {
    SkillsTree::shared()
        .skill(id)
        .map(|skill| modifiers::text(lang, &skill.name))
}

/// A copy's power after `uses` successful activations at `rate`: what its passive gives now and
/// its next activation fires with (the game's own rule).
fn power_at(uses: u16, rate: WearRate) -> f32 {
    ArtefactWear::new(uses).power(rate)
}

/// The same at the standard rate, the kinds' tables'.
fn power(uses: u16) -> f32 {
    power_at(uses, WearRate::Standard)
}

/// Compare the standard, Artifact-master and Sponge II retention rates. The
/// detailed tables below use each kind's own rate without a booster.
fn wear_section(lang: Lang) -> String {
    let booster = modifiers::text(lang, ARTEFACT_MASTER);
    let sponge = SkillsTree::shared().skill(own_skill(Kind::Sponge));
    let mut rates = vec![
        (lang.tc("artefact", "Power"), WearRate::Standard),
        (booster.clone(), WearRate::Master),
    ];
    if let Some(skill) = sponge {
        rates.push((modifiers::text(lang, &skill.name), WearRate::Sponge));
    }
    let mut steps = format!(
        "<ol class=wear-steps><li class=wear-steps-head><small>{}</small>",
        escape(&lang.t("Activations")),
    );
    for (name, _) in &rates {
        let _ = write!(steps, "<b>{}</b>", escape(name));
    }
    steps.push_str("</li>");
    for uses in 0..=ACTIVATIONS {
        let _ = write!(steps, "<li><small>{uses}</small>");
        for (_, rate) in &rates {
            let percent = View::Wear(1.0).number(power_at(uses, *rate) * 100.0);
            let _ = write!(steps, "<b>{percent}%</b>");
        }
        steps.push_str("</li>");
    }
    steps.push_str("</ol>");
    let text = lang.tf(
        "Each activation leaves an artefact 80% of its power: 100 → 80 → 64 → 51%…, and 90% while its holder has the {booster} in a pocket: 100 → 90 → 81 → 73%… It never runs out, and its activations stay with that copy until you get a new one.",
        &[("booster", &booster)],
    );
    // The Pilgrim container's restoration: its rate, and from no power to full.
    let restore = restoration().map(|(id, share)| (modifiers::item_name(lang, id), share));
    let restore_text = restore.as_ref().map_or_else(String::new, |(item, share)| {
        format!(
            "<p class=wear-text>{}</p>",
            escape(&lang.tf(
                "{item}: +{rate} of full power a second, from none to full in {time}.",
                &[
                    ("item", item),
                    ("rate", &format!("{}%", number(share * 100.0))),
                    ("time", &time(lang, 1.0 / share)),
                ],
            ))
        )
    });

    // Each kind's table, closed until its name opens it, as the stats' Maps board opens a map's
    // modes (`stats-opener`, the site's style); the finer points in notes under it.
    let mut kinds = String::new();
    for artefact in artefacts::all() {
        let power = |uses| match artefact.kind {
            Kind::Sponge => power_at(uses, WearRate::Sponge),
            _ => power(uses),
        };
        let rows: Vec<(u16, Vec<Line>, Vec<Line>)> = (0..=ACTIVATIONS)
            .map(|uses| {
                let (carried, fired) = lines(lang, artefact, View::Wear(power(uses)));
                (uses, carried, fired)
            })
            .collect();
        let Some((_, carried, fired)) = rows.first() else {
            continue;
        };
        let head = |lines: &[Line]| -> String {
            lines
                .iter()
                .map(|(label, _)| format!("<th>{}</th>", escape(label)))
                .collect()
        };
        let mut body = String::new();
        for (uses, carried, fired) in &rows {
            let _ = write!(
                body,
                "<tr><th>{uses}</th><td>{}%</td>",
                View::Wear(1.0).number(power(*uses) * 100.0)
            );
            for (_, value) in carried.iter().chain(fired) {
                let _ = write!(body, "<td>{}</td>", escape(value));
            }
            // The Pilgrim's line back to full (the quick slot shows it climb).
            if let Some((_, share)) = &restore {
                let missing = 1.0 - power(*uses);
                let back = if missing > 0.0 {
                    time(lang, missing / share)
                } else {
                    "—".to_owned()
                };
                let _ = write!(body, "<td>{}</td>", escape(&back));
            }
            body.push_str("</tr>");
        }
        let mut notes = Vec::new();
        if artefact.kind == Kind::Sponge {
            if let Some(skill) = sponge {
                notes.push(modifiers::text(lang, &skill.description));
            }
        } else {
            notes.push(lang.t("Only the copies a press fires wear."));
        }
        let limit = lang.t("Regeneration limit");
        if carried.iter().any(|(label, _)| label.starts_with(&limit)) {
            notes.push(
                lang.t("Regeneration limit adds to each body part's own limit, never past full."),
            );
        }
        if matches!(&artefact.effects, Effects::Lifebone { cures, .. } if !cures.is_empty()) {
            notes.push(lang.t("It still cures injuries on every activation."));
        }
        let skills: Vec<String> = power_skills(artefact.kind)
            .into_iter()
            .filter_map(|id| skill_name(lang, id))
            .collect();
        if !skills.is_empty() {
            notes.push(lang.tf(
                "Its skills work at its power: {skills}.",
                &[("skills", &skills.join(", "))],
            ));
        }
        let notes: String = notes
            .iter()
            .map(|note| format!("<p class=wiki-note>{}</p>", escape(note)))
            .collect();
        let restore_head = restore.as_ref().map_or_else(String::new, |(item, _)| {
            format!(
                "<th rowspan=2>{}</th>",
                escape(&lang.tf("Back to full ({item})", &[("item", item)]))
            )
        });
        let _ = write!(
            kinds,
            "<details class=wear-kind id=\"wear-{}\"><summary class=stats-opener>{}</summary>\
             <div class=table-scroll><table class=\"artefact-table wear-table\"><thead>\
             <tr><th rowspan=2>{}</th><th rowspan=2>{}</th><th colspan={}>{}</th><th colspan={}>{}</th>{restore_head}</tr>\
             <tr>{}{}</tr></thead><tbody>{body}</tbody></table></div>{notes}</details>",
            anchor(artefact.kind),
            escape(&name(lang, artefact)),
            escape(&lang.t("Activations")),
            escape(&lang.tc("artefact", "Power")),
            carried.len(),
            escape(&lang.t("Passive")),
            fired.len(),
            escape(&lang.t("Next activation")),
            head(carried),
            head(fired),
        );
    }

    format!(
        "<section class=\"modifiers artefact-wear\" id=wear><h2>{}</h2><p class=wear-text>{}</p>\
         {restore_text}{steps}<div class=wear-kinds>{kinds}</div></section>",
        escape(&lang.t("Power per activation")),
        escape(&text),
    )
}

/// The page's body in `lang`.
pub(crate) fn body(lang: Lang) -> String {
    let code = lang.code();
    let seconds = modifiers::text(lang, "st_item_props_sec");
    let kg = modifiers::text(lang, "st_item_props_kg");
    // A Sponge can be reused as soon as it is picked up. Other kinds cool down after activation.
    let cooldown = |artefact: &ArtefactConfig| match artefact.effects {
        Effects::Sponge { .. } => "—".to_owned(),
        _ => format!(
            "{}<br><small>{}</small>",
            escape(&modifiers::with_unit(
                &number(artefact.cooldown_s),
                &seconds
            )),
            escape(&lang.tf(
                "every {time}",
                &[("time", &time(lang, artefact.active_s + artefact.cooldown_s))],
            )),
        ),
    };
    let all = artefacts::all();

    let mut rows = String::new();
    for artefact in all {
        let (carried, fired) = lines(lang, artefact, View::Card);
        let picture = picture(artefact);
        let skill = SkillsTree::shared()
            .skill(own_skill(artefact.kind))
            .and_then(|skill| {
                Some(format!(
                    "{}<p>{}</p>",
                    skill_link(lang, skill.id)?,
                    escape(&modifiers::text(lang, &skill.description))
                ))
            })
            .unwrap_or_default();
        let _ = write!(
            rows,
            "<tr id=\"{}\"><th>{picture}<span>{}</span></th><td>{}</td><td>{}</td>\
             <td class=num>{}</td><td class=num>{}</td>\
             <td class=num>{}</td><td class=artefact-skill>{skill}</td></tr>",
            anchor(artefact.kind),
            escape(&name(lang, artefact)),
            list(&carried),
            list(&fired),
            escape(&modifiers::with_unit(&number(artefact.active_s), &seconds)),
            cooldown(artefact),
            escape(&modifiers::with_unit(&number(artefact.weight), &kg)),
        );
    }
    let table = format!(
        "<div class=table-scroll><table class=artefact-table><thead><tr><th>{}</th><th>{}</th>\
         <th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></thead><tbody>{rows}\
         </tbody></table></div>",
        lang.t("Artefact"),
        lang.t("Passive"),
        lang.t("Active"),
        lang.t("Active time"),
        lang.t("Cooldown"),
        lang.t("Weight"),
        lang.t("Skill"),
    );

    let rules = [
        lang.t("Carried in a container: passive. A death leaves them in that kit."),
        lang.t("A key fires every ready copy of its kind and restarts the cooldown of the ones still cooling."),
        lang.t("Copies of a kind add up (Onyx's passive and Rattle's active multiply); at most 4 count."),
        lang.t("Spring's and Larkspur's actives add to the passive; Onyx's and Rattle's replace it."),
        lang.t("Onyx fired together: one reduction, 1 s longer per extra copy."),
        lang.t("Sponge: thrown, it bursts on the first player it touches; a new round clears its cloud."),
        lang.t("Coil: carried, other players' artefacts near it are weaker; its activation disables every artefact within its reach, its carrier's too, until its active ends."),
    ];
    let rules: String = rules
        .iter()
        .map(|line| format!("<li>{}</li>", escape(line)))
        .collect();

    let skill_links: String = SKILLS
        .iter()
        .filter_map(|&id| skill_link(lang, id))
        .map(|link| format!("<li>{link}</li>"))
        .collect();
    let skills_section = if skill_links.is_empty() {
        String::new()
    } else {
        format!(
            "<section class=modifiers><h2>{}</h2><ul class=artefact-skills>{skill_links}</ul></section>",
            lang.t("Skills")
        )
    };

    format!(
        "<p class=breadcrumb><a href=\"/wiki?lang={code}\">{}</a> / {}</p>\
         <div class=wiki-heading><div><h1>{}</h1></div></div>{table}\
         <section class=modifiers><h2>{}</h2><ul class=mode-rules>{rules}</ul></section>{}{skills_section}",
        lang.t("Wiki"),
        lang.t("Artefacts"),
        lang.t("Artefacts"),
        lang.t("Rules"),
        wear_section(lang),
    )
}

/// A kind's row anchor.
fn anchor(kind: Kind) -> &'static str {
    match kind {
        Kind::Lifebone => "lifebone",
        Kind::Spring => "spring",
        Kind::Sponge => "sponge",
        Kind::Rattle => "rattle",
        Kind::Coil => "coil",
        Kind::Onyx => "onyx",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascade_also_shares_rattle_and_extends_coil() {
        assert_eq!(power_skills(Kind::Rattle), [CASCADE]);
        assert_eq!(power_skills(Kind::Coil), [CASCADE]);
        assert!(power_skills(Kind::Sponge).is_empty());
        for kind in [Kind::Spring, Kind::Lifebone, Kind::Onyx] {
            assert_eq!(power_skills(kind), [own_skill(kind), RESONANCE, CASCADE]);
        }
    }

    #[test]
    fn every_language_names_every_artefact() {
        for lang in Lang::ALL {
            for artefact in artefacts::all() {
                let name = name(lang, artefact);
                assert!(
                    !name.is_empty() && !name.contains("artefact_"),
                    "{lang:?}: {name}"
                );
            }
        }
        let names: Vec<String> = artefacts::all().iter().map(|a| name(Lang::En, a)).collect();
        assert_eq!(names, ["Larkspur", "Spring", "Onyx"]);
    }

    #[test]
    fn every_artefact_has_its_row_and_numbers() {
        let page = body(Lang::En);
        for anchor in ["lifebone", "spring", "onyx"] {
            assert!(page.contains(&format!("<tr id=\"{anchor}\">")), "{anchor}");
        }
        // Each kind's numbers as its config has them.
        for artefact in artefacts::all() {
            let shown = match &artefact.effects {
                Effects::Sponge { .. } | Effects::Rattle { .. } | Effects::Coil { .. } => Vec::new(),
                Effects::Onyx {
                    passive, active, ..
                } => vec![
                    format!(
                        "Damage <b>{}</b>",
                        View::Card.percent(passive.damage.mul - 1.0)
                    ),
                    format!(
                        "Damage <b>{}</b>",
                        View::Card.percent(active.damage.mul - 1.0)
                    ),
                ],
                Effects::Spring { speed, active, .. } => vec![
                    format!("Movement speed <b>{}</b>", View::Card.percent(speed.0)),
                    format!(
                        "Movement speed <b>{}</b>",
                        View::Card.percent(active.speed.0)
                    ),
                ],
                Effects::Lifebone { regeneration, .. } => vec![format!(
                    "Regeneration <b>+{} HP/s</b>",
                    number(regeneration[0].speed.add * 100.0)
                )],
            };
            for line in shown {
                assert!(page.contains(&line), "{line}");
            }
        }
        assert!(!page.contains('⟦'));
    }

    #[test]
    fn a_worn_term_is_the_patchs_share_of_the_fresh_change() {
        // The patch's at_power: x + ((x + add) × mul - x) × power.
        for full in [
            Affine {
                add: 0.0,
                mul: 0.25,
            },
            Affine { add: 0.1, mul: 1.0 },
            Affine { add: 1.0, mul: 1.0 },
            Affine {
                add: -2.0,
                mul: 0.5,
            },
        ] {
            for uses in 0..=ACTIVATIONS {
                let worn = View::Wear(power(uses)).affine(full);
                for x in [0.03_f32, 0.5, 8.0] {
                    let patch = x + ((x + full.add) * full.mul - x) * power(uses);
                    assert!(
                        ((x + worn.add) * worn.mul - patch).abs() < 1e-5,
                        "{full:?} {uses} {x}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_kind_has_its_numbers_by_activation() {
        let page = body(Lang::En);
        for anchor in ["lifebone", "spring", "onyx"] {
            assert!(
                page.contains(&format!("<details class=wear-kind id=\"wear-{anchor}\">")),
                "{anchor}"
            );
        }
        for step in ["100%", "80%", "64%", "51.2%", "41%", "32.8%", "10.7%"] {
            assert!(page.contains(&format!("<b>{step}</b>")), "{step}");
        }
        if let Some(sponge) = artefacts::all().iter().find(|a| a.kind == Kind::Sponge) {
            let table = page.split_once("id=\"wear-sponge\"").unwrap().1.split_once("</details>").unwrap().0;
            for (uses, charge) in [(1, 0.7), (2, 0.49), (3, 0.343)] {
                let percent = View::Wear(charge).number(charge * 100.0);
                let start = format!("<tr><th>{uses}</th><td>{percent}%</td>");
                let row = table.split_once(&start).unwrap().1.split_once("</tr>").unwrap().0;
                let Effects::Sponge { cloud, .. } = &sponge.effects else { unreachable!() };
                assert!(row.contains(&time(Lang::En, sponge.active_s * charge)));
                assert!(row.contains(&health_rate(Lang::En, zone(cloud).part_rate_at(0.0) * charge)));
            }
        }
        // With the Artifact-master: 90 % each.
        assert!(page.contains("<li><small>3</small><b>51.2%</b><b>72.9%</b>"));
        assert!(page.contains("<li><small>10</small><b>10.7%</b><b>34.9%</b>"));
        assert!(page.contains("<b>Artifact-master</b>"));
        if SkillsTree::shared().skill(own_skill(Kind::Sponge)).is_some() {
            assert!(page.contains("<b>Artifact-master</b><b>Sponge II</b></li>"));
            assert!(page.contains("<li><small>3</small><b>51.2%</b><b>72.9%</b><b>34.3%</b></li>"));
        }
        // One column a line: every row has the fresh copy's lines, in its order.
        for artefact in artefacts::all() {
            let labels = |uses| {
                let (carried, fired) = lines(Lang::En, artefact, View::Wear(power(uses)));
                carried
                    .into_iter()
                    .chain(fired)
                    .map(|(label, _)| label)
                    .collect::<Vec<_>>()
            };
            assert!(!labels(0).is_empty());
            for uses in 1..=ACTIVATIONS {
                assert_eq!(labels(uses), labels(0), "{:?} after {uses}", artefact.kind);
            }
        }
        // After one activation: 80 % of each fresh change (Spring's, Onyx's from the config).
        let after_one = |artefact: &ArtefactConfig| {
            let (carried, fired) = lines(Lang::En, artefact, View::Wear(power(1)));
            carried.into_iter().chain(fired).collect::<Vec<_>>()
        };
        let one = |fraction: f32| {
            let text = format!("{:.1}", fraction * 0.8 * 100.0);
            let text = text.trim_end_matches('0').trim_end_matches('.');
            if fraction > 0.0 {
                format!("+{text}%")
            } else {
                format!("{text}%")
            }
        };
        for artefact in artefacts::all() {
            let shown = after_one(artefact);
            let has = |label: &str, value: String| {
                assert!(
                    shown.contains(&(label.to_owned(), value.clone())),
                    "{label} {value}: {shown:?}"
                );
            };
            match &artefact.effects {
                Effects::Sponge { .. } | Effects::Rattle { .. } | Effects::Coil { .. } => continue,
                Effects::Spring { speed, active, .. } => {
                    has("Movement speed", one(speed.0));
                    has("Movement speed", one(active.speed.0));
                    has(
                        "Stamina use",
                        format!("×{}", number(1.0 + active.stamina_use.0.max(-1.0) * 0.8)),
                    );
                }
                Effects::Onyx {
                    passive, active, ..
                } => {
                    has("Damage", one(passive.damage.mul - 1.0));
                    has("Damage", one(active.damage.mul - 1.0));
                }
                Effects::Lifebone { .. } => has("Missing health restored", "80%".to_owned()),
            }
        }
    }
}
