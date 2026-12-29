//! A team's skill by the score in a match: the commanders' passes look at the score, and a bot takes what they gave at its next
//! life. How much a lead calls for is tested where the table is (`tuning/score.rs`), the steps where the rule is (`score_skill.rs`).

use survarium::v026g::loadouts::BotTier;

use super::*;
use crate::v026g::bots::objective::{LoneMode, Mode, TeamMode};
use crate::v026g::bots::tuning::CrewTunings;

/// Four places of a match of `mode`, two a team or each alone, the server's bots where `driven`, in play after one poll.
fn in_play(mode: Mode, driven: [bool; 4], tuning: Tuning) -> Bots {
    in_play_traced(mode, driven, tuning, Trace::none(0))
}

fn in_play_traced(mode: Mode, driven: [bool; 4], tuning: Tuning, trace: Trace) -> Bots {
    let (sides, world) = match mode {
        Mode::Teams(_) => ([Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND], soak_world()),
        Mode::Lone(_) => ([0, 1, 2, 3].map(Side::Lone), lone_field()),
    };
    let tunings = CrewTunings::new(Arc::new(tuning));
    let mut bots = Bots::new_with(0x5C0E, mode, 0, &sides, &driven, &[None; 4], tunings, trace);
    bots.map_ready(world);
    for place in 0..4 {
        bots.entered(place, true, 0);
        bots.fixed(place, body(place, 1_000, 100, true), Some(1.0));
    }
    bots.poll(Clock { clock: 1_100, time_left_s: 890.0, total_s: 900.0, match_runs: true });
    bots
}

/// A world's word on the body of `place`, put in the match at `inserted`.
fn body(place: usize, time: u32, inserted: u32, alive: bool) -> Fix {
    let at = [(10.0, 30.0), (14.0, 30.0), (70.0, 30.0), (72.0, 34.0)][place];
    Fix {
        fall: None, controller: None, gates: None, jump: None, carried: None, time, alive, inserted,
        feet: alive.then_some(Vec3::new(at.0, 0.0, at.1)), yaw: 0.0, pitch: 0.0, keys: 0, speed: Some(0.0),
    }
}

/// The looks of these numbers, 30 s apart, at a score of `points` by team with seven and a half minutes left: what the commanders'
/// log said of it.
fn looked(bots: &mut Bots, looks: std::ops::RangeInclusive<u32>, points: [u32; 2]) -> Vec<String> {
    let mut notes = Vec::new();
    for look in looks {
        // Two polls a tick apart: team 1's pass is put off a tick where both are due at once.
        for clock in [look * 30_000, look * 30_000 + TICK_MS] {
            let clock = Clock { clock, time_left_s: 450.0, total_s: 900.0, match_runs: true };
            let world = bots.tactics.as_ref().map(|t| t.world.clone());
            let mut view = bots.tracker.view(&clock, &bots.sides.match_wide().kin, world.as_deref());
            if let Mode::Teams(_) = view.mode {
                view.standing.set_points(points);
            }
            bots.commanders(PlayNow::On, &view, |bots, slot| bots.commander(slot, &view, &mut notes));
        }
    }
    notes.into_iter().map(|note| note.text).filter(|text| text.contains("skill by the score")).collect()
}

/// The (aim, tactics) skill each place's bot plays its life at; none for a human.
fn skills(bots: &Bots) -> [Option<(f32, f32)>; 4] {
    [0, 1, 2, 3].map(|place| bots.bots[place].as_ref().map(|bot| (bot.skill, bot.tactics_skill.get())))
}

/// Every body dies and comes back.
fn new_lives(bots: &mut Bots) {
    for place in 0..4 {
        bots.fixed(place, body(place, 300_000, 100, false), Some(0.0));
        bots.fixed(place, body(place, 308_000, 308_000, true), Some(1.0));
    }
}

/// In every mode of two teams, with bots alone and with a human on either team: the side far behind plays its next lives 0.30 better,
/// tactics too; the side ahead aims 0.20 worse and keeps its tactics. The life under way keeps its skill. Each change is a line of
/// the log.
#[test]
fn the_side_behind_plays_better_and_the_side_ahead_aims_worse_from_the_next_life() {
    let points = |mode| match mode {
        TeamMode::Batteries | TeamMode::TimedBatteries => [1, 8],
        TeamMode::TeamDeathmatch => [15, 45],
        TeamMode::Research => [5, 85],
        TeamMode::ArtefactHunt => [0, 4],
    };
    for mode in TeamMode::ALL {
        for driven in [[true; 4], [false, true, false, true]] {
            let case = format!("{mode:?}, bots {driven:?}");
            let mut bots = in_play(Mode::Teams(mode), driven, Tuning::default());
            let start = Tuning::default().skill.of_tier(BotTier::default()).start;
            let at_start = driven.map(|bot| bot.then_some((start, start)));
            assert_eq!(skills(&bots), at_start, "{case}");
            let said = looked(&mut bots, 1..=4, points(mode));
            let of = |team: &str| said.iter().filter(|line| line.starts_with(team)).collect::<Vec<_>>();
            assert_eq!((of("team 0's").len(), of("team 1's").len(), said.len()), (3, 2, 5), "{case}: a line a step: {said:#?}");
            let first = of("team 0's")[0];
            let [ours, theirs] = points(mode);
            assert!(first.contains(&format!("+0.00 -> +0.10 ({ours} to {theirs}, ")) && first.contains(": 100 % of it)"), "{first}");
            assert_eq!(skills(&bots), at_start, "{case}: the life under way keeps its skill");
            new_lives(&mut bots);
            for (place, skill) in skills(&bots).into_iter().enumerate().filter_map(|(place, skill)| Some((place, skill?))) {
                let (aim, tactics) = if place < 2 { (start + 0.3, start + 0.3) } else { (start - 0.2, start) };
                assert!((skill.0 - aim).abs() < 1e-4 && (skill.1 - tactics).abs() < 1e-4, "{case}, place {place}: {skill:?}");
            }
        }
    }
}

/// A team with no bot has nobody to give it to: no word, no part. With both numbers at 0 nobody has any, and a new life plays at the
/// dial's skill. Every player alone: nobody is behind.
#[test]
fn nobody_gets_it_without_a_bot_a_number_or_a_team() {
    let parts = |bots: &Bots| bots.sides.crews().map(|crew| crew.by_score.part()).collect::<Vec<_>>();
    let batteries = Mode::Teams(TeamMode::Batteries);
    let mut humans_ahead = in_play(batteries, [true, true, false, false], Tuning::default());
    let said = looked(&mut humans_ahead, 1..=4, [1, 8]);
    assert!(said.len() == 3 && said.iter().all(|line| line.starts_with("team 0's")), "{said:#?}");
    assert_eq!(parts(&humans_ahead)[1], 0.0);

    let mut off = in_play(batteries, [true; 4], Tuning::bench());
    let at_start = skills(&off);
    assert_eq!((looked(&mut off, 1..=4, [1, 8]), parts(&off)), (Vec::new(), vec![0.0; 2]));
    new_lives(&mut off);
    assert_eq!(skills(&off), at_start, "the dial's, bit for bit");

    for mode in LoneMode::ALL {
        let mut alone = in_play(Mode::Lone(mode), [false, true, true, true], Tuning::default());
        assert_eq!((looked(&mut alone, 1..=4, [0, 0]), parts(&alone)), (Vec::new(), vec![0.0]), "{mode:?}");
    }
}

/// The trace has a line a team at every look, with the rule off too; and the line of a new play says what this life plays at beside
/// the dial's skill, which the score does not move.
#[test]
fn the_trace_tells_every_look_and_what_a_life_plays_at() {
    let dir = std::env::temp_dir().join(format!("srp-score-skill-{}", std::process::id()));
    let start = Tuning::default().skill.of_tier(BotTier::default()).start;
    for (tuning, offsets) in [(Tuning::default(), [0.3, -0.2]), (Tuning::bench(), [0.0, 0.0])] {
        let trace = Trace::open(&dir, 0x5C0E, 0, u64::MAX);
        let mut bots = in_play_traced(Mode::Teams(TeamMode::Batteries), [true; 4], tuning, trace);
        looked(&mut bots, 1..=4, [1, 8]);
        new_lives(&mut bots);
        looked(&mut bots, 11..=11, [1, 8]);
        // The file is whole once the match is gone.
        drop(bots);
        let text = std::fs::read_to_string(dir.join("bots_00005c0e.jsonl")).unwrap();
        let lines: Vec<serde_json::Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        for (team, offset) in offsets.into_iter().enumerate() {
            let of_team: Vec<&serde_json::Value> = lines.iter().filter(|line| line["team"] == team).collect();
            let near = |value: &serde_json::Value, wanted: f32| value.as_f64().is_some_and(|x| (x - f64::from(wanted)).abs() < 1e-4);
            let (aim, tactics) = (start + offset, start + offset.max(0.0));
            let looks: Vec<_> = of_team.iter().map(|line| &line["score_rule"]).filter(|look| !look.is_null()).collect();
            assert_eq!(looks.len(), 5, "team {team}, a line a look: {looks:?}");
            let (last, lead) = (looks[4], [-7.0, 7.0][team]);
            assert!(near(&last["lead"], lead) && near(&last["left_min"], 7.5) && near(&last["share"], 1.0), "team {team}: {last}");
            assert!(near(&last["offset"], offset), "team {team}: {last}");
            assert!(near(&last["skill"], aim) && near(&last["tactics_skill"], tactics), "team {team}: {last}");
            let plays: Vec<_> = of_team.iter().filter(|line| line["t"].as_u64() >= Some(330_000) && line["takes"].is_string()).collect();
            assert!(!plays.is_empty(), "team {team}: a new life takes a play");
            for play in plays {
                assert!(near(&play["skill"], start), "team {team}: {play}");
                assert!(near(&play["life_skill"], aim) && near(&play["life_tactics_skill"], tactics), "team {team}: {play}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
