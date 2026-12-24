//! Play 22: use a consumable (`player_bots_behaviour.md` §3; the record's
//! §8.8): the medkit, the bandages and the antitoxin of the bot's own kit,
//! by one rule, run as a reflex habit ([`wish`], asked by `drive/reflex_tick.rs` every tick).

use super::{Candidate, Ctx, Family, Has, Play, PlayKind, PlayTuning, Rank, Rng, Step, TargetRef, considerations};
use crate::v026g::bots::curve::{Consideration, Curve, Input};
use crate::v026g::bots::pools::{Pool, Pools};
use crate::v026g::bots::stock::{Course, Drug, DrugFactors, Held, Pantry, Press};
#[cfg(test)]
use crate::v026g::bots::stock::ShownDrug;
#[cfg(test)]
use survarium::v026g::loadouts::PocketStore;
use crate::v026g::bots::tuning::{HealTuning, NeedWeights};
use crate::v026g::drive::key;

super::num::numbers! {
/// Legacy play numbers kept so `PlayKind::Heal` has a valid `PlaysTuning` entry.
Heal {
    BELOW = 0.6,
    MEDKITS = 2.0,
    WAIT_MIN_S = 1.5,
    WAIT_MAX_S = 3.0,
}}

/// What a consumable does, the client's (PROVEN, `fact-health-recovery.md`
/// §2; the bandages of revision 32): nothing for `delay_s` after the press,
/// then each pool it treats gains its amount over `active_s`, evenly (the
/// rate is amount / `active_s`, [`DrugAmounts::CourseTotal`], A306), up to
/// the pool's most. The amounts are the configs' (`medicines.tsv` of main).
pub(crate) struct Item {
    pub(crate) drug: Drug,
    pub(crate) delay_s: f32,
    pub(crate) active_s: f32,
    /// The pools it is pressed for, and the amount each gains over the course.
    pub(crate) treats: &'static [(Pool, f32)],
    /// Pools it also restores but is never pressed for (they count in the reckoning, not in the need): the
    /// Medikit's pain, a pool that mends on its own and that the bandages are for.
    pub(crate) also: &'static [(Pool, f32)],
}

pub(crate) const ITEMS: [Item; Drug::ALL.len()] = [
    Item {
        drug: Drug::Medkit,
        delay_s: 2.0,
        active_s: 2.5,
        treats: &[
            (Pool::Body, 1.0),
            (Pool::Head, 1.0),
            (Pool::Hands, 1.0),
            (Pool::Legs, 1.0),
        ],
        // All of the pain over the course (`scripts/content-edit/medicines.tsv` `medkit` pain 1, the owner, 2026-12-03;
        // 0.4 from revision 40).
        also: &[(Pool::Pain, 1.0)],
    },
    Item {
        drug: Drug::Bandages,
        delay_s: 1.0,
        active_s: 1.0,
        treats: &[
            (Pool::Hands, 1.0),
            (Pool::Legs, 1.0),
            (Pool::Body, 0.35),
            (Pool::Head, 0.14),
            (Pool::Pain, 0.35),
        ],
        also: &[],
    },
    // Antitoxin restores 1/30 of the infection pool per second throughout its active time.
    Item {
        drug: Drug::Antitoxin,
        delay_s: 1.0,
        active_s: 20.0,
        treats: &[(Pool::Infection, 2.0 / 3.0)],
        also: &[],
    },
    // The military medkit (A311, `loadouts::KitMedkit`): `scripts/content-edit/medicines.tsv` `military_medkit`: use_s 2,
    // active_s 1, limbs 1, body 0.6, head 0.24, pain 0.5 (course totals, as the Medikit's; `make_pack.py` writes them to
    // `data/influences[].amount`). The pain is restored, never pressed for, as the Medikit's.
    Item {
        drug: Drug::Military,
        delay_s: 2.0,
        active_s: 1.0,
        treats: &[
            (Pool::Body, 0.6),
            (Pool::Head, 0.24),
            (Pool::Hands, 1.0),
            (Pool::Legs, 1.0),
        ],
        also: &[(Pool::Pain, 0.5)],
    },
    // The Faction Wars medkits from medicines.tsv. Black Market leaves limbs
    // untreated, Science treats infection as well.
    Item {
        drug: Drug::BlackMarket,
        delay_s: 2.0,
        active_s: 1.0,
        treats: &[(Pool::Body, 1.0), (Pool::Head, 1.0)],
        also: &[(Pool::Pain, 1.0)],
    },
    Item {
        drug: Drug::Science,
        delay_s: 2.0,
        active_s: 3.0,
        treats: &[
            (Pool::Body, 1.0), (Pool::Head, 1.0), (Pool::Hands, 1.0),
            (Pool::Legs, 1.0), (Pool::Infection, 1.0),
        ],
        also: &[(Pool::Pain, 0.5)],
    },
];

fn item(drug: Drug) -> &'static Item {
    ITEMS
        .iter()
        .find(|item| item.drug == drug)
        .expect("an item for every drug")
}

impl Item {
    /// [A341] Its delay for a bot whose medical skills give `f` (Fast Bandaging: the activation delay, 0x33D486), s.
    fn delay_for(&self, f: DrugFactors) -> f32 {
        self.delay_s * f.delay
    }

    /// From the press until the effect is over, ms.
    /// Whether a ranged hit that took health stops it (patch 84, `client-patches/rust/patches/src/drug_interrupt.rs`:
    /// only a drug that heals a pool other than the infection, `Effect::Heals`; the antitoxin goes on).
    fn hit_stops(&self) -> bool {
        self.treats.iter().chain(self.also).any(|&(pool, _)| pool != Pool::Infection)
    }

    fn window_ms(&self, f: DrugFactors) -> u32 {
        ((self.delay_for(f) + self.active_s) * 1000.0) as u32
    }

    /// Every pool it restores, and its rate a second (`amount / active_s`, A306), for a bot whose medical skills give `f`
    /// (Medical Training: every amount times `f.amount`): [`Self::treats`] and [`Self::also`].
    fn restores(&self, f: DrugFactors) -> impl Iterator<Item = (Pool, f32)> + '_ {
        self.treats
            .iter()
            .chain(self.also)
            .map(move |&(pool, amount)| (pool, (amount / self.active_s) * f.amount))
    }

    /// When the effect of `press` ends, ms: its window's end, or the hit that stopped it before then (patch 84) when
    /// `hit_stops` is true.
    fn ends(&self, press: Press, hit_stops: bool, f: DrugFactors) -> u32 {
        let end = press.at + self.window_ms(f);
        // [Gap 11] A world late enough for the press showed its course: the world's end, or over by its time.
        match press.world {
            Some(Course::Running { ends, .. }) => return ends,
            Some(Course::Over { by }) => return end.min(by),
            None => {}
        }
        match press.hit {
            Some(hit) if hit_stops && hit < end && self.hit_stops() => hit,
            _ => end,
        }
    }
}

/// Kept so `PlayKind::Heal` retains a valid `PlayTuning` entry.
fn tuning() -> PlayTuning {
    PlayTuning {
        rank: Rank::Fight,
        considerations: vec![
            Consideration::new(
                Input::Health,
                0.0,
                1.0,
                Curve::Piecewise {
                    points: vec![(0.0, 1.0), (1.0, 0.3)],
                },
            ),
            considerations::cooldown(5.0),
        ],
        numbers: Default::default(),
    }
}

/// This play's row of the table.
pub(super) const PLAY: Play = Play {
    kind: PlayKind::Heal,
    family: Family::None,
    seeks_fight: false,
    holds_angle: false,
    takes_post: false,
    keeps_alive: true,
    attacks_container: false,
    needs: Has::Itself,
    tuning,
    numbers: NUMBERS,
};

/// Medkits it may still use in its kit slots.
pub(super) fn medkits_left(cx: &Ctx) -> u32 {
    cx.bot.pantry.held().iter().filter(|held| held.drug.is_medkit()).map(|held| u32::from(held.hand)).sum()
}

/// Whether `held` was pressed and its effect is not over (a hit stops it under patch 84).
fn busy(held: &Held, now: u32, f: DrugFactors) -> bool {
    held.pressed
        .is_some_and(|press| now < item(held.drug).ends(press, true, f))
}

/// Whether a drug it took is still at work at `now`.
pub(crate) fn at_work(pantry: &Pantry, now: u32) -> bool {
    pantry.held().iter().any(|held| busy(held, now, pantry.factors()))
}

/// [S6] Whether a drug pressed may still give the pain pool back at `now` (an item whose pools include pain, pressed and its
/// window or the world's course not over; a hit is not taken to have stopped it): the fall gate then judges a walk-off by
/// its hardest landing alone (`mapdata::SecondLanding::HardestOnly`).
pub(crate) fn pain_course_may_run(pantry: &Pantry, now: u32) -> bool {
    let f = pantry.factors();
    pantry.held().iter().any(|held| {
        let it = item(held.drug);
        held.pressed.is_some_and(|press| {
            it.treats.iter().chain(it.also).any(|&(pool, amount)| pool == Pool::Pain && amount > 0.0)
                && now < it.ends(press, false, f)
        })
    })
}

/// Its pools as they will be once every drug pressed has acted: the last
/// world's, and for each press the part of its effect after that world.
#[cfg(test)]
fn projected(cx: &Ctx) -> Pools {
    projected_of(
        cx.bot.pools.unwrap_or_else(|| Pools::of_body(cx.me.health)),
        cx.view.world_time,
        cx.bot.pantry,
    )
}

/// [`projected`] from the raw inputs (the reflex habit has no [`Ctx`]): a drug a hit stopped acts to the hit only.
fn projected_of(mut pools: Pools, seen: u32, pantry: &Pantry) -> Pools {
    let f = pantry.factors();
    for held in pantry.held() {
        let Some(press) = held.pressed else {
            continue;
        };
        let it = item(held.drug);
        let heals_from = match press.world {
            Some(Course::Running { heals_from, .. }) => heals_from,
            _ => press.at + (it.delay_for(f) * 1000.0) as u32,
        };
        let from = heals_from.max(seen);
        let to = it.ends(press, true, f);
        if to > from {
            let secs = (to - from) as f32 / 1000.0;
            for (pool, rate) in it.restores(f) {
                pools.add(pool, rate * secs);
            }
        }
    }
    pools
}

fn weight(w: &NeedWeights, pool: Pool) -> f32 {
    match pool {
        Pool::Body => w.body,
        Pool::Head => w.head,
        Pool::Legs => w.legs,
        Pool::Hands => w.hands,
        Pool::Pain => w.pain,
        Pool::Infection => w.infection,
    }
}

/// The need `item` answers in `pools`: the worst weighted missing share of
/// the pools it treats.
fn need(item: &Item, pools: &Pools, w: &NeedWeights) -> f32 {
    item.treats
        .iter()
        .map(|&(pool, _)| weight(w, pool) * pools.missing(pool))
        .fold(0.0, f32::max)
}

/// Like [`need`], optionally treating [`Pool::Pain`] from `item.also` when the
/// bot holds no [`Drug::Bandages`] in stock (e.g. Campers with Military medkits
/// or bandage-depleted bots).
fn need_for(item: &Item, pools: &Pools, w: &NeedWeights, also_pain: bool) -> f32 {
    let base = need(item, pools, w);
    if also_pain && item.also.iter().any(|&(pool, amount)| pool == Pool::Pain && amount > 0.0) {
        base.max(weight(w, Pool::Pain) * pools.missing(Pool::Pain))
    } else {
        base
    }
}

/// The need that is left once `item` has done all it will.
fn left_after(item: &Item, pools: &Pools, w: &NeedWeights, f: DrugFactors) -> f32 {
    let mut after = *pools;
    for (pool, rate) in item.restores(f) {
        after.add(pool, rate * item.active_s);
    }
    ITEMS
        .iter()
        .map(|it| need(it, &after, w))
        .fold(0.0, f32::max)
}

/// The item to press now and the need it answers: of the units in its slots
/// that are not active, the one that leaves the least need (the shorter
/// when two leave as much); none when no need reaches `start_need`.
#[cfg(test)]
fn choose<'a>(cx: &'a Ctx) -> Option<(&'a Held, f32)> {
    choose_of(&projected(cx), cx.bot.pantry, &cx.tuning.heal, cx.now)
}

/// [`choose`] from the raw inputs: the projected pools, the pantry, the tuning, the time.
fn choose_of<'a>(
    pools: &Pools,
    pantry: &'a Pantry,
    heal: &HealTuning,
    now: u32,
) -> Option<(&'a Held, f32)> {
    let w = &heal.weights_in_use();
    let f = pantry.factors();
    let no_bandages = pantry.in_hand(Drug::Bandages) == 0;
    let total = |held: &Held| {
        let it = item(held.drug);
        it.delay_for(f) + it.active_s
    };
    let picked = pantry
        .held()
        .iter()
        .filter(|held| held.hand > 0 && !busy(held, now, f))
        .map(|held| (held, need_for(item(held.drug), pools, w, no_bandages)))
        .filter(|&(_, need)| need >= heal.start_need)
        .map(|(held, need)| (held, need, left_after(item(held.drug), pools, w, f)))
        .min_by(|a, b| {
            if (a.2 - b.2).abs() < 0.05 {
                total(a.0).total_cmp(&total(b.0))
            } else {
                a.2.total_cmp(&b.2)
            }
        })
        .map(|(held, need, _)| (held, need));
    if let Some((held, n)) = picked
        && no_bandages
        && need(item(held.drug), pools, w) < heal.start_need
    {
        log::trace!(
            "heal: pain fallback picked {:?} (need={:.2}, pain={:.2}) with no bandages in stock",
            held.drug,
            n,
            pools.pain
        );
    }
    picked
}

/// What the heal habit asks of the reflex this tick (the press is the reflex's, no play is taken).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Wish {
    /// The item's quick-use key.
    pub(crate) key: u32,
    /// How far the cover walk may go while the item's delay runs, m: the
    /// walk speed times the delay (`HealTuning::walk_mps`).
    pub(crate) reach_m: f32,
    /// No walk with a known enemy this near, m (`HealTuning::enemy_m`).
    pub(crate) enemy_m: f32,
}

/// The press the bot wants now, from its own knowledge alone (pools, kit,
/// the time): none for a carrier (the client most likely ignores the key with a battery in the hands:
/// `process_quick_slots` 0x2D8DA0, so a press would be counted as used and heal nothing), when
/// no need reaches `start_need`, or while the item is active.
#[allow(clippy::too_many_arguments, reason = "the body's facts and the kit, each from another owner")]
pub(crate) fn wish(
    pools: Option<Pools>,
    health: f32,
    world_time: u32,
    _last_hit_ms: Option<u32>,
    hands_full: bool,
    pantry: &Pantry,
    heal: &HealTuning,
    now: u32,
) -> Option<Wish> {
    if hands_full {
        return None;
    }
    let pools = projected_of(
        pools.unwrap_or_else(|| Pools::of_body(health)),
        world_time,
        pantry,
    );
    let (held, _) = choose_of(&pools, pantry, heal, now)?;
    Some(Wish {
        key: key::QUICK[held.quick],
        reach_m: heal.walk_mps * item(held.drug).delay_for(pantry.factors()),
        enemy_m: heal.enemy_m,
    })
}

/// Heal runs solely as a reflex habit ([`wish`]); no `PlayKind::Heal` candidate is emitted.
pub(super) fn candidates(_cx: &Ctx, _out: &mut Vec<Candidate>) {}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State;

pub(super) fn start(_target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> State {
    State
}

pub(super) fn step(_state: &mut State, _target: TargetRef, _cx: &Ctx, _rng: &mut Rng) -> Step {
    Step::Done("habit")
}

#[cfg(test)]
mod tests {
    use super::super::{PlayKind, Vec3};
    use super::*;

    /// Patch 84 since revision 69: a hit stops the medkits and the bandages, never the antitoxin (it heals the
    /// infection alone), and the antitoxin stays active for 20 s.
    #[test]
    fn a_hit_stops_every_drug_but_the_antitoxin() {
        for drug in Drug::ALL.into_iter().filter(|drug| *drug != Drug::Antitoxin) {
            assert!(item(drug).hit_stops(), "{drug:?}");
        }
        assert!(!item(Drug::Antitoxin).hit_stops());
        assert_eq!(item(Drug::Antitoxin).active_s, 20.0);
    }
    use crate::v026g::bots::plays::tests::Scenario;
    use crate::v026g::bots::stock::{Reading, Readings};
    use crate::v026g::bots::objective::{Mode, TeamMode};

    fn hurt_bot(health: f32, at: Vec3) -> Scenario {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, at).health = health;
        s
    }

    #[test]
    fn faction_wars_medkits_treat_their_own_pools() {
        let w = NeedWeights::default();
        let mut hurt = Pools::FULL;
        hurt.legs[0] = 0.0;
        let attack = item(Drug::of_name("blackmarket_medkit").unwrap());
        let support = item(Drug::of_name("science_medkit").unwrap());
        assert_eq!(need(attack, &hurt, &w), 0.0);
        assert_eq!(need(support, &hurt, &w), w.legs);
        assert_eq!((attack.active_s, support.active_s), (1.0, 3.0));
        assert!(support.treats.contains(&(Pool::Infection, 1.0)));
    }

    #[test]
    fn the_need_is_the_worst_weighted_missing_share_of_the_pools_an_item_treats() {
        let w = NeedWeights::default();
        let medkit = item(Drug::Medkit);
        let bandages = item(Drug::Bandages);
        let antitoxin = item(Drug::Antitoxin);
        assert_eq!(need(medkit, &Pools::FULL, &w), 0.0);
        assert!((need(medkit, &Pools::of_body(0.8), &w) - 0.2).abs() < 1e-6);
        assert!((need(medkit, &Pools::of_body(0.3), &w) - 0.7).abs() < 1e-6);
        let mut pools = Pools::FULL;
        pools.head = 0.3;
        assert!((need(medkit, &pools, &w) - 0.25).abs() < 1e-6);
        let mut pools = Pools::FULL;
        pools.legs = [0.0, 0.5];
        assert!((need(medkit, &pools, &w) - w.legs).abs() < 1e-6);
        assert_eq!(need(antitoxin, &pools, &w), 0.0);
        let mut pools = Pools::FULL;
        pools.pain = 0.0;
        assert!((need(bandages, &pools, &w) - w.pain).abs() < 1e-6);
        assert_eq!(need(medkit, &pools, &w), 0.0);
        pools.infection = 0.7;
        assert!((need(antitoxin, &pools, &w) - 0.3 * w.infection).abs() < 1e-6);
        assert_eq!(need(medkit, &pools, &w), 0.0);
    }

    #[test]
    fn what_it_pressed_is_counted_as_acting_so_a_hurt_is_not_answered_twice() {
        let mut s = hurt_bot(0.4, Vec3::new(30.0, 0.0, 10.0));
        s.pantry = Pantry::medkits_with(PocketStore::PerMatch);
        let now = s.view.clock;
        assert!(choose(&s.cx(0)).is_some());
        s.pantry.pressed(0, now - 1_000);
        assert!(choose(&s.cx(0)).is_none(), "the second medkit waits");
        s.view.clock = now + 10_000;
        s.view.world_time = now + 9_500;
        assert!(choose(&s.cx(0)).is_some());
        s.pantry.pressed(0, now + 10_000);
        s.view.clock = now + 30_000;
        s.view.world_time = now + 29_500;
        assert!(choose(&s.cx(0)).is_none());
        s.pantry.new_life(0);
        assert!(choose(&s.cx(0)).is_none());
    }

    #[test]
    fn the_item_that_leaves_the_least_need_is_pressed_and_the_shorter_when_equal() {
        let mut s = hurt_bot(0.8, Vec3::new(30.0, 0.0, 10.0));
        let drug = |drug, quick| Reading {
            kit: 0,
            drug,
            quick,
            slot: 1,
            in_use: true,
            in_hand: Some(1),
            stored: 0,
        };
        s.pantry.read(
            1_000,
            &Readings {
                kit: 0,
                kits: 1,
                alive: true,
                drugs: vec![drug(Drug::Medkit, 0), drug(Drug::Bandages, 3)],
            },
        );
        let cx = s.cx(0);
        let (held, _) = choose(&cx).unwrap();
        assert_eq!(held.drug, Drug::Bandages);
        s.view.places[0].health = 0.3;
        let cx = s.cx(0);
        let (held, _) = choose(&cx).unwrap();
        assert_eq!(held.drug, Drug::Medkit);
    }

    /// The habit's wish for a body at `health` with the bots' standard kit (two medkits) at 10 s.
    fn wish_for(health: f32, carrying: bool, pantry: &Pantry) -> Option<Wish> {
        wish(
            None,
            health,
            10_000,
            None,
            carrying,
            pantry,
            &HealTuning::default(),
            10_000,
        )
    }

    #[test]
    fn the_habit_wishes_the_kits_key_from_a_need_of_0_15_and_not_before() {
        let mut pantry = Pantry::medkits();
        pantry.new_life(0);
        assert_eq!(wish_for(0.9, false, &pantry), None);
        for health in [0.84, 0.78, 0.5] {
            let w = wish_for(health, false, &pantry).unwrap_or_else(|| panic!("{health}"));
            assert_eq!(w.key, key::QUICK[0], "{health}");
            assert_eq!((w.reach_m, w.enemy_m), (7.0, 10.0));
        }
        assert_eq!(wish_for(1.0, false, &pantry), None);
    }

    #[test]
    fn the_habit_wishes_nothing_for_a_carrier_an_active_item_or_an_empty_slot() {
        let mut pantry = Pantry::medkits();
        pantry.new_life(0);
        assert!(wish_for(0.5, false, &pantry).is_some());
        assert_eq!(wish_for(0.5, true, &pantry), None);
        assert!(pantry.pressed(0, 10_000));
        assert_eq!(wish_for(0.5, false, &pantry), None, "the first medkit is active");
        let later = |pantry: &Pantry, now: u32| {
            wish(None, 0.5, now, None, false, pantry, &HealTuning::default(), now)
        };
        assert!(later(&pantry, 15_500).is_some());
        assert!(pantry.pressed(0, 16_000));
        assert_eq!(later(&pantry, 30_000), None);
    }

    #[test]
    fn a_drugs_amounts_are_course_totals_over_its_active_time() {
        let rates = |drug: Drug| item(drug).restores(DrugFactors::NONE).collect::<Vec<_>>();
        let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
        for (pool, rate) in rates(Drug::Medkit) {
            assert!(close(rate, 1.0 / 2.5), "medkit {pool:?} {rate}");
        }
        let antitoxin = rates(Drug::Antitoxin);
        assert!(antitoxin.len() == 1 && close(antitoxin[0].1, 1.0 / 30.0), "{antitoxin:?}");
        for it in &ITEMS {
            for &(pool, amount) in it.treats.iter().chain(it.also) {
                let rate = amount / it.active_s;
                assert!(close(rate * it.active_s, amount), "{:?} {pool:?}", it.drug);
            }
        }
    }

    #[test]
    fn a_medkit_stopped_one_second_in_healed_two_fifths() {
        let mut pantry = Pantry::medkits();
        pantry.new_life(0);
        assert!(pantry.pressed(0, 10_000));
        pantry.hit(13_000);
        let hurt = Pools::of_body(0.3);
        let total = projected_of(hurt, 12_000, &pantry).body;
        assert!((total - (0.3 + 1.0 / 2.5)).abs() < 1e-4, "{total}");
    }

    #[test]
    fn the_worlds_course_is_the_one_the_reckoning_goes_by() {
        let mut pantry = Pantry::medkits();
        pantry.new_life(0);
        assert!(pantry.pressed(0, 10_000));
        pantry.courses(11_000, 0, &[ShownDrug { drug: Drug::Medkit, quick: 0, course: Some((500, 2_500)) }]);
        let hurt = Pools::of_body(0.3);
        let at_13 = projected_of(hurt, 13_000, &pantry).body;
        assert!((at_13 - (0.3 + 1.0 / 2.5)).abs() < 1e-4, "1 s of the course left: {at_13}");
        let f = pantry.factors();
        let held = pantry.at_key(0).expect("the medkit").clone();
        assert!(busy(&held, 13_999, f) && !busy(&held, 14_000, f));
        pantry.courses(12_500, 0, &[ShownDrug { drug: Drug::Medkit, quick: 0, course: None }]);
        assert_eq!(projected_of(hurt, 12_500, &pantry).body, 0.3);
        let held = pantry.at_key(0).expect("the medkit").clone();
        assert!(!busy(&held, 12_500, f));
    }

    #[test]
    fn a_drug_a_bullet_stopped_is_known_stopped() {
        let mut pantry = Pantry::medkits();
        pantry.new_life(0);
        assert!(pantry.pressed(0, 10_000));
        pantry.hit(11_000);
        let hurt = Pools::of_body(0.5);
        assert_eq!(projected_of(hurt, 11_500, &pantry).body, 0.5, "stopped in its delay");
        assert!(wish(None, 0.5, 11_500, Some(11_000), false, &pantry, &HealTuning::default(), 11_500).is_some(), "pressed again at once");
    }

    #[test]
    fn no_heal_play_is_a_candidate() {
        let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
        s.bot(0, 0, Vec3::new(30.0, 0.0, 10.0)).health = 0.4;
        assert!(s.candidates(0).iter().all(|c| c.kind != PlayKind::Heal));
    }

    fn kit_with_bandages() -> Pantry {
        let mut pantry = Pantry::medkits();
        pantry.read(
            1_000,
            &Readings {
                kit: 0,
                kits: 1,
                alive: true,
                drugs: [(Drug::Medkit, 0), (Drug::Bandages, 1)]
                    .into_iter()
                    .map(|(drug, quick)| Reading {
                        kit: 0,
                        drug,
                        quick,
                        slot: 2,
                        in_use: true,
                        in_hand: Some(2),
                        stored: 0,
                    })
                    .collect(),
            },
        );
        pantry
    }

    fn pools(body: f32, pain: f32) -> Pools {
        Pools {
            body,
            pain,
            ..Pools::FULL
        }
    }

    #[test]
    fn a_low_pain_pool_alone_wishes_the_bandages_key() {
        let pantry = kit_with_bandages();
        let heal = HealTuning::default();
        assert_eq!(heal.weights_in_use().pain, 0.4);
        assert_eq!(heal.weights_in_use().body, heal.weights.body);
        let w = wish(Some(pools(1.0, 0.5)), 1.0, 10_000, None, false, &pantry, &heal, 10_000).expect("pain 0.5");
        assert_eq!(w.key, key::QUICK[1]);
        assert_eq!(w.reach_m, 3.5);
        assert_eq!(wish(Some(pools(1.0, 0.7)), 1.0, 10_000, None, false, &pantry, &heal, 10_000), None);
        assert_eq!(wish(Some(pools(1.0, 0.5)), 1.0, 10_000, None, true, &pantry, &heal, 10_000), None);
        let mut medkits_only = Pantry::medkits();
        medkits_only.new_life(0);
        let fallback = wish(Some(pools(1.0, 0.5)), 1.0, 10_000, None, false, &medkits_only, &heal, 10_000)
            .expect("medkit pain fallback when holding no bandages");
        assert_eq!(fallback.key, key::QUICK[0]);
        assert_eq!(wish(Some(pools(1.0, 0.7)), 1.0, 10_000, None, false, &medkits_only, &heal, 10_000), None);
    }

    #[test]
    fn camper_military_medkit_and_bandage_depleted_kits_treat_low_pain_while_preserving_bandage_priority() {
        let heal = HealTuning::default();
        let mut camper = Pantry::medkits();
        camper.read(
            1_000,
            &Readings {
                kit: 0,
                kits: 1,
                alive: true,
                drugs: vec![Reading {
                    kit: 0,
                    drug: Drug::Military,
                    quick: 0,
                    slot: 2,
                    in_use: true,
                    in_hand: Some(2),
                    stored: 0,
                }],
            },
        );
        let (held, n) = choose_of(&pools(1.0, 0.05), &camper, &heal, 10_000).expect("camper dying of pain");
        assert_eq!(held.drug, Drug::Military);
        assert!(n >= heal.urgent_need, "need={n} must reach urgent_need");
        let w = wish(Some(pools(1.0, 0.05)), 1.0, 10_000, None, false, &camper, &heal, 10_000).expect("camper wish");
        assert_eq!(w.key, key::QUICK[0]);
        assert_eq!(choose_of(&pools(1.0, 0.7), &camper, &heal, 10_000), None);

        let mut mixed = kit_with_bandages();
        let (held, _) = choose_of(&pools(1.0, 0.2), &mixed, &heal, 10_000).expect("bandages first");
        assert_eq!(held.drug, Drug::Bandages);
        assert!(mixed.pressed(1, 10_000));
        assert!(mixed.pressed(1, 15_000));
        assert_eq!(mixed.in_hand(Drug::Bandages), 0);
        let (held, _) = choose_of(&pools(1.0, 0.2), &mixed, &heal, 20_000).expect("medkit fallback after bandages spent");
        assert_eq!(held.drug, Drug::Medkit);
    }

    #[test]
    fn a_hurt_body_with_a_low_pain_pool_uses_the_medkit_alone() {
        let mut pantry = kit_with_bandages();
        let heal = HealTuning::default();
        let asks = |pain: f32, pantry: &mut Pantry| {
            let mut keys = Vec::new();
            for step in 0..3 {
                let now = 10_000 + step * 100;
                let got = wish(Some(pools(0.4, pain)), 0.4, 10_000, None, false, pantry, &heal, now);
                if let Some(w) = got {
                    let quick = key::QUICK.iter().position(|&k| k == w.key).expect("a quick key");
                    assert!(pantry.pressed(quick, now));
                    keys.push(w.key);
                }
            }
            keys.sort_unstable();
            keys
        };
        assert_eq!(asks(0.2, &mut pantry), [key::QUICK[0]], "the medkit heals all of the pain: no bandages after it");
    }
}
