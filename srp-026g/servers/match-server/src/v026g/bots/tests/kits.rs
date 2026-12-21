use super::*;

#[test]
fn faction_wars_uses_each_issued_kits_actual_quick_keys() {
    use crate::v026g::bots::stock::{Drug, Pantry};
    use crate::v026g::bots::traps::Habit;
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::loadouts::Loadout;
    use survarium::v026g::match_msgs::static_info::MatchProfile;

    let dictionary = Dictionary::shared();
    let combat = Loadout::from_names(dictionary, [(13, "medkit"), (14, "rgd-5"), (15, "bandages")]).unwrap();
    let anomaly = Loadout::from_names(dictionary, [(13, "antitoxin"), (15, "base_trap"), (16, "medkit")]).unwrap();
    let profile = MatchProfile::from_loadouts(
        "bot", 0, &[&combat, &anomaly], [0.0; survarium::v026g::skills::MODIFIERS], dictionary, 1,
    );
    let mut traps = Habit::issued(&profile).unwrap();
    let mut pantry = Pantry::of_profile(&profile);
    let keys = |pantry: &Pantry| pantry.held().iter().map(|held| (held.drug, held.quick)).collect::<Vec<_>>();
    assert_eq!(traps.kit(), None);
    assert_eq!(keys(&pantry), [(Drug::Medkit, 0), (Drug::Bandages, 2)]);
    traps.wear(1);
    pantry.new_life(1);
    assert_eq!(traps.kit().unwrap().key, key::QUICK[1]);
    assert_eq!(keys(&pantry), [(Drug::Antitoxin, 0), (Drug::Medkit, 2)]);
    traps.wear(0);
    assert_eq!(traps.kit(), None);
}

/// The registry replaces both teams' lobby gear before the bots start.
/// Use those same profiles to check what a bot plays on each life.
#[test]
fn faction_wars_bots_spawn_and_respawn_in_the_two_issued_kits() {
    use crate::v026g::registry::{Equipment, MatchRegistry};
    use session::v026g::match_kind::{BotsFrom, MatchKind};
    use survarium::v026g::dictionary::Dictionary;
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
    use survarium::v026g::maps::{self, GameMode};

    let map = maps::find(1, maps::weather::EVENING, GameMode::FactionWars).unwrap();
    let mut setup = crate::v026g::tests::setup(4, map.id);
    setup.kind = MatchKind::WithBots(BotsFrom::Standing);
    let equipment = BotEquipment::of(BotTier::Six, RusherKits::default());
    for (n, player) in setup.players[2..].iter_mut().enumerate() {
        player.driven = true;
        player.account_id = 0;
        player.session_id = 0;
        player.profile = bot_profile(n + 1, n as u8, BotRole::Flanker, equipment);
    }
    let registry = MatchRegistry::new("127.0.0.1", 1236);
    let ticket = registry.create(setup).unwrap();
    let formed = registry.formed(ticket.match_id).unwrap();
    let Equipment::FactionWars { bots, .. } = &formed.equipment else { panic!("no faction draw") };
    assert_eq!(bots[2].unwrap().0.tier, BotTier::Six);
    let roles: Vec<_> = bots.iter().map(|bot| bot.map(|(_, role)| role.name())).collect();
    assert_eq!(roles, [None, None, Some("flanker"), Some("flanker")]);
    let mut bots = Bots::new(
        formed.match_id, map.mode.rules(), map.level,
        &[0, 1, 0, 1], &[false, false, true, true], &roles, Arc::new(Tuning::default()), Trace::none(0),
    ).with_faction_kits(&formed.profiles, BotTier::Six).unwrap();
    for place in [2, 3] {
        let bot = bots.bots[place].as_mut().unwrap();
        let player = &formed.profiles[place - 2];
        let profile = &formed.profiles[place];
        assert_eq!(bot.gear.kits.len(), 2);
        assert_eq!(bot.gear.kit_rates.len(), 2);
        for (index, kit) in profile.kits.iter().enumerate() {
            let teammate = &player.kits[index];
            assert_eq!(kit.name, teammate.name);
            for slot in 0..=7 {
                assert_eq!(
                    kit.slots[slot].map(|(i, _)| profile.items[usize::from(i)].dict_id),
                    teammate.slots[slot].map(|(i, _)| player.items[usize::from(i)].dict_id),
                );
            }
            let item = &profile.items[usize::from(kit.slots[7].unwrap().0)];
            let (arms, reserve) = bot.gear.kits[index];
            assert_eq!(arms.primary.0.item, Dictionary::shared().item(item.dict_id).unwrap().name);
            let stacks = kit.slots[8..=9].iter().flatten();
            assert_eq!(arms.primary.1, stacks.clone().map(|&(_, count)| u32::from(count)).sum::<u32>());
            assert_eq!(reserve, stacks.map(|&(i, _)| profile.items[usize::from(i)].condition_or_stack).sum::<u32>());
        }
        assert_eq!(bot.reflex.held_gun().item, bot.gear.kits[0].0.primary.0.item);
        assert_eq!(bot.pick_kit(), None);
        bot.gear.kits[0].1 = bot.gear.life_carried;
        let hands = bot.reflex.hands();
        (hands.primary.rounds, hands.primary.spare) = (0, 0);
        assert_eq!(bot.pick_kit(), Some((1, 0, bot.gear.kits[1].1)));
        bot.new_life(0.5, None, Vec3::ZERO);
        assert_eq!(bot.gear.kit, 1);
        assert_eq!(bot.reflex.held_gun().item, bot.gear.kits[1].0.primary.0.item);
        assert_eq!(bot.reflex.left(), bot.gear.kits[1].0.primary.1);
        assert!(bots.worn_kit(place, 2, 1_000).is_empty());
        assert_eq!(bots.bots[place].as_ref().unwrap().gear.kit, 1);
    }
}

#[test]
fn faction_wars_backpack_change_keeps_shared_storage() {
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};

    let equipment = BotEquipment::of(BotTier::Low, RusherKits::default());
    let mut profile = bot_profile(1, 0, BotRole::Support, equipment);
    survarium::v026g::faction_wars::Teams::draw(3, 10).unwrap().arm(&mut profile);
    // Model the one-primary case, where both kits reference the same stacks.
    let combat = profile.kits[0].slots;
    profile.kits[1].slots[7..=9].copy_from_slice(&combat[7..=9]);
    let mut bots = Bots::new(
        0x417, survarium::v026g::maps::RuleMode::Batteries, 1,
        &[0], &[true], &[Some("support")], Arc::new(Tuning::default()), Trace::none(0),
    ).with_faction_kits(&[profile], BotTier::Low).unwrap();
    let bot = bots.bots[0].as_mut().unwrap();
    let start = bot.kit_left(0);
    bot.reflex.hands().primary.rounds -= 1;
    assert_eq!(bot.kit_left(1), start - 1);
    bot.new_life(0.5, None, Vec3::ZERO);
    assert_eq!(bots.worn_kit(0, 1, 1_000).len(), 1);
    let bot = bots.bots[0].as_ref().unwrap();
    assert_eq!(bot.kit_left(1), start - 1);
    assert_eq!(bot.kit_left(0), start - 1);
}

/// A kit's ammo is its storage for the match: each life starts with the
/// slot's rounds while the storage has them, only the rounds fired are
/// gone, and when the present kit has less than a magazine left the bot
/// picks, once, the kit with the most rounds for its next life.
#[test]
pub(crate) fn a_bot_spent_of_its_first_kit_picks_its_second_for_the_next_life() {
    // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
    let _kit = survarium::v026g::loadouts::KitSwitches::OFF.scope();
    use survarium::v026g::loadouts::BOT_AMMO_LIVES;
    let mut bots = Bots::new(
        0x417,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[0, 1],
        &[true, true],
        &[Some("flanker"), Some("rusher")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bot = bots.bots[0].as_mut().unwrap();
    let items: Vec<&str> = bot
        .gear.kits
        .iter()
        .map(|(arms, _)| arms.primary.0.item)
        .collect();
    assert_eq!(items, ["vityaz", "ak_74u", "mp_153"]);
    // Each kit full: a life's rounds (the bags' most) times the lives.
    let life: Vec<u32> = bot.gear.kits.iter().map(|(arms, _)| arms.primary.1).collect();
    assert_eq!(life, [200, 120, 60]);
    let left: Vec<u32> = bot.gear.kits.iter().map(|&(_, left)| left).collect();
    assert_eq!(
        left,
        life.iter().map(|n| n * BOT_AMMO_LIVES).collect::<Vec<_>>()
    );
    assert_eq!(bot.reflex.left(), 200);
    // Full: no choice. A life that fires 160 of its 200: the kit has
    // 1040 left, and it keeps the kit.
    assert_eq!(bot.pick_kit(), None);
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (32, 8);
    assert_eq!(bot.pick_kit(), None);
    // The next life in the same kit starts full again from its storage.
    bot.new_life(0.5, None, Vec3::ZERO);
    assert_eq!((bot.gear.kit, bot.gear.kits[0].1, bot.reflex.left()), (0, 1040, 200));
    // Its storage down to 210, and this life fires 190 of them: 20 left,
    // under a magazine. The fullest other kit for the next life (the
    // AK-74U's 720 before the MP-153's 360), chosen once.
    bot.gear.kits[0].1 = 210;
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (10, 0);
    assert_eq!(bot.pick_kit(), Some((1, 20, 720)));
    assert_eq!(bot.pick_kit(), None);
    // Its next life is in kit 2 with a life's 120 of the AK-74U; kit 1
    // keeps its 20.
    bot.new_life(0.5, None, Vec3::ZERO);
    assert_eq!(bot.gear.kit, 1);
    assert_eq!(bot.reflex.held_gun().item, "ak_74u");
    assert_eq!(bot.reflex.left(), 120);
    assert_eq!(bot.gear.kits[0].1, 20);
    // The rusher's kits: the MP-153, the Vityaz, the AK-74U.
    let rusher = bots.bots[1].as_ref().unwrap();
    let items: Vec<&str> = rusher
        .gear.kits
        .iter()
        .map(|(arms, _)| arms.primary.0.item)
        .collect();
    assert_eq!(items, ["mp_153", "vityaz", "ak_74u"]);
}

/// Three kits, the first empty: the bot picks the fullest of the others,
/// whichever its place.
#[test]
pub(crate) fn a_bot_with_its_first_kit_empty_picks_the_fullest() {
    // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
    let _kit = survarium::v026g::loadouts::KitSwitches::OFF.scope();
    let mut bots = Bots::new(
        0x418,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[0],
        &[true],
        &[Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!(bot.gear.kits.len(), 3);
    // This life's 200 were the kit's last, all fired.
    bot.gear.kits[0].1 = 200;
    bot.gear.kits[1].1 = 100;
    bot.gear.kits[2].1 = 300;
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (0, 0);
    assert!(bot.reflex.dry());
    assert_eq!(bot.pick_kit(), Some((2, 0, 300)));
    assert_eq!(bot.pick_kit(), None);
    bot.new_life(0.5, None, Vec3::ZERO);
    assert_eq!((bot.gear.kit, bot.reflex.held_gun().item), (2, "mp_153"));
    assert_eq!(bot.reflex.left(), 60);
    assert_eq!(bot.gear.kits[0].1, 0);
}

/// Every kit under a magazine: another only when it has more rounds than
/// the present one, chosen once, and the choice does not go back and
/// forth while the present kit runs down.
#[test]
pub(crate) fn every_kit_low_the_bot_picks_the_fullest_once() {
    // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
    let _kit = survarium::v026g::loadouts::KitSwitches::OFF.scope();
    let mut bots = Bots::new(
        0x419,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[0],
        &[true],
        &[Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bot = bots.bots[0].as_mut().unwrap();
    // The Vityaz's storage 200, this life fired 180: 20 left (under a
    // magazine). The AK-74U's kit 10 (of 30), the MP-153's 1.
    bot.gear.kits[0].1 = 200;
    bot.gear.kits[1].1 = 10;
    bot.gear.kits[2].1 = 1;
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (20, 0);
    // Nothing fuller than the present kit: it stays.
    assert_eq!(bot.pick_kit(), None);
    // Down to 5: the AK-74U's 10, once.
    bot.reflex.hands().primary.rounds = 5;
    assert_eq!(bot.pick_kit(), Some((1, 5, 10)));
    for rounds in [4, 2, 0] {
        bot.reflex.hands().primary.rounds = rounds;
        assert_eq!(bot.pick_kit(), None, "{rounds}");
    }
    bot.new_life(0.5, None, Vec3::ZERO);
    assert_eq!((bot.gear.kit, bot.reflex.left()), (1, 10));
    // In the AK-74U's kit with its 10: the Vityaz's has nothing, the
    // MP-153's 1. No kit with more: it stays, and never goes back to the empty one.
    assert_eq!(bot.pick_kit(), None);
    bot.reflex.hands().primary.rounds = 0;
    bot.reflex.hands().primary.spare = 0;
    assert_eq!(bot.pick_kit(), Some((2, 0, 1)));
    assert_eq!(bot.pick_kit(), None);
}

/// A bot's kits are its tier's (`Bots::with_tiers`, read from its
/// profile): three kits, each with a life's rounds of its own ammo.
#[test]
pub(crate) fn a_bot_of_a_higher_tier_carries_that_tiers_kits() {
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits};
    let equipment = |tier| BotEquipment::of(tier, RusherKits::default());
    let bots = Bots::new(
        0x41A,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[0, 1, 1],
        &[true, true, true],
        &[Some("support"), Some("camper"), None],
        Arc::new(Tuning::default()),
        Trace::none(0),
    )
    .with_tiers(&[
        Some(equipment(BotTier::High)),
        Some(equipment(BotTier::Mid)),
        Some(equipment(BotTier::High)),
    ]);
    let items = |place: usize| -> Vec<&str> {
        bots.bots[place]
            .as_ref()
            .unwrap()
            .gear.kits
            .iter()
            .map(|(arms, _)| arms.primary.0.item)
            .collect()
    };
    assert_eq!(items(0), ["ak_12", "sr3m", "vsk_94"]);
    assert_eq!(items(1), ["sv_98", "akmn", "pp2000"]);
    // A bot of no role keeps none.
    assert!(items(2).is_empty());
    let support = bots.bots[0].as_ref().unwrap();
    assert_eq!(support.reflex.held_gun().item, "ak_12");
    assert_eq!(support.reflex.left(), support.gear.kits[0].0.primary.1);
    assert_eq!(support.role, Some(BotRole::Support));
}

/// The rusher and the flanker carry the kit their equipment says: the
/// rusher's own first, and the flanker's third (`BotRole::kit_roles`), each
/// with a life's rounds of its ammo; the others carry none of the rusher's.
#[test]
pub(crate) fn a_rusher_carries_the_kit_its_equipment_says() {
    use survarium::v026g::loadouts::{BotEquipment, BotMask, BotRole, BotTier};
    for tier in BotTier::ALL {
        for rusher in tier
            .rusher_kits()
            .iter()
            .copied()
            .filter(|&kit| kit.worn_in(tier) == kit)
        {
            let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
            let bots = Bots::new(
                0x41B,
                survarium::v026g::maps::RuleMode::Batteries,
                0,
                &[0, 0, 1, 1],
                &[true; 4],
                &[
                    Some("rusher"),
                    Some("flanker"),
                    Some("support"),
                    Some("camper"),
                ],
                Arc::new(Tuning::default()),
                Trace::none(0),
            )
            .with_tiers(&[Some(equipment); 4]);
            let items = |place: usize| -> Vec<&str> {
                bots.bots[place]
                    .as_ref()
                    .unwrap()
                    .gear.kits
                    .iter()
                    .map(|(arms, _)| arms.primary.0.item)
                    .collect()
            };
            let weapon = |role| tier.gear().of_kit(role, rusher).weapon;
            let at = format!("{tier} {}", rusher.name());
            assert_eq!(
                items(0),
                [
                    weapon(BotRole::Rusher),
                    weapon(BotRole::Flanker),
                    weapon(BotRole::Support)
                ],
                "{at}"
            );
            assert_eq!(
                items(1),
                [
                    weapon(BotRole::Flanker),
                    weapon(BotRole::Support),
                    weapon(BotRole::Rusher)
                ],
                "{at}"
            );
            for place in [2, 3] {
                assert!(!items(place).contains(&weapon(BotRole::Rusher)), "{at}");
            }
            // The rusher starts with its kit's weapon and a life of its ammo.
            let rusher_bot = bots.bots[0].as_ref().unwrap();
            assert_eq!(
                rusher_bot.reflex.held_gun().item,
                weapon(BotRole::Rusher),
                "{at}"
            );
            assert_eq!(
                rusher_bot.reflex.left(),
                rusher_bot.gear.kits[0].0.primary.1,
                "{at}"
            );
        }
    }
}

/// On the live game data (`SRP_GAME_DATA`, the server's file: the repo's test
/// data lacks `fn_p90` and `kriss_vector`) the bots carry every rusher kit of
/// both higher tiers. Run alone:
/// `SRP_GAME_DATA=<server-game-data.db> cargo test -p match-server --lib
/// -- --ignored on_the_live_data_the_rusher_kits_reach_the_bots`
#[test]
#[ignore = "needs SRP_GAME_DATA, the server's game data"]
pub(crate) fn on_the_live_data_the_rusher_kits_reach_the_bots() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
    a_bot_of_a_higher_tier_carries_that_tiers_kits();
    a_rusher_carries_the_kit_its_equipment_says();
    super::bench::the_bench_bots_are_the_lobbys_by_role_and_tier();
}

/// A resupply zone's top-up moves rounds from the kit's storage into the
/// stack: what the bot holds rises to the life's count (or what the storage
/// has), what the kit has for the match is unchanged, and the next life
/// starts from the same storage.
#[test]
pub(crate) fn a_top_up_moves_the_kits_storage_into_the_stack_and_nowhere_else() {
    // The old kit: these rules are those of the kit before the owner's choices, which are the defaults now.
    let _kit = survarium::v026g::loadouts::KitSwitches::OFF.scope();
    let mut bots = Bots::new(
        0x418,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[0],
        &[true],
        &[Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!(bot.ammo().missing(), 0, "a full kit has nothing to refill");
    // A life that fired 160 of its 200: 40 in the bags and the magazine.
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (32, 8);
    let kit_total = bot.kit_left(0);
    assert_eq!(kit_total, 1_200 - 160);
    let ammo = bot.ammo();
    assert_eq!((ammo.have, ammo.whole), (40, 200));
    assert_eq!(ammo.missing(), 160);
    assert_eq!(bot.top_up(), 160);
    assert_eq!(bot.reflex.left(), 200);
    assert_eq!(bot.reflex.hands().primary.rounds, 32, "the magazine is not touched");
    assert_eq!(bot.kit_left(0), kit_total, "the kit's rounds only moved");
    assert_eq!(bot.ammo().missing(), 0);
    // The storage short: only what it has. The kit's last 70 rounds, 10 in
    // hand: 60 more, not the 190 the life's count would allow.
    bot.gear.kits[0].1 = 70;
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (0, 10);
    bot.gear.life_carried = 80;
    assert_eq!(bot.kit_left(0), 70 - (80 - 10));
    let ammo = bot.ammo();
    assert_eq!(ammo.storage, 0);
    assert_eq!(bot.top_up(), 0, "nothing in the storage to give");
}

/// [Gap 15] A world shows a bot's life in another kit than the one it counts on (the client spawned it in its own list's
/// kit, F56): the life's arms and ammo become that kit's, as at a spawn in it, and the kit it counted on keeps its storage
/// whole. Its own kit, a kit it has no arms of, or the switch off: nothing moves.
#[test]
pub(crate) fn a_life_the_world_shows_in_another_kit_takes_that_kits_arms() {
    // The old kit, as the tests above: the flanker's Vityaz, AK-74U and MP-153.
    let _kit = survarium::v026g::loadouts::KitSwitches::OFF.scope();
    let new = |tuning: Tuning| {
        Bots::new(
            0x41A,
            survarium::v026g::maps::RuleMode::Batteries,
            0,
            &[0],
            &[true],
            &[Some("flanker")],
            Arc::new(tuning),
            Trace::none(0),
        )
    };
    let mut bots = new(Tuning::default());
    let storage: Vec<u32> = bots.bots[0].as_ref().unwrap().gear.kits.iter().map(|&(_, left)| left).collect();
    assert!(bots.worn_kit(0, 0, 1_000).is_empty(), "its own kit");
    assert!(bots.worn_kit(0, 5, 1_000).is_empty(), "no such kit");
    let notes = bots.worn_kit(0, 1, 1_000);
    assert_eq!(notes.len(), 1, "{notes:?}");
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!((bot.gear.kit, bot.reflex.held_gun().item, bot.reflex.left()), (1, "ak_74u", 120));
    assert_eq!(bot.gear.kits.iter().map(|&(_, left)| left).collect::<Vec<_>>(), storage, "no storage spent");
    assert_eq!(bot.worn_kit_moves(), 1);
    // This life fires 20 of the AK-74U's: at the next spawn (in the kit of its choice, the first) that kit has them off.
    let hands = bot.reflex.hands();
    hands.primary.rounds -= 20;
    bot.new_life(0.5, None, Vec3::ZERO);
    assert_eq!((bot.gear.kits[0].1, bot.gear.kits[1].1), (storage[0], storage[1] - 20));
    assert_eq!((bot.gear.kit, bot.reflex.held_gun().item), (0, "vityaz"));
}

/// What the Faction Wars arming gives, as text: a golden. A Faction Wars match arms its bots by the profile the server issued
/// (`Bots::with_faction_kits`), not by their role's table, and no other test sees all of what that gives them; a change of the
/// arming that is meant to change nothing must give this text again.
mod faction_arms {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fmt::Write;

    use survarium::v026g::equipment_level::EquipmentLevel;
    use survarium::v026g::faction_wars::{Teams, previews};
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
    use survarium::v026g::match_msgs::static_info::MatchProfile;

    use super::super::super::bot_state::Reserves;
    use super::super::super::guns::Gun;
    use super::super::super::stock::Pantry;
    use super::super::settings::bench_settings;
    use super::*;

    const FILE: &str = "faction_arms_golden.txt";
    const GOLDEN: &str = include_str!("data/faction_arms_golden.txt");

    /// Every gun the kits hold, each named by its item and its number among that item's (one item has another gun for each set
    /// of skills and modifications).
    #[derive(Default)]
    struct Guns(Vec<(String, &'static Gun)>);

    impl Guns {
        fn name(&mut self, gun: &'static Gun) -> String {
            if let Some((name, _)) = self.0.iter().find(|(_, known)| *known == gun) {
                return name.clone();
            }
            let n = self.0.iter().filter(|(_, known)| known.item == gun.item).count() + 1;
            let name = format!("{}#{n}", gun.item);
            self.0.push((name.clone(), gun));
            name
        }
    }

    /// The fields of a struct's `Debug` text, one each: `a: 1`, `b: B { c: 2 }`.
    fn fields(debug: &str) -> Vec<&str> {
        let (Some(open), Some(close)) = (debug.find('{'), debug.rfind('}')) else { return vec![debug] };
        let inner = &debug[open + 1..close];
        let (mut depth, mut from, mut out) = (0, 0, Vec::new());
        for (at, c) in inner.char_indices() {
            match c {
                '{' | '(' | '[' => depth += 1,
                '}' | ')' | ']' => depth -= 1,
                ',' if depth == 0 => {
                    out.push(inner[from..at].trim());
                    from = at + 1;
                }
                _ => {}
            }
        }
        out.push(inner[from..].trim());
        out.retain(|field| !field.is_empty());
        out
    }

    /// One bot as it is armed, then as each of its kits is worn (a world shows it in that kit).
    fn bot_text(bots: &mut Bots, place: usize, profile: &MatchProfile, guns: &mut Guns) -> String {
        let mut text = String::new();
        let mut pantry = Pantry::of_profile(profile);
        let kits = {
            let bot = bots.bots[place].as_ref().unwrap();
            let reserves = match bot.gear.reserves {
                Reserves::PerKit => "each kit's own",
                Reserves::Shared => "shared by the kits",
            };
            writeln!(text, "  reserves: {reserves}").unwrap();
            writeln!(text, "  fall scale: {:?}", bot.hits.fall_scale).unwrap();
            writeln!(text, "  hands: {:?}", bot.hand_times()).unwrap();
            writeln!(text, "  first kit: {}, next kit: {}", bot.gear.kit, bot.gear.kit_chosen).unwrap();
            writeln!(text, "  stamina rates: {}", bot.gear.kit_rates.len()).unwrap();
            bot.gear.kits.len()
        };
        for kit in 0..kits {
            // Kit 0 is worn from the arming; the others as a world shows them.
            bots.worn_kit(place, kit as u8, 1_000);
            pantry.new_life(kit);
            let bot = bots.bots[place].as_mut().unwrap();
            assert_eq!(bot.gear.kit, kit, "the bot wears the kit it is shown in");
            let (arms, left) = bot.gear.kits[kit];
            let hands = *bot.reflex.hands();
            let pistol = arms.pistol.map(|(gun, rounds)| (guns.name(gun), rounds));
            writeln!(text, "  kit {kit}: gun {}, pistol {pistol:?}", guns.name(arms.primary.0)).unwrap();
            writeln!(text, "    ammo: {} a life, {} a match, {left} left", arms.primary.1, arms.reserve).unwrap();
            writeln!(
                text,
                "    in hand: {}, {} loaded, {} spare, this life {}",
                guns.name(hands.held().gun), hands.primary.rounds, hands.primary.spare, bot.gear.life_carried
            )
            .unwrap();
            writeln!(text, "    stamina: {:?}", bot.gear.kit_rates.get(kit)).unwrap();
            writeln!(text, "    speeds: {:?}", survarium::v026g::bot_skills::profile_kit_speeds(profile, kit)).unwrap();
            writeln!(text, "    traps: {:?}", bot.features.traps.habit.kit()).unwrap();
            let drugs: Vec<_> = pantry.held().iter().map(|held| (held.drug, held.quick, held.hand)).collect();
            writeln!(text, "    drugs (what, quick key, in hand): {drugs:?}").unwrap();
        }
        text
    }

    /// Every tier's bots of the four roles on both sides of every meeting of factions the game data has at the tier's level.
    fn arming() -> String {
        let mut guns = Guns::default();
        let mut text = String::new();
        for tier in BotTier::ALL {
            let level = u16::from(*tier.levels().end());
            let mut unseen: BTreeSet<[u8; 2]> = previews(EquipmentLevel::from_match(level))
                .map(|sides| {
                    let mut meeting = sides.map(|(faction, _)| faction);
                    meeting.sort_unstable();
                    meeting
                })
                .collect();
            assert!(!unseen.is_empty(), "tier {tier}: no meeting of two factions");
            let mut meetings = BTreeMap::new();
            // The draw of a match without a ballot, one seed after another until every meeting came up.
            for seed in 0..10_000 {
                let teams = Teams::draw(level, seed).unwrap();
                let mut meeting = teams.factions();
                meeting.sort_unstable();
                if unseen.remove(&meeting) {
                    meetings.insert(meeting, teams);
                }
                if unseen.is_empty() {
                    break;
                }
            }
            assert!(unseen.is_empty(), "tier {tier}: no draw of the meetings {unseen:?}");
            for teams in meetings.into_values() {
                meeting_text(tier, teams, &mut guns, &mut text);
            }
        }
        made_up(&mut guns, &mut text);
        for (name, gun) in &guns.0 {
            writeln!(text, "\ngun {name}").unwrap();
            for field in fields(&format!("{gun:?}")) {
                writeln!(text, "  {field}").unwrap();
            }
        }
        text
    }

    /// Two issued profiles made up for what the test data's factions leave at nothing: every one of the 68 modifiers another
    /// value in each kit (which of them the arming reads, and from which kit), with the traps and drugs of a flanker's first
    /// two kits; and two kits on the same ammunition.
    fn made_up(guns: &mut Guns, text: &mut String) {
        let tier = BotTier::High;
        let mut apart = bot_profile(1, 0, BotRole::Flanker, BotEquipment::of(tier, RusherKits::default()));
        apart.kits.truncate(2);
        for (kit, scale) in apart.kits.iter_mut().zip([1.0f32, 2.0]) {
            for (n, modifier) in kit.modifiers.iter_mut().enumerate() {
                *modifier = scale * (0.01 + 0.001 * n as f32);
            }
            // The packed technical skills are a whole number: ranks 1 and 2 of Dexterous Hands.
            kit.modifiers[technical_skills::MODIFIER] = scale;
        }
        let mut shared = apart.clone();
        let ammo = shared.kits[0].slots;
        shared.kits[1].slots[7..=9].copy_from_slice(&ammo[7..=9]);
        for (what, profile) in [("every modifier set", apart), ("one ammunition for both kits", shared)] {
            let mut bots = Bots::new(
                0x41D, survarium::v026g::maps::RuleMode::Batteries, 1,
                &[0], &[true], &[Some("flanker")], Arc::new(Tuning::default()), Trace::none(0),
            )
            .with_faction_kits(std::slice::from_ref(&profile), tier)
            .expect("a bot can use both kits");
            write!(text, "\nmade up, tier {tier}, {what}\n{}", bot_text(&mut bots, 0, &profile, guns)).unwrap();
        }
    }

    /// One meeting: a team of the four roles on each side; the roles whose bots are the same, once.
    fn meeting_text(tier: BotTier, teams: Teams, guns: &mut Guns, text: &mut String) {
        let equipment = BotEquipment::of(tier, RusherKits::default());
        let seats: Vec<(u8, BotRole)> = [0, 1].into_iter().flat_map(|team| BotRole::ALL.map(|role| (team, role))).collect();
        let profiles: Vec<MatchProfile> = seats
            .iter()
            .enumerate()
            .map(|(n, &(team, role))| {
                let mut profile = bot_profile(n + 1, team, role, equipment);
                teams.arm(&mut profile);
                profile
            })
            .collect();
        let sides: Vec<u8> = seats.iter().map(|&(team, _)| team).collect();
        let roles: Vec<_> = seats.iter().map(|(_, role)| Some(role.name())).collect();
        let mut bots = Bots::new(
            0x41C, survarium::v026g::maps::RuleMode::Batteries, 1,
            &sides, &vec![true; seats.len()], &roles, Arc::new(Tuning::default()), Trace::none(0),
        )
        .with_faction_kits(&profiles, tier)
        .expect("a bot can use both issued kits");
        let factions = teams.factions();
        for team in 0..2 {
            let mut same: Vec<(Vec<&str>, String)> = Vec::new();
            for (place, &(side, role)) in seats.iter().enumerate().filter(|(_, seat)| usize::from(seat.0) == team) {
                let bot = bots.bots[place].as_ref().unwrap();
                let who = format!("  skill: {:?}\n", bot.skill);
                assert_eq!((bot.team, bot.role), (side, Some(role)), "the arming keeps who the bot is");
                assert_eq!(bot.personality(&Tuning::default()).name, role.name(), "the arming keeps who the bot is");
                let bot = who + &bot_text(&mut bots, place, &profiles[place], guns);
                match same.iter_mut().find(|(_, known)| *known == bot) {
                    Some((names, _)) => names.push(role.name()),
                    None => same.push((vec![role.name()], bot)),
                }
            }
            for (names, bot) in same {
                let names = names.join(", ");
                write!(text, "\ntier {tier}, faction {} against {}, {names}\n{bot}", factions[team], factions[1 - team]).unwrap();
            }
        }
    }

    /// A golden text's blocks: the first line of each, and its lines.
    fn blocks(text: &str) -> BTreeMap<&str, Vec<&str>> {
        text.trim()
            .split("\n\n")
            .map(|block| {
                let mut lines = block.lines();
                (lines.next().unwrap_or(""), lines.collect())
            })
            .collect()
    }

    /// The differences, each under the block it is in: the golden's line, then the one now.
    fn differences(want: &str, got: &str) -> Vec<String> {
        let (want, got) = (blocks(want), blocks(got));
        let mut out = Vec::new();
        for name in want.keys().chain(got.keys()).collect::<BTreeSet<_>>() {
            match (want.get(name), got.get(name)) {
                (Some(_), None) => out.push(format!("{name}: gone")),
                (None, Some(_)) => out.push(format!("{name}: new")),
                (Some(want), Some(got)) => {
                    for n in 0..want.len().max(got.len()) {
                        let line = |lines: &Vec<&str>| lines.get(n).map_or("(no line)", |line| line.trim()).to_owned();
                        if want.get(n) != got.get(n) {
                            out.push(format!("{name}\n    was {}\n    now {}", line(want), line(got)));
                        }
                    }
                }
                (None, None) => {}
            }
        }
        out
    }

    #[test]
    fn the_faction_wars_arming_is_what_it_was() {
        let got = arming();
        if let Some(out) = bench_settings().var_os("SRP_WRITE_GOLDEN") {
            let out = std::path::Path::new(&out);
            std::fs::create_dir_all(out).unwrap();
            std::fs::write(out.join(FILE), got.trim_start()).unwrap();
            return;
        }
        let golden = GOLDEN.replace("\r\n", "\n");
        let different = differences(&golden, &got);
        assert!(
            different.is_empty(),
            "the Faction Wars arming gives something else in {} places (tests/data/{FILE}; SRP_WRITE_GOLDEN=<folder> writes it \
             there):\n{}",
            different.len(),
            different.iter().take(30).cloned().collect::<Vec<_>>().join("\n")
        );
        assert_eq!(golden.trim(), got.trim(), "the order of the blocks changed");
    }

    /// The same text of the live game's data (every faction it has a uniform for), to compare two builds by: it goes with each
    /// revision's data, so it is no golden here. Run alone:
    /// `SRP_GAME_DATA=<server-game-data.db> SRP_WRITE_GOLDEN=<folder> cargo test -p match-server --lib -- --ignored
    /// write_the_faction_wars_arming_of_the_live_data`
    #[test]
    #[ignore = "needs SRP_GAME_DATA, the server's game data, and SRP_WRITE_GOLDEN"]
    fn write_the_faction_wars_arming_of_the_live_data() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA reads and passes srp's checks");
        let out = bench_settings().var_os("SRP_WRITE_GOLDEN").expect("SRP_WRITE_GOLDEN: the folder to write to");
        let out = std::path::Path::new(&out);
        std::fs::create_dir_all(out).unwrap();
        std::fs::write(out.join("faction_arms_live.txt"), arming().trim_start()).unwrap();
    }

    /// The comparison names the block and shows both lines.
    #[test]
    fn a_difference_of_the_arming_is_named() {
        let was = "a\n  x: 1\n  y: 2\n\nb\n  z: 3\n";
        assert!(differences(was, was).is_empty());
        assert_eq!(differences(was, "a\n  x: 1\n  y: 5\n\nb\n  z: 3\n"), ["a\n    was y: 2\n    now y: 5"]);
        assert_eq!(differences(was, "a\n  x: 1\n  y: 2\n\nc\n  z: 3\n"), ["b: gone", "c: new"]);
        assert_eq!(fields("G { a: 1, b: B { c: [2, 3], d: (4, 5) } }"), ["a: 1", "b: B { c: [2, 3], d: (4, 5) }"]);
    }
}
