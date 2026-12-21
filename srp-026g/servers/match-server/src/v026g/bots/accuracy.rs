//! [accuracy] The bots' shooting accuracy as the game resolves their bullets: by bot, weapon class and skill band, and the
//! match's totals at humans and at bots. Counts only: nothing decides by them. At the match's end they are one record of
//! the bot trace (`{"accuracy": ...}`, [`Accuracy::json`]) and one log line ([`Accuracy::line`]).
//!
//! - **The unit is the game's bullet**, the same as the humans' `shots` and `hits` of a match (`g26_match_players`):
//!   statistics event 22 adds each shot's bullet count, a shotgun's every pellet (`on_player_weapon_firing` 0x2F5500), and
//!   event 23 one for each bullet's first hit on another team's player (`on_player_damaged` 0x2F5450 under `hit_impl`'s
//!   flag); a pellet is a bullet of its own. A grenade's or a trap's hit is never in event 23 (its source gives no bullet:
//!   `docs/notes/kill_weapon.md` section 2, PROVEN; `snapshot_rules.md` 3.5).
//! - **A hit is the game's**: the trusted worlds' counts by place. Each world's rise over the world before goes to the
//!   place's bot then; a count that fell (a place taken by a new entry) starts over, as [`super::hit_share`] does.
//! - **The weapon class** is that of the bullets' weapon: patch 165's per-weapon counts (shots and hits by dict id) when
//!   their rises add up to the events'; otherwise the weapon in the bot's hands at the world. Dict id 0 (no weapon known)
//!   is kept apart (`no_weapon`), out of the rows and their splits: by the rule above it holds no grenade's hit, and a bot
//!   holds two weapons, so it is expected to stay 0.
//! - **Hits on humans or on bots**: the victims' `received_damage[kit][inflictor]`, which the same hit adds to for an
//!   enemy (generate_hit_event 0x2DA10A). The damage the bot did to human places and to bot places since the world before
//!   splits its hit rise; with none, the hits' target is not known (`hits_unknown`). A bot's grenade hurts too and is no
//!   bullet: it moves only the split of hits it shares a world with.
//! - **Bullets at humans or at bots**: the game does not say at whom a bullet that missed was fired; the bot's own presses
//!   do. Each tick's rounds go, with the tick's time, to the target of its last press ([`RoundsAt`], the rounds of the
//!   trace's `fired` records). A world takes the presses of its own time and before (the bullets it counts), so the last
//!   presses of a burst wait for the world whose bullets they are. A rise with no press taken is split by the bot's share
//!   of the match so far (`by_share`); one with neither is `unaimed`. So `at_humans + at_bots` cover the bullets whose
//!   hits are in `on_humans + on_bots`, and "at humans" is `on_humans / at_humans`.
//! - **The skill band** is the bot's skill at the world (`Bot::skill`, set at each spawn), in steps of 0.05.
//! - **The check**: at the end, each bot place's counted bullets and hits beside its last world's events 22/23. Counted
//!   above them means a rise was counted twice (a world rolled back and rose again); below, bullets of the place before
//!   its first world or of an entry before the bot's. A place that changed hands (its bot left and a late joiner took it,
//!   or another team's) is marked and not compared: its counts are the bot's, its last events the last entry's.
//!
//! Known limits: the hit split weighs damage, not bullets (a mixed world's hits split by pain); a row's hits can come
//! from bullets of an earlier world (`hits > fired` in a row at a respawn's skill change); a target's kind is the place's
//! at the world that takes the press.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use survarium::v026g::match_msgs::MAX_PLAYERS;
use survarium::v026g::match_msgs::snapshot::{PlayerStatistics, WeaponCounts, event};

use super::guns::WeaponClass;
use super::side::Side;
use super::view::Place;

/// The most presses a bot keeps untaken (a match whose worlds never come keeps the last ones only).
const KEPT_PRESSES: usize = 4_096;

/// A bot's rounds by its presses' targets, each tick's with its time, until a world takes them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct RoundsAt(VecDeque<(u32, Place, u32)>);

impl RoundsAt {
    /// `rounds` fired at `time` at `target` (times rise).
    pub(super) fn add(&mut self, time: u32, target: Place, rounds: u32) {
        match self.0.back_mut() {
            Some(last) if last.0 == time && last.1 == target => last.2 = last.2.saturating_add(rounds),
            _ => {
                if self.0.len() >= KEPT_PRESSES {
                    self.0.pop_front();
                }
                self.0.push_back((time, target, rounds));
            }
        }
    }

    /// The rounds fired at `until` and before, by target; the later ones stay.
    pub(super) fn take_until(&mut self, until: u32) -> Vec<(Place, u32)> {
        let n = self.0.partition_point(|&(time, ..)| time <= until);
        self.0.drain(..n).map(|(_, target, rounds)| (target, rounds)).collect()
    }
}

/// A place's counts in one trusted world (its statistics, over its kits).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlaceCounts {
    /// Bullets fired (event 22) and bullets that hit an enemy (event 23).
    pub(super) fired: u32,
    pub(super) hits: u32,
    /// Patch 165's counts: (dict id, shots, hits); empty from a game that keeps none.
    weapons: Vec<(u16, u32, u32)>,
    /// The damage it took from each inflictor place.
    pub(super) received_from: [f32; MAX_PLAYERS],
}

impl Default for PlaceCounts {
    fn default() -> Self {
        Self { fired: 0, hits: 0, weapons: Vec::new(), received_from: [0.0; MAX_PLAYERS] }
    }
}

impl PlaceCounts {
    /// A place's statistics and its per-weapon counts (`None`: the world has no block).
    pub(crate) fn of(player: &PlayerStatistics, weapons: Option<&[WeaponCounts]>) -> Self {
        let sum = |kits: &[u16]| kits.iter().map(|&n| u32::from(n)).sum::<u32>();
        let mut received_from = [0.0; MAX_PLAYERS];
        for kit in &player.received_damage {
            received_from.iter_mut().zip(kit).for_each(|(sum, &d)| *sum += d);
        }
        Self {
            fired: sum(&player.events[event::BULLET_FIRE]),
            hits: sum(&player.events[event::BULLET_HIT]),
            weapons: weapons
                .unwrap_or_default()
                .iter()
                .map(|w| (w.dict_id, u32::from(w.shots), u32::from(w.hits)))
                .collect(),
            received_from,
        }
    }
}

/// A place's entry at a world, as the counts need it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Occupant {
    Bot(BotNow),
    /// A human's, or nobody's (an empty place fires nothing and takes no damage).
    Other,
}

/// A bot at a world: its side, its life's skill, the class of the weapon in its hands, and its rounds pressed at humans
/// and at bots up to the world's time and since the world before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BotNow {
    pub(super) side: Side,
    pub(super) skill: f32,
    pub(super) held: WeaponClass,
    pub(super) aimed: Aimed,
}

/// Rounds pressed at humans and at bots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Aimed {
    pub(super) humans: u32,
    pub(super) bots: u32,
}

impl Aimed {
    fn add(&mut self, other: Aimed) {
        self.humans = self.humans.saturating_add(other.humans);
        self.bots = self.bots.saturating_add(other.bots);
    }

    fn any(&self) -> bool {
        self.humans > 0 || self.bots > 0
    }
}

/// One row's counts: bullets fired and of them aimed at humans and at bots; hits, and of them on humans and on bots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Row {
    fired: u64,
    at_humans: u64,
    at_bots: u64,
    hits: u64,
    on_humans: u64,
    on_bots: u64,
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

/// Bullets and hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tally {
    fired: u64,
    hits: u64,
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

/// The class of a weapon by its non-zero dict id (the game data's weapons); `None` for an item that is no weapon.
fn class_of_dict(dict_id: u16) -> Option<WeaponClass> {
    survarium::v026g::weapons::all().iter().find(|w| w.dict_id == dict_id).map(WeaponClass::of)
}

/// A rise split by weapon: the classes' `(class, fired, hits)`, and dict id 0's `(fired, hits)`.
type ByClass = (Vec<(Option<WeaponClass>, u32, u32)>, (u32, u32));

/// The match's counts.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Accuracy {
    /// Each place's counts at the last world.
    last: Vec<Option<PlaceCounts>>,
    /// By bot place, its rounds pressed at humans and at bots so far (since its entry's first world): the share that
    /// splits a rise with no press taken.
    share: Vec<Aimed>,
    /// By (bot place, weapon class, skill band in hundredths).
    rows: BTreeMap<(Place, &'static str, u32), Row>,
    /// By bot place: its side at its last counted world, and its bullets and hits under dict id 0.
    sides: BTreeMap<Place, Side>,
    /// Counted bot places that changed hands since (a bot that left gives its place to a late joiner and never comes
    /// back, `Bots::entered`; or another team's): their counts are several entries', their last events the last one's.
    changed: BTreeSet<Place>,
    no_weapon: BTreeMap<Place, Tally>,
    /// Bullets split by the bot's share of the match (no press taken with their world).
    by_share: u64,
}

impl Accuracy {
    /// A trusted world's counts by place, and each place's entry then.
    pub(super) fn world(&mut self, counts: &[PlaceCounts], who: &[Occupant]) {
        self.world_with(counts, who, class_of_dict)
    }

    fn world_with(&mut self, counts: &[PlaceCounts], who: &[Occupant], class_of: impl Fn(u16) -> Option<WeaponClass>) {
        if self.last.len() < counts.len() {
            self.last.resize(counts.len(), None);
        }
        if self.share.len() < counts.len() {
            self.share.resize(counts.len(), Aimed::default());
        }
        let before: Vec<Option<PlaceCounts>> =
            counts.iter().enumerate().map(|(place, now)| self.last[place].replace(now.clone())).collect();
        for (shooter, now) in counts.iter().enumerate() {
            let Some(Occupant::Bot(bot)) = who.get(shooter).copied() else {
                self.share[shooter] = Aimed::default();
                if self.sides.contains_key(&shooter) {
                    self.changed.insert(shooter);
                }
                continue;
            };
            if self.sides.get(&shooter).is_some_and(|&side| side != bot.side) {
                self.changed.insert(shooter);
            }
            // The first world, or a count that fell: no rise to put to anyone; a new entry's share.
            let Some(prev) = before[shooter].as_ref().filter(|p| now.fired >= p.fired && now.hits >= p.hits) else {
                self.share[shooter] = bot.aimed;
                continue;
            };
            let (fired, hits) = (now.fired - prev.fired, now.hits - prev.hits);
            // Bullets split by the presses the world took, else by the share so far.
            let weights = if bot.aimed.any() {
                Some(bot.aimed)
            } else if fired > 0 && self.share[shooter].any() {
                self.by_share += u64::from(fired);
                Some(self.share[shooter])
            } else {
                None
            };
            self.share[shooter].add(bot.aimed);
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
            let (classes, (no_fired, no_hits)) = Self::by_class(prev, now, (fired, hits), bot.held, &class_of);
            if no_fired > 0 || no_hits > 0 {
                let apart = self.no_weapon.entry(shooter).or_default();
                apart.fired += u64::from(no_fired);
                apart.hits += u64::from(no_hits);
            }
            for (class, fired, hits) in classes {
                let (at_humans, at_bots) = weights
                    .and_then(|w| split(fired, f64::from(w.humans), f64::from(w.bots)))
                    .unwrap_or((0, 0));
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
            self.sides.insert(shooter, bot.side);
        }
    }

    /// A rise `(fired, hits)` by weapon class: patch 165's per-weapon rises when they add up to it (dict id 0's apart),
    /// else all the held weapon's.
    fn by_class(
        prev: &PlaceCounts,
        now: &PlaceCounts,
        (fired, hits): (u32, u32),
        held: WeaponClass,
        class_of: &impl Fn(u16) -> Option<WeaponClass>,
    ) -> ByClass {
        let held_all = || (vec![(Some(held), fired, hits)], (0, 0));
        let mut parts: Vec<(Option<WeaponClass>, u32, u32)> = Vec::new();
        let mut apart = (0u32, 0u32);
        let (mut sum_fired, mut sum_hits) = (0u32, 0u32);
        for &(dict_id, shots, hit) in &now.weapons {
            let (was_shots, was_hits) =
                prev.weapons.iter().find(|w| w.0 == dict_id).map_or((0, 0), |&(_, shots, hits)| (shots, hits));
            let (Some(d_shots), Some(d_hits)) = (shots.checked_sub(was_shots), hit.checked_sub(was_hits)) else {
                return held_all();
            };
            sum_fired = sum_fired.saturating_add(d_shots);
            sum_hits = sum_hits.saturating_add(d_hits);
            if d_shots == 0 && d_hits == 0 {
                continue;
            }
            if dict_id == 0 {
                apart = (apart.0 + d_shots, apart.1 + d_hits);
                continue;
            }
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
            (parts, apart)
        } else {
            held_all()
        }
    }

    /// The match's totals: all the bots' rows added up.
    fn total(&self) -> Row {
        let mut total = Row::default();
        self.rows.values().for_each(|row| total.add(row));
        total
    }

    /// Each counted bot place's bullets and hits: its rows' and dict id 0's.
    fn counted(&self) -> BTreeMap<Place, Tally> {
        let mut counted: BTreeMap<Place, Tally> = BTreeMap::new();
        for (&(place, ..), row) in &self.rows {
            let t = counted.entry(place).or_default();
            t.fired += row.fired;
            t.hits += row.hits;
        }
        for (&place, apart) in &self.no_weapon {
            let t = counted.entry(place).or_default();
            t.fired += apart.fired;
            t.hits += apart.hits;
        }
        counted
    }

    /// A place's events 22 and 23 at its last world.
    fn events(&self, place: Place) -> Option<Tally> {
        self.last
            .get(place)?
            .as_ref()
            .map(|c| Tally { fired: u64::from(c.fired), hits: u64::from(c.hits) })
    }

    /// The check, of the bot places that did not change hands: those whose counts equal their last world's events, and
    /// those above or below them (`place counted/events` of bullets and hits).
    fn check(&self) -> (usize, Vec<String>, Vec<String>) {
        let (mut equal, mut above, mut below) = (0, Vec::new(), Vec::new());
        for (place, c) in self.counted() {
            let Some(e) = self.events(place).filter(|_| !self.changed.contains(&place)) else {
                continue;
            };
            let text = format!("{place}: {}/{} fired, {}/{} hits", c.fired, e.fired, c.hits, e.hits);
            if c == e {
                equal += 1;
            } else if c.fired > e.fired || c.hits > e.hits {
                above.push(text);
            } else {
                below.push(text);
            }
        }
        (equal, above, below)
    }

    /// The match-end log line.
    pub(super) fn line(&self) -> String {
        let t = self.total();
        let pct = |hits: u64, fired: u64| match fired {
            0 => "-".to_owned(),
            _ => format!("{:.1} %", 100.0 * hits as f64 / fired as f64),
        };
        let apart = self.no_weapon.values().fold(Tally::default(), |a, b| Tally { fired: a.fired + b.fired, hits: a.hits + b.hits });
        let (equal, above, below) = self.check();
        let list = |v: &[String]| match v.len() {
            0 => "none".to_owned(),
            n if n <= 4 => v.join("; "),
            n => format!("{}; {} more", v[..4].join("; "), n - 4),
        };
        format!(
            "bots accuracy (the game's bullets, a shotgun pellet each): at humans {}/{} ({}), at bots {}/{} ({}); all {}/{} ({}); \
             {} bullets split by the bot's share so far, {} with no press known, {} hits on no known target, {}/{} under no \
             weapon; counted = the last world's events 22/23 for {} bot places, above them: {}, below them: {}; \
             {} changed hands (not compared)",
            t.on_humans,
            t.at_humans,
            pct(t.on_humans, t.at_humans),
            t.on_bots,
            t.at_bots,
            pct(t.on_bots, t.at_bots),
            t.hits,
            t.fired,
            pct(t.hits, t.fired),
            self.by_share,
            t.fired - t.at_humans - t.at_bots,
            t.hits - t.on_humans - t.on_bots,
            apart.hits,
            apart.fired,
            equal,
            list(&above),
            list(&below),
            self.changed.len(),
        )
    }

    /// The match-end record: the totals and each bot's rows, its dict id 0 counts and its place's last events.
    pub(super) fn json(&self) -> serde_json::Value {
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
        let tally = |t: Tally| serde_json::json!({ "fired": t.fired, "hits": t.hits });
        serde_json::json!({
            "unit": "bullet: statistics events 22/23, a shotgun pellet each",
            "at_humans": { "fired": t.at_humans, "hits": t.on_humans },
            "at_bots": { "fired": t.at_bots, "hits": t.on_bots },
            "all": { "fired": t.fired, "hits": t.hits },
            "by_share": self.by_share,
            "unaimed": t.fired - t.at_humans - t.at_bots,
            "hits_unknown": t.hits - t.on_humans - t.on_bots,
            "bots": bots
                .into_iter()
                .map(|(place, rows)| {
                    serde_json::json!({
                        "bot": place,
                        "team": self.sides.get(&place).map(|side| side.byte()),
                        "rows": rows,
                        "no_weapon": self.no_weapon.get(&place).copied().map(tally),
                        "events": self.events(place).map(tally),
                        "changed_hands": self.changed.contains(&place),
                    })
                })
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
        Occupant::Bot(BotNow { side: Side::of_byte(team), skill, held: WeaponClass::Rifle, aimed: Aimed { humans, bots } })
    }

    fn counts(fired: u32, hits: u32, weapons: &[(u16, u32, u32)], received_from: &[f32]) -> PlaceCounts {
        let mut from = [0.0; MAX_PLAYERS];
        from[..received_from.len()].copy_from_slice(received_from);
        PlaceCounts { fired, hits, weapons: weapons.to_vec(), received_from: from }
    }

    /// Places: 0 a human, 1 a bot of team 1 shooting, 2 a bot of team 0. The first world puts nothing; the next ones put
    /// each rise to the shooter's class and band, its bullets split by its presses' targets and its hits by the damage.
    #[test]
    fn a_bots_rise_splits_by_its_targets_and_the_damage_it_did() {
        let mut acc = Accuracy::default();
        let who = |h: u32, b: u32, skill: f32| [Occupant::Other, bot(1, skill, h, b), bot(0, 0.5, 0, 0)];
        acc.world_with(
            &[counts(0, 0, &[], &[0.0; 3]), counts(5, 1, &[(RIFLE, 5, 1)], &[0.0; 3]), counts(0, 0, &[], &[0.0; 3])],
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
        // Counted 60/15 against events 65/16: the first world's 5/1 came before any rise.
        assert!(line.contains("for 0 bot places, above them: none, below them: 1: 60/65 fired, 15/16 hits"), "{line}");
        let json = acc.json();
        assert_eq!(json["at_humans"], serde_json::json!({"fired": 50, "hits": 11}));
        assert_eq!(json["bots"][0]["bot"], 1);
        assert_eq!(json["bots"][0]["team"], 1);
        assert_eq!(json["bots"][0]["events"], serde_json::json!({"fired": 65, "hits": 16}));
        assert_eq!(json["bots"][0]["rows"].as_array().unwrap().len(), 3);
    }

    /// A rise with no press taken splits by the bot's share so far; with no share either it is unaimed. Weapon rises that
    /// do not add up go to the held weapon; hits with no damage are on no known target; a count that fell starts over.
    #[test]
    fn the_share_the_fallbacks_and_a_restart() {
        let mut acc = Accuracy::default();
        let who = |h: u32, b: u32| [Occupant::Other, bot(1, 1.0, h, b)];
        let z = [0.0; 2];
        acc.world_with(&[counts(0, 0, &[], &z), counts(0, 0, &[], &z)], &who(0, 0), class_of);
        // No block, no press, no share, no damage: unaimed, on no known target.
        acc.world_with(&[counts(0, 0, &[], &z), counts(10, 2, &[], &z)], &who(0, 0), class_of);
        assert_eq!(acc.rows[&(1, "Rifle", 100)], Row { fired: 10, hits: 2, ..Row::default() });
        // Presses 3:1 with this world's bullets.
        acc.world_with(&[counts(0, 0, &[], &z), counts(18, 2, &[], &z)], &who(3, 1), class_of);
        // The next world's bullets came with no press taken: the share so far, 3:1.
        acc.world_with(&[counts(0, 0, &[], &z), counts(22, 2, &[], &z)], &who(0, 0), class_of);
        assert_eq!(acc.rows[&(1, "Rifle", 100)].at_humans, 6 + 3);
        assert_eq!(acc.by_share, 4);
        // A count that fell: a new entry; nothing counted, its share starts again from its presses.
        acc.world_with(&[counts(0, 0, &[], &z), counts(3, 0, &[], &z)], &who(0, 2), class_of);
        acc.world_with(&[counts(0, 0, &[], &z), counts(5, 1, &[], &z)], &who(0, 0), class_of);
        let total = acc.total();
        assert_eq!((total.fired, total.at_humans, total.at_bots, total.hits), (24, 9, 5, 3));
        let json = acc.json();
        assert_eq!((json["unaimed"].clone(), json["hits_unknown"].clone(), json["by_share"].clone()), (10.into(), 3.into(), 6.into()));
    }

    /// Dict id 0's rise is kept apart, out of the rows; the check sees a count rolled back and risen again as counted twice.
    #[test]
    fn no_weapon_apart_and_the_check() {
        let mut acc = Accuracy::default();
        let who = [Occupant::Other, bot(1, 0.9, 4, 0)];
        let hit_human = |d: f32| [0.0, d];
        acc.world_with(&[counts(0, 0, &[], &[0.0; 2]), counts(0, 0, &[], &[0.0; 2])], &who, class_of);
        acc.world_with(
            &[counts(0, 0, &[], &hit_human(0.5)), counts(12, 3, &[(0, 2, 1), (RIFLE, 10, 2)], &[0.0; 2])],
            &who,
            class_of,
        );
        assert_eq!(acc.rows[&(1, "Rifle", 90)], Row { fired: 10, at_humans: 10, at_bots: 0, hits: 2, on_humans: 2, on_bots: 0 });
        assert_eq!(acc.no_weapon[&1], Tally { fired: 2, hits: 1 });
        assert_eq!(acc.check(), (1, vec![], vec![]), "rows and dict 0 add up to the events");
        // A world rolled back (11/3) and the next rose again to 14/3: the 12 -> 11 fall starts over, 11 -> 14 counts.
        acc.world_with(&[counts(0, 0, &[], &hit_human(0.5)), counts(11, 3, &[(0, 2, 1), (RIFLE, 9, 2)], &[0.0; 2])], &who, class_of);
        acc.world_with(&[counts(0, 0, &[], &hit_human(0.5)), counts(14, 3, &[(0, 2, 1), (RIFLE, 12, 2)], &[0.0; 2])], &who, class_of);
        let (_, above, _) = acc.check();
        assert_eq!(above, ["1: 15/14 fired, 3/3 hits"]);
        let json = acc.json();
        assert_eq!(json["bots"][0]["no_weapon"], serde_json::json!({"fired": 2, "hits": 1}));
        assert!(acc.line().contains("1/2 under no weapon"), "{}", acc.line());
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

    /// A place that changed hands (its bot left, a late joiner took it) is marked and left out of the check: its counts are
    /// the bot's, its last events the joiner's.
    #[test]
    fn a_place_that_changed_hands_is_not_compared() {
        let mut acc = Accuracy::default();
        let z = [0.0; 2];
        let bot_there = [Occupant::Other, bot(1, 0.5, 2, 0)];
        let human_there = [Occupant::Other, Occupant::Other];
        acc.world_with(&[counts(0, 0, &[], &z), counts(0, 0, &[], &z)], &bot_there, class_of);
        acc.world_with(&[counts(0, 0, &[], &z), counts(10, 2, &[], &z)], &bot_there, class_of);
        assert_eq!(acc.check(), (1, vec![], vec![]));
        // The joiner's counts go on from the place's.
        acc.world_with(&[counts(0, 0, &[], &z), counts(25, 7, &[], &z)], &human_there, class_of);
        assert_eq!(acc.check(), (0, vec![], vec![]), "not compared");
        assert!(acc.line().ends_with("; 1 changed hands (not compared)"), "{}", acc.line());
        assert_eq!(acc.json()["bots"][0]["changed_hands"], true);
    }

    /// A world takes the presses of its time and before; the later ones wait for the next.
    #[test]
    fn a_world_takes_the_presses_up_to_its_time() {
        let mut at = RoundsAt::default();
        at.add(1_000, 3, 2);
        at.add(1_000, 3, 1);
        at.add(1_050, 0, 4);
        at.add(1_100, 3, 1);
        assert_eq!(at.take_until(1_050), [(3, 3), (0, 4)]);
        assert_eq!(at.take_until(1_050), []);
        assert_eq!(at.take_until(2_000), [(3, 1)]);
    }
}
