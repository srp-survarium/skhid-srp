//! [accuracy] The bots' shooting accuracy as the game resolves their bullets: by bot, weapon class and skill band, and the
//! match's totals at humans and at bots. Counts only: nothing decides by them. At the match's end they are one record of
//! the bot trace (`{"accuracy": ...}`, [`Accuracy::json`]) and one log line ([`Accuracy::line`]).
//!
//! - **The unit is the game's bullet**, the same as the humans' `shots` and `hits` of a match (`g26_match_players`):
//!   statistics event 22 adds each shot's bullet count, a shotgun's every pellet (`on_player_weapon_firing` 0x2F5500), and
//!   event 23 one for each bullet's first hit on another team's player (`on_player_damaged` 0x2F5450 under `hit_impl`'s
//!   flag); a pellet is a bullet of its own (`docs/notes/snapshot_rules.md` 3.5, `docs/notes/kill_weapon.md`).
//! - **A hit is the game's**: the trusted worlds' counts by place. Each world's rise over the world before goes to the
//!   place's bot then; a count that fell (a place taken by a new entry) starts over, as [`super::hit_share`] does.
//! - **The weapon class** is that of the bullets' weapon: patch 165's per-weapon counts (shots and hits by dict id) when
//!   their rises add up to the events'; otherwise the weapon in the bot's hands at the world.
//! - **Hits on humans or on bots**: the victims' `received_damage[kit][inflictor]`, which the same hit adds to for an
//!   enemy (generate_hit_event 0x2DA10A). The damage the bot did to human places and to bot places since the world before
//!   splits its hit rise; with none, the hits' target is not known (`hits_unknown`). A bot's grenade hurts too and is no
//!   bullet: it moves only the split of hits it shares a world with.
//! - **Bullets at humans or at bots**: the game does not say at whom a bullet that missed was fired; the bot's own presses
//!   do. Each tick's rounds go to the target of its last press ([`RoundsAt`], the rounds of the trace's `fired` records),
//!   and they split the bullet rise of the next world that has one. A rise with no press counted is `unaimed`.
//!   "At humans" is then `on_humans / at_humans`: a bullet fired at a bot that hit a human (rare) counts on the humans'.
//! - **The skill band** is the bot's skill at the world (`Bot::skill`, set at each spawn), in steps of 0.05.

use std::collections::BTreeMap;

use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, WeaponCounts, event};

use super::guns::WeaponClass;
use super::view::Place;

/// The rounds a bot's shots fired at each target place since they were last taken (by its presses' targets).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoundsAt(Vec<u32>);

impl RoundsAt {
    pub fn add(&mut self, target: Place, rounds: u32) {
        if self.0.len() <= target {
            self.0.resize(target + 1, 0);
        }
        self.0[target] = self.0[target].saturating_add(rounds);
    }

    /// The rounds at each target, from 0.
    pub fn by_target(&self) -> impl Iterator<Item = (Place, u32)> + '_ {
        self.0.iter().copied().enumerate().filter(|&(_, n)| n > 0)
    }
}

/// A place's counts in one trusted world (its statistics, over its kits).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaceCounts {
    /// Bullets fired (event 22) and bullets that hit an enemy (event 23).
    pub fired: u32,
    pub hits: u32,
    /// Patch 165's counts: (dict id, shots, hits); empty from a game that keeps none.
    pub weapons: Vec<(u16, u32, u32)>,
    /// The damage it took from each inflictor place.
    pub received_from: Vec<f32>,
}

impl PlaceCounts {
    /// A place's statistics and its per-weapon counts (`None`: the world has no block).
    pub fn of(player: &PlayerStatistics, weapons: Option<&[WeaponCounts]>) -> Self {
        let sum = |kits: &[u16]| kits.iter().map(|&n| u32::from(n)).sum::<u32>();
        let inflictors = player.received_damage.first().map_or(0, |kit| kit.len());
        Self {
            fired: sum(&player.events[event::BULLET_FIRE]),
            hits: sum(&player.events[event::BULLET_HIT]),
            weapons: weapons
                .unwrap_or_default()
                .iter()
                .map(|w| (w.dict_id, u32::from(w.shots), u32::from(w.hits)))
                .collect(),
            received_from: (0..inflictors).map(|i| player.received_damage.iter().map(|kit| kit[i]).sum()).collect(),
        }
    }
}

/// A place's entry at a world, as the counts need it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Occupant {
    Bot(BotNow),
    /// A human's, or nobody's (an empty place fires nothing and takes no damage).
    Other,
}

/// A bot at a world: its team, its life's skill, the class of the weapon in its hands, and its rounds since the world
/// before at humans and at bots (by its presses' targets).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotNow {
    pub team: u8,
    pub skill: f32,
    pub held: WeaponClass,
    pub aimed: Aimed,
}

/// Rounds pressed at humans and at bots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Aimed {
    pub humans: u32,
    pub bots: u32,
}

impl Aimed {
    fn add(&mut self, other: Aimed) {
        self.humans = self.humans.saturating_add(other.humans);
        self.bots = self.bots.saturating_add(other.bots);
    }
}

/// One row's counts: bullets fired and of them aimed at humans and at bots; hits, and of them on humans and on bots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub fired: u64,
    pub at_humans: u64,
    pub at_bots: u64,
    pub hits: u64,
    pub on_humans: u64,
    pub on_bots: u64,
}

impl Row {
    fn add(&mut self, other: &Row) {
        self.fired += other.fired;
        self.at_humans += other.at_humans;
        self.at_bots += other.at_bots;
        self.hits += other.hits;
        self.on_humans += other.on_humans;
        self.on_bots += other.on_bots;
    }

    fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "fired": self.fired, "at_humans": self.at_humans, "at_bots": self.at_bots,
            "hits": self.hits, "on_humans": self.on_humans, "on_bots": self.on_bots,
        })
    }
}

/// `n` split by the weights `a` and `b`: `None` when both are none.
fn split(n: u32, a: f64, b: f64) -> Option<(u64, u64)> {
    if (a + b).partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let first = ((f64::from(n) * a / (a + b)).round() as u64).min(u64::from(n));
    Some((first, u64::from(n) - first))
}

fn class_label(class: Option<WeaponClass>) -> &'static str {
    match class {
        Some(WeaponClass::Pistol) => "Pistol",
        Some(WeaponClass::Smg) => "Smg",
        Some(WeaponClass::Rifle) => "Rifle",
        Some(WeaponClass::MachineGun) => "MachineGun",
        Some(WeaponClass::Shotgun) => "Shotgun",
        Some(WeaponClass::Marksman) => "Marksman",
        Some(WeaponClass::Bolt) => "Bolt",
        None => "unknown",
    }
}

/// The skill band: hundredths, down to a step of 0.05.
fn band(skill: f32) -> u32 {
    let hundredths = (skill.max(0.0) * 100.0).round() as u32;
    hundredths / 5 * 5
}

/// The class of a weapon by its dict id (the game data's weapons); `None` for 0 (no weapon known) or another item.
fn class_of_dict(dict_id: u16) -> Option<WeaponClass> {
    survarium::v026g::weapons::all()
        .iter()
        .find(|w| w.dict_id == dict_id && dict_id != 0)
        .map(WeaponClass::of)
}

/// The match's counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accuracy {
    /// Each place's counts at the last world.
    last: Vec<Option<PlaceCounts>>,
    /// By bot place, its rounds pressed not yet put to a bullet rise.
    pending: Vec<Aimed>,
    /// By (bot place, weapon class, skill band in hundredths).
    rows: BTreeMap<(Place, &'static str, u32), Row>,
    /// Each bot place's team at its last counted world.
    teams: BTreeMap<Place, u8>,
}

impl Accuracy {
    /// A trusted world's counts by place, and each place's entry then.
    pub fn world(&mut self, counts: &[PlaceCounts], who: &[Occupant]) {
        self.world_with(counts, who, class_of_dict)
    }

    fn world_with(&mut self, counts: &[PlaceCounts], who: &[Occupant], class_of: impl Fn(u16) -> Option<WeaponClass>) {
        if self.last.len() < counts.len() {
            self.last.resize(counts.len(), None);
        }
        if self.pending.len() < who.len() {
            self.pending.resize(who.len(), Aimed::default());
        }
        let before: Vec<Option<PlaceCounts>> =
            counts.iter().enumerate().map(|(place, now)| self.last[place].replace(now.clone())).collect();
        for (shooter, now) in counts.iter().enumerate() {
            let Some(Occupant::Bot(bot)) = who.get(shooter).copied() else {
                if let Some(pending) = self.pending.get_mut(shooter) {
                    *pending = Aimed::default();
                }
                continue;
            };
            self.pending[shooter].add(bot.aimed);
            // The first world, or a count that fell: no rise to put to anyone.
            let Some(prev) = before[shooter].as_ref().filter(|p| now.fired >= p.fired && now.hits >= p.hits) else {
                self.pending[shooter] = Aimed::default();
                continue;
            };
            let (fired, hits) = (now.fired - prev.fired, now.hits - prev.hits);
            if fired == 0 && hits == 0 {
                continue;
            }
            // The damage it did since the world before, to humans and to bots.
            let (mut on_humans, mut on_bots) = (0.0f64, 0.0f64);
            for (victim, victim_now) in counts.iter().enumerate() {
                let Some(victim_before) = before[victim].as_ref() else {
                    continue;
                };
                let (Some(&was), Some(&is)) = (victim_before.received_from.get(shooter), victim_now.received_from.get(shooter))
                else {
                    continue;
                };
                if victim == shooter || is <= was {
                    continue;
                }
                match who.get(victim) {
                    Some(Occupant::Bot(_)) => on_bots += f64::from(is - was),
                    _ => on_humans += f64::from(is - was),
                }
            }
            let aimed = if fired > 0 { std::mem::take(&mut self.pending[shooter]) } else { Aimed::default() };
            for (class, fired, hits) in Self::by_class(prev, now, (fired, hits), bot.held, &class_of) {
                let (at_humans, at_bots) = split(fired, f64::from(aimed.humans), f64::from(aimed.bots)).unwrap_or((0, 0));
                let (on_h, on_b) = split(hits, on_humans, on_bots).unwrap_or((0, 0));
                let row = Row {
                    fired: u64::from(fired),
                    at_humans,
                    at_bots,
                    hits: u64::from(hits),
                    on_humans: on_h,
                    on_bots: on_b,
                };
                self.rows.entry((shooter, class_label(class), band(bot.skill))).or_default().add(&row);
            }
            self.teams.insert(shooter, bot.team);
        }
    }

    /// A rise `(fired, hits)` by weapon class: patch 165's per-weapon rises when they add up to it, else all the held
    /// weapon's.
    fn by_class(
        prev: &PlaceCounts,
        now: &PlaceCounts,
        (fired, hits): (u32, u32),
        held: WeaponClass,
        class_of: &impl Fn(u16) -> Option<WeaponClass>,
    ) -> Vec<(Option<WeaponClass>, u32, u32)> {
        let mut parts: Vec<(Option<WeaponClass>, u32, u32)> = Vec::new();
        let (mut sum_fired, mut sum_hits) = (0u32, 0u32);
        for &(dict_id, shots, hit) in &now.weapons {
            let (was_shots, was_hits) =
                prev.weapons.iter().find(|w| w.0 == dict_id).map_or((0, 0), |&(_, shots, hits)| (shots, hits));
            let (Some(d_shots), Some(d_hits)) = (shots.checked_sub(was_shots), hit.checked_sub(was_hits)) else {
                return vec![(Some(held), fired, hits)];
            };
            if d_shots == 0 && d_hits == 0 {
                continue;
            }
            sum_fired = sum_fired.saturating_add(d_shots);
            sum_hits = sum_hits.saturating_add(d_hits);
            let class = class_of(dict_id);
            match parts.iter_mut().find(|p| p.0 == class) {
                Some(part) => {
                    part.1 += d_shots;
                    part.2 += d_hits;
                }
                None => parts.push((class, d_shots, d_hits)),
            }
        }
        if (sum_fired, sum_hits) == (fired, hits) {
            parts
        } else {
            vec![(Some(held), fired, hits)]
        }
    }

    /// The match's totals: all the bots' rows added up.
    pub fn total(&self) -> Row {
        let mut total = Row::default();
        self.rows.values().for_each(|row| total.add(row));
        total
    }

    /// The match-end log line.
    pub fn line(&self) -> String {
        let t = self.total();
        let pct = |hits: u64, fired: u64| match fired {
            0 => "-".to_owned(),
            _ => format!("{:.1} %", 100.0 * hits as f64 / fired as f64),
        };
        format!(
            "bots accuracy (the game's bullets, a shotgun pellet each): at humans {}/{} ({}), at bots {}/{} ({}); all {}/{} ({}); \
             {} bullets with no press counted, {} hits on no known target",
            t.on_humans,
            t.at_humans,
            pct(t.on_humans, t.at_humans),
            t.on_bots,
            t.at_bots,
            pct(t.on_bots, t.at_bots),
            t.hits,
            t.fired,
            pct(t.hits, t.fired),
            t.fired - t.at_humans - t.at_bots,
            t.hits - t.on_humans - t.on_bots,
        )
    }

    /// The match-end record: the totals and each bot's rows.
    pub fn json(&self) -> serde_json::Value {
        let mut bots: BTreeMap<Place, Vec<serde_json::Value>> = BTreeMap::new();
        for (&(place, class, band), row) in &self.rows {
            let mut value = row.json();
            if let Some(object) = value.as_object_mut() {
                object.insert("class".into(), class.into());
                object.insert("skill".into(), (f64::from(band) / 100.0).into());
            }
            bots.entry(place).or_default().push(value);
        }
        let t = self.total();
        serde_json::json!({
            "unit": "bullet: statistics events 22/23, a shotgun pellet each",
            "at_humans": { "fired": t.at_humans, "hits": t.on_humans },
            "at_bots": { "fired": t.at_bots, "hits": t.on_bots },
            "all": { "fired": t.fired, "hits": t.hits },
            "unaimed": t.fired - t.at_humans - t.at_bots,
            "hits_unknown": t.hits - t.on_humans - t.on_bots,
            "bots": bots
                .into_iter()
                .map(|(place, rows)| serde_json::json!({ "bot": place, "team": self.teams.get(&place), "rows": rows }))
                .collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIFLE: u16 = 10;
    const PISTOL: u16 = 20;

    fn class_of(dict_id: u16) -> Option<WeaponClass> {
        match dict_id {
            RIFLE => Some(WeaponClass::Rifle),
            PISTOL => Some(WeaponClass::Pistol),
            _ => None,
        }
    }

    fn bot(team: u8, skill: f32, humans: u32, bots: u32) -> Occupant {
        Occupant::Bot(BotNow { team, skill, held: WeaponClass::Rifle, aimed: Aimed { humans, bots } })
    }

    fn counts(fired: u32, hits: u32, weapons: &[(u16, u32, u32)], received_from: &[f32]) -> PlaceCounts {
        PlaceCounts { fired, hits, weapons: weapons.to_vec(), received_from: received_from.to_vec() }
    }

    /// Places: 0 a human, 1 a bot of team 1 shooting, 2 a bot of team 0. The first world puts nothing; the next ones put
    /// each rise to the shooter's class and band, its bullets split by its presses' targets and its hits by the damage.
    #[test]
    fn a_bots_rise_splits_by_its_targets_and_the_damage_it_did() {
        let mut acc = Accuracy::default();
        let who = |h: u32, b: u32, skill: f32| [Occupant::Other, bot(1, skill, h, b), bot(0, 0.5, 0, 0)];
        acc.world_with(
            &[counts(0, 0, &[], &[0.0, 0.0, 0.0]), counts(5, 1, &[(RIFLE, 5, 1)], &[0.0; 3]), counts(0, 0, &[], &[0.0; 3])],
            &who(5, 0, 0.75),
            class_of,
        );
        assert_eq!(acc.total(), Row::default(), "the first world puts nothing");
        // 30 bullets, all at the human; 9 hits, the damage to the human only.
        acc.world_with(
            &[counts(0, 0, &[], &[0.0, 0.9, 0.0]), counts(35, 10, &[(RIFLE, 35, 10)], &[0.0; 3]), counts(0, 0, &[], &[0.0; 3])],
            &who(30, 0, 0.75),
            class_of,
        );
        let row = Row { fired: 30, at_humans: 30, at_bots: 0, hits: 9, on_humans: 9, on_bots: 0 };
        assert_eq!(acc.rows[&(1, "Rifle", 75)], row);
        // 20 rifle and 10 pistol bullets, a third pressed at the bot; 6 hits, damage 1:2 human to bot; skill 0.83 -> band 0.80.
        acc.world_with(
            &[
                counts(0, 0, &[], &[0.0, 1.2, 0.0]),
                counts(65, 16, &[(RIFLE, 55, 14), (PISTOL, 10, 2)], &[0.0; 3]),
                counts(0, 0, &[], &[0.0, 0.6, 0.0]),
            ],
            &who(20, 10, 0.83),
            class_of,
        );
        assert_eq!(acc.rows[&(1, "Rifle", 80)], Row { fired: 20, at_humans: 13, at_bots: 7, hits: 4, on_humans: 1, on_bots: 3 });
        assert_eq!(acc.rows[&(1, "Pistol", 80)], Row { fired: 10, at_humans: 7, at_bots: 3, hits: 2, on_humans: 1, on_bots: 1 });
        let total = acc.total();
        assert_eq!((total.fired, total.at_humans, total.at_bots, total.hits, total.on_humans, total.on_bots), (60, 50, 10, 15, 11, 4));
        let line = acc.line();
        assert!(line.contains("at humans 11/50 (22.0 %), at bots 4/10 (40.0 %); all 15/60 (25.0 %)"), "{line}");
        let json = acc.json();
        assert_eq!(json["at_humans"], serde_json::json!({"fired": 50, "hits": 11}));
        assert_eq!(json["bots"][0]["bot"], 1);
        assert_eq!(json["bots"][0]["team"], 1);
        assert_eq!(json["bots"][0]["rows"].as_array().unwrap().len(), 3);
    }

    /// Weapon rises that do not add up to the events' go to the held weapon; a rise with no press is unaimed and hits with
    /// no damage are on no known target; presses wait for the world whose bullets rise; a count that fell starts over.
    #[test]
    fn the_fallbacks_and_a_restart() {
        let mut acc = Accuracy::default();
        let who = |h: u32| [Occupant::Other, bot(1, 1.0, h, 0)];
        acc.world_with(&[counts(0, 0, &[], &[0.0; 2]), counts(0, 0, &[], &[0.0; 2])], &who(0), class_of);
        // No block, no press, no damage.
        acc.world_with(&[counts(0, 0, &[], &[0.0; 2]), counts(10, 2, &[], &[0.0; 2])], &who(0), class_of);
        assert_eq!(acc.rows[&(1, "Rifle", 100)], Row { fired: 10, hits: 2, ..Row::default() });
        // Presses with no rise yet wait for the next world's.
        acc.world_with(&[counts(0, 0, &[], &[0.0; 2]), counts(10, 2, &[], &[0.0; 2])], &who(4), class_of);
        acc.world_with(&[counts(0, 0, &[], &[0.0; 2]), counts(14, 2, &[], &[0.0; 2])], &who(0), class_of);
        assert_eq!(acc.rows[&(1, "Rifle", 100)].at_humans, 4);
        // A count that fell: a new entry; nothing counted, the next rise is.
        acc.world_with(&[counts(0, 0, &[], &[0.0; 2]), counts(3, 0, &[], &[0.0; 2])], &who(9), class_of);
        acc.world_with(&[counts(0, 0, &[], &[0.0; 2]), counts(5, 1, &[], &[0.0, 0.0])], &who(2), class_of);
        let total = acc.total();
        assert_eq!((total.fired, total.at_humans, total.hits), (16, 6, 3));
        let json = acc.json();
        assert_eq!(json["unaimed"], 10);
        assert_eq!(json["hits_unknown"], 3);
    }

    /// A place's statistics as the counts read them: events 22 and 23 over the kits, the per-weapon block, and the damage by
    /// inflictor over the kits.
    #[test]
    fn a_places_counts_are_its_statistics() {
        let mut player = PlayerStatistics::default();
        player.events[event::BULLET_FIRE] = [30, 0, 8];
        player.events[event::BULLET_HIT][0] = 9;
        player.received_damage[0][3] = 0.25;
        player.received_damage[2][3] = 0.5;
        let weapons = [WeaponCounts { dict_id: RIFLE, shots: 38, hits: 9, ..WeaponCounts::default() }];
        let counts = PlaceCounts::of(&player, Some(&weapons));
        assert_eq!((counts.fired, counts.hits), (38, 9));
        assert_eq!(counts.weapons, [(RIFLE, 38, 9)]);
        assert_eq!(counts.received_from[3], 0.75);
        assert_eq!(PlaceCounts::of(&player, None).weapons, []);
    }

    #[test]
    fn the_bands_are_steps_of_005() {
        assert_eq!([0.75, 0.79, 0.8, 0.85, 0.9, 1.0, 0.449].map(band), [75, 75, 80, 85, 90, 100, 45]);
    }

    #[test]
    fn rounds_go_to_their_target() {
        let mut at = RoundsAt::default();
        at.add(3, 2);
        at.add(3, 1);
        at.add(0, 4);
        assert_eq!(at.by_target().collect::<Vec<_>>(), [(0, 4), (3, 3)]);
    }
}
