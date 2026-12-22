//! The two ways to arm a bot of a match with the lobby's own kits, side by side over the lobby's whole catalogue: by its role's table
//! (`Bots::with_tiers`) and by the profile the games were given (`Bots::with_issued_kits`). A fact on which they differ is named here,
//! with the rule that is true of the game.

use std::collections::BTreeMap;

use survarium::v026g::loadouts::{BotEquipment, BotMask, BotRole, BotTier, KitSwitches, RusherKits, bot_profile};
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::super::super::objective::{Mode, TeamMode};
use super::super::super::tuning::CrewTunings;
use super::*;

/// The tuning with `kit.issued` as `issued`.
fn tuning(issued: bool) -> CrewTunings {
    let mut tuning = Tuning::default();
    tuning.kit.issued = issued;
    CrewTunings::new(Arc::new(tuning))
}

/// A match of the one bot `who` on `side`, not armed yet.
fn alone(who: BotIdentity, side: Side, issued: bool) -> Bots {
    Bots::new_with(0x424, Mode::Teams(TeamMode::Batteries), 1, &[side], &[true], &[Some(who)], tuning(issued), Trace::none(0))
}

/// What a bot has in the kit it wears, each fact by its name. A kit's weight is one of its own: every other number of the
/// stamina rates beside it.
fn facts(bots: &Bots) -> [(&'static str, String); 8] {
    let bot = bots.bots[0].as_ref().unwrap();
    let kit = bot.gear.worn().unwrap();
    let rates = format!("{:?}", kit.rates);
    let (weight, rest): (Vec<&str>, Vec<&str>) = rates.split(", ").partition(|field| field.starts_with("weight: "));
    [
        ("arms", format!("{:?}", kit.arms)),
        ("rounds of the match", kit.left.to_string()),
        ("stamina", rest.join(", ")),
        ("weight", weight.concat()),
        ("traps", format!("{:?}", bot.features.traps.habit.kit())),
        ("fall damage", format!("{:?}", bot.hits.fall_scale)),
        ("technical skills", format!("{:?}", bot.gear.technical)),
        ("skill", format!("{:?}", bot.skill)),
    ]
}

/// Every kit of every bot the lobby makes (tier, rusher's kit, role): the facts on which the two ways differ, each with a line a kit.
fn differences() -> BTreeMap<&'static str, Vec<String>> {
    let mut apart: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    for tier in BotTier::ALL {
        for &rusher in tier.rusher_kits().iter().filter(|kit| kit.worn_in(tier) == **kit) {
            for role in BotRole::ALL {
                let equipment = BotEquipment { tier, rusher, mask: BotMask::Table };
                let who = BotIdentity { equipment, role };
                let profile = bot_profile(1, 0, role, equipment);
                let mut table = alone(who, Side::FIRST, true).with_tiers(&[Some(who)]);
                let mut issued = alone(who, Side::FIRST, true).with_issued_kits(&[Some(who)], &[profile], None).unwrap();
                // From a kit it does not start in, so each is worn once.
                for number in [1, 2, 0] {
                    table.worn_kit(0, number, 1_000);
                    issued.worn_kit(0, number, 1_000);
                    for ((name, table), (_, issued)) in facts(&table).into_iter().zip(facts(&issued)) {
                        if !same(name, &table, &issued) {
                            let at = format!("{tier} {} {role} kit {number}", rusher.name());
                            apart.entry(name).or_default().push(format!("{at}: table {table}, issued {issued}"));
                        }
                    }
                }
            }
        }
    }
    apart
}

/// The number of a `weight: 0.1` text.
fn weight(text: &str) -> f32 {
    text.trim_start_matches("weight: ").parse().unwrap()
}

/// Whether fact `name` is the same by both ways. The weights are sums of the same items in another order: equal but for rounding.
fn same(name: &str, table: &str, issued: &str) -> bool {
    table == issued || name == "weight" && (weight(table) - weight(issued)).abs() < 1e-5
}

/// The two ways agree on every fact but the weight, where the profile's is the game's: the kit's items with their weight upgrades,
/// so never the heavier. With the upgrades off they agree on that too.
fn the_two_ways_agree_but_for_the_weight() {
    for switches in [true, false].map(|kit| [true, false].map(|upgrades| KitSwitches { kit, upgrades })).into_iter().flatten() {
        let _kit = switches.scope();
        let mut apart = differences();
        let weights = apart.remove("weight").unwrap_or_default();
        assert!(apart.is_empty(), "{switches:?}: {apart:#?}");
        assert_eq!(!weights.is_empty(), switches.upgrades, "{switches:?}: {weights:#?}");
        for line in &weights {
            let (table, issued) = line.split_once(": table ").and_then(|(_, both)| both.split_once(", issued ")).unwrap();
            assert!(weight(issued) < weight(table), "{switches:?}: {line}");
        }
        eprintln!("{switches:?}: another weight in {} kits{}", weights.len(), weights.first().map(|line| format!(", as {line}")).unwrap_or_default());
    }
}

#[test]
fn the_lobbys_profile_arms_a_bot_as_its_roles_table_does_but_for_the_weight() {
    the_two_ways_agree_but_for_the_weight();
}

/// The same over the players' data, where the bots have technical skills.
#[test]
#[ignore = "needs the live game data (SRP_GAME_DATA)"]
fn on_the_live_data_the_two_ways_agree_but_for_the_weight() {
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA names the server's game data");
    the_two_ways_agree_but_for_the_weight();
}

/// The technical skills of the kits it was issued are a bot's own: on its own side, and on a team once `kit.issued` is on.
#[test]
fn a_bot_has_the_technical_skills_of_its_issued_kits() {
    let equipment = BotEquipment::of(BotTier::Mid, RusherKits::default());
    let who = BotIdentity { equipment, role: BotRole::Support };
    let mut profile: MatchProfile = bot_profile(1, 0, who.role, equipment);
    for kit in &mut profile.kits {
        // Dexterous Hands of rank 1.
        kit.modifiers[technical_skills::MODIFIER] = 1.0;
    }
    let ranked = technical_skills::Skills::parse(1.0).unwrap();
    assert_ne!(ranked, technical_skills::Skills::default());
    let own = Side::Lone(0);
    for (side, issued, has) in [(Side::FIRST, false, false), (Side::FIRST, true, true), (own, false, true), (own, true, true)] {
        let bots = alone(who, side, issued).with_issued_kits(&[Some(who)], std::slice::from_ref(&profile), None).unwrap();
        let technical = bots.bots[0].as_ref().unwrap().gear.technical;
        assert_eq!(technical, if has { ranked } else { technical_skills::Skills::default() }, "{side:?}, kit.issued {issued}");
    }
}
