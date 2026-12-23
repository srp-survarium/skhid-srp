//! The kits a match is played with where they are not the lobby's bots' own: drawn and dealt over the roster by the server's own
//! arming (`twist::draw`, `registry::Equipment`), after each bot's role and tier were read from the lobby's gear.

use super::seat::frags_of;
use super::*;
use crate::v026g::registry::Equipment;
use survarium::v026g::arms_race::{Ladder, Tier};
use survarium::v026g::dictionary::Dictionary;
use survarium::v026g::equipment_level::EquipmentLevel;
use survarium::v026g::faction_wars::Teams;
use survarium::v026g::loadouts::BotTier;
use survarium::v026g::maps::{self, GameMode, MatchMap, RuleMode, weather};
use survarium::v026g::match_msgs::static_info::MatchProfile;
use survarium::v026g::twist::{self, Armed, Played, Twist, Version};

/// The kits of a match.
pub(super) enum Kits {
    /// The lobby's: the three kits of each bot's role and tier.
    Lobbys,
    /// Faction Wars', by a meeting of two factions (`SRP_BENCH_FACTION_WARS`).
    Factions,
    /// A twist's of Free for All (`SRP_BENCH_TWIST`).
    Twist(Armed),
    /// Arms Race's: one kit for everyone, and the ladder whose guns it changes.
    Race(Ladder),
}

/// The words of `SRP_BENCH_TWIST`.
const TWISTS: [(&str, Twist); 4] =
    [("cowboy", Twist::Cowboy), ("pistols", Twist::Pistols), ("racket", Twist::Racket), ("roulette", Twist::Roulette)];

/// The twist `settings` ask for.
pub(super) fn twist_of(settings: &BenchSettings) -> Option<(&'static str, Twist)> {
    let word = settings.var("SRP_BENCH_TWIST").ok().filter(|word| !word.is_empty())?;
    let known = TWISTS.into_iter().find(|(name, _)| *name == word);
    Some(known.unwrap_or_else(|| panic!("SRP_BENCH_TWIST={word:?}: one of {:?}", TWISTS.map(|(name, _)| name))))
}

/// Deals the kits a match on `map` plays with, by the run's settings, over the roster's.
pub(super) fn deal(roster: &mut BenchRoster, run: &Run, map: &MapBench) -> Kits {
    let MapBench { level, mode, .. } = *map;
    deal_kits(roster, (level, mode), run.seed, twist_of(bench_settings()), bench_settings().is_on("SRP_BENCH_FACTION_WARS"))
}

/// The highest level a room of `tier`'s bots lets in: a room is of an equipment level, whose cap can be over the tier's own top.
fn room_cap(tier: BotTier) -> u8 {
    EquipmentLevel::from_grade(*tier.levels().end()).cap()
}

fn deal_kits(
    roster: &mut BenchRoster,
    (level, mode): (u8, RuleMode),
    seed: u32,
    twist: Option<(&'static str, Twist)>,
    factions: bool,
) -> Kits {
    let room_level = room_cap(roster.identities.iter().flatten().map(|bot| bot.equipment.tier).max().unwrap_or_default());
    // Every draw of the server's by the map and the seed: a pair of runs is dealt the same.
    let mut rng = Rng::new((u64::from(level) * 1000 + u64::from(seed)) ^ 0x7157);
    let mut below = |n: usize| rng.below(n.max(1));
    let row = |of: GameMode| {
        let row = maps::find(level, weather::DAY, of).unwrap_or_else(|| panic!("level {level}: the game data has no map of {of:?}"));
        MatchMap::of(row.id).unwrap_or_else(|| panic!("{}: no match is played on it", row.project))
    };
    let kits = match (mode.into(), twist) {
        (GameMode::FreeForAll, Some((name, twist))) => {
            let version = Version::Twist(twist);
            let played = twist::draw(row(GameMode::FreeForAll), room_level, &|each| each == version, &[], &mut below)
                .unwrap_or_else(|| panic!("level {level}: no {name} in a room of level {room_level}"));
            arm(roster, played, room_level, seed);
            eprintln!("  twist: {name}, room level {room_level}, {:?}", guns_of(&roster.profiles[0]));
            Kits::Twist(played.armed().expect("a twist is drawn armed"))
        }
        (GameMode::ArmsRace, None) => {
            let tier = Tier::of_room(room_level).unwrap_or_else(|| panic!("no Arms Race in a room of level {room_level} (SRP_BENCH_TIER)"));
            let played = Played::arms_race(row(GameMode::FreeForAll), tier).expect("the Arms Race map of a Free for All one");
            let ladder = arm(roster, played, room_level, seed).ladder().expect("an Arms Race's ladder");
            let names: Vec<&str> = ladder.guns().filter_map(|(_, rung)| Some(Dictionary::shared().item(rung.gun)?.name.as_str())).collect();
            eprintln!("  ladder: room level {room_level}, {names:?}");
            Kits::Race(ladder)
        }
        (_, Some((name, _))) => panic!("SRP_BENCH_TWIST={name}: a twist is of Free for All (mode 8), not of {mode}"),
        (_, None) if factions => {
            arm_factions(roster, level, seed);
            Kits::Factions
        }
        (_, None) => return Kits::Lobbys,
    };
    // What the roster says of the profiles, read again.
    roster.upgrades = roster.profiles.iter().map(Upgrades::of).collect();
    roster.grenades = roster.profiles.iter().map(frags_of).collect();
    kits
}

/// Arms every profile as the match server arms a match of `played` (`registry::Equipment`).
fn arm(roster: &mut BenchRoster, played: Played, room_level: u8, seed: u32) -> Equipment {
    let equipment = Equipment::draw(played, u16::from(room_level), seed, Tier::Full).expect("the server's equipment of the match");
    for profile in &mut roster.profiles {
        equipment.arm(played, profile);
    }
    equipment
}

/// A Faction Wars match (`SRP_BENCH_FACTION_WARS`): the roster's profiles armed by the server's own draw and arming
/// (`faction_wars::Teams`, as `registry::Equipment` draws and arms a match without a ballot), after each bot's role and tier
/// were read from the lobby's gear. The meeting goes by the map and the seed.
fn arm_factions(roster: &mut BenchRoster, level: u8, seed: u32) {
    let tier = roster.identities.iter().flatten().map(|bot| bot.equipment.tier).max().unwrap_or_default();
    let match_level = u16::from(*tier.levels().end());
    let teams = Teams::draw(match_level, u32::from(level) * 1000 + seed)
        .expect("SRP_BENCH_FACTION_WARS: the game data has no Faction Wars draw at the bots' level");
    for profile in &mut roster.profiles {
        teams.arm(profile);
    }
    let sides: Vec<String> = (0u8..)
        .zip(teams.factions())
        .filter_map(|(team, faction)| {
            let profile = roster.profiles.iter().find(|profile| profile.team == team)?;
            Some(format!("team {team} faction {faction} {:?}", guns_of(profile)))
        })
        .collect();
    // run-ab.sh takes a `factions` cell for one only with this line in its log.
    eprintln!("  faction wars: tier {tier}, match level {match_level}, {}", sides.join(", "));
}

/// The names of the weapons 1 a profile's kits hold.
fn guns_of(profile: &MatchProfile) -> Vec<&'static str> {
    let name = |kit: usize| {
        let (index, _) = profile.kits[kit].slots[7]?;
        let item = profile.items.get(usize::from(index))?;
        Dictionary::shared().item(item.dict_id).map(|item| item.name.as_str())
    };
    (0..profile.kits.len()).filter_map(name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use survarium::v026g::loadouts::{BotEquipment, RusherKits};
    use survarium::v026g::lobby::rooms::RoomSize;

    /// Eight lone players of `tier` with the lobby's kits.
    fn room(tier: BotTier) -> BenchRoster {
        let tunings = super::super::super::tuning::CrewTunings::new(Arc::new(Tuning::default()));
        let seats = Seat::of_room(RoomSize::InAll(8), &tunings);
        bench_roster(&seats, BotEquipment::of(tier, RusherKits::default()), &tunings)
    }

    /// The first map of `mode` the game data has.
    fn level_of(mode: RuleMode) -> u8 {
        (0..=u8::MAX).find(|&level| maps::find(level, weather::DAY, mode.into()).is_some()).unwrap_or_else(|| panic!("no map of mode {mode}"))
    }

    fn guns(roster: &BenchRoster) -> Vec<Vec<&'static str>> {
        roster.profiles.iter().map(guns_of).collect()
    }

    /// The room is of the bots' equipment level, not of their own top: the lowest tier's lets in level 6, from which Roulette and
    /// Pistols have a band.
    #[test]
    fn a_room_lets_in_its_equipment_levels_cap() {
        assert_eq!([BotTier::Low, BotTier::Six, BotTier::Mid, BotTier::High].map(room_cap), [6, 6, 10, 15]);
        assert!(survarium::v026g::roulette::Band::allowed(room_cap(BotTier::Low)).next().is_some());
        assert!(survarium::v026g::pistols::Band::allowed(room_cap(BotTier::Low)).next().is_some());
    }

    /// A twist and a ladder give the whole room the same guns, but for Racket, which gives its own for a player's sniper rifles and
    /// silenced guns alone; the same seed deals the same, and what the roster says of the profiles is of the kits dealt. Plain Free
    /// for All keeps the lobby's kits.
    #[test]
    #[ignore = "needs the live game data (SRP_GAME_DATA)"]
    fn each_twist_and_each_ladder_deals_its_guns_to_the_whole_room() {
        survarium::v026g::game_data::init().expect("SRP_GAME_DATA names the server's game data");
        let tier = BotTier::ALL.into_iter().max_by_key(|tier| *tier.levels().end()).expect("a tier");
        let (plain, race) = ((level_of(RuleMode::FreeForAll), RuleMode::FreeForAll), (level_of(RuleMode::ArmsRace), RuleMode::ArmsRace));
        let mut lobbys = room(tier);
        let before = guns(&lobbys);
        assert!(matches!(deal_kits(&mut lobbys, plain, 1, None, false), Kits::Lobbys));
        assert_eq!(guns(&lobbys), before);
        for (at, twist) in TWISTS.into_iter().map(|twist| (plain, Some(twist))).chain([(race, None)]) {
            for seed in 0..4 {
                let (mut one, mut again) = (room(tier), room(tier));
                match (deal_kits(&mut one, at, seed, twist, false), twist) {
                    (Kits::Twist(_), Some(_)) => {}
                    (Kits::Race(ladder), None) => {
                        let first = ladder.guns().next().map(|(_, rung)| rung.gun).expect("a rung");
                        assert_eq!(Dictionary::shared().item(first).map(|item| item.name.as_str()), guns(&one)[0].first().copied());
                    }
                    _ => panic!("{twist:?}: other kits"),
                }
                deal_kits(&mut again, at, seed, twist, false);
                let dealt = guns(&one);
                assert_eq!(dealt, guns(&again), "{twist:?} seed {seed}");
                assert!(dealt != before && !dealt[0].is_empty(), "{twist:?} seed {seed}: {dealt:?}");
                if let Some((_, Twist::Racket)) = twist {
                    let own = |(gun, own): (&&str, &&str)| gun == own || *gun == "ak_12";
                    assert!(dealt.iter().flatten().zip(before.iter().flatten()).all(own), "seed {seed}: {dealt:?}, from {before:?}");
                } else {
                    assert!(dealt.iter().all(|guns| *guns == dealt[0]), "{twist:?} seed {seed}: {dealt:?}");
                }
                assert_eq!(one.grenades.len(), one.profiles.len());
                for (profile, grenades) in one.profiles.iter().zip(&one.grenades) {
                    assert_eq!(format!("{:?}", frags_of(profile)), format!("{grenades:?}"));
                }
            }
        }
    }
}
