//! Patch 229: srp's own player modifiers, beside the game's 68 (docs/notes/srp-modifiers.md).
//!
//! An armour piece or a booster carries them in its cooked config as `parameters/<name>` (a
//! modification's path, as every bonus), read once when the item is made. They count for the kit
//! whose lists the game links the item's own nodes into (add_modifiers), until the game empties
//! that kit's lists: so a kit's value is always what its items give, where and when the game's
//! own 68 are, and nothing of it is kept in the world. A kit that wears a whole armour set with
//! srp modifiers in its bonus has them too: srp decides the set is whole (as for the set's lines of
//! the 68) and packs them into the kit's block, which the game has from the match's static info
//! ([`SetLines`], [`with_set`]).
#![forbid(unsafe_code)]

use crate::vostok::{Context, Flow, NoExit, srp_modifiers as hooks};

/// srp's modifiers and a whole set's lines of them: one definition with srp's servers, which pack a
/// kit's whole armour set into its block ([`SetLines`], `docs/notes/set-bonuses.md`).
pub use srp_modifier_kinds::{SetLines, SrpModifier};

/// An item's srp modifiers, as its config gives them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Values([f32; SrpModifier::ALL.len()]);

impl Values {
    pub fn read(mut value: impl FnMut(SrpModifier) -> f32) -> Values {
        Values(SrpModifier::ALL.map(&mut value))
    }

    pub fn get(self, kind: SrpModifier) -> f32 {
        self.0[kind.index()]
    }

    fn is_empty(self) -> bool {
        self.0.iter().all(|&value| value == 0.0)
    }
}

/// A kit's value of `kind`: `items`, what its linked items carry, and then what its whole armour
/// set adds: `set`, the kit's block's [`srp_modifier_kinds::SET_MODIFIER`] as srp packed it (0 for
/// a kit in no whole set; srp is its only writer, so a value that is no packing adds nothing).
pub fn with_set(items: f32, set: f32, kind: SrpModifier) -> f32 {
    items + SetLines::parse(set).map_or(0.0, |lines| lines.get(kind))
}

/// Adjust only the multiplier routed from the face or brain into pain. The game applies
/// this to the damage left after armour and before recording the largest hit per bullet.
pub fn head_pain(coefficient: f32, change: f32) -> f32 {
    (coefficient + coefficient * change).max(0.0)
}

/// A blast's damage to a player whose kit's [`SrpModifier::BlastDamage`] is `sum`: times
/// max(0, 1 + sum). A blast's piercing is 1 (bullet_manager::explode 0x339853), so no armour
/// stops one; this is the only cut.
pub fn blast_damage(damage: f32, sum: f32) -> f32 {
    damage * (1.0 + sum).max(0.0)
}

/// The ms passed at an ammo crate (update_use's EAX, compared with the crate's
/// `resupply_time_in_ms` and divided by it for the bar) for a kit whose
/// [`SrpModifier::CrateRefillTime`] is `sum`: they count as elapsed / max(0, 1 + sum), so the crate
/// takes its time times max(0, 1 + sum). Whole numbers, the same in every game; at 0 or below the
/// use ends at once.
pub fn crate_refill_ms(elapsed: u32, sum: f32) -> u32 {
    // The factor in whole thousandths, to the nearest (no `round` in no_std; `as` saturates below
    // 0): the grades are whole thousandths, so -0.2 is 800 and 3 s are 2400 ms, not 2401.
    // u32 only: a u64 division needs __udivdi3, which the arena does not link. A hold of over 71
    // minutes saturates, and so ends the use.
    let thousandths = ((1.0 + sum) * 1000.0 + 0.5) as u32;
    match thousandths {
        1000 => elapsed,
        0 => u32::MAX,
        factor => elapsed.checked_mul(1000).map_or(u32::MAX, |ms| ms / factor),
    }
}

/// What the game does to an item's nodes and a kit's lists, as the hooks see it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event<I, K> {
    /// An armour piece or a booster is made from its config.
    Made(I, Values),
    /// It is destroyed.
    Unmade(I),
    /// Its nodes are linked into the lists of kit `K` (add_modifiers).
    Linked(I, K),
    /// Kit `K`'s lists are made empty (its construction, a spawn, a world load, a reset).
    Emptied(K),
}

struct Row<I, K> {
    item: I,
    values: Values,
    kit: Option<K>,
}

// The high bits of the product spread aligned item and kit keys. A collision
// only lengthens a chain or displaces a cached sum. Every lookup checks the key.
const BUCKETS: usize = 64;

pub(crate) trait Key: Copy + Eq {
    fn bucket(self) -> usize;
}

impl Key for u32 {
    fn bucket(self) -> usize {
        const GOLDEN: u32 = 0x9E37 << 16 | 0x79B1;
        (self.wrapping_mul(GOLDEN) >> (32 - BUCKETS.trailing_zeros())) as usize
    }
}

/// A row keeps its slot until Unmade or a replacement Made. Each index can
/// therefore unlink the row without moving other rows or updating their keys.
#[derive(Clone, Copy)]
struct Slot(core::num::NonZeroU16);

impl Slot {
    fn new(index: usize) -> Self {
        Self(core::num::NonZeroU16::new((index + 1) as u16).expect("bounded table index"))
    }

    fn index(self) -> usize {
        usize::from(self.0.get()) - 1
    }
}

struct Index<const N: usize> {
    heads: [Option<Slot>; BUCKETS],
    next: [Option<Slot>; N],
}

impl<const N: usize> Index<N> {
    const fn new() -> Self {
        assert!(N <= u16::MAX as usize);
        Self { heads: [None; BUCKETS], next: [None; N] }
    }

    fn insert(&mut self, bucket: usize, index: usize) {
        self.next[index] = self.heads[bucket].replace(Slot::new(index));
    }

    fn indices(&self, bucket: usize) -> impl Iterator<Item = usize> {
        core::iter::successors(self.heads[bucket], |slot| self.next[slot.index()]).map(Slot::index)
    }

    fn retain(&mut self, bucket: usize, mut keep: impl FnMut(usize) -> bool) {
        let mut previous: Option<Slot> = None;
        let mut current = self.heads[bucket];
        while let Some(slot) = current {
            current = self.next[slot.index()];
            if keep(slot.index()) {
                previous = Some(slot);
            } else {
                self.next[slot.index()] = None;
                match previous {
                    Some(before) => self.next[before.index()] = current,
                    None => self.heads[bucket] = current,
                }
            }
        }
    }
}

struct Sums<K> {
    kit: K,
    values: [Option<f32>; SrpModifier::ALL.len()],
}

/// One item index for constructors, destructors and linking. A second index
/// covers just the linked rows, so a kit reset and its reads visit one chain.
pub(crate) struct Table<I, K, const N: usize> {
    rows: [Option<Row<I, K>>; N],
    items: Index<N>,
    kits: Index<N>,
    sums: [Option<Sums<K>>; BUCKETS],
}

impl<I: Key, K: Key, const N: usize> Table<I, K, N> {
    pub const fn new() -> Self {
        Self {
            rows: [const { None }; N],
            items: Index::new(),
            kits: Index::new(),
            sums: [const { None }; BUCKETS],
        }
    }

    fn find(&self, item: I) -> Option<usize> {
        self.items.indices(item.bucket()).find(|&at| self.rows[at].as_ref().is_some_and(|row| row.item == item))
    }

    fn unlink(&mut self, at: usize) {
        if let Some(kit) = self.rows[at].as_mut().and_then(|row| row.kit.take()) {
            self.kits.retain(kit.bucket(), |other| other != at);
            self.sums[kit.bucket()] = None;
        }
    }

    fn remove(&mut self, item: I) {
        if let Some(at) = self.find(item) {
            self.unlink(at);
            self.items.retain(item.bucket(), |other| other != at);
            self.rows[at] = None;
        }
    }

    pub fn apply(&mut self, event: Event<I, K>) {
        match event {
            Event::Made(item, values) => {
                self.remove(item);
                if !values.is_empty() {
                    let at = self.rows.iter().position(Option::is_none)
                        .unwrap_or_else(|| panic!("srp modifiers: more than {N} items carry them"));
                    self.rows[at] = Some(Row { item, values, kit: None });
                    self.items.insert(item.bucket(), at);
                }
            }
            Event::Unmade(item) => self.remove(item),
            Event::Linked(item, kit) => {
                let Some(at) = self.find(item) else { return };
                self.unlink(at);
                self.rows[at].as_mut().expect("indexed item").kit = Some(kit);
                self.kits.insert(kit.bucket(), at);
                self.sums[kit.bucket()] = None;
            }
            Event::Emptied(kit) => {
                let bucket = kit.bucket();
                if self.kits.heads[bucket].is_none() {
                    return;
                }
                self.sums[bucket] = None;
                self.kits.retain(bucket, |at| {
                    let row = self.rows[at].as_mut().expect("linked item");
                    if row.kit != Some(kit) {
                        return true;
                    }
                    row.kit = None;
                    false
                });
            }
        }
    }

    /// Cache each requested kind until a change to this kit's bucket. A set's
    /// bonus is still read from the kit itself and added by the caller.
    pub fn sum(&mut self, kit: K, kind: SrpModifier) -> f32 {
        let bucket = kit.bucket();
        if self.kits.heads[bucket].is_none() {
            return 0.0;
        }
        let cached = &mut self.sums[bucket];
        if cached.as_ref().is_some_and(|s| s.kit != kit) {
            *cached = None;
        }
        let sums = cached.get_or_insert_with(|| Sums { kit, values: [None; SrpModifier::ALL.len()] });
        *sums.values[kind.index()].get_or_insert_with(|| {
            let values = || self.kits.indices(bucket).filter_map(|at| {
                let row = self.rows[at].as_ref().expect("linked item");
                (row.kit == Some(kit)).then(|| row.values.get(kind))
            });
            // Keep the original total order, including repeated contributions.
            let mut total = 0.0;
            let mut last: Option<f32> = None;
            while let Some(next) = values()
                .filter(|value| last.is_none_or(|last| value.total_cmp(&last).is_gt()))
                .min_by(f32::total_cmp)
            {
                for _ in values().filter(|value| value.total_cmp(&next).is_eq()) {
                    total += next;
                }
                last = Some(next);
            }
            total
        })
    }
}


pub fn on_armour_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::armour_made(ctx);
    Flow::Continue
}

pub fn on_booster_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::booster_made(ctx);
    Flow::Continue
}

pub fn on_armour_unmade(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::armour_unmade(ctx);
    Flow::Continue
}

pub fn on_booster_unmade(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::booster_unmade(ctx);
    Flow::Continue
}

pub fn on_armour_linked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::armour_linked(ctx);
    Flow::Continue
}

pub fn on_booster_linked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::booster_linked(ctx);
    Flow::Continue
}

pub fn on_spawn_emptied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::spawn_emptied(ctx);
    Flow::Continue
}

pub fn on_load_emptied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::load_emptied(ctx);
    Flow::Continue
}

pub fn on_reset_emptied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::reset_emptied(ctx);
    Flow::Continue
}

pub fn on_kit_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::kit_made(ctx);
    Flow::Continue
}

pub fn on_kit_copied(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::kit_copied(ctx);
    Flow::Continue
}

pub fn on_head_pain(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::route_head_pain(ctx);
    Flow::Continue
}

pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::blast_hit(ctx);
    Flow::Continue
}

pub fn on_grenade_throw(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::grenade_throw(ctx);
    Flow::Continue
}

/// An ammo crate's use: the ms passed count faster for a backpack's refill time (after Dexterous
/// Hands, order 0).
pub fn on_crate_refill(ctx: &mut Context<'_>) -> Flow<NoExit> {
    hooks::crate_refill(ctx);
    Flow::Continue
}

/// A negative duration roll shortens the clip by playing it at the reciprocal rate.
pub fn grenade_playback_rate(time_modifier: f32) -> f32 {
    1.0 / (1.0 + time_modifier)
}

#[cfg(test)]
mod tests {
    use super::{Event::*, SrpModifier::*, *};

    type Kits = Table<u32, u32, 4>;

    fn values(crouch: f32, wear: f32, knockback: f32) -> Values {
        Values::read(|kind| match kind {
            CrouchSpeed => crouch,
            BackpedalSpeed => 0.0,
            ArtefactWear => wear,
            MeleeKnockback => knockback,
            BlastDamage => 0.0,
            QuietSteps | GrenadeThrowTime | CrateRefillTime | ArtefactRestore | ArtefactPower | GreenMedkitStack | HeadPain => 0.0,
        })
    }

    fn run(events: &[Event<u32, u32>]) -> Kits {
        let mut table = Kits::new();
        events.iter().for_each(|&event| table.apply(event));
        table
    }

    #[test]
    fn a_kit_counts_the_items_linked_into_it_since_it_was_emptied() {
        let trousers = values(0.12, 0.0, 0.0);
        let master = values(0.0, 1.0, 0.0);
        let protein = values(0.0, 0.0, 15.0);
        let mut table = run(&[Made(1, trousers), Made(2, master), Made(3, protein), Linked(1, 10), Linked(2, 10)]);
        assert_eq!(table.sum(10, CrouchSpeed), 0.12);
        assert_eq!(table.sum(10, ArtefactWear), 1.0);
        assert_eq!(table.sum(10, MeleeKnockback), 0.0);
        // a kit change: the new kit emptied and filled, the old one's links stay, as its lists do
        table.apply(Emptied(11));
        table.apply(Linked(3, 11));
        assert_eq!((table.sum(11, MeleeKnockback), table.sum(10, ArtefactWear)), (15.0, 1.0));
        // a respawn or a world load empties the kit and links what its inventory holds again
        table.apply(Emptied(10));
        assert_eq!(table.sum(10, CrouchSpeed), 0.0);
        table.apply(Linked(1, 10));
        assert_eq!((table.sum(10, CrouchSpeed), table.sum(10, ArtefactWear)), (0.12, 0.0));
        // a destroyed item counts nowhere, a new one at its address starts unlinked
        table.apply(Unmade(1));
        assert_eq!(table.sum(10, CrouchSpeed), 0.0);
        table.apply(Made(1, trousers));
        assert_eq!(table.sum(10, CrouchSpeed), 0.0);
        // a pair of trousers rolls one kind: the other stays 0
        let backpedal = Values::read(|kind| if kind == BackpedalSpeed { 0.12 } else { 0.0 });
        table.apply(Made(4, backpedal));
        table.apply(Linked(4, 10));
        assert_eq!((table.sum(10, BackpedalSpeed), table.sum(10, CrouchSpeed)), (0.12, 0.0));
    }

    #[test]
    fn items_without_srp_modifiers_take_no_room() {
        let mut table = run(&[Made(1, Values::default()), Made(2, Values::default()), Made(3, Values::default())]);
        for item in 4..8 {
            table.apply(Made(item, values(0.04, 0.0, 0.0)));
        }
        table.apply(Linked(1, 10));
        assert_eq!(table.sum(10, CrouchSpeed), 0.0);
        table.apply(Made(5, Values::default()));
        table.apply(Made(9, values(0.06, 0.0, 0.0)));
        table.apply(Linked(9, 10));
        assert_eq!(table.sum(10, CrouchSpeed), 0.06);
    }

    #[test]
    #[should_panic(expected = "more than 4 items")]
    fn a_full_table_stops() {
        run(&[1, 2, 3, 4, 5].map(|item| Made(item, values(0.04, 0.0, 0.0))));
    }

    #[test]
    fn the_sum_is_the_same_in_any_order() {
        let parts = [0.1, 0.2, 0.3, 0.1];
        let mut forward = run(&[
            Made(1, values(parts[0], 0.0, 0.0)), Made(2, values(parts[1], 0.0, 0.0)),
            Made(3, values(parts[2], 0.0, 0.0)), Made(4, values(parts[3], 0.0, 0.0)),
            Linked(1, 7), Linked(2, 7), Linked(3, 7), Linked(4, 7),
        ]);
        let mut backward = run(&[
            Made(4, values(parts[2], 0.0, 0.0)), Made(3, values(parts[3], 0.0, 0.0)),
            Made(2, values(parts[0], 0.0, 0.0)), Made(1, values(parts[1], 0.0, 0.0)),
            Linked(4, 7), Linked(3, 7), Linked(2, 7), Linked(1, 7),
        ]);
        assert_eq!(forward.sum(7, CrouchSpeed).to_bits(), backward.sum(7, CrouchSpeed).to_bits());
        assert_eq!(forward.sum(7, CrouchSpeed), 0.1 + 0.1 + 0.2 + 0.3);
    }

    #[test]
    fn collisions_relinking_and_reuse_keep_only_the_right_items() {
        // Force distinct keys into one chain for both indices.
        let mut keys = (1u32..).filter(|n| n.bucket() == 0);
        let [a, b, c, d, x, y] = core::array::from_fn(|_| keys.next().unwrap());
        let mut table = run(&[
            Made(a, values(1.0, 0.0, 0.0)), Made(b, values(2.0, 0.0, 0.0)),
            Made(c, values(4.0, 0.0, 0.0)), Made(d, values(8.0, 0.0, 0.0)),
            Linked(a, x), Linked(b, y), Linked(c, x), Linked(d, y),
        ]);
        let both = |table: &mut Kits| (table.sum(x, CrouchSpeed), table.sum(y, CrouchSpeed));
        assert_eq!(both(&mut table), (5.0, 10.0));
        table.apply(Emptied(x));
        assert_eq!(both(&mut table), (0.0, 10.0));
        table.apply(Linked(b, x));
        table.apply(Linked(b, x));
        assert_eq!(both(&mut table), (2.0, 8.0));
        table.apply(Made(b, values(16.0, 0.0, 0.0)));
        assert_eq!(both(&mut table), (0.0, 8.0));
        table.apply(Linked(b, x));
        table.apply(Unmade(d));
        table.apply(Unmade(a));
        table.apply(Made(c, Values::default()));
        table.apply(Linked(c, y));
        assert_eq!(both(&mut table), (16.0, 0.0));
        table.apply(Made(d, values(3.0, 0.0, 0.0)));
        table.apply(Linked(d, y));
        assert_eq!(both(&mut table), (16.0, 3.0));
    }

    #[test]
    fn cached_sums_match_a_sorted_multiset_after_every_event() {
        // An independent model keyed by small item numbers, with no index or cache.
        let mut model = [None; 32];
        let mut table = Table::<u32, u32, 32>::new();
        let mut state = 17u32;
        let mut draw = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state >> 16
        };
        let parts = [0.0, 0.1, 0.1, -0.15, 0.0008, 1.0, -0.0, 1000.0];
        for step in 0..800 {
            let item = draw() % 32;
            let kit = draw() % 4;
            let event = match draw() % 12 {
                0..=2 => Made(item, Values::read(|_| parts[draw() as usize % parts.len()])),
                3 => Made(item, Values::default()),
                4 => Unmade(item),
                5 => Emptied(kit),
                _ => Linked(item, kit),
            };
            table.apply(event);
            match event {
                Made(i, v) => model[i as usize] = (!v.is_empty()).then_some((v, None)),
                Unmade(i) => model[i as usize] = None,
                Linked(i, k) => {
                    if let Some((_, owner)) = &mut model[i as usize] {
                        *owner = Some(k);
                    }
                }
                Emptied(k) => {
                    for (_, owner) in model.iter_mut().flatten() {
                        if *owner == Some(k) {
                            *owner = None;
                        }
                    }
                }
            }
            for k in 0..4 {
                for kind in SrpModifier::ALL {
                    let mut list = model.iter().flatten().filter(|(_, owner)| *owner == Some(k))
                        .map(|(v, _)| v.get(kind)).collect::<std::vec::Vec<_>>();
                    list.sort_by(f32::total_cmp);
                    let expected = list.into_iter().fold(0.0f32, |a, b| a + b).to_bits();
                    for _ in 0..2 {
                        assert_eq!(table.sum(k, kind).to_bits(), expected, "{step} {event:?} {k} {kind:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_wrap_changes_head_pain_before_the_pool_caps_a_lethal_hit() {
        let change = with_set(0.0, 3298.0, HeadPain);
        assert!((head_pain(1.5, change) - 1.275).abs() < 1e-6);
        assert_eq!(head_pain(1.5, with_set(0.0, 2817.0, HeadPain)), 1.5);
        assert_eq!(head_pain(1.5, with_set(0.0, 0.0, HeadPain)), 1.5);
        assert_eq!(head_pain(1.5, -2.0), 0.0);
        let remaining = |damage: f32| (0.28 - damage * head_pain(1.5, change)).max(0.0);
        assert!((remaining(0.20) - 0.025).abs() < 1e-6);
        assert_eq!(remaining(0.25), 0.0);
    }

    #[test]
    fn a_whole_sets_lines_add_to_the_items() {
        use srp_modifier_kinds::SetLine;
        let quiet = SetLine::new(QuietSteps, 0.1).unwrap();
        let blast = SetLine::new(BlastDamage, -0.15).unwrap();
        let set = SetLines::Two(quiet, blast).modifier();
        assert_eq!(with_set(0.12, set, QuietSteps), 0.12 + 0.1);
        assert_eq!(with_set(-0.1, set, BlastDamage), -0.1 + -0.15);
        assert_eq!(with_set(0.08, set, CrouchSpeed), 0.08);
        // No whole set (or one piece off: srp sends 0), and a value that is no packing.
        assert_eq!(with_set(0.12, 0.0, QuietSteps), 0.12);
        assert_eq!(with_set(0.12, 0.5, QuietSteps), 0.12);
    }

    #[test]
    fn blast_protection_cuts_a_blast_and_never_heals() {
        assert_eq!(blast_damage(80.0, 0.0), 80.0);
        assert_eq!(blast_damage(80.0, -0.15), 80.0 * (1.0 - 0.15));
        assert_eq!(blast_damage(80.0, -1.5), 0.0);
    }

    #[test]
    fn a_backpack_shortens_the_three_second_crate() {
        // The first ms of a use that counts as the crate's 3000, at each grade.
        let done = |sum: f32| (0..=3_000).find(|&ms| crate_refill_ms(ms, sum) >= 3_000).unwrap();
        assert_eq!([-0.05, -0.1, -0.15, -0.2, -0.25, 0.0].map(done), [2_850, 2_700, 2_550, 2_400, 2_250, 3_000]);
        assert_eq!(crate_refill_ms(u32::MAX, -0.25), u32::MAX);
        assert_eq!(crate_refill_ms(3_000, 0.0), 3_000);
        assert_eq!(crate_refill_ms(1, -1.0), u32::MAX);
    }

    #[test]
    fn the_names_are_the_configs_keys() {
        let names = SrpModifier::ALL.map(|kind| kind.name().to_str().unwrap());
        assert_eq!(
            names,
            [
                "srp_crouch_speed_modifier",
                "srp_backpedal_speed_modifier",
                "srp_artefact_wear_modifier",
                "srp_melee_knockback_modifier",
                "srp_blast_damage_modifier",
                "srp_quiet_steps_modifier",
                "srp_grenade_throw_time_modifier",
                "srp_crate_refill_time_modifier",
                "srp_artefact_restore_modifier",
                "srp_artefact_power_modifier",
                "srp_green_medkit_stack_modifier",
                "srp_head_pain_modifier",
            ]
        );
        let table = include_str!("../../../../scripts/content-edit/modifications.tsv");
        for (ids, name) in [
            (1382..=1384, names[0]),
            (1392..=1394, names[1]),
            (1350..=1350, names[2]),
            (1330..=1330, names[3]),
            (1402..=1404, names[4]),
            (1412..=1414, names[5]),
            (1422..=1424, names[6]),
            (1452..=1454, names[7]),
            (1460..=1460, names[8]),
            (1490..=1490, names[9]),
            (1500..=1500, names[10]),
            (1530..=1530, names[11]),
        ] {
            for id in ids {
                let row = table.lines().find(|line| line.starts_with(&format!("{id}\t"))).unwrap();
                assert_eq!(row.split('\t').nth(1), Some(format!("parameters/{name}").as_str()), "{id}");
            }
        }
    }
}
