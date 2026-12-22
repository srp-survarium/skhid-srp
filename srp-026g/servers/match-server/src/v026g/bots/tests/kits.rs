use super::*;
use super::bot_state::KitArms;
use crate::v026g::bots::signals::LifeSkill;

mod faction_arms;
mod issued;
mod ladder;
pub(super) mod twists;

/// A bot's kits the match loads, the lowest number first.
fn kits(bot: &Bot) -> Vec<KitArms> {
    bot.gear.kits.iter().copied().flatten().collect()
}

/// The items of their guns.
fn guns(bot: &Bot) -> Vec<&'static str> {
    kits(bot).iter().map(|kit| kit.arms.primary.0.item).collect()
}

/// `bots` armed as the lobby gives them, `who[place]` in the three kits of its tier and role.
pub(super) fn in_the_lobbys_kits(bots: Bots, who: &[BotIdentity]) -> Bots {
    use survarium::v026g::loadouts::bot_profile;
    let profiles: Vec<_> = who.iter().enumerate().map(|(place, bot)| bot_profile(place + 1, 0, bot.role, bot.equipment)).collect();
    let who: Vec<_> = who.iter().copied().map(Some).collect();
    bots.with_issued_kits(&who, &profiles, None).expect("a bot can use its own kits")
}

/// Kit `number` of a bot has `rounds` left for the match.
fn set_left(bot: &mut Bot, number: usize, rounds: u32) {
    bot.gear.kits[number].as_mut().unwrap().left = rounds;
}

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
    let mut traps = Habit::issued(&profile);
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
    let Equipment::FactionWars { .. } = &formed.equipment else { panic!("no faction draw") };
    assert_eq!(formed.places[2].bot_identity.unwrap().equipment.tier, BotTier::Six);
    let identities: Vec<_> = formed.places.iter().map(|place| place.bot_identity).collect();
    let roles: Vec<_> = identities.iter().map(|bot| bot.map(|bot| bot.role.name())).collect();
    assert_eq!(roles, [None, None, Some("flanker"), Some("flanker")]);
    let mut bots = Bots::new(
        formed.match_id, map.mode.rules(), map.level,
        &[Side::FIRST, Side::SECOND, Side::FIRST, Side::SECOND], &[false, false, true, true], &roles, Arc::new(Tuning::default()), Trace::none(0),
    ).with_issued_kits(&identities, &formed.profiles, None).unwrap();
    for place in [2, 3] {
        let bot = bots.bots[place].as_mut().unwrap();
        let player = &formed.profiles[place - 2];
        let profile = &formed.profiles[place];
        assert_eq!(kits(bot).len(), 2);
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
            let KitArms { arms, left: reserve, .. } = kits(bot)[index];
            assert_eq!(arms.primary.0.item, Dictionary::shared().item(item.dict_id).unwrap().name);
            let stacks = kit.slots[8..=9].iter().flatten();
            assert_eq!(arms.primary.1, stacks.clone().map(|&(_, count)| u32::from(count)).sum::<u32>());
            assert_eq!(reserve, stacks.map(|&(i, _)| profile.items[usize::from(i)].condition_or_stack).sum::<u32>());
        }
        assert_eq!(bot.reflex.held_gun().item, kits(bot)[0].arms.primary.0.item);
        assert_eq!(bot.pick_kit(), None);
        let carried = bot.gear.life_carried;
        set_left(bot, 0, carried);
        let hands = bot.reflex.hands();
        (hands.primary.rounds, hands.primary.spare) = (0, 0);
        assert_eq!(bot.pick_kit(), Some((1, 0, kits(bot)[1].left)));
        bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
        assert_eq!(bot.gear.kit, 1);
        assert_eq!(bot.reflex.held_gun().item, kits(bot)[1].arms.primary.0.item);
        assert_eq!(bot.reflex.left(), kits(bot)[1].arms.primary.1);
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
        &[Side::FIRST], &[true], &[Some("support")], Arc::new(Tuning::default()), Trace::none(0),
    ).with_issued_kits(&[Some(BotIdentity { equipment, role: BotRole::Support })], &[profile], None).unwrap();
    let bot = bots.bots[0].as_mut().unwrap();
    let start = bot.kit_left(0);
    bot.reflex.hands().primary.rounds -= 1;
    assert_eq!(bot.kit_left(1), start - 1);
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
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
        &[Side::FIRST, Side::SECOND],
        &[true, true],
        &[Some("flanker"), Some("rusher")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!(guns(bot), ["vityaz", "ak_74u", "mp_153"]);
    // Each kit full: a life's rounds (the bags' most) times the lives.
    let life: Vec<u32> = kits(bot).iter().map(|kit| kit.arms.primary.1).collect();
    assert_eq!(life, [200, 120, 60]);
    let left: Vec<u32> = kits(bot).iter().map(|kit| kit.left).collect();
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
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!((bot.gear.kit, kits(bot)[0].left, bot.reflex.left()), (0, 1040, 200));
    // Its storage down to 210, and this life fires 190 of them: 20 left,
    // under a magazine. The fullest other kit for the next life (the
    // AK-74U's 720 before the MP-153's 360), chosen once.
    set_left(bot, 0, 210);
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (10, 0);
    assert_eq!(bot.pick_kit(), Some((1, 20, 720)));
    assert_eq!(bot.pick_kit(), None);
    // Its next life is in kit 2 with a life's 120 of the AK-74U; kit 1
    // keeps its 20.
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!(bot.gear.kit, 1);
    assert_eq!(bot.reflex.held_gun().item, "ak_74u");
    assert_eq!(bot.reflex.left(), 120);
    assert_eq!(kits(bot)[0].left, 20);
    // The rusher's kits: the MP-153, the Vityaz, the AK-74U.
    let rusher = bots.bots[1].as_ref().unwrap();
    assert_eq!(guns(rusher), ["mp_153", "vityaz", "ak_74u"]);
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
        &[Side::FIRST],
        &[true],
        &[Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!(kits(bot).len(), 3);
    // This life's 200 were the kit's last, all fired.
    set_left(bot, 0, 200);
    set_left(bot, 1, 100);
    set_left(bot, 2, 300);
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (0, 0);
    assert!(bot.reflex.dry());
    assert_eq!(bot.pick_kit(), Some((2, 0, 300)));
    assert_eq!(bot.pick_kit(), None);
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!((bot.gear.kit, bot.reflex.held_gun().item), (2, "mp_153"));
    assert_eq!(bot.reflex.left(), 60);
    assert_eq!(kits(bot)[0].left, 0);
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
        &[Side::FIRST],
        &[true],
        &[Some("flanker")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bot = bots.bots[0].as_mut().unwrap();
    // The Vityaz's storage 200, this life fired 180: 20 left (under a
    // magazine). The AK-74U's kit 10 (of 30), the MP-153's 1.
    set_left(bot, 0, 200);
    set_left(bot, 1, 10);
    set_left(bot, 2, 1);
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
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!((bot.gear.kit, bot.reflex.left()), (1, 10));
    // In the AK-74U's kit with its 10: the Vityaz's has nothing, the
    // MP-153's 1. No kit with more: it stays, and never goes back to the empty one.
    assert_eq!(bot.pick_kit(), None);
    bot.reflex.hands().primary.rounds = 0;
    bot.reflex.hands().primary.spare = 0;
    assert_eq!(bot.pick_kit(), Some((2, 0, 1)));
    assert_eq!(bot.pick_kit(), None);
}

/// A bot's kits are its tier's: three kits, each with a life's rounds of its own ammo.
#[test]
pub(crate) fn a_bot_of_a_higher_tier_carries_that_tiers_kits() {
    use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits};
    let equipment = |tier| BotEquipment::of(tier, RusherKits::default());
    let bots = Bots::new(
        0x41A,
        survarium::v026g::maps::RuleMode::Batteries,
        0,
        &[Side::FIRST, Side::SECOND],
        &[true, true],
        &[Some("support"), Some("camper")],
        Arc::new(Tuning::default()),
        Trace::none(0),
    );
    let bots = in_the_lobbys_kits(bots, &[
        BotIdentity { equipment: equipment(BotTier::High), role: BotRole::Support },
        BotIdentity { equipment: equipment(BotTier::Mid), role: BotRole::Camper },
    ]);
    let items = |place: usize| guns(bots.bots[place].as_ref().unwrap());
    assert_eq!(items(0), ["ak_12", "sr3m", "vsk_94"]);
    assert_eq!(items(1), ["sv_98", "akmn", "pp2000"]);
    let support = bots.bots[0].as_ref().unwrap();
    assert_eq!(support.reflex.held_gun().item, "ak_12");
    assert_eq!(support.reflex.left(), kits(support)[0].arms.primary.1);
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
                &[Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND],
                &[true; 4],
                &[
                    Some("rusher"),
                    Some("flanker"),
                    Some("support"),
                    Some("camper"),
                ],
                Arc::new(Tuning::default()),
                Trace::none(0),
            );
            let roles = [BotRole::Rusher, BotRole::Flanker, BotRole::Support, BotRole::Camper];
            let bots = in_the_lobbys_kits(bots, &roles.map(|role| BotIdentity { equipment, role }));
            let items = |place: usize| guns(bots.bots[place].as_ref().unwrap());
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
                kits(rusher_bot)[0].arms.primary.1,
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
        &[Side::FIRST],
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
    set_left(bot, 0, 70);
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
            &[Side::FIRST],
            &[true],
            &[Some("flanker")],
            Arc::new(tuning),
            Trace::none(0),
        )
    };
    let mut bots = new(Tuning::default());
    let left = |bot: &Bot| kits(bot).iter().map(|kit| kit.left).collect::<Vec<u32>>();
    let storage = left(bots.bots[0].as_ref().unwrap());
    assert!(bots.worn_kit(0, 0, 1_000).is_empty(), "its own kit");
    assert!(bots.worn_kit(0, 5, 1_000).is_empty(), "no such kit");
    let notes = bots.worn_kit(0, 1, 1_000);
    assert_eq!(notes.len(), 1, "{notes:?}");
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!((bot.gear.kit, bot.reflex.held_gun().item, bot.reflex.left()), (1, "ak_74u", 120));
    assert_eq!(left(bot), storage, "no storage spent");
    assert_eq!(bot.worn_kit_moves(), 1);
    // This life fires 20 of the AK-74U's: at the next spawn (in the kit of its choice, the first) that kit has them off.
    let hands = bot.reflex.hands();
    hands.primary.rounds -= 20;
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!((kits(bot)[0].left, kits(bot)[1].left), (storage[0], storage[1] - 20));
    assert_eq!((bot.gear.kit, bot.reflex.held_gun().item), (0, "vityaz"));
}
