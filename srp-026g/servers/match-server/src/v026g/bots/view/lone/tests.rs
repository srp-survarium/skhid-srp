use super::*;

/// Catch the Artifact's rule in worlds of one recorded match (`rec026g_20261212-140051_3dc7de41`), as the game wrote it: before the
/// start, the artefact lying, carried, and lying where its carrier fell.
const CATCH_BEFORE: &str = "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000005100";
const CATCH_LYING: &str = "01007ae9ffffa1230000e30a0000f85c000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000006200";
const CATCH_CARRIED: &str = "0101090000000000000000ce0400000000000000000000000000000000000000000000000000001c0c0000000000000000000000000000000000000000000000000000000000000000000000000000000000005300";
const CATCH_DROPPED: &str = "0100004b0000c710000084c5ffff92b800000000000000000000ce040000000000000000000000000000000000000000000000000000863d0000000000000000000000000000000000000000000000000000000000000000000000000000000000006200";

/// Arms Race's rule in worlds of one recorded match (`rec026g_20261211-214506_697d8f82`): on the way up, one place with the battery,
/// and that place's win.
const RACE_CLIMB: &str = "0204000300000000000000000000000000000000001500";
const RACE_BATTERY: &str = "1110081e00000000000000000000000000000000001500";
const RACE_WON: &str = "1411081e00000000000000000000000000000000041500";

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len()).step_by(2).map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex")).collect()
}

/// What a recorded world's Catch the Artifact shows: the artefact, and each place's seconds held that has any.
fn caught(hex: &str) -> (ArtefactShown, Vec<(Place, u32)>) {
    let rule = LoneShown::rule_for_test();
    let read = catch_battery_rule::Rule::read_back(rule.limits(), &bytes(hex)).expect("the game's own bytes");
    match LoneShown::of_catch(&read.rule, rule) {
        Some(LoneShown::Catch { to_win_ms: 180_000, artefact, held_ms }) => {
            assert!(held_ms.iter().all(|ms| ms % 1000 == 0), "whole seconds, as shown: {held_ms:?}");
            (artefact, held_ms.iter().enumerate().filter(|&(_, &ms)| ms > 0).map(|(place, &ms)| (place, ms / 1000)).collect())
        }
        shown => panic!("{shown:?}"),
    }
}

/// The artefact as every map shows it in worlds the game wrote: none before the start, then where it lies and when it moves on, a
/// minute after it came to lie there; who has it; and the Tab list's seconds, rounded down.
#[test]
fn a_recorded_catch_shows_the_artefact_and_the_seconds_held() {
    let rule = LoneShown::rule_for_test();
    assert_eq!(caught(CATCH_BEFORE), (ArtefactShown::NotYet, vec![]));
    let at = Vec3::new(-5.766, 9.121, 2.787);
    assert_eq!(caught(CATCH_LYING), (ArtefactShown::Lying { at, returns_at: 83_800, rule }, vec![]));
    // Place 2 let it go after 1.23 s; place 9 has it for 3.1 s.
    assert_eq!(caught(CATCH_CARRIED), (ArtefactShown::Carried { by: 9 }, vec![(2, 1), (9, 3)]));
    let at = Vec3::new(19.2, 4.295, -14.972);
    assert_eq!(caught(CATCH_DROPPED), (ArtefactShown::Lying { at, returns_at: 107_250, rule }, vec![(2, 1), (9, 15)]));
}

/// The ladder as the Tab list shows it in worlds the game wrote, and the battery in the hands of the one who made every gun's kills;
/// the strike that won is his 31st (`arms_race_rule::LADDER_KILLS`).
#[test]
fn a_recorded_race_shows_the_ladder_and_who_has_the_battery() {
    for (hex, climbed, battery) in
        [(RACE_CLIMB, [2, 4, 0, 3], None), (RACE_BATTERY, [17, 16, 8, 30], Some(3)), (RACE_WON, [20, 17, 8, 31], Some(3))]
    {
        let read = survarium::v026g::arms_race::Rule::read_back(&bytes(hex)).expect("the game's own bytes");
        let shown = LoneShown::of_race(&read.rule);
        let LoneShown::Race { to_battery: 30, ref ladder_kills } = shown else { panic!("{shown:?}") };
        assert_eq!((&ladder_kills[..4], ladder_kills[4..].iter().any(|&kills| kills > 0)), (&climbed[..], false));
        assert_eq!((0..LadderPlace::all().count()).find(|&place| shown.battery_in_hands(place)), battery);
    }
}

/// In every recorded match of the two modes (`SRP_LONE_RECORDINGS`: `.srprec` files or folders of them, `:`-joined; `SRP_GAME_DATA`
/// the server's game data with their maps), what the bots are shown at each world against the rest of that world: a carrier is alive
/// and his seconds grow while he holds, a lying artefact returns within the minute, nobody's ladder kills fall or pass his kills,
/// and a battery in the hands is on the battery rung. Prints the counts, and with `SRP_LONE_BYTES` each new picture's rule bytes
/// (the unit tests' worlds were taken from them).
#[test]
#[ignore = "needs SRP_LONE_RECORDINGS (recorded matches of modes 19 and 20) and SRP_GAME_DATA; run alone"]
fn the_recorded_worlds_agree_with_what_is_shown() {
    use crate::v026g::{record, sur_convert};
    use std::collections::BTreeMap;
    use srp_validate::arms_race_rule::PLACES as LADDER_PLACES;
    use survarium::v026g::maps::{MapId, MatchMap, RuleMode};
    use survarium::v026g::match_msgs::snapshot::{self, event};
    survarium::v026g::game_data::init().expect("SRP_GAME_DATA");
    let listed = std::env::var("SRP_LONE_RECORDINGS").expect("SRP_LONE_RECORDINGS");
    let print = std::env::var_os("SRP_LONE_BYTES").is_some();
    let mut paths: Vec<std::path::PathBuf> = Vec::new();
    for entry in listed.split(':').filter(|e| !e.is_empty()).map(std::path::PathBuf::from) {
        if entry.is_dir() {
            paths.extend(std::fs::read_dir(&entry).unwrap().filter_map(|f| f.ok().map(|f| f.path())).filter(|p| p.extension().is_some_and(|e| e == "srprec")));
        } else {
            paths.push(entry);
        }
    }
    paths.sort();
    let mut counts: BTreeMap<&'static str, u32> = BTreeMap::new();
    for path in &paths {
        let notes = record::read_notes(path).expect("notes");
        let told = || {
            notes.iter().filter(|n| n.kind == record::NOTE).filter_map(|n| serde_json::from_slice::<serde_json::Value>(&n.bytes).ok())
        };
        let revisions: std::collections::BTreeSet<u16> = told()
            .filter(|v| v["note"] == "revision")
            .filter_map(|v| u16::try_from(v["revision"].as_u64()?).ok())
            .collect();
        let layouts: Vec<Option<u16>> = revisions.into_iter().map(Some).chain(std::iter::once(None)).collect();
        let tables = sur_convert::tables_of_file(path, &notes).expect("tables");
        let Some(map) = told().find_map(|v| v["map_id"].as_u64()).and_then(|id| MatchMap::of(MapId::new(id as u16))) else {
            *counts.entry("matches on a map this game data has not").or_default() += 1;
            continue;
        };
        let map = map.map();
        let mode = map.mode.rules();
        assert!(matches!(mode, RuleMode::CatchTheBattery | RuleMode::ArmsRace), "{} is of mode {mode:?}", path.display());
        *counts.entry(if mode == RuleMode::ArmsRace { "Arms Race matches" } else { "Catch the Artifact matches" }).or_default() += 1;
        let mut last: Option<(u32, LoneShown)> = None;
        for (&time, bodies) in &tables.worlds {
            // The roster grows as players join: a world reads at its own size alone, the one at which its rule is whole.
            let read = (1..=LADDER_PLACES).rev().find_map(|places| {
                bodies.iter().find_map(|body| {
                    let decoded = snapshot::decode(time, body, places, mode, 0)?;
                    let rules = decoded.rules.filter(|rules| rules.catch_the_battery.is_some() || rules.arms_race.is_some())?;
                    Some((body, rules, decoded.statistics))
                })
            });
            let Some((body, rules, statistics)) = read else {
                *counts.entry("worlds not read").or_default() += 1;
                continue;
            };
            let shown = LoneShown::of(&rules, map.catch_battery).expect("a world of the mode shows its rule");
            *counts.entry("worlds").or_default() += 1;
            let hands = hands(body, time, &layouts);
            match &shown {
                LoneShown::Kills { .. } => panic!("a rule of its own shows as Free for All"),
                LoneShown::Catch { artefact, held_ms, .. } => {
                    match *artefact {
                        ArtefactShown::NotYet => *counts.entry("artefact not yet").or_default() += 1,
                        ArtefactShown::Lying { returns_at, .. } => {
                            assert!((time..=time + 60_000).contains(&returns_at), "at {time} ms it returns at {returns_at}");
                            *counts.entry("artefact lying").or_default() += 1;
                        }
                        ArtefactShown::Carried { by } => {
                            *counts.entry("artefact carried").or_default() += 1;
                            *counts.entry(if hands.get(&by).is_some_and(|h| h.alive) { "its carrier alive" } else { "its carrier not alive" }).or_default() += 1;
                            if let Some((before, LoneShown::Catch { artefact: ArtefactShown::Carried { by: was }, held_ms: held_before, .. })) = &last
                                && *was == by
                            {
                                // The whole seconds of the time between, give or take the second each end rounds away.
                                let grew = f64::from(held_ms[by] - held_before[by]) / 1000.0;
                                let passed = f64::from(time - before) / 1000.0;
                                let held_on = (grew - passed).abs() <= 1.0;
                                *counts.entry(if held_on { "carried on, seconds as passed" } else { "carried on, let go between" }).or_default() += 1;
                            }
                        }
                    }
                }
                LoneShown::Race { ladder_kills, .. } => {
                    if let Some((_, LoneShown::Race { ladder_kills: before, .. })) = &last {
                        assert!(ladder_kills.iter().zip(before).all(|(now, was)| now >= was), "{time} ms: {before:?} then {ladder_kills:?}");
                    }
                    if let Some(statistics) = &statistics {
                        for (place, player) in statistics.players.iter().enumerate() {
                            let kills: u32 = player.events[event::KILL].iter().map(|&n| u32::from(n)).sum();
                            assert!(u32::from(ladder_kills[place]) <= kills, "{time} ms: place {place} has {} of {kills} kills", ladder_kills[place]);
                        }
                    }
                    for (&place, hands) in &hands {
                        match (shown.battery_in_hands(place), hands.battery) {
                            (true, true) => *counts.entry("on the battery rung, battery in hands").or_default() += 1,
                            (true, false) if hands.alive => *counts.entry("on the battery rung alive, hands without it").or_default() += 1,
                            (false, true) => panic!("{time} ms: place {place} has a battery below its rung"),
                            _ => {}
                        }
                    }
                }
            }
            let news = |(_, was): &(u32, LoneShown)| match (was, &shown) {
                (LoneShown::Catch { artefact: was, .. }, LoneShown::Catch { artefact, .. }) => was != artefact,
                _ => *was != shown,
            };
            if print && last.as_ref().is_none_or(news) {
                eprintln!("{mode:?} {time} {}", hex(&rules));
            }
            last = Some((time, shown));
        }
    }
    eprintln!("{} recordings: {counts:#?}", paths.len());
    assert!(counts.get("worlds").is_some_and(|&n| n > 0));
}

/// The hands of a world's bodies, by place.
struct Hands {
    alive: bool,
    battery: bool,
}

/// [`Hands`] of a world's `body`, read as one of the revisions it was played on.
fn hands(body: &[u8], time: u32, layouts: &[Option<u16>]) -> std::collections::BTreeMap<Place, Hands> {
    use survarium::v026g::match_msgs::{motion::Motion, players};
    let blocks = players::walk(body).map(|(blocks, _)| blocks).unwrap_or_default();
    blocks
        .into_iter()
        .filter_map(|block| {
            let hands = layouts.iter().find_map(|&revision| {
                let state = match revision {
                    Some(revision) => players::state_at_revision(block.state, revision)?,
                    None => std::borrow::Cow::Borrowed(block.state),
                };
                let (items, motion) = Motion::find(&state, time)?;
                let read = srp_validate::world::PlayerState::read(&state[..], items, None).ok()?;
                Some(Hands { alive: motion.alive, battery: read.inventory().carried().is_some() })
            })?;
            Some((usize::from(block.place), hands))
        })
        .collect()
}

/// The lone rule's bytes of a world, as the game writes them.
fn hex(rules: &Rules) -> String {
    let mut out = Vec::new();
    if let Some(rule) = &rules.catch_the_battery {
        rule.fields(&mut |field| match field.value {
            catch_battery_rule::Value::U8(v) => out.push(v),
            catch_battery_rule::Value::U16(v) => out.extend(v.to_le_bytes()),
            catch_battery_rule::Value::U32(v) => out.extend(v.to_le_bytes()),
        });
    }
    if let Some(rule) = &rules.arms_race {
        rule.fields(&mut |field| match field.value {
            srp_validate::arms_race_rule::Value::U8(v) => out.push(v),
            srp_validate::arms_race_rule::Value::U16(v) => out.extend(v.to_le_bytes()),
        });
    }
    let size = out.len() as u16;
    out.extend(size.to_le_bytes());
    out.iter().map(|byte| format!("{byte:02x}")).collect()
}
