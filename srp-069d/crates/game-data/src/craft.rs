//! Workshop crafting rules (docs/notes/workshop.md): item-aware modifier pools, rank costs, reroll
//! costs, maximum rank, exchange. Data: `items[dict id]` parameters and `mod_groups` of game.options.
//!
//! Rules from the client data: a modifier group is allowed on an item when its `type` is in the item's
//! `available_modifications_mask` (LIKELY, server rule); one group per type; types already on the item
//! are excluded; grade by `drop_weight`. Rank = `min(3, base_rarity_level + modifiers on the item)`;
//! rank 3 is never craftable. Costs are `details_to_craft` / `premium_to_craft` indexed by rank.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::Deserialize;

/// Success chance in percent paid with spare parts (the "free" button) / gold: push 9B, shown by `CraftItem` and by
/// `ModuleUpgradePanel` (one pair for both windows: PROVEN, docs/notes/workshop.md section 1) and rolled by the
/// server. Values: fan wiki "Workshop", row "Same Rarity", snapshot 2022-05-27: 50 % with the ordinary currency
/// (the "Silver" column), 100 % with gold. NOT in the client or the game data (the push is the only carrier);
/// whether the 2022 table matches 0.69d is LIKELY, not checked. The outcome of a missed roll: result 0 = "neutral"
/// (`craft_result_neutral_label`), see `crate::merge`.
pub const CRAFT_CHANCE: (f32, f32) = (50.0, 100.0);
/// Offered rows per craft or reroll (the UI list size).
pub const OFFER_ROWS: usize = 3;
/// Highest rank: an item at rank 3 cannot be upgraded further.
pub const MAX_RANK: u32 = 3;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ItemParams {
    #[serde(default)]
    pub base_rarity_level: u32,
    /// indices of the set flags of `available_modifications_mask` (23 slot classes)
    #[serde(default)]
    pub mask: Vec<u32>,
    #[serde(default)]
    pub details_to_craft: Vec<u32>,
    #[serde(default)]
    pub premium_to_craft: Vec<u32>,
    #[serde(default)]
    pub details_to_reroll: u32,
    #[serde(default)]
    pub premium_to_reroll: u32,
    /// pocket group -> cells per unit (consumables)
    #[serde(default)]
    pub pocket_contains: BTreeMap<String, u32>,
    /// (modification group, value), e.g. (173, 1) = one pocket slot
    #[serde(default)]
    pub default_modifications: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModGroup {
    /// slot class (0..22)
    #[serde(rename = "type")]
    pub kind: u32,
    /// (grade, drop weight)
    pub grades: Vec<(u32, f64)>,
}

/// Source of randomness for the pickers (the server passes a real generator, tests a fixed one).
pub trait Roll {
    /// uniform in `0..n` (n > 0)
    fn below(&mut self, n: u32) -> u32;
    /// uniform in `[0, 1)`
    fn unit(&mut self) -> f64;
}

/// Small deterministic generator (SplitMix64) for tests and seeds.
pub struct SplitMix(pub u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl Roll for SplitMix {
    fn below(&mut self, n: u32) -> u32 {
        (self.next() % n.max(1) as u64) as u32
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Debug, Default)]
pub struct CraftData {
    items: HashMap<u16, ItemParams>,
    groups: BTreeMap<u32, ModGroup>,
}

/// What the upgrade costs and whether it is allowed (45 07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CraftQuote {
    pub rank: u32,
    pub price: u32,
    /// rank < 3, a price exists and the offer list is not empty is checked by the caller with `choices`
    pub allowed: bool,
}

impl CraftData {
    pub(crate) fn new(items: HashMap<u16, ItemParams>, groups: BTreeMap<u32, ModGroup>) -> CraftData {
        CraftData { items, groups }
    }

    pub fn params(&self, did: u16) -> Option<&ItemParams> {
        self.items.get(&did)
    }

    pub fn group(&self, group: u32) -> Option<&ModGroup> {
        self.groups.get(&group)
    }

    pub fn groups(&self) -> impl Iterator<Item = (u32, &ModGroup)> {
        self.groups.iter().map(|(g, m)| (*g, m))
    }

    /// Client rank: `min(3, base_rarity_level + modifiers on the record)`; 3 = not craftable.
    pub fn rank(&self, did: u16, n_mods: usize) -> u32 {
        let base = self.params(did).map(|p| p.base_rarity_level).unwrap_or(0);
        (base as usize + n_mods).min(MAX_RANK as usize) as u32
    }

    /// Upgrades still possible on a fresh item (3 for rank 0, 0 for rank-3 items).
    pub fn max_upgrades(&self, did: u16) -> u32 {
        MAX_RANK - self.rank(did, 0)
    }

    /// Price of the next upgrade: `details_to_craft` (spare parts) or `premium_to_craft` (gold) by rank;
    /// 0 at rank 3 or when the item has no cost row. The same as `CraftItem` shows (PROVEN, docs/notes/workshop.md
    /// section 1): `root.fill_item_craft_data` (0x20028CA90) sends the item's own `details_to_craft` unchanged and its
    /// `premium_to_craft` as `trunc(p * factor + 0.5)`, factor 1.0 unless a 94 notice of kind 0x24 / 0x25 / 0x26 sets
    /// 0.5 / 0.7 / 1.5 (the server sends none), and `CraftItem` indexes both by `ItemData.rank`.
    pub fn craft_price(&self, did: u16, n_mods: usize, gold: bool) -> u32 {
        let rank = self.rank(did, n_mods);
        if rank >= MAX_RANK {
            return 0;
        }
        let Some(p) = self.params(did) else { return 0 };
        let row = if gold { &p.premium_to_craft } else { &p.details_to_craft };
        if row.is_empty() {
            return 0;
        }
        row[(rank as usize).min(row.len() - 1)]
    }

    pub fn craft_quote(&self, did: u16, n_mods: usize, gold: bool) -> CraftQuote {
        let rank = self.rank(did, n_mods);
        let price = self.craft_price(did, n_mods, gold);
        CraftQuote { rank, price, allowed: rank < MAX_RANK && price > 0 }
    }

    /// Reroll cost (45 05): `premium_to_reroll` gold or `details_to_reroll` spare parts.
    pub fn reroll_price(&self, did: u16, gold: bool) -> u32 {
        self.params(did)
            .map(|p| if gold { p.premium_to_reroll } else { p.details_to_reroll })
            .unwrap_or(0)
    }

    /// Gold price of a "premium" row of a spare-parts reroll (45 06). The client shows `premium_cost` =
    /// `premium_to_reroll * f + 0.5` truncated (PROVEN 0x20028CF76..0x20028CFD8), f = lobby +0x7A52E4 = 1.0 unless a
    /// push 94 record of type 0x24..0x26 sets a sale factor; this server sends no such record, so the price is
    /// `premium_to_reroll`.
    pub fn reroll_premium_price(&self, did: u16) -> u32 {
        self.reroll_price(did, true)
    }

    /// Slot classes (types) an item accepts.
    pub fn mask(&self, did: u16) -> BTreeSet<u32> {
        self.params(did).map(|p| p.mask.iter().copied().collect()).unwrap_or_default()
    }

    /// Candidate groups per slot class: types in the item's mask, minus the types of its current modifiers
    /// (the pair `keep` being rerolled does not count as held). Groups sorted.
    pub fn candidates(&self, did: u16, mods: &[(u16, u16)], keep: Option<(u16, u16)>) -> BTreeMap<u32, Vec<u32>> {
        let mask = self.mask(did);
        let used: BTreeSet<u32> = mods
            .iter()
            .filter(|m| Some(**m) != keep)
            .filter_map(|(g, _)| self.groups.get(&(*g as u32)).map(|e| e.kind))
            .collect();
        let mut by_type: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (g, e) in &self.groups {
            if mask.contains(&e.kind) && !used.contains(&e.kind) {
                by_type.entry(e.kind).or_default().push(*g);
            }
        }
        by_type
    }

    /// Up to 3 offered (group, grade) pairs, sorted: 3 random types, one random group each, grade by weight.
    pub fn choices(&self, did: u16, mods: &[(u16, u16)], keep: Option<(u16, u16)>, rng: &mut dyn Roll) -> Vec<(u16, u16)> {
        let by_type = self.candidates(did, mods, keep);
        let mut types: Vec<u32> = by_type.keys().copied().collect();
        // partial Fisher-Yates: the first `take` entries are a random sample
        let take = OFFER_ROWS.min(types.len());
        for i in 0..take {
            let j = i + rng.below((types.len() - i) as u32) as usize;
            types.swap(i, j);
        }
        let mut out = Vec::new();
        for t in &types[..take] {
            let gs = &by_type[t];
            let grp = gs[rng.below(gs.len() as u32) as usize];
            let e = &self.groups[&grp];
            let total: f64 = e.grades.iter().map(|g| g.1).sum();
            let mut r = rng.unit() * total;
            let mut grade = e.grades.last().map(|g| g.0).unwrap_or(0);
            for (gr, w) in &e.grades {
                if r < *w {
                    grade = *gr;
                    break;
                }
                r -= *w;
            }
            out.push((grp as u16, grade as u16));
        }
        out.sort_unstable();
        out
    }

    /// `n` modifiers for a new item, one slot type each: every step offers [`Self::choices`] (3 random allowed types
    /// not on the item yet, a random group of each, grade by `drop_weight`) and takes one of them at random. Fewer
    /// when the item allows fewer types. Used for the hidden modifiers of a treasure-hunt item (`item_quality`,
    /// CHOICE: the workshop rules, the original server's roll is in no file).
    pub fn roll_mods(&self, did: u16, n: usize, rng: &mut dyn Roll) -> Vec<(u16, u16)> {
        let mut mods = Vec::new();
        for _ in 0..n {
            let offer = self.choices(did, &mods, None, rng);
            if offer.is_empty() {
                break;
            }
            mods.push(offer[rng.below(offer.len() as u32) as usize]);
        }
        mods
    }

    /// Reroll list (45 05): always [`OFFER_ROWS`] rows (the reader 0x200190918 reads exactly three pairs), no
    /// (group, grade) pair twice (copies showed as identical rows: the client draws exactly what is sent,
    /// 0x2002477E0 / 0x2002472D0).
    ///
    /// CHOICE (no file gives the original server's rule): first [`Self::choices`] as before (one row per free type, its
    /// weights unchanged), then, while rows are missing:
    /// 1. other groups of the free types, types not offered yet first, each in random order with a grade by weight;
    /// 2. other grades of the free groups, drawn by weight without replacement;
    /// 3. the old pair (a row that changes nothing) only when the pool holds no other pair;
    /// 4. a repeat of the last row only when the item allows fewer distinct pairs than rows (no such item in the 0.69d
    ///    data: every free group has more than three grades; the test checks it).
    ///
    /// The old pair is also kept out of the first pass's rows when another pair can take its place. No grade of drop
    /// weight 0 is offered: steps 1 and 2 skip them, and the first pass (like `roll_mods` of the treasure hunt, which
    /// draws from the same `choices`) cannot reach one, since every craftable group of the 0.69d data has only positive
    /// weights (the test checks every offered row).
    pub fn reroll_choices(&self, did: u16, mods: &[(u16, u16)], old: (u16, u16), rng: &mut dyn Roll) -> Vec<(u16, u16)> {
        let first = self.choices(did, mods, Some(old), rng);
        let by_type = self.candidates(did, mods, Some(old));
        let mut offer: Vec<(u16, u16)> = Vec::new();
        for p in first {
            if p != old && !offer.contains(&p) {
                offer.push(p);
            }
        }
        if offer.len() >= OFFER_ROWS {
            // the one-row-per-type draw filled the list: no more draws (the generator's stream stays as before)
            offer.sort_unstable();
            return offer;
        }
        let kind_of = |g: u32| self.groups.get(&g).map(|e| e.kind);
        // 1: groups not offered yet, those of a type not offered yet first
        let offered_groups: BTreeSet<u32> = offer.iter().map(|p| p.0 as u32).collect();
        let mut groups: Vec<u32> = by_type.values().flatten().copied().filter(|g| !offered_groups.contains(g)).collect();
        for i in 0..groups.len() {
            let j = i + rng.below((groups.len() - i) as u32) as usize;
            groups.swap(i, j);
        }
        let offered_types: BTreeSet<u32> = offer.iter().filter_map(|p| kind_of(p.0 as u32)).collect();
        groups.sort_by_key(|g| kind_of(*g).is_some_and(|t| offered_types.contains(&t)));
        for g in groups {
            if offer.len() >= OFFER_ROWS {
                break;
            }
            let free: Vec<(u32, f64)> = self.groups[&g].grades.iter().copied().filter(|(gr, w)| *w > 0.0 && (g as u16, *gr as u16) != old).collect();
            if let Some(gr) = weighted(&free, rng) {
                offer.push((g as u16, gr as u16));
            }
        }
        // 2: other grades of the free groups, by weight without replacement
        let mut pool: Vec<((u16, u16), f64)> = by_type
            .values()
            .flatten()
            .flat_map(|g| self.groups[g].grades.iter().map(move |(gr, w)| ((*g as u16, *gr as u16), *w)))
            .filter(|(p, w)| *w > 0.0 && *p != old && !offer.contains(p))
            .collect();
        while offer.len() < OFFER_ROWS && !pool.is_empty() {
            let total: f64 = pool.iter().map(|x| x.1).sum();
            let mut r = rng.unit() * total;
            let mut at = pool.len() - 1;
            for (i, (_, w)) in pool.iter().enumerate() {
                if r < *w {
                    at = i;
                    break;
                }
                r -= *w;
            }
            offer.push(pool.swap_remove(at).0);
        }
        // 3 and 4
        if offer.len() < OFFER_ROWS {
            offer.push(old);
        }
        while offer.len() < OFFER_ROWS {
            offer.push(*offer.last().unwrap());
        }
        offer.sort_unstable();
        offer
    }

    /// Does a craft roll succeed? `chance` in percent (CRAFT_CHANCE).
    pub fn roll_success(chance: f32, rng: &mut dyn Roll) -> bool {
        rng.unit() * 100.0 < chance as f64
    }
}

/// One grade of `(grade, weight)` rows by weight (the draw of [`CraftData::choices`]); None for an empty list.
fn weighted(rows: &[(u32, f64)], rng: &mut dyn Roll) -> Option<u32> {
    let last = rows.last()?.0;
    let total: f64 = rows.iter().map(|g| g.1).sum();
    let mut r = rng.unit() * total;
    for (gr, w) in rows {
        if r < *w {
            return Some(*gr);
        }
        r -= *w;
    }
    Some(last)
}

/// Silver per gold in the exchange window (`exchange_currency_rates`, all 250) and the 8D `+0x28` rate.
pub const EXCHANGE_RATE: u32 = 250;

/// 46 03: exchange `gold_units` (clamped to the gold held); returns (gold spent, silver gained).
pub fn exchange(gold_units: u32, gold_held: u32) -> (u32, u64) {
    let n = gold_units.min(gold_held);
    (n, n as u64 * EXCHANGE_RATE as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every held modifier of every item with a modification mask, rerolled with many seeds: three rows, no pair
    /// twice, every row a pair the item may hold (its group free with the old pair rerolled, a grade of that group), and
    /// the old pair only when no other pair is left. The fewer-than-three-types case of the old padding is in the data.
    #[test]
    fn reroll_rows_are_three_different_allowed_pairs() {
        crate::require_tables!();
        let gd = crate::testing::shared();
        let c = &gd.craft;
        let (mut items, mut padded_before, mut old_offered) = (0, 0, 0);
        for d in 0..=u16::MAX {
            if c.params(d).is_none_or(|p| p.mask.is_empty()) {
                continue;
            }
            for seed in 0..4u64 {
                let mods = c.roll_mods(d, 3, &mut SplitMix(seed));
                for &old in &mods {
                    let by_type = c.candidates(d, &mods, Some(old));
                    let pairs: usize = by_type.values().flatten().map(|g| c.groups[g].grades.iter().filter(|x| x.1 > 0.0).count()).sum();
                    if c.choices(d, &mods, Some(old), &mut SplitMix(seed)).len() < OFFER_ROWS {
                        padded_before += 1;
                    }
                    for s in 0..8u64 {
                        let rows = c.reroll_choices(d, &mods, old, &mut SplitMix(seed * 31 + s));
                        assert_eq!(rows.len(), OFFER_ROWS, "item {d} old {old:?}");
                        let set: BTreeSet<(u16, u16)> = rows.iter().copied().collect();
                        assert_eq!(set.len(), OFFER_ROWS, "item {d} mods {mods:?} old {old:?}: a pair twice in {rows:?}");
                        for (g, gr) in &rows {
                            let e = c.group(*g as u32).expect("known group");
                            assert!(by_type.get(&e.kind).is_some_and(|v| v.contains(&(*g as u32))), "item {d}: group {g} not free in {rows:?}");
                            assert!(e.grades.iter().any(|x| x.0 == *gr as u32 && x.1 > 0.0), "item {d}: grade {gr} of group {g}, drop weight > 0");
                        }
                        if rows.contains(&old) {
                            old_offered += 1;
                            assert!(pairs <= OFFER_ROWS, "item {d}: the old pair offered while {pairs} pairs exist");
                        }
                    }
                }
            }
            items += 1;
        }
        assert!(items > 100, "{items} items with a mask");
        assert!(padded_before > 0, "the bug case (fewer than three free types) occurs in the data");
        assert_eq!(old_offered, 0, "every item keeps three pairs besides the old one");
    }

    /// Control: with three or more free types and no old pair among the first rows, the offer is exactly the
    /// one-row-per-type draw of `choices` (same seed, same rows); `roll_mods` is untouched.
    #[test]
    fn a_reroll_with_three_free_types_keeps_the_choices_draw() {
        crate::require_tables!();
        let gd = crate::testing::shared();
        let c = &gd.craft;
        let mut same = 0;
        for d in 0..=u16::MAX {
            if c.params(d).is_none_or(|p| p.mask.len() < 5) {
                continue;
            }
            let mods = c.roll_mods(d, 1, &mut SplitMix(u64::from(d)));
            let Some(&old) = mods.first() else { continue };
            for s in 0..4u64 {
                let first = c.choices(d, &mods, Some(old), &mut SplitMix(s));
                if first.len() == OFFER_ROWS && !first.contains(&old) {
                    assert_eq!(c.reroll_choices(d, &mods, old, &mut SplitMix(s)), first, "item {d} seed {s}");
                    same += 1;
                }
            }
        }
        assert!(same > 100, "{same} offers compared");
    }
}
