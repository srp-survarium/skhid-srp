//! What walking through a damage zone costs a body, in the pools the zone's hits really take
//! from (batteries F2).
//!
//! The client routes a zone's hit once to each part named in the zone's `hit_parts_filter`,
//! through that part's armour against the zone's damage type (0x319AF0 -> `base_player::hit`
//! 0x2D9AE0 -> `body_part_parameters::hit_by_type` 0x329FF0: the damage times
//! `1 - clamp(armour - piercing, 0, 1)`), and the body table sends the result to pools by the
//! part and the type: toxic and radiation to **infection** (no regeneration, death at 0), fire
//! and shock to pain and the part's own pool, blunt to pain and the body
//! (`gameplay/hit_params/human_hit_params.options`, PROVEN). The bots measured every zone against
//! the body pool (part 0) and counted the raw hit: a toxic cloud they could cross in the books
//! killed them through a pool they never looked at, and a mask did nothing for them.
//!
//! [`Cost`] is a walk's loss in the pools that kill at 0 (body, head, infection and pain: the
//! table's thresholds), [`Reserve`] what a
//! body has left of them, and [`Budget`] the pair a decision needs: a reserve and the armour the
//! cost is worked out with. With no armour ([`Budget::raw`], the switch off) a zone costs its raw
//! hit in the body pool and the other pools are never short: the numbers the code always had.

use std::ops::{Add, Div, Mul};
use std::sync::Arc;

#[cfg(test)]
use mapdata::Vec3;
use survarium::v026g::damage::{self, ArmourParams};

use super::hazards::Hazard;
use super::pools::{self, Pools};

/// A walk's loss in each pool that can kill.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Cost {
    pub(super) body: f32,
    pub(super) head: f32,
    pub(super) infection: f32,
    pub(super) pain: f32,
}

impl Cost {
    pub(super) const ZERO: Self = Self {
        body: 0.0,
        head: 0.0,
        infection: 0.0,
        pain: 0.0,
    };

    /// A loss of the body pool alone (the raw hit).
    pub(super) fn body(amount: f32) -> Self {
        Self {
            body: amount,
            ..Self::ZERO
        }
    }

    /// The loss of a named pool of the body table; the pools that do not kill count for nothing.
    fn of_pool(pool: &str, amount: f32) -> Self {
        match pool {
            "body" => Self::body(amount),
            "head" => Self {
                head: amount,
                ..Self::ZERO
            },
            "infection" => Self {
                infection: amount,
                ..Self::ZERO
            },
            "pain" => Self {
                pain: amount,
                ..Self::ZERO
            },
            _ => Self::ZERO,
        }
    }

    /// Whether every pool's loss is finite.
    pub(super) fn is_finite(&self) -> bool {
        self.body.is_finite()
            && self.head.is_finite()
            && self.infection.is_finite()
            && self.pain.is_finite()
    }

    /// The largest loss of any pool.
    pub(super) fn most(&self) -> f32 {
        self.body.max(self.head).max(self.infection).max(self.pain)
    }
}

impl Add for Cost {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            body: self.body + other.body,
            head: self.head + other.head,
            infection: self.infection + other.infection,
            pain: self.pain + other.pain,
        }
    }
}

impl Mul<f32> for Cost {
    type Output = Self;

    fn mul(self, k: f32) -> Self {
        Self {
            body: self.body * k,
            head: self.head * k,
            infection: self.infection * k,
            pain: self.pain * k,
        }
    }
}

impl Div<f32> for Cost {
    type Output = Self;

    fn div(self, k: f32) -> Self {
        Self {
            body: self.body / k,
            head: self.head / k,
            infection: self.infection / k,
            pain: self.pain / k,
        }
    }
}

impl std::iter::Sum for Cost {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::ZERO, Add::add)
    }
}

/// What a body has of the pools that kill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Reserve {
    pub(super) body: f32,
    pub(super) head: f32,
    pub(super) infection: f32,
    pub(super) pain: f32,
}

impl Reserve {
    /// The body pool alone known; the others are never short.
    fn body(health: f32) -> Self {
        Self {
            body: health,
            head: f32::INFINITY,
            infection: f32::INFINITY,
            pain: f32::INFINITY,
        }
    }

    /// The pools of a bot's last world.
    fn of(pools: &Pools) -> Self {
        Self {
            body: pools.body,
            head: pools.head,
            infection: pools.infection,
            pain: pools.pain,
        }
    }

    /// Whether the body bears `cost` in every pool it takes from: at most `share` of the pool and
    /// leaves `left` of it. The body pool is always asked (what the code always did); the others
    /// only when the walk takes from them.
    pub(super) fn bears(&self, cost: Cost, share: f32, left: f32) -> bool {
        self.refusal(cost, share, left).is_none()
    }

    /// [owner-5] The first pool that does not bear `cost` ([`Self::bears`], the same tests in the same order), as the log
    /// writes it: the pool, its cost against the share it may take or the reserve it must leave (`left` scaled by each
    /// pool's max so `head` with `HEAD_MAX = 0.4` is compared on its own scale). `None`: borne.
    pub(super) fn refusal(&self, cost: Cost, share: f32, left: f32) -> Option<String> {
        let pool = |name: &str, value: f32, cost: f32, max: f32| {
            let min_left = left * max;
            if cost > share * value {
                Some(format!("{name} pool: cost {cost:.3} over {share:.2} of {value:.3}"))
            } else if value - cost < min_left {
                Some(format!("{name} pool: cost {cost:.3} leaves {:.3}, under {min_left:.2}", value - cost))
            } else {
                None
            }
        };
        pool("body", self.body, cost.body, pools::BODY_MAX)
            .or_else(|| (cost.head > 0.0).then(|| pool("head", self.head, cost.head, pools::HEAD_MAX)).flatten())
            .or_else(|| (cost.infection > 0.0).then(|| pool("infection", self.infection, cost.infection, pools::INFECTION_MAX)).flatten())
            .or_else(|| (cost.pain > 0.0).then(|| pool("pain", self.pain, cost.pain, pools::PAIN_MAX)).flatten())
    }

    /// The largest share of a pool `cost` takes (the body pool's with `max(1e-3)` under it, as the
    /// old `cost / health`): 0 for a pool it does not touch.
    pub(super) fn share(&self, cost: Cost) -> f32 {
        let of = |value: f32, cost: f32| if cost > 0.0 { cost / value.max(1e-3) } else { 0.0 };
        (cost.body / self.body.max(1e-3))
            .max(of(self.head, cost.head))
            .max(of(self.infection, cost.infection))
            .max(of(self.pain, cost.pain))
    }

    /// [zone start gate] Why a walk that costs `cost` is not begun (`None`: it may be): a pool it takes from is under `floor`
    /// at the start (`crossing::START_HEALTH`). Only the pools it takes from are read. A toxic or radiation crossing that
    /// costs the infection pool alone is not refused for a body pool the zone never touches. Chemical Plant's battery 0:
    /// 27 of 27 refusals were at body 0.24-0.67, the crossing infection only, and a human's body stayed 1.000 in that zone.
    /// Whether the walk kills or cripples stays [`Self::bears`]'s (the body pool always asked, `left` kept in each).
    pub(super) fn start_refusal(&self, cost: Cost, floor: f32) -> Option<String> {
        [
            ("body", self.body, cost.body, pools::BODY_MAX),
            ("head", self.head, cost.head, pools::HEAD_MAX),
            ("infection", self.infection, cost.infection, pools::INFECTION_MAX),
            ("pain", self.pain, cost.pain, pools::PAIN_MAX),
        ]
        .into_iter()
        .find(|&(_, have, takes, max)| takes > 0.0 && have < floor * max)
        .map(|(name, have, takes, max)| {
            format!(
                "{name} pool {have:.3} under {:.2} at the start (the walk takes {takes:.3} of it)",
                floor * max
            )
        })
    }

    /// [zone start gate] The pools `cost` takes from and what the body has of each, for the log: `infection 0.544 of 1.000`.
    pub(super) fn taken(&self, cost: Cost) -> String {
        let parts: Vec<String> = [("body", self.body, cost.body), ("head", self.head, cost.head), ("infection", self.infection, cost.infection), ("pain", self.pain, cost.pain)]
            .into_iter()
            .filter(|&(_, _, takes)| takes > 0.0)
            .map(|(name, have, takes)| format!("{name} {takes:.3} of {have:.3}"))
            .collect();
        if parts.is_empty() { "none".to_string() } else { parts.join(", ") }
    }

    /// Whether `cost` leaves at least `left` of each pool's max in every pool it takes from (the body pool always).
    pub(super) fn leaves(&self, cost: Cost, left: f32) -> bool {
        self.body - cost.body >= left * pools::BODY_MAX
            && (cost.head <= 0.0 || self.head - cost.head >= left * pools::HEAD_MAX)
            && (cost.infection <= 0.0 || self.infection - cost.infection >= left * pools::INFECTION_MAX)
            && (cost.pain <= 0.0 || self.pain - cost.pain >= left * pools::PAIN_MAX)
    }
}

/// What a body's kit brings against a zone's hits: its items' armour, and the two modifiers of its kit that
/// change a zone's hit (`owner-5/zone-price-design.md` 1.1, 1.4; PROVEN). Each bot's own: none is assumed.
/// - The armour of a part against a hit type is the SUM of the worn items' (`armor` 0x33F2C0 / 0x33F2DD), plus
///   Resistance's 0.05 a rank against the anomalous types (the client's hook at `body_part_parameters::hit_by_type`
///   0x32A083, patch 109; `client-patches/.../artefact_skills.rs` `Skills::armour`).
/// - An anomalous hit (toxic, radiation, fire, shock: the type table 0x92075C) is first scaled by
///   `max(0, 1 + anomaly_damage)` (modifier 8, `apply_anomaly_damage_modifier` 0x332890 -> `apply_modifier` 0x2D5AE0).
///
/// Not read: modifier 51 (`toxic_damage`, the infection share, 0x3328F0) and 58 (the antitoxin's coefficient, only
/// while the drug is on, 0x33DB30). No file of the rev-56 game data carries either and they are 0 in all 360 bot kits;
/// which hits 51 scales is not settled by the design's read.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ZoneArmour {
    items: Vec<&'static ArmourParams>,
    /// Resistance's rank, 0..=5 ([`resistance_rank`]).
    resistance: u8,
    /// `max(0, 1 + anomaly_damage)`; 1 for a kit without the modifier.
    anomaly_scale: Scale,
}

/// `max(0, 1 + modifier)`: a kit's scale of a hit (`apply_modifier` 0x2D5AE0); 1 when the kit has none.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Scale(f32);

impl Default for Scale {
    fn default() -> Self {
        Self(1.0)
    }
}

impl Scale {
    fn of_modifier(value: f32) -> Self {
        Self(if value.is_finite() { (1.0 + value).max(0.0) } else { 1.0 })
    }
}

/// Resistance's armour a rank against the anomalous types (`Skills::armour`: 5 isolation points).
const RESISTANCE_ARMOUR: f32 = 0.05;
/// Resistance's highest rank.
const RESISTANCE_MOST: u8 = 5;

/// The Keeper draw's highest value in bits 9..11 of modifier 40 (`artefact_skills.rs` `Draw::MOST`).
const DRAW_MOST: u32 = 6;

/// Resistance's rank in a kit's modifier 40 (`artefact_power`): bits 0..2 of the packed artefact skills, as the
/// client's patch reads them (`artefact_skills.rs` `Skills::parse`): a value that is not a whole number in 0..16384,
/// a rank past 5 or a Keeper draw (bits 9..11) of 7 is no skill at all.
fn resistance_rank(artefact_power: f32) -> u8 {
    if !(0.0..16384.0).contains(&artefact_power) || artefact_power != (artefact_power as u32) as f32 {
        return 0;
    }
    let bits = artefact_power as u32;
    let rank = (bits & 7) as u8;
    if rank <= RESISTANCE_MOST && (bits >> 9) & 7 <= DRAW_MOST { rank } else { 0 }
}

/// Whether `hit_type` is one of the anomalous types (toxic, radiation, fire, shock: 4..7 of the client's table).
fn anomalous(hit_type: &str) -> bool {
    matches!(hit_type, "toxic" | "radiation" | "fire" | "shock")
}

impl ZoneArmour {
    /// The armour among the items with the dictionary ids `dict_ids` (the items of a kit), no modifier.
    pub(super) fn of_items(dict_ids: impl IntoIterator<Item = u16>) -> Self {
        let mut items: Vec<&'static ArmourParams> = dict_ids
            .into_iter()
            .filter_map(|id| damage::armour().iter().find(|a| a.dict_id == id))
            .collect();
        items.sort_by_key(|a| a.dict_id);
        items.dedup_by_key(|a| a.dict_id);
        Self { items, ..Self::default() }
    }

    /// What a body with `profile` wears in its kit `kit`: the armour among that kit's items, and its modifiers ([`Self::of_kit`]).
    pub(crate) fn of_profile(profile: &survarium::v026g::match_msgs::static_info::MatchProfile, kit: usize) -> Self {
        let kit = profile.kits.get(kit);
        let slots = kit.into_iter().flat_map(|kit| kit.slots.iter().flatten());
        let ids = slots.filter_map(|&(index, _)| profile.items.get(usize::from(index)).map(|item| item.dict_id));
        Self::of_kit(ids, kit.map_or(&[][..], |kit| &kit.modifiers[..]))
    }

    /// [`Self::of_items`] with the kit's resolved modifiers `modifiers` (`MatchProfile` kit, by
    /// `survarium::v026g::skills::modifier_index`): modifier 8 and Resistance's rank in 40. The client reads the player's
    /// live kit in use; the server takes it from the worlds (`driven.rs`).
    pub(crate) fn of_kit(dict_ids: impl IntoIterator<Item = u16>, modifiers: &[f32]) -> Self {
        let at = |name: &str| survarium::v026g::skills::modifier_index(name).and_then(|i| modifiers.get(i).copied());
        Self {
            resistance: at("artefact_power").map_or(0, resistance_rank),
            anomaly_scale: at("anomaly_damage").map_or(Scale::default(), Scale::of_modifier),
            ..Self::of_items(dict_ids)
        }
    }

    /// The armour of the part `part` against hits of `hit_type`: the worn items' summed, plus Resistance's.
    pub(super) fn against(&self, part: &str, hit_type: &str) -> f32 {
        let worn: f32 = self.items.iter().map(|item| item.of_type(part, hit_type)).sum();
        if anomalous(hit_type) { worn + f32::from(self.resistance) * RESISTANCE_ARMOUR } else { worn }
    }

    /// A zone's hit of `hit_type` before armour, `raw`, under the kit's modifier 8.
    fn scaled(&self, hit_type: &str, raw: f32) -> f32 {
        if anomalous(hit_type) { raw * self.anomaly_scale.0 } else { raw }
    }

    /// A number that is equal for equal armour: the key of what depends on it.
    pub(super) fn key(&self) -> u64 {
        let step = |h: u64, v: u64| (h ^ v).wrapping_mul(0x100_0000_01b3);
        let items = self.items.iter().fold(0xcbf2_9ce4_8422_2325, |h, a| step(h, u64::from(a.dict_id)));
        step(step(items, u64::from(self.resistance)), u64::from(self.anomaly_scale.0.to_bits()))
    }
}

/// A zone's hit as the client hands it out (`damage_zone_core::hit_objects` 0x319AF0): `per_part_s` a second at full
/// intensity to each part its `hit_parts_filter` names, of its damage type. That is what the zone hands the parts,
/// not what the body loses: each part's share goes through the part's armour against the type
/// (`body_part_parameters::hit_by_type` 0x329FF0) and on to the pools by the body table (0x33FA80,
/// `human_hit_params`; [`damage::BodyParams::zone_hit`]). A baked zone's is read from its `Hazard`, a live field's
/// from its damage zone (`live_zones::WorldField::hit`).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ZoneHit {
    /// The parts named (a map file of format 4 or later): routed by the body table.
    Parts {
        /// The zone's `damage_type`.
        hit_type: String,
        /// `hit_parts_filter`'s names.
        parts: Vec<String>,
        /// What each part is handed a second at full intensity ([`mapdata::Damage::part_rate_per_s`]).
        per_part_s: f32,
        /// `max_armor_piercing`.
        piercing: f32,
    },
    /// Only the parts' count known (a file written before format 4, or the bench's made-up fields): `per_s` handed in
    /// all, priced as the raw hit in the body pool.
    Raw { per_s: f32 },
}

impl ZoneHit {
    /// The hit of a zone of `hit_type` whose file gives `damage`.
    pub(super) fn of(hit_type: &str, damage: &mapdata::Damage) -> Self {
        if damage.part_names.is_empty() {
            return Self::Raw { per_s: damage.rate_per_s() };
        }
        Self::Parts {
            hit_type: hit_type.to_owned(),
            parts: damage.part_names.clone(),
            per_part_s: damage.part_rate_per_s(),
            piercing: damage.armor_piercing,
        }
    }

    /// The hit of an active `FLM1` napalm ground pool: `total_per_s` raw pre-isolation `"fire"` DPS
    /// distributed across torso and feet (`front`, `left_foot`, `right_foot`), evaluated against the
    /// kit's thermal isolation and Resistance skill.
    pub(super) fn fire_pool(total_per_s: f32) -> Self {
        const PARTS: [&str; 3] = ["front", "left_foot", "right_foot"];
        Self::Parts {
            hit_type: "fire".to_owned(),
            parts: PARTS.into_iter().map(str::to_owned).collect(),
            per_part_s: total_per_s / PARTS.len() as f32,
            piercing: 0.0,
        }
    }

    /// What it hands the parts a second at full intensity, summed ([`mapdata::Damage::rate_per_s`]).
    pub(super) fn handed_per_s(&self) -> f32 {
        match self {
            Self::Parts { parts, per_part_s, .. } => per_part_s * parts.len() as f32,
            Self::Raw { per_s } => *per_s,
        }
    }

    /// What it takes a second at full intensity from the pools that kill, under `armour` (`None`: the raw hit in the
    /// body pool, the model off, as a baked zone's [`Hazard::cost_per_s`]).
    pub(super) fn cost_per_s(&self, armour: Option<&ZoneArmour>) -> Cost {
        match (self, armour) {
            (Self::Parts { hit_type, parts, per_part_s, piercing }, Some(armour)) => {
                routed(hit_type, parts, *per_part_s, *piercing, armour)
            }
            _ => Cost::body(self.handed_per_s()),
        }
    }
}

/// The pools that kill, under `armour`, for `per_part` a second of `hit_type` to each of `parts`
/// ([`damage::BodyParams::zone_hit`]), after the kit's modifier of an anomalous hit ([`ZoneArmour::scaled`]).
fn routed(hit_type: &str, parts: &[String], per_part: f32, piercing: f32, armour: &ZoneArmour) -> Cost {
    damage::human()
        .zone_hit(parts, hit_type, armour.scaled(hit_type, per_part), piercing, |part, hit_type| armour.against(part, hit_type))
        .into_iter()
        .map(|(pool, amount)| Cost::of_pool(&pool, amount))
        .sum()
}

/// How a battery's crossing was weighed with the pools routed (the bench's tally): asked, borne, refused.
/// Raw asks are not counted.
#[cfg(test)]
pub(super) mod asks {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTS: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

    pub(crate) fn count(borne: bool) {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        COUNTS[if borne { 1 } else { 2 }].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn counts() -> [u64; 3] {
        [0, 1, 2].map(|k| COUNTS[k].load(Ordering::Relaxed))
    }
}

/// The reserve a decision weighs a cost against, and the armour the cost is worked out with
/// (`None`: the raw hit in the body pool, the model off).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Budget {
    pub(super) reserve: Reserve,
    pub(super) armour: Option<Arc<ZoneArmour>>,
}

impl Budget {
    /// The raw model: `health` of the body pool, zones counted by their raw hit.
    pub(super) fn raw(health: f32) -> Self {
        Self {
            reserve: Reserve::body(health),
            armour: None,
        }
    }

    /// The pool-aware model: the pools of a bot and its armour.
    fn routed(pools: &Pools, armour: Arc<ZoneArmour>) -> Self {
        Self {
            reserve: Reserve::of(pools),
            armour: Some(armour),
        }
    }

    /// A bot's budget: its pools (`pools`, the body pool the world's latest: enemy fire counts) and the armour it wears.
    pub(super) fn of_bot(
        health: f32,
        pools: Option<Pools>,
        armour: &Arc<ZoneArmour>,
    ) -> Self {
        let pools = Pools { body: health, ..pools.unwrap_or(Pools::of_body(health)) };
        Self::routed(&pools, armour.clone())
    }

    /// The body pool the old rules read.
    pub(super) fn health(&self) -> f32 {
        self.reserve.body
    }

    /// What equal armour makes equal, for keys of what is worked out once for it (0: raw).
    #[cfg(test)]
    fn armour_key(&self) -> u64 {
        self.armour.as_ref().map_or(0, |a| a.key())
    }
}

/// [Gap 12] A walk's loss by the client's rule of when a zone hits (`damage_zone_core::hit_objects` 0x319AF0): a continuous
/// zone hits on every tick, its rate a second; an interval zone (`Damage::continuous` false) skips while its last hit
/// plus its interval is still ahead (0x319B01..0x319B1B), and a hit sets the ZONE's last hit to now (0x319D0E..0x319D15):
/// the cadence is the zone's, not the visit's, and an empty zone keeps its last hit (`hit_objects` runs only while its
/// sensor has members, 0x307E80). So an idle zone hits a body at once on entry, then every `interval_ms` while it is
/// in it; one that left and comes back before the interval is up takes no new hit. Priced so, each hit at the weight of
/// the step it falls in, not as the rate's fraction: a 0.3 s cut through a 0.6-a-second electro zone of Vostok Radar
/// Station takes 0.6, which the rate priced at 0.18. Each zone is idle when the walk begins (the most a walk can take;
/// a zone another body keeps hitting may be mid-cadence). Feed it the walk's steps in order ([`Self::step`]). 150 of
/// the 537 damage zones of the shipped projects are interval zones (fire 0.1 every 500 ms, electro 0.6 every 1,000 ms,
/// windmills and the underbridge).
#[derive(Clone, Debug, Default)]
pub(super) struct WalkPrice {
    /// The walk's time so far, s.
    clock: f32,
    /// The loss so far.
    loss: Cost,
    /// Each interval zone met: when, on the walk's clock, it may hit next.
    zones: Vec<ZoneClock>,
}

/// An interval zone's cadence on a walk's clock ([`WalkPrice`]).
#[derive(Clone, Copy, Debug)]
struct ZoneClock {
    /// The zone (`Hazard::zone`).
    zone: usize,
    /// Its interval, s.
    interval_s: f32,
    /// When it may hit next, s: its last hit plus its interval.
    next_s: f32,
}

impl WalkPrice {
    /// `seconds` on a floor where the zones `zones` hit, each at its weight of its full hit (the intensity there, or
    /// 1), under `armour` (`None`: the raw hit in the body pool), and live fields that take `live` a second (their
    /// hit priced under the same armour, [`ZoneHit::cost_per_s`]). A step in no zone is `zones` empty.
    pub(super) fn step<'z>(
        &mut self,
        zones: impl Iterator<Item = (&'z Hazard, f32)>,
        armour: Option<&ZoneArmour>,
        seconds: f32,
        live: Cost,
    ) {
        let (start, end) = (self.clock, self.clock + seconds);
        self.loss = self.loss + live * seconds;
        for (zone, weight) in zones {
            let per_s = match armour {
                None => Cost::body(zone.hit_per_s()),
                Some(armour) => zone.cost_per_s(armour),
            } * weight;
            let Some(interval_ms) = zone.damage.as_ref().filter(|d| !d.continuous && d.interval_ms > 0).map(|d| d.interval_ms)
            else {
                self.loss = self.loss + per_s * seconds;
                continue;
            };
            let interval_s = interval_ms as f32 / 1000.0;
            // One hit at this step's weight: the rate over one interval.
            let hit = per_s * interval_s;
            let at = match self.zones.iter().position(|c| c.zone == zone.zone) {
                Some(at) => at,
                None => {
                    self.zones.push(ZoneClock { zone: zone.zone, interval_s, next_s: start });
                    self.zones.len() - 1
                }
            };
            let clock = &mut self.zones[at];
            // Its hits in the step: from when it may hit next (or the step's start), every interval.
            let mut when = clock.next_s.max(start);
            while when < end {
                self.loss = self.loss + hit;
                when += clock.interval_s;
            }
            clock.next_s = clock.next_s.max(when);
        }
        self.clock = end;
    }

    /// The walk's loss so far.
    pub(super) fn total(&self) -> Cost {
        self.loss
    }
}

impl Hazard {
    /// What standing in this zone costs a second at full intensity under `armour`, in the pools
    /// that kill. A zone the map file gives no hit for is lethal (infinite, as
    /// [`Hazard::hit_per_s`]); one whose file names no parts (written before format 4) is its raw
    /// hit in the body pool, as before.
    pub(super) fn cost_per_s(&self, armour: &ZoneArmour) -> Cost {
        let Some(damage) = &self.damage else {
            return Cost::body(f32::INFINITY);
        };
        if damage.part_names.is_empty() {
            return Cost::body(self.hit_per_s());
        }
        self.cost_of(damage, damage.part_rate_per_s(), armour)
    }

    /// [`Self::cost_per_s`] by the client's rule for a body whose feet are at `point`: each part's hit
    /// `max_hit x 1000 / interval_ms` at the zone's intensity there ([`mapdata::Damage::rate_at`]), the interval included. What
    /// the bench's stand-in hurts its bodies with.
    #[cfg(test)]
    pub(super) fn client_cost_per_s(&self, armour: &ZoneArmour, point: Vec3) -> Cost {
        let Some(damage) = &self.damage else {
            return Cost::body(f32::INFINITY);
        };
        if damage.part_names.is_empty() {
            return Cost::body(self.hit_rate_at(point));
        }
        let d = mapdata::Shape::least_normalised_distance(&self.shapes, point);
        self.cost_of(damage, damage.part_rate_at(d), armour)
    }

    /// The pools that kill, under `armour`, for `per_part` a second to each part the zone hits ([`routed`], as a live
    /// field's [`ZoneHit::cost_per_s`]).
    fn cost_of(&self, damage: &mapdata::Damage, per_part: f32, armour: &ZoneArmour) -> Cost {
        routed(&self.damage_type, &damage.part_names, per_part, damage.armor_piercing, armour)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::anomalies::Control;

    /// [owner-5] `Reserve::refusal` is `bears`' own tests: none exactly when it bears, else the first pool that fails,
    /// by its share or its reserve.
    #[test]
    fn a_refusal_is_none_exactly_when_the_body_bears_it() {
        let reserve = Reserve { body: 1.0, head: 0.8, infection: 0.5, pain: 1.0 };
        let costs = [0.0f32, 0.1, 0.24, 0.26, 0.4, 0.6, 0.9];
        for &body in &costs {
            for &infection in &costs {
                for (share, left) in [(0.5, 0.4), (1.0, 0.0), (0.3, 0.6)] {
                    let cost = Cost { body, head: 0.0, infection, pain: 0.0 };
                    assert_eq!(reserve.bears(cost, share, left), reserve.refusal(cost, share, left).is_none(), "{cost:?} {share} {left}");
                }
            }
        }
        let cost = Cost { body: 0.1, head: 0.0, infection: 0.3, pain: 0.0 };
        assert_eq!(reserve.refusal(cost, 0.5, 0.0).as_deref(), Some("infection pool: cost 0.300 over 0.50 of 0.500"));
        assert_eq!(reserve.refusal(cost, 1.0, 0.4).as_deref(), Some("infection pool: cost 0.300 leaves 0.200, under 0.40"));
    }
    use crate::v026g::bots::hazards::Activity;
    use mapdata::{Damage, Vec3};

    fn zone(damage_type: &str, parts: &[&str], max_hit: f32, piercing: f32) -> Hazard {
        Hazard {
            name: "zone".into(),
            zone: 0,
            anomaly: None,
            damage_type: damage_type.into(),
            damage: Some(Damage {
                max_hit,
                armor_piercing: piercing,
                interval_ms: 1000,
                continuous: true,
                parts: parts.len() as u8,
                part_names: parts.iter().map(|p| (*p).to_owned()).collect(),
                ..Damage::default()
            }),
            centre: Vec3::ZERO,
            shapes: Vec::new(),
            control: Control::Static,
            activity: Activity::Always,
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    /// [Gap 12] An interval zone takes whole hits: one on entry, one each interval after (`ceil(t / interval)`), on the
    /// zone's own cadence (leaving it and coming back within the interval takes none). A continuous zone takes its rate.
    #[test]
    fn an_interval_zone_takes_whole_hits_a_continuous_one_its_rate() {
        let mut electro = zone("shock", &[], 0.6, 0.0);
        electro.damage.as_mut().unwrap().continuous = false;
        let hit = electro.hit_per_s(); // a second's rate: one hit every 1000 ms
        let walk = |steps: &[(bool, f32)]| {
            let mut price = WalkPrice::default();
            for &(inside, seconds) in steps {
                let zones: Vec<(&Hazard, f32)> = if inside { vec![(&electro, 1.0)] } else { Vec::new() };
                price.step(zones.into_iter(), None, seconds, Cost::ZERO);
            }
            price.total().body
        };
        assert!(near(walk(&[(true, 0.1), (true, 0.1), (true, 0.1)]), hit), "a 0.3 s cut takes one whole hit");
        assert!(near(walk(&[(true, 0.5), (true, 0.5)]), hit), "one second: one hit");
        assert!(near(walk(&[(true, 0.6), (true, 0.6)]), 2.0 * hit), "1.2 s: a second hit");
        // The cadence is the zone's: back in before its interval is up, no new hit; after it, a hit at once.
        assert!(near(walk(&[(true, 0.2), (false, 0.2), (true, 0.2)]), hit), "back in within the interval: no new hit");
        assert!(near(walk(&[(true, 0.2), (false, 1.0), (true, 0.2)]), 2.0 * hit), "back in after it: a hit");
        let fire = zone("fire", &[], 0.1, 0.0);
        let mut price = WalkPrice::default();
        price.step(std::iter::once((&fire, 1.0)), None, 0.3, Cost::ZERO);
        assert!(near(price.total().body, 0.3 * fire.hit_per_s()), "continuous: its rate");
    }

    /// Acid on the face costs the infection pool, not the body; a mask lowers it.
    #[test]
    fn a_toxic_zone_costs_the_infection_pool_and_a_mask_lowers_it() {
        let acid = zone("toxic", &["face"], 0.25, 0.0);
        let bare = acid.cost_per_s(&ZoneArmour::default());
        assert!(near(bare.infection, 0.25) && bare.body == 0.0 && bare.head == 0.0, "{bare:?}");
        // A mask that covers the face against toxic lowers it by its armour.
        if let Some((mask, _, armour)) = damage::armour().iter().find_map(|a| {
            a.typed
                .iter()
                .find(|(hit_box, ty, v)| hit_box == "face" && ty == "toxic" && *v > 0.0)
                .map(|(_, _, v)| (a, (), *v))
        }) {
            let worn = ZoneArmour::of_items([mask.dict_id]);
            assert!(near(worn.against("face", "toxic"), armour));
            let masked = acid.cost_per_s(&worn);
            assert!(near(masked.infection, 0.25 * (1.0 - armour.clamp(0.0, 1.0))), "{masked:?}");
            assert!(masked.infection < bare.infection);
            assert_eq!(worn.key(), ZoneArmour::of_items([mask.dict_id, mask.dict_id]).key());
            assert_ne!(worn.key(), ZoneArmour::default().key());
        }
        // Old files: no names, the raw hit in the body pool.
        let mut old = zone("toxic", &["face"], 0.25, 0.0);
        old.damage.as_mut().unwrap().part_names.clear();
        let raw = old.cost_per_s(&ZoneArmour::default());
        assert_eq!(raw, Cost::body(0.25 * 1.0));
    }

    /// [zone price] A bot's own kit prices a zone (design 1.4): Resistance 5 in modifier 40 adds 0.25 to the face's toxic
    /// armour, so a 0.70 mask counts 0.95 and the moss's 0.100 a second falls to 0.005; no mask, to 0.075. Modifier 8
    /// scales an anomalous hit before armour, never a bullet's type. A malformed modifier 40 is no skill.
    #[test]
    fn a_kits_resistance_and_anomaly_modifier_price_a_zone_by_the_clients_rule() {
        use survarium::v026g::skills::{MODIFIERS, modifier_index};
        let moss = zone("toxic", &["face"], 0.1, 0.0);
        let mut mods = [0.0f32; MODIFIERS];
        mods[modifier_index("artefact_power").unwrap()] = 5.0 + 8.0 + 2.0 * 512.0; // rank 5, Keeper, a draw
        let resisting = ZoneArmour::of_kit([], &mods);
        assert!(near(resisting.against("face", "toxic"), 0.25) && near(resisting.against("face", "ranged"), 0.0));
        assert!(near(moss.cost_per_s(&resisting).infection, 0.075), "no mask: 0.100 to 0.075");
        if let Some(mask) = damage::armour().iter().find(|a| a.typed.iter().any(|(b, t, v)| b == "face" && t == "toxic" && (*v - 0.7).abs() < 1e-6)) {
            let ids = [mask.dict_id];
            assert!(near(moss.cost_per_s(&ZoneArmour::of_items(ids)).infection, 0.030));
            assert!(near(moss.cost_per_s(&ZoneArmour::of_kit(ids, &mods)).infection, 0.005), "a 0.70 mask counts 0.95");
        }
        assert_ne!(resisting.key(), ZoneArmour::default().key());
        for bad in [6.0, 5.5, -1.0, 16384.0, 5.0 + 7.0 * 512.0] {
            assert_eq!(resistance_rank(bad), 0, "{bad}");
        }
        let mut weaker = [0.0f32; MODIFIERS];
        weaker[modifier_index("anomaly_damage").unwrap()] = -0.4;
        let kit = ZoneArmour::of_kit([], &weaker);
        assert!(near(moss.cost_per_s(&kit).infection, 0.06), "x (1 - 0.4)");
        assert!(near(kit.scaled("ranged", 1.0), 1.0));
        weaker[modifier_index("anomaly_damage").unwrap()] = -2.0;
        assert_eq!(moss.cost_per_s(&ZoneArmour::of_kit([], &weaker)).infection, 0.0, "max(0, 1 + S)");
    }

    /// Fire on the feet takes the pain pool (it kills at 0, and regenerates) and the legs' own
    /// pools, which do not kill: the cost is pain alone, 0.8 of the hit a foot.
    #[test]
    fn fire_on_the_feet_costs_the_pain_pool() {
        let fire = zone("fire", &["left_foot", "right_foot"], 0.1, 0.0);
        let cost = fire.cost_per_s(&ZoneArmour::default());
        assert!(near(cost.pain, 0.16) && cost.body == 0.0 && cost.infection == 0.0, "{cost:?}");
        // Fire on the torso takes the body pool too.
        let torso = zone("fire", &["front"], 0.1, 0.0);
        assert!(near(torso.cost_per_s(&ZoneArmour::default()).body, 0.1));
    }

    /// What a zone hands the parts is not what the body loses: the dynamic anomalies' pack (`dynamic_anomalies.md`'s
    /// table, `build.py` `MAX_HIT`) hands spring's nine parts 0.0625 of shock a second each, 0.5625 in all, and the
    /// body table takes pain 0.5 (every part feeds pain, 8.0 in all), the body 0.125 (back and front) and the head
    /// 0.0625 (brain); onyx's radiation on the same nine and lifebone's toxic on the face take infection 0.5. A
    /// [`ZoneHit`] prices as the baked zone of the same damage, and with no armour model as its raw hit.
    #[test]
    fn a_zones_hit_is_what_it_hands_the_parts_and_the_pools_take_it_by_type() {
        let nine = ["back", "front", "brain", "left_hip", "right_hip", "left_foot", "right_foot", "left_arm", "right_arm"];
        let bare = ZoneArmour::default();
        let hit = |hit_type: &str, parts: &[&str], max_hit: f32| {
            let baked = zone(hit_type, parts, max_hit, 0.0);
            let hit = ZoneHit::of(hit_type, baked.damage.as_ref().unwrap());
            assert_eq!(hit.cost_per_s(Some(&bare)), baked.cost_per_s(&bare), "{hit_type}: as the baked zone");
            assert_eq!(hit.cost_per_s(None), Cost::body(baked.hit_per_s()), "{hit_type}: the model off, its raw hit");
            assert!(near(hit.handed_per_s(), baked.hit_per_s()), "{hit_type}");
            hit
        };
        let spring = hit("shock", &nine, 0.0625);
        assert!(near(spring.handed_per_s(), 0.5625), "handed: {}", spring.handed_per_s());
        let cost = spring.cost_per_s(Some(&bare));
        assert!(near(cost.pain, 0.5) && near(cost.body, 0.125) && near(cost.head, 0.0625) && cost.infection == 0.0, "{cost:?}");
        let onyx = hit("radiation", &nine, 0.0556).cost_per_s(Some(&bare));
        assert!(near(onyx.infection, 9.0 * 0.0556) && onyx.body == 0.0 && onyx.head == 0.0 && onyx.pain == 0.0, "{onyx:?}");
        let lifebone = hit("toxic", &["face"], 0.5).cost_per_s(Some(&bare));
        assert!(near(lifebone.infection, 0.5) && lifebone.body == 0.0 && lifebone.pain == 0.0, "{lifebone:?}");
        // Only the parts' count known: the raw hit in the body pool, armour or not.
        let raw = ZoneHit::Raw { per_s: 0.5 };
        assert_eq!(raw.cost_per_s(Some(&bare)), Cost::body(0.5));
        assert_eq!(raw.cost_per_s(None), Cost::body(0.5));
    }

    /// A zone with no hit in the file is lethal.
    #[test]
    fn a_zone_with_no_hit_is_lethal() {
        let mut none = zone("toxic", &["face"], 0.25, 0.0);
        none.damage = None;
        assert!(!none.cost_per_s(&ZoneArmour::default()).is_finite());
    }

    #[test]
    fn a_reserve_bears_the_pools_the_walk_takes_from() {
        let full = Reserve {
            body: 1.0,
            head: 0.4,
            infection: 1.0,
            pain: 1.0,
        };
        // Share 0.5 and left 0.4 of a pool.
        assert!(full.bears(Cost::body(0.4), 0.5, 0.4));
        assert!(!full.bears(Cost::body(0.6), 0.5, 0.4));
        // Infection: 0.45 of 1.0 is borne; 0.3 of a 0.5 pool is not (over half).
        assert!(full.bears(Cost { infection: 0.45, ..Cost::ZERO }, 0.5, 0.4));
        let sick = Reserve { infection: 0.5, ..full };
        assert!(!sick.bears(Cost { infection: 0.3, ..Cost::ZERO }, 0.5, 0.4));
        // A pool the walk does not take from is not asked.
        assert!(full.bears(Cost::body(0.1), 0.5, 0.4));
        assert!(full.leaves(Cost { infection: 0.5, ..Cost::ZERO }, 0.4));
        assert!(!sick.leaves(Cost { infection: 0.3, ..Cost::ZERO }, 0.4));
    }

    /// `head` has max `HEAD_MAX = 0.40` (not 1.0): full-HP head must pass `start_refusal`, `refusal`, and `leaves`
    /// for a small head cost, while injured head (50% of max = 0.20) fails `start_refusal(cost, 0.70)`.
    #[test]
    fn head_pool_thresholds_scale_by_head_max() {
        let full = Reserve::of(&Pools::FULL);
        let small = Cost { head: 0.05, ..Cost::ZERO };
        assert_eq!(full.start_refusal(small, 0.70), None, "full head (0.40) meets 70% of HEAD_MAX (0.28)");
        assert_eq!(full.refusal(small, 0.5, 0.4), None, "head 0.40 - 0.05 = 0.35 >= 0.4 * 0.40 = 0.16");
        assert!(full.leaves(small, 0.4), "leaves 0.35 >= 0.16");

        // Head cost that drops below 40% of HEAD_MAX (0.16) is refused by both `refusal` and `leaves`.
        let heavy = Cost { head: 0.25, ..Cost::ZERO };
        assert!(full.refusal(heavy, 1.0, 0.4).is_some_and(|m| m.contains("head pool") && m.contains("under 0.16")));
        assert!(!full.leaves(heavy, 0.4));

        // Injured head at 50% of HEAD_MAX (0.20) fails `start_refusal` at 0.70 (threshold 0.28).
        let injured = Reserve { head: 0.20, ..full };
        let gate = injured.start_refusal(small, 0.70).expect("injured head must fail 70% start floor");
        assert!(gate.contains("head pool 0.200 under 0.28"), "{gate}");
    }

    /// The raw budget is the old rule: the body pool only, whatever the other pools.
    #[test]
    fn the_raw_budget_is_the_old_rule() {
        let budget = Budget::raw(0.8);
        assert_eq!(budget.armour_key(), 0);
        assert!(budget.reserve.bears(Cost::body(0.3), 0.5, 0.4));
        assert!(!budget.reserve.bears(Cost::body(0.5), 0.5, 0.4));
        // Even a zero cost needs 0.4 left in the body pool, as the old `bears(0, h)` did.
        assert!(!Reserve::body(0.3).bears(Cost::ZERO, 0.5, 0.4));
    }

    /// The pools that kill are the ones the table says kill.
    #[test]
    fn body_head_infection_and_pain_kill_and_the_limbs_do_not() {
        let human = damage::human();
        for name in ["body", "head", "infection", "pain"] {
            assert!(human.part(name).unwrap().lethal, "{name}");
        }
        for name in ["right_leg", "left_hand"] {
            assert!(!human.part(name).unwrap().lethal, "{name}");
        }
    }
}
