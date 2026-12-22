//! What the Faction Wars arming gives, as text: a golden. A Faction Wars match arms its bots by the profile the server issued
//! (`Bots::with_issued_kits`), not by their role's table, and no other test sees all of what that gives them; a change of the
//! arming that is meant to change nothing must give this text again.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::faction_wars::{Teams, previews};
use survarium::v026g::loadouts::{BotEquipment, BotRole, BotTier, RusherKits, bot_profile};
use survarium::v026g::match_msgs::static_info::MatchProfile;

use super::super::super::bot_state::KitArms;
use super::super::super::guns::Gun;
use super::super::super::stock::Pantry;
use super::super::settings::bench_settings;
use super::*;

const FILE: &str = "faction_arms_golden.txt";
const GOLDEN: &str = include_str!("../data/faction_arms_golden.txt");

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
        let kits: Vec<_> = bot.gear.kits.iter().flatten().collect();
        let shared = kits.iter().skip(1).all(|kit| kits[0].shares_rounds(kit));
        let reserves = if shared { "shared by the kits" } else { "each kit's own" };
        writeln!(text, "  reserves: {reserves}").unwrap();
        writeln!(text, "  fall scale: {:?}", bot.hits.fall_scale).unwrap();
        writeln!(text, "  hands: {:?}", bot.hand_times()).unwrap();
        writeln!(text, "  first kit: {}, next kit: {}", bot.gear.kit, bot.gear.kit_chosen).unwrap();
        writeln!(text, "  stamina rates: {}", kits.len()).unwrap();
        kits.len()
    };
    for kit in 0..kits {
        // Kit 0 is worn from the arming; the others as a world shows them.
        bots.worn_kit(place, kit as u8, 1_000);
        pantry.new_life(kit);
        let bot = bots.bots[place].as_mut().unwrap();
        assert_eq!(bot.gear.kit, kit, "the bot wears the kit it is shown in");
        let KitArms { arms, left, rates, .. } = *bot.gear.worn().unwrap();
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
        writeln!(text, "    stamina: {:?}", Some(rates)).unwrap();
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
    let flanker = BotIdentity { equipment: BotEquipment::of(tier, RusherKits::default()), role: BotRole::Flanker };
    let mut apart = bot_profile(1, 0, flanker.role, flanker.equipment);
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
            &[Side::FIRST], &[true], &[Some("flanker")], Arc::new(Tuning::default()), Trace::none(0),
        )
        .with_issued_kits(&[Some(flanker)], std::slice::from_ref(&profile), None)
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
    let identities: Vec<_> = seats.iter().map(|&(_, role)| Some(BotIdentity { equipment, role })).collect();
    let mut bots = Bots::new(
        0x41C, survarium::v026g::maps::RuleMode::Batteries, 1,
        &Side::of_bytes(&sides), &vec![true; seats.len()], &roles, Arc::new(Tuning::default()), Trace::none(0),
    )
    .with_issued_kits(&identities, &profiles, None)
    .expect("a bot can use both issued kits");
    let factions = teams.factions();
    for team in 0..2 {
        let mut same: Vec<(Vec<&str>, String)> = Vec::new();
        for (place, &(side, role)) in seats.iter().enumerate().filter(|(_, seat)| usize::from(seat.0) == team) {
            let bot = bots.bots[place].as_ref().unwrap();
            let who = format!("  skill: {:?}\n", bot.skill);
            assert_eq!((bot.side, bot.role), (Side::of_byte(side), Some(role)), "the arming keeps who the bot is");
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
