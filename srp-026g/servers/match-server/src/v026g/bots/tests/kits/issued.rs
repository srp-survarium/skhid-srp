//! A bot armed by the kits a match issued it (`Bots::with_issued_kits`): one to three kits by the world's numbers, a sidearm,
//! the bench's kit switches, and why a bot cannot be armed. What it gives in Faction Wars is the golden of `faction_arms.rs`.

use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, KitSwitches, Loadout, RusherKits, bot_profile};
use survarium::v026g::match_msgs::static_info::{KIT_NOT_LOADED, MatchKit, MatchProfile};
use survarium::v026g::skills::{MODIFIERS, modifier_index};

use super::super::super::guns::ArmError;
use super::super::settings::bench_settings;
use super::*;

const FLANKER: BotRole = BotRole::Flanker;

fn equipment(tier: BotTier) -> BotEquipment {
    BotEquipment::of(tier, RusherKits::default())
}

/// A match of one bot, a flanker of the middle tier, armed by `profile`.
fn armed(profile: &MatchProfile) -> Result<Bots, (usize, ArmError)> {
    Bots::new(
        0x41F, survarium::v026g::maps::RuleMode::Batteries, 1,
        &[Side::FIRST], &[true], &[Some(FLANKER.name())], Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&[Some(BotIdentity { equipment: equipment(BotTier::Mid), role: FLANKER })], std::slice::from_ref(profile), None)
}

/// The flanker's own three kits.
fn three_kits() -> MatchProfile {
    bot_profile(1, 0, FLANKER, equipment(BotTier::Mid))
}

/// Kit `number` as a match has one it does not load.
fn unload(profile: &mut MatchProfile, number: usize) {
    let kit = &mut profile.kits[number];
    *kit = MatchKit::new(KIT_NOT_LOADED, kit.id, String::new(), [None; survarium::dictionary::PROFILE_SLOTS], kit.modifiers);
}

/// A profile of kits of these items by slot, with no skills.
fn of_items(kits: &[&[(u8, &str)]]) -> MatchProfile {
    let kits: Vec<_> = kits.iter().map(|kit| Loadout::from_names(Dictionary::shared(), kit.iter().copied()).unwrap()).collect();
    MatchProfile::from_loadouts("bot", 0, &kits.iter().collect::<Vec<_>>(), [0.0; MODIFIERS], Dictionary::shared(), 1)
}

/// The gun's item in slot `slot` of kit `number`, as the profile has it.
fn item_in(profile: &MatchProfile, number: usize, slot: usize) -> &'static str {
    let (index, _) = profile.kits[number].slots[slot].expect("the kit holds something there");
    &Dictionary::shared().item(profile.items[usize::from(index)].dict_id).unwrap().name
}

/// The kits by number: which are the bot's.
fn numbers(bot: &Bot) -> [bool; 3] {
    bot.gear.kits.map(|kit| kit.is_some())
}

/// The bot in place 0, its life's rounds all fired.
fn spent(bots: &mut Bots) -> &mut Bot {
    let bot = bots.bots[0].as_mut().unwrap();
    let (kit, carried) = (bot.gear.kit, bot.gear.life_carried);
    set_left(bot, kit, carried);
    let hands = bot.reflex.hands();
    (hands.primary.rounds, hands.primary.spare) = (0, 0);
    bot
}

/// One kit, whether the profile has no other or the match does not load the others (Arms Race): nothing to change to.
#[test]
fn a_bot_of_one_kit_stays_in_it() {
    let mut alone = three_kits();
    alone.kits.truncate(1);
    let mut first_loaded = three_kits();
    unload(&mut first_loaded, 1);
    unload(&mut first_loaded, 2);
    for profile in [alone, first_loaded] {
        let mut bots = armed(&profile).unwrap();
        let bot = spent(&mut bots);
        assert_eq!(numbers(bot), [true, false, false]);
        assert_eq!(bot.reflex.held_gun().item, item_in(&profile, 0, 7));
        assert_eq!(bot.kit_left(0), 0);
        assert_eq!(bot.pick_kit(), None);
        for other in [1, 2] {
            assert!(bots.worn_kit(0, other, 1_000).is_empty(), "no life is in kit {other}");
        }
        assert_eq!(bots.bots[0].as_ref().unwrap().gear.kit, 0);
    }
}

/// Three kits: each number has the profile's gun, rounds, storage, traps and stamina rates of that number, worn and chosen by it.
#[test]
fn a_bot_of_three_kits_has_each_at_its_number() {
    let mut profile = three_kits();
    // Its traps in the third kit only, and other stamina rates in each.
    let spending = modifier_index("stamina_spending_speed").unwrap();
    for (kit, modifier) in profile.kits.iter_mut().zip([0.1, 0.2, 0.3]) {
        kit.modifiers[spending] = modifier;
    }
    for kit in &mut profile.kits[..2] {
        for slot in survarium::v026g::loadouts::POCKET_SLOTS {
            kit.slots[usize::from(slot)] = None;
        }
    }
    let mut bots = armed(&profile).unwrap();
    assert_eq!(numbers(bots.bots[0].as_ref().unwrap()), [true; 3]);
    for number in [1, 2, 0] {
        assert_eq!(bots.worn_kit(0, number as u8, 1_000).len(), 1, "kit {number}");
        let bot = bots.bots[0].as_ref().unwrap();
        let (stack, rounds) = profile.kits[number].slots[8].unwrap();
        let stored = profile.items[usize::from(stack)].condition_or_stack;
        assert_eq!(bot.reflex.held_gun().item, item_in(&profile, number, 7), "kit {number}");
        assert_eq!((bot.reflex.left(), bot.kit_left(number)), (u32::from(rounds), stored), "kit {number}");
        assert_eq!(bot.features.traps.habit.kit().is_some(), number == 2, "kit {number}");
        let rates = stamina::Rates::issued(&profile.items, &profile.kits[number]);
        assert_eq!(bot.effort.stamina.gauge().rates, rates, "kit {number}");
    }
    let bot = spent(&mut bots);
    let fullest = if bot.kit_left(2) > bot.kit_left(1) { 2 } else { 1 };
    assert_eq!(bot.pick_kit().map(|(number, ..)| number), Some(fullest));
}

/// A second kit the match does not load leaves a gap: the third is still number 2, in the world and in a choice.
#[test]
fn a_kit_that_is_not_loaded_keeps_its_number() {
    let mut profile = three_kits();
    unload(&mut profile, 1);
    let third = item_in(&profile, 2, 7);
    let mut bots = armed(&profile).unwrap();
    assert_eq!(numbers(bots.bots[0].as_ref().unwrap()), [true, false, true]);
    assert!(bots.worn_kit(0, 1, 1_000).is_empty(), "no life is in a kit that is not loaded");
    assert_eq!(bots.worn_kit(0, 2, 1_000).len(), 1);
    assert_eq!(bots.bots[0].as_ref().unwrap().reflex.held_gun().item, third);

    let mut bots = armed(&profile).unwrap();
    let bot = spent(&mut bots);
    assert_eq!(bot.pick_kit().map(|(number, ..)| number), Some(2));
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!((bot.gear.kit, bot.reflex.held_gun().item), (2, third));
}

/// The first life is in the lowest kit the match loads, as the game binds a place: that kit's gun, rounds, fall and traps.
#[test]
fn a_bots_first_life_is_in_the_lowest_loaded_kit() {
    let mut profile = three_kits();
    unload(&mut profile, 0);
    let fall = modifier_index("fall_damage").unwrap();
    for (kit, modifier) in profile.kits.iter_mut().zip([-0.5, -0.25, 0.0]) {
        kit.modifiers[fall] = modifier;
    }
    let mut bots = armed(&profile).unwrap();
    let bot = bots.bots[0].as_mut().unwrap();
    assert_eq!((bot.gear.kit, bot.gear.kit_chosen), (1, 1));
    assert_eq!(bot.reflex.held_gun().item, item_in(&profile, 1, 7));
    assert_eq!(bot.reflex.left(), bot.gear.kits[1].unwrap().arms.primary.1);
    assert_eq!(bot.hits.fall_scale, Some(0.75));
    assert!(bot.features.traps.habit.kit().is_some(), "the second kit's traps");
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!(bot.gear.kit, 1);
}

/// Kits on the same stacks spend one reserve, the others their own.
#[test]
fn kits_of_the_same_stacks_spend_one_reserve() {
    let mut profile = three_kits();
    let first = profile.kits[0].slots;
    profile.kits[2].slots[7..=9].copy_from_slice(&first[7..=9]);
    let mut bots = armed(&profile).unwrap();
    let bot = bots.bots[0].as_mut().unwrap();
    let whole = [0, 1, 2].map(|number| bot.kit_left(number));
    bot.reflex.hands().primary.rounds -= 3;
    let after_three = [whole[0] - 3, whole[1], whole[2] - 3];
    assert_eq!([0, 1, 2].map(|number| bot.kit_left(number)), after_three);
    bot.new_life(LifeSkill::even(0.5), None, Vec3::ZERO);
    assert_eq!([0, 1, 2].map(|number| bot.kit_left(number)), after_three, "and in the next life");
}

const RIFLE: [(u8, &str); 2] = [(7, "ak_74u"), (8, "ammo_5.45x39_7n6m")];

/// A gun in weapon 2's slot with ammunition is the pistol: its own rounds, taken when weapon 1 is out. Without ammunition it is
/// none.
#[test]
fn a_gun_in_the_second_slot_is_the_pistol() {
    let profile = of_items(&[
        &[RIFLE[0], RIFLE[1], (10, "tt_33"), (11, "ammo_7.62x25")],
        &[RIFLE[0], RIFLE[1], (10, "tt_33")],
        &RIFLE,
    ]);
    let (_, rounds) = profile.kits[0].slots[11].unwrap();
    let mut bots = armed(&profile).unwrap();
    let pistols = bots.bots[0].as_ref().unwrap().gear.kits.map(|kit| kit.unwrap().arms.pistol.map(|(gun, rounds)| (gun.item, rounds)));
    assert_eq!(pistols, [Some(("tt_33", u32::from(rounds))), None, None]);
    let bot = spent(&mut bots);
    assert!(!bot.reflex.dry(), "the pistol has rounds");
    assert!(bot.reflex.hands().switch_ms().is_some(), "the pistol is taken");
}

/// The arms are kept once for each combination, the pistol in it: two kits with one rifle and other pistols are two.
#[test]
fn kits_with_one_rifle_and_other_pistols_are_other_arms() {
    let profile = of_items(&[
        &[RIFLE[0], RIFLE[1], (10, "tt_33"), (11, "ammo_7.62x25")],
        &[RIFLE[0], RIFLE[1], (10, "pm"), (11, "ammo_9x18_makarov")],
        &RIFLE,
    ]);
    let arms = [0, 1, 2].map(|number| Arms::issued(&profile, number).unwrap());
    assert_eq!(arms.map(|arms| arms.primary), [arms[0].primary; 3], "one rifle");
    assert_eq!(arms.map(|arms| arms.pistol.map(|(gun, _)| gun.item)), [Some("tt_33"), Some("pm"), None]);
    assert!(std::ptr::eq(arms[0], Arms::issued(&profile, 0).unwrap()), "the same kit is made once");
}

/// The upgrades switch reaches an issued kit as it reaches the table of the lobby's guns: under every setting, each kit of the lobby's own
/// profile has the arms the table has. (With both paths on one rule, a switch one of them forgot shows here.)
#[test]
fn an_issued_kit_goes_by_the_kit_switches_as_the_role_table_does() {
    for switches in [true, false].map(|kit| [true, false].map(|upgrades| KitSwitches { kit, upgrades })).into_iter().flatten() {
        let _kit = switches.scope();
        let mut upgraded = 0;
        for tier in BotTier::ALL {
            for role in BotRole::ALL {
                let profile = bot_profile(1, 0, role, equipment(tier));
                for (number, table) in Arms::kits_of(equipment(tier), role).into_iter().enumerate() {
                    let issued = Arms::issued(&profile, number).unwrap();
                    assert_eq!(issued, table, "{switches:?} {tier} {role} kit {number}");
                    let plain = super::super::super::guns::gun(issued.primary.0.item).unwrap();
                    upgraded += u32::from(issued.primary.0.reload != plain.reload);
                }
            }
        }
        assert_eq!(upgraded > 0, switches.upgrades, "{switches:?}: the skills' reload is an upgrade");
    }
}

/// `SRP_BENCH_UPGRADES_ONLY`: a bot of the team that keeps the upgrades has the gun its client fires, one of the other team the
/// plain gun. The setting is read once a process, so each value has a process of its own.
#[test]
fn the_bench_gives_the_upgrades_to_one_teams_issued_kits() {
    let Ok(only) = bench_settings().var("SRP_BENCH_UPGRADES_ONLY") else {
        let name = "v026g::bots::tests::kits::issued::the_bench_gives_the_upgrades_to_one_teams_issued_kits";
        for only in ["0", "1"] {
            let run = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name])
                .env("SRP_BENCH_UPGRADES_ONLY", only)
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&run.stdout);
            assert!(run.status.success() && said.contains("1 passed"), "only team {only}: {said}");
        }
        return;
    };
    let flanker = BotIdentity { equipment: equipment(BotTier::Mid), role: FLANKER };
    let bots = Bots::new(
        0x420, survarium::v026g::maps::RuleMode::Batteries, 1,
        &[Side::FIRST, Side::SECOND], &[true; 2], &[Some(FLANKER.name()); 2], Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&[Some(flanker); 2], &[three_kits(), three_kits()], None)
    .unwrap();
    for (team, bot) in bots.bots.iter().flatten().enumerate() {
        let gun = bot.reflex.held_gun();
        let plain = super::super::super::guns::gun(gun.item).unwrap();
        assert_eq!(gun.reload != plain.reload, team.to_string() == only, "team {team}, upgrades of team {only} only");
    }
}

/// The technical skills of the kits it was issued are a bot's own.
#[test]
fn a_bot_has_the_technical_skills_of_its_issued_kits() {
    let mut profile = three_kits();
    for kit in &mut profile.kits {
        // Dexterous Hands of rank 1.
        kit.modifiers[technical_skills::MODIFIER] = 1.0;
    }
    let ranked = technical_skills::Skills::parse(1.0).unwrap();
    assert_ne!(ranked, technical_skills::Skills::default());
    let bots = armed(&profile).unwrap();
    assert_eq!(bots.bots[0].as_ref().unwrap().gear.technical, ranked);
}

/// What a bot cannot be armed by is named, with its place.
#[test]
fn a_bot_that_cannot_be_armed_says_why() {
    let why = |profile: &MatchProfile| armed(profile).err();
    let mut empty = three_kits();
    for number in 0..3 {
        unload(&mut empty, number);
    }
    assert_eq!(why(&empty), Some((0, ArmError::NoKit)));
    let mut unarmed = three_kits();
    unarmed.kits[1].slots[7] = None;
    assert_eq!(why(&unarmed), Some((0, ArmError::NoWeapon { kit: 1 })));
    let mut dry = three_kits();
    dry.kits[2].slots[8] = None;
    assert_eq!(why(&dry), Some((0, ArmError::NoAmmo { kit: 2 })));
    // Its rounds in the weapon's slot: an item the game data has no gun of.
    let mut wrong = three_kits();
    wrong.kits[0].slots[7] = wrong.kits[0].slots[8];
    let dict_id = wrong.items[usize::from(wrong.kits[0].slots[8].unwrap().0)].dict_id;
    assert_eq!(why(&wrong), Some((0, ArmError::UnknownWeapon { kit: 0, dict_id })));
    let none = Bots::new(
        0x421, survarium::v026g::maps::RuleMode::Batteries, 1,
        &[Side::FIRST], &[true], &[Some(FLANKER.name())], Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&[None], &[], None);
    assert_eq!(none.err(), Some((0, ArmError::NoProfile)));
    assert_eq!(ArmError::NoAmmo { kit: 2 }.to_string(), "kit 3 has no ammunition for weapon 1", "the log counts kits from 1");
}
