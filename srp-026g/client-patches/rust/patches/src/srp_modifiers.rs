//! Patch 229: srp's own player modifiers, beside the game's 68 (docs/notes/srp-modifiers.md).
//!
//! An armour piece or a booster carries them in its cooked config as `parameters/<name>` (a
//! modification's path, as every bonus), read once when the item is made. They count for the kit
//! whose lists the game links the item's own nodes into (add_modifiers), until the game empties
//! that kit's lists: so a kit's value is always what its items give, where and when the game's
//! own 68 are, and nothing of it is kept in the world.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use crate::vostok::{Context, Flow, NoExit, collection::BoundedVec, srp_modifiers as hooks};

/// srp's modifiers, additive: a kit's value is the sum of its items' (0 without one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SrpModifier {
    /// The trousers' crouch-walk speed (1382-1384): the crouch states' speeds times 1 + it
    /// (patch 228).
    CrouchSpeed,
    /// The trousers' backpedal speed (1392-1394): the backward states' speeds times 1 + it
    /// (patch 228).
    BackpedalSpeed,
    /// The Artifact-master's mark (1350): above 0, its holder's artefacts keep 90 % per
    /// activation, not 80 % (patch 109).
    ArtefactWear,
    /// The Anomalous Force Protein's knockback (1330): a gun-stock kill's ragdoll is pushed
    /// 1 + it times as hard (patch 76, visual only).
    MeleeKnockback,
    /// Body armour's blast protection (1402-1404): a blast's damage to its wearer times 1 + it
    /// ([`blast_damage`]).
    BlastDamage,
    /// The boots' quiet steps (1412-1414): the wearer's steps are heard 1 - it as far, by every
    /// listener (patch 259).
    QuietSteps,
    /// The gloves' rolled change to the duration of a grenade throw (1422-1424).
    GrenadeThrowTime,
    /// The backpacks' ammo crate refill time (1452-1454): a crate's time times max(0, 1 + it)
    /// ([`crate_refill_ms`]).
    CrateRefillTime,
    /// The Pilgrim container's restoration (1460): the share of full power its holder's worn
    /// artefacts get back per second of game time (patch 109, [`crate::artefact_skills::Restoration`]).
    ArtefactRestore,
}

impl SrpModifier {
    pub const ALL: [SrpModifier; 9] = [
        SrpModifier::CrouchSpeed,
        SrpModifier::BackpedalSpeed,
        SrpModifier::ArtefactWear,
        SrpModifier::MeleeKnockback,
        SrpModifier::BlastDamage,
        SrpModifier::QuietSteps,
        SrpModifier::GrenadeThrowTime,
        SrpModifier::CrateRefillTime,
        SrpModifier::ArtefactRestore,
    ];

    /// Its key in an item config's `parameters` table.
    pub const fn name(self) -> &'static CStr {
        match self {
            SrpModifier::CrouchSpeed => c"srp_crouch_speed_modifier",
            SrpModifier::BackpedalSpeed => c"srp_backpedal_speed_modifier",
            SrpModifier::ArtefactWear => c"srp_artefact_wear_modifier",
            SrpModifier::MeleeKnockback => c"srp_melee_knockback_modifier",
            SrpModifier::BlastDamage => c"srp_blast_damage_modifier",
            SrpModifier::QuietSteps => c"srp_quiet_steps_modifier",
            SrpModifier::GrenadeThrowTime => c"srp_grenade_throw_time_modifier",
            SrpModifier::CrateRefillTime => c"srp_crate_refill_time_modifier",
            SrpModifier::ArtefactRestore => c"srp_artefact_restore_modifier",
        }
    }

    const fn index(self) -> usize {
        self as usize
    }
}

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

/// The items that carry srp modifiers, and the kit each counts for.
pub struct Table<I, K, const N: usize> {
    rows: BoundedVec<Row<I, K>, N>,
}

impl<I: Copy + PartialEq, K: Copy + PartialEq, const N: usize> Table<I, K, N> {
    pub const fn new() -> Self {
        Table { rows: BoundedVec::new() }
    }

    pub fn apply(&mut self, event: Event<I, K>) {
        match event {
            Event::Made(item, values) => {
                self.remove(item);
                if !values.is_empty() {
                    let row = Row { item, values, kit: None };
                    assert!(self.rows.push(row).is_ok(), "srp modifiers: more than {N} items carry them");
                }
            }
            Event::Unmade(item) => self.remove(item),
            Event::Linked(item, kit) => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.item == item) {
                    row.kit = Some(kit);
                }
            }
            Event::Emptied(kit) => {
                for row in self.rows.iter_mut().filter(|row| row.kit == Some(kit)) {
                    row.kit = None;
                }
            }
        }
    }

    /// Kit `kit`'s value of `kind`: its items' summed from the smallest up, so every game adds
    /// the same numbers in the same order whatever order the items were made in.
    pub fn sum(&self, kit: K, kind: SrpModifier) -> f32 {
        let values = || self.rows.iter().filter(move |row| row.kit == Some(kit)).map(move |row| row.values.get(kind));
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
    }

    fn remove(&mut self, item: I) {
        let at = self.rows.iter().position(|row| row.item == item);
        if let Some(at) = at {
            self.rows.swap_remove(at);
        }
    }
}

impl<I: Copy + PartialEq, K: Copy + PartialEq, const N: usize> Default for Table<I, K, N> {
    fn default() -> Self {
        Self::new()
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
            QuietSteps | GrenadeThrowTime | CrateRefillTime | ArtefactRestore => 0.0,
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
        let forward = run(&[
            Made(1, values(parts[0], 0.0, 0.0)), Made(2, values(parts[1], 0.0, 0.0)),
            Made(3, values(parts[2], 0.0, 0.0)), Made(4, values(parts[3], 0.0, 0.0)),
            Linked(1, 7), Linked(2, 7), Linked(3, 7), Linked(4, 7),
        ]);
        let backward = run(&[
            Made(4, values(parts[2], 0.0, 0.0)), Made(3, values(parts[3], 0.0, 0.0)),
            Made(2, values(parts[0], 0.0, 0.0)), Made(1, values(parts[1], 0.0, 0.0)),
            Linked(4, 7), Linked(3, 7), Linked(2, 7), Linked(1, 7),
        ]);
        assert_eq!(forward.sum(7, CrouchSpeed).to_bits(), backward.sum(7, CrouchSpeed).to_bits());
        assert_eq!(forward.sum(7, CrouchSpeed), 0.1 + 0.1 + 0.2 + 0.3);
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
        ] {
            for id in ids {
                let row = table.lines().find(|line| line.starts_with(&format!("{id}\t"))).unwrap();
                assert_eq!(row.split('\t').nth(1), Some(format!("parameters/{name}").as_str()), "{id}");
            }
        }
    }
}
