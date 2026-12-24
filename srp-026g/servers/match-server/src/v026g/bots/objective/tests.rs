//! The unit tests of the mode seam (`objective.rs`, `objective/rules.rs`).

use srp_validate::arms_race_rule;
use survarium::v026g::maps::{GameMode, MapMode, RuleMode};

use super::rules::{ModeError, Respawn, Unsupported};
use super::*;
use crate::v026g::bots::know::Theft;
use crate::v026g::bots::plays::tests::Scenario;
use crate::v026g::bots::side::{MatchShape, TEAMS};
use crate::v026g::bots::view::{HuntArtefact, HuntShown, NextRound, RestartShown, RestartStep, RoundClock, RoundShown};

/// Fully behind at 5 tickets, and nothing said of rounds.
const TICKETS_5: GapFull = GapFull { tickets: Some(5.0), rounds: None };

#[test]
fn the_modes_the_bots_play_parse() {
    for rules in [
        RuleMode::Batteries,
        RuleMode::TimedBatteries,
        RuleMode::TeamDeathmatch,
        RuleMode::Research,
        RuleMode::ArtefactHunt,
        RuleMode::FreeForAll,
        RuleMode::CatchTheBattery,
        RuleMode::ArmsRace,
        RuleMode::Mission,
    ] {
        assert_eq!(Mode::parse(rules.number()).map(Mode::id), Ok(rules.number()));
        assert_eq!(Mode::of_rules(rules).map(Mode::rules), Ok(rules));
        // The game knows two teams at the most; a mission's sides are more.
        let shape = if rules == RuleMode::Mission { MatchShape::Parties } else { rules.sides().into() };
        assert_eq!(Mode::of_rules(rules).map(Mode::shape), Ok(shape), "{rules:?}");
    }
    assert_eq!(Mode::parse(0), Err(Unsupported(0)));
    assert_eq!(Mode::parse(6), Err(Unsupported(6)));
    // `ALL` is every mode the parse gives.
    let parsed: Vec<u8> = (0..=u8::MAX).filter_map(|id| Mode::parse(id).ok()).map(Mode::id).collect();
    let mut all = Mode::ALL.map(Mode::id);
    all.sort_unstable();
    assert_eq!(parsed, all);
}

/// The bot mode of a match of every mode a map can be (`game/driven.rs`, and the registry's refusal of the
/// server's bots in a mode without one). Blackout and Faction Wars play as batteries.
#[test]
fn every_mode_gets_its_bot_mode_or_none() {
    use GameMode as G;
    let table = [
        (G::Batteries, Some(Mode::Teams(TeamMode::Batteries))),
        (G::TimedBatteries, Some(Mode::Teams(TeamMode::TimedBatteries))),
        (G::TeamDeathmatch, Some(Mode::Teams(TeamMode::TeamDeathmatch))),
        (G::Research, Some(Mode::Teams(TeamMode::Research))),
        (G::FreeForAll, Some(Mode::Lone(LoneMode::FreeForAll))),
        (G::FreezeTag, None),
        (G::Blackout, Some(Mode::Teams(TeamMode::Batteries))),
        (G::FactionWars, Some(Mode::Teams(TeamMode::Batteries))),
        (G::ArtefactHunt, Some(Mode::Teams(TeamMode::ArtefactHunt))),
        (G::CatchTheBattery, Some(Mode::Lone(LoneMode::CatchTheBattery))),
        (G::ArmsRace, Some(Mode::Lone(LoneMode::ArmsRace))),
        (G::Mission, Some(Mode::Mission)),
    ];
    assert_eq!(table.map(|(game, _)| game), GameMode::ALL);
    for (game, mode) in table {
        assert_eq!(Mode::of_rules(game.rules()).ok(), mode, "{game:?}");
        assert_eq!(Mode::of_game(game).ok(), mode, "{game:?}");
    }
}

/// Every playable map of a mode the bots play gives its rules with its own numbers; every other mode is refused
/// by name. Every offered Player vs Bots map gives its rules, in the four modes the test data has them of (it has no
/// Research pack, so it offers no Research map: a Research map's rules:
/// [`a_research_map_gives_its_rules_numbers`]; every offered map on a release's data: the lobby's
/// `every_offered_map_is_on_the_game_data`).
#[test]
fn every_playable_map_gives_its_rules_or_a_named_refusal() {
    use survarium::v026g::maps;
    let (mut seen, mut blackout, mut wars) = (std::collections::BTreeSet::new(), 0, 0);
    for map in maps::playable() {
        let id = map.id;
        match ModeRules::of(map) {
            Ok(rules) => {
                assert_eq!(rules.mode().rules(), map.mode.rules(), "{id:?}");
                assert_eq!(rules.respawn_ms(), Some(map.respawn_time * 1000), "{id:?}");
                match rules {
                    ModeRules::Teams { mode, score, items, .. } => {
                        assert_eq!(rules.shape(), Some(mode.shape()), "{id:?}");
                        match score {
                            Score::Items { to_win } => assert_eq!(to_win, map.victory_items_count, "{id:?}"),
                            Score::Tickets { full } => assert_eq!(full, map.tickets_count, "{id:?}"),
                            Score::Points { goal, rates } => {
                                let rule = map.research.expect("a Research map has its rule's numbers");
                                assert_eq!((goal, rates), (rule.target, rule.points_rate), "{id:?}");
                            }
                            Score::Rounds { to_win } => {
                                let rule = map.artefact_hunt.expect("an Artifact Hunt map has its rule's numbers");
                                assert_eq!(to_win, rule.goal(), "{id:?}");
                            }
                        }
                        if let Some(Spawns::Clock { every_ms, stations, .. }) = items {
                            assert_eq!((every_ms, stations), (map.vi_spawn_time * 1000, map.spawn_points_count), "{id:?}");
                        }
                    }
                    ModeRules::Mission => panic!("{id:?} is offered to nobody"),
                    ModeRules::Lone { mode, goal, .. } => assert_eq!(LoneGoal::of(mode, map), Some(goal), "{id:?}"),
                }
                if map.mode == GameMode::Blackout {
                    blackout += 1;
                }
                if map.mode == GameMode::FactionWars {
                    assert_eq!(rules.mode(), Mode::Teams(TeamMode::Batteries));
                    wars += 1;
                }
                seen.insert(rules.mode().id());
            }
            Err(ModeError::NotPlayed(mode)) => {
                assert_eq!(mode, map.mode, "{id:?}");
                assert!(Mode::of_rules(mode.rules()).is_err(), "{id:?}");
            }
            Err(error @ ModeError::NoRule(_)) => panic!("{id:?}: {error}"),
        }
    }
    // What the tests' data has maps of: Batteries (Blackout and Faction Wars too), Timed Batteries, Team Deathmatch
    // and the free-for-all. The bots' other modes have maps on a release's data alone.
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [2, 3, 4, 8]);
    assert!(blackout > 0);
    assert_eq!(wars, blackout);
    let mut offered = std::collections::BTreeSet::new();
    for &id in session::v026g::pvb::MAPS.iter() {
        let map = maps::map_mode(id).expect("an offered map is in the data");
        let rules = ModeRules::of(map).unwrap_or_else(|error| panic!("{id:?}: {error}"));
        offered.insert(rules.mode().id());
    }
    assert_eq!(offered.into_iter().collect::<Vec<_>>(), [2, 3, 4, 8]);
}

/// The `has_homes` split changes no answer: at every one of its 24 old sites, for every mode the bots played then
/// and both respawn states, the new question gives what the old expression gave (`has_homes` was "not Team
/// Deathmatch"). Research's answers: [`research_scores_by_points_with_no_items`].
#[test]
fn each_split_question_answers_what_has_homes_did() {
    for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TimedBatteries), Mode::Teams(TeamMode::TeamDeathmatch)] {
        let objective = mode.objective();
        let has_homes = mode != Mode::Teams(TeamMode::TeamDeathmatch);
        let mut s = Scenario::field(mode);
        for team in [0u8, 1] {
            for can in [[true, true], [true, false], [false, true], [false, false]] {
                s.view.standing.set_can_respawn(can);
                let can_respawn = can[usize::from(team & 1)];
                let case = format!("{mode:?} team {team} can_respawn {can:?}");
                // The plays' and the think's battery gates, home_spots, is_actor, enemy_actors and the push
                // opening (commander 1291): `has_homes()`.
                assert_eq!(objective.has_items(), has_homes, "{case}");
                // The breach's points (commander 64): `has_homes()`.
                assert_eq!(objective.score() == Some(ScoreKind::Items), has_homes, "{case}");
                // The Team Deathmatch holds (plays/mod.rs 1352, 1943) and the stale strike point (trade.rs):
                // `!has_homes()`.
                assert_eq!(objective.score() == Some(ScoreKind::Tickets), !has_homes, "{case}");
                // The retreat's and the reflex's `has_homes() || can_respawn[team]`.
                assert_eq!(objective.may_respawn(&s.view, Side::of_byte(team)), has_homes || can_respawn, "{case}");
                // The strike's `!has_homes() && can_respawn[team]` (commander 1331).
                assert_eq!(
                    objective.score() == Some(ScoreKind::Tickets) && objective.may_respawn(&s.view, Side::of_byte(team)),
                    !has_homes && can_respawn,
                    "{case}"
                );
            }
        }
    }
}

/// [F1] The questions `is_actor` was split into each answer what it did, for every mode and body: the battery modes'
/// carrier, nobody in Team Deathmatch. `is_actor` was `has_items() && carrying.is_some()`; the call sites, by question:
/// `carries` (Ambush, Escort's own, GuardLead, Intercept, LateDenial, Raid, Collect's takes, a take's coverers),
/// `keeps_way` (the reflex's cover, legs and match-up, the trap reaction's calm), `shaky_slot` (the commander's
/// slots), `busy_with_objective` (the threat jobs, the push's and the strike's pre-emption), `escorted` (whom Escort
/// covers).
#[test]
fn each_body_question_answers_what_is_actor_did() {
    for mode in TeamMode::ALL.map(Mode::Teams) {
        let objective = mode.objective();
        let has_items = objective.has_items();
        for carrying in [None, Some(0), Some(3)] {
            let mut s = Scenario::field(mode);
            s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carried = carrying.into();
            let body = &s.view.places[0];
            let was_actor = has_items && carrying.is_some();
            let case = format!("{mode:?} carrying {carrying:?}");
            assert_eq!(objective.carries(body), was_actor, "{case}");
            assert_eq!(objective.keeps_way(body), was_actor, "{case}");
            assert_eq!(objective.shaky_slot(body), was_actor, "{case}");
            assert_eq!(objective.busy_with_objective(&s.view, body, None::<&crate::v026g::bots::plays::Running>).is_some(), was_actor, "{case}");
            assert_eq!(objective.escorted(body), was_actor, "{case}");
        }
    }
}

/// The artefact's carrier is the one who carries, though his hands are free and his gun is in them: he is escorted and sent on no job,
/// his walk is the objective's and he keeps his way.
#[test]
fn an_armed_carrier_is_a_carrier() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
    s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carried = Carried::Artefact;
    let (objective, body) = (s.view.objective(), &s.view.places[0]);
    assert!(!body.carried.hands_full());
    assert!(objective.carries(body) && objective.escorted(body) && objective.keeps_way(body) && objective.shaky_slot(body));
    assert!(objective.walk_is_objective(body) && !objective.free_for_a_job(body));
    assert!(!objective.wins_by_strike(body));
    let busy = objective.busy_with_objective(&s.view, body, None::<&crate::v026g::bots::plays::Running>);
    assert_eq!(busy, Some(ObjectiveBusy::Carrying));
}

/// Full hands are free for no job in any mode; the walk of a body is the objective's where what it has in its hands is the
/// mode's: a battery to bring home, or Arms Race's to strike with.
#[test]
fn full_hands_are_free_for_no_job_and_walk_for_the_objective_where_the_mode_has_a_battery() {
    for mode in Mode::ALL {
        let mut s = Scenario::field(mode);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        let (objective, free) = (mode.objective(), &s.view.places[0]);
        let full = PlaceView { carried: Carried::Battery(0), ..free.clone() };
        assert!(objective.free_for_a_job(free) && !objective.free_for_a_job(&full), "{mode:?}");
        let has_one = matches!(
            mode,
            Mode::Teams(TeamMode::Batteries | TeamMode::TimedBatteries) | Mode::Lone(LoneMode::ArmsRace)
        );
        assert!(!objective.walk_is_objective(free), "{mode:?}");
        assert_eq!(objective.walk_is_objective(&full), has_one, "{mode:?}");
    }
}

/// Every play that has numbers by mode reads each mode's own: the weights apart, the hold times Team Deathmatch's own
/// (and Research's and Artifact Hunt's), the batteries' in both battery modes.
#[test]
fn every_play_table_has_every_modes_keys() {
    use crate::v026g::bots::plays::{PlayKind, crossfire, cut, flank, hold_exit, numbers};
    let having = |start: &str| -> Vec<PlayKind> {
        PlayKind::ALL.into_iter().filter(|&kind| numbers(kind).iter().any(|number| number.name().starts_with(start))).collect()
    };
    let weights = [flank::WEIGHT, crossfire::WEIGHT, hold_exit::WEIGHT, cut::WEIGHT];
    let holds = [crossfire::HOLD_S, hold_exit::HOLD_S, cut::HOLD_S];
    assert_eq!(having("weight_"), weights.map(|weight| weight.tdm.kind()));
    assert_eq!(having("hold_tdm_"), holds.map(|hold| hold.tdm.0.kind()));
    assert_eq!(having("hold_batteries_"), having("hold_tdm_"));
    for mode in TeamMode::ALL {
        let (weight, hold) = match mode {
            TeamMode::TeamDeathmatch => ("weight_tdm", ("hold_tdm_min_s", "hold_tdm_max_s")),
            TeamMode::Batteries => ("weight_batteries", ("hold_batteries_min_s", "hold_batteries_max_s")),
            TeamMode::TimedBatteries => ("weight_timed", ("hold_batteries_min_s", "hold_batteries_max_s")),
            TeamMode::Research => ("weight_research", ("hold_tdm_min_s", "hold_tdm_max_s")),
            TeamMode::ArtefactHunt => ("weight_hunt", ("hold_tdm_min_s", "hold_tdm_max_s")),
        };
        for each in weights {
            assert_eq!((mode.by_mode(each).name(), mode.by_mode(each).kind()), (weight, each.tdm.kind()));
        }
        for each in holds {
            let (min, max) = mode.by_mode(each);
            assert_eq!(((min.name(), max.name()), min.kind(), max.kind()), (hold, each.tdm.0.kind(), each.tdm.0.kind()));
        }
    }
}

/// The objective's questions read the mode's [`rules::TeamShape`]; their answers are what the old match on the modes gave,
/// for every mode it had and every question.
#[test]
fn the_shape_answers_as_the_match_on_the_modes_did() {
    let full = crate::v026g::bots::signals::BEHIND_FULL;
    for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TimedBatteries), Mode::Teams(TeamMode::TeamDeathmatch)] {
        let (tdm, timed) = (mode == Mode::Teams(TeamMode::TeamDeathmatch), mode == Mode::Teams(TeamMode::TimedBatteries));
        let objective = mode.objective();
        assert_eq!(objective.has_items(), !tdm, "{mode:?}");
        assert_eq!(objective.score() == Some(ScoreKind::Tickets), tdm, "{mode:?}");
        assert_eq!(objective.refills_on_a_clock(), timed, "{mode:?}");
        let mut s = Scenario::field(mode);
        s.view.standing.set_points([30, 10]);
        s.view.battery_clock = Some(clock_at_12s());
        assert_eq!(objective.tickets(&s.view, Side::SECOND), tdm.then_some(10), "{mode:?}");
        assert_eq!(objective.score_gap(&s.view, Side::FIRST), Some(if tdm { 2.0 } else { 20.0 }), "{mode:?}");
        let at_five = objective.score_gap_full_at(&s.view, Side::SECOND, TICKETS_5);
        assert_eq!(at_five, Some(if tdm { -20.0 * full / 5.0 } else { -20.0 }), "{mode:?}");
        let clock = if timed { ObjectiveClock::Next { at_ms: 12_000, give_ms: 1_000 } } else { ObjectiveClock::Never };
        assert_eq!(objective.clock(&s.view), clock, "{mode:?}");
        for can in [true, false] {
            s.view.standing.set_can_respawn([can, can]);
            assert_eq!(objective.last_stand(&s.view, Side::FIRST), tdm && !can, "{mode:?}");
            assert_eq!(objective.enemy_back_at(&s.view, Side::SECOND, 5_000, 8_000), can.then_some(13_000), "{mode:?}");
            // The old `has_homes() || can_respawn[team]` of the retreat and the reflex.
            assert_eq!(objective.may_respawn(&s.view, Side::FIRST), !tdm || can, "{mode:?}");
        }
    }
}

/// In Team Deathmatch the side that trails far enough begins a strike at men, sooner in the last minutes, and a side whose dead stay
/// dead has none. Nor has a mode whose objective is there all the time, however far a side trails.
#[test]
fn a_side_that_trails_in_team_deathmatch_begins_a_strike() {
    let rule = TdmStrikeTuning::default();
    let (early, late) = (rule.late_left_s, rule.late_left_s - 1.0);
    let asked = |mode: Mode, points, can_respawn, time_left_s| {
        let mut s = Scenario::field(mode);
        s.view.standing.set_points(points);
        s.view.standing.set_can_respawn([can_respawn, true]);
        mode.objective().strike_now(&s.view, Side::FIRST, time_left_s, &rule)
    };
    let deathmatch = Mode::Teams(TeamMode::TeamDeathmatch);
    for (points, time_left_s, want) in [
        ([10, 10], late, StrikeNow::GoesOn),
        ([13, 10], late, StrikeNow::GoesOn),
        ([10, 12], early, StrikeNow::GoesOn),
        ([10, 12], late, StrikeNow::MayBegin),
        ([10, 13], early, StrikeNow::MayBegin),
    ] {
        assert_eq!(asked(deathmatch, points, true, time_left_s), want, "{points:?}, {time_left_s} s left");
    }
    assert_eq!(asked(deathmatch, [0, 13], false, early), StrikeNow::No);
    for mode in [TeamMode::Batteries, TeamMode::TimedBatteries, TeamMode::Research, TeamMode::ArtefactHunt] {
        assert_eq!(asked(Mode::Teams(mode), [10, 90], true, late), StrikeNow::No, "{mode:?}");
        assert!(!Mode::Teams(mode).objective().has_strikes(), "{mode:?}");
    }
}

/// Research by its [`rules::TeamShape`]: no items (so no homes, no carrier, no clock), points from the units owned, a tenth of
/// the gap each, and the dead always come back.
#[test]
fn research_scores_by_points_with_no_items() {
    let objective = Mode::Teams(TeamMode::Research).objective();
    assert!(!objective.has_items());
    assert_eq!(objective.score(), Some(ScoreKind::Points));
    assert!(!objective.refills_on_a_clock());
    let mut s = Scenario::field(Mode::Teams(TeamMode::Research));
    assert!(objective.home_spots(&s.tactics.world.map).is_empty());
    s.view.standing.set_points([30, 70]);
    s.view.battery_clock = Some(clock_at_12s());
    assert_eq!(objective.tickets(&s.view, Side::FIRST), None);
    assert_eq!(objective.score_gap(&s.view, Side::FIRST), Some(-4.0));
    assert_eq!(objective.score_gap_full_at(&s.view, Side::SECOND, TICKETS_5), Some(4.0));
    assert_eq!(objective.clock(&s.view), ObjectiveClock::Never);
    for can in [[true, true], [false, false]] {
        s.view.standing.set_can_respawn(can);
        assert!(objective.may_respawn(&s.view, Side::FIRST));
        assert!(!objective.last_stand(&s.view, Side::FIRST));
    }
}

/// Artifact Hunt's answers by where the match stands: its dead come back, with the wave while a round is played on its regular clock and
/// with everyone when the next begins; in sudden death who falls is out, on both sides alike, so that neither is held back as the last of
/// a side that cannot come back against one that can. The countdown to sudden death, in which each side opens it, answers as sudden death.
#[test]
fn a_hunts_dead_come_back_but_in_sudden_death() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
    let objective = s.view.objective();
    assert_eq!((objective.score(), objective.has_items(), objective.refills_on_a_clock()), (Some(ScoreKind::Rounds), false, false));
    assert_eq!((objective.clock(&s.view), objective.prize_is_held()), (ObjectiveClock::Never, false));
    assert_eq!(objective.dial_reads(), Some(DialReads::Duels(Sides::Teams)));
    assert!(objective.home_spots(&s.tactics.world.map).is_empty());
    let played = |clock| RoundShown::Play { clock, of: HuntArtefact::Awaited };
    let restart = |step| RoundShown::Restart(RestartShown { step, until: 303_000 });
    let regular = played(RoundClock::Regular { next_wave: 310_000, every_ms: 20_000 });
    // (the round, the dead come back and nobody is out, an enemy's death at 295 s is back at)
    for (round, comes_back, back_at) in [
        (RoundShown::NotBegun, true, None),
        (regular, true, Some(310_000)),
        (restart(RestartStep::Decided), true, None),
        (restart(RestartStep::Fade), true, None),
        (restart(RestartStep::Countdown { next: NextRound::Regular }), true, None),
        (restart(RestartStep::Countdown { next: NextRound::SuddenDeath { left_ms: 180_000 } }), false, None),
        (played(RoundClock::SuddenDeath { until: 400_000 }), false, None),
        (RoundShown::Over, true, None),
    ] {
        s.view.hunt.as_mut().expect("the hunt's field has its picture").round = round;
        // The world's flag is "not in sudden death", whichever way: it is not asked.
        for flag in [true, false] {
            s.view.standing.set_can_respawn([flag; 2]);
            for (side, enemy) in [(Side::FIRST, Side::SECOND), (Side::SECOND, Side::FIRST)] {
                let case = format!("{round:?}, {side:?}, the world's flag {flag}");
                assert_eq!(objective.may_respawn(&s.view, side), comes_back, "{case}");
                assert_eq!(objective.last_stand(&s.view, side), !comes_back, "{case}");
                assert_eq!(objective.enemy_back_at(&s.view, enemy, 295_000, 20_000), back_at, "{case}");
            }
        }
    }
}

/// Three tenths of the rounds that win behind is fully behind: one round of five two thirds of it.
#[test]
fn a_round_behind_is_two_thirds_of_fully_behind() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::ArtefactHunt));
    s.view.standing.set_points([1, 2]);
    let objective = s.view.objective();
    let full = crate::v026g::bots::tuning::Tuning::default().gap_full(s.view.mode.into());
    let gap = |side| objective.score_gap_full_at(&s.view, side, full).expect("a gap") / crate::v026g::bots::signals::BEHIND_FULL;
    let (behind, ahead) = (gap(Side::FIRST), gap(Side::SECOND));
    assert!((behind + 2.0 / 3.0).abs() < 1e-4 && (ahead - 2.0 / 3.0).abs() < 1e-4, "{behind} {ahead}");
    assert_eq!(objective.tickets(&s.view, Side::FIRST), None);
}

/// The jobs about the one artefact go by the side's living bots alone, not by its people nor its dead; no other mode divides so.
#[test]
fn the_jobs_go_by_the_sides_living_bots() {
    let table = JobsTable::default();
    for mode in Mode::ALL {
        let mut s = Scenario::field(mode);
        for place in 0..5 {
            s.bot(place, 0, Vec3::new(20.0, 0.0, 30.0));
        }
        s.human(5, 0, Vec3::new(20.0, 0.0, 30.0));
        s.bot(6, 1, Vec3::new(60.0, 0.0, 30.0));
        s.view.places[4].alive = false;
        let hunt = mode == Mode::Teams(TeamMode::ArtefactHunt);
        let jobs = |living: usize| hunt.then(|| table.of(living));
        assert_eq!(s.view.objective().jobs(&s.view, Scope::FIRST, &table), jobs(4), "{mode:?}");
        assert_eq!(s.view.objective().jobs(&s.view, Scope::SECOND, &table), jobs(1), "{mode:?}");
    }
}

/// An Artifact Hunt map gives the rounds that win and its waves from its rule's numbers; one without them is refused by name.
#[test]
fn an_artifact_hunt_map_gives_its_rules_numbers() {
    let of_teams = survarium::v026g::maps::playable_in(GameMode::TeamDeathmatch).next().expect("a Team Deathmatch in the test data");
    let rule = HuntShown::rule_for_test();
    let map = MapMode { mode: GameMode::ArtefactHunt, artefact_hunt: Some(rule), respawn_time: 20, ..*of_teams };
    let (score, respawn) = (Score::Rounds { to_win: 5 }, Respawn::Waves { ms: 20_000 });
    let rules = ModeRules::Teams { mode: TeamMode::ArtefactHunt, score, respawn, items: None };
    assert_eq!(ModeRules::of(&map), Ok(rules));
    assert_eq!(rules.shape(), Some(TeamMode::ArtefactHunt.shape()));
    assert_eq!(ModeRules::of(&MapMode { artefact_hunt: None, ..map }), Err(ModeError::NoRule(GameMode::ArtefactHunt)));
}

/// A Research map (as the Research pack adds one: `survarium`'s fixture) gives the rules of its config: the rule's
/// goal and rates, the respawn time, no items. A map without the rule's numbers is refused by name.
#[test]
fn a_research_map_gives_its_rules_numbers() {
    use survarium::v026g::maps::fixtures;
    let added = fixtures::AddedMap::level_12_research();
    let table = fixtures::table_of(&fixtures::with_map(&added)).unwrap();
    let map = table.iter().find(|map| map.id == added.id).unwrap();
    let rules = ModeRules::of(map).unwrap();
    let score = Score::Points { goal: 100 * research_rule::MICRO, rates: [375, 750, 1750] };
    let respawn = Respawn::Always { ms: map.respawn_time * 1000 };
    assert_eq!(rules, ModeRules::Teams { mode: TeamMode::Research, score, respawn, items: None });
    assert_eq!(rules.shape(), Some(TeamMode::Research.shape()));
    let bare = MapMode { research: None, ..*map };
    assert_eq!(ModeRules::of(&bare), Err(ModeError::NoRule(GameMode::Research)));
}

/// A battery is brought to its side's container, the artefact to its side's base; nothing is brought home in the other modes.
#[test]
fn a_sides_home_is_where_its_mode_brings_the_item() {
    use super::super::view::TakeRule;
    for mode in Mode::ALL {
        let mut s = Scenario::field(mode);
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).carried = Carried::Battery(0);
        s.bot(1, 0, Vec3::new(22.0, 0.0, 30.0));
        let hauls = matches!(mode, Mode::Teams(TeamMode::Batteries) | Mode::Teams(TeamMode::TimedBatteries));
        let objective = mode.objective();
        assert_eq!(objective.has_items(), hauls, "{mode:?}");
        let homes = [Side::FIRST, Side::SECOND].map(|side| s.cx(0).home_of(side));
        let brings = hauls || mode == Mode::Teams(TeamMode::ArtefactHunt);
        for (n, home) in homes.into_iter().enumerate() {
            // Beside the base's box, from where the press reaches it.
            let from_base = |at: Vec3| at.distance_xz(s.view.put_by(TEAMS[n]).expect("the hunt's map").base());
            let right = match objective.home() {
                Some(Home::Container) => home == s.view.containers.get(n).map(|c| c.at),
                Some(Home::Base) => home.is_some_and(|at| from_base(at) <= TakeRule::REACH_M),
                None => home.is_none(),
            };
            assert!(right && home.is_some() == brings, "{mode:?}: {homes:?}");
        }
        let hunt = mode == Mode::Teams(TeamMode::ArtefactHunt);
        assert_eq!([false, true].map(|stolen| objective.carrier_alarm(stolen)), [hunt, brings], "{mode:?}");
        assert_eq!(objective.carries(&s.view.places[0]), hauls, "{mode:?}");
        assert!(!objective.carries(&s.view.places[1]), "{mode:?}");
        assert_eq!(objective.own_actors(&s.view, Scope::FIRST).count(), usize::from(hauls), "{mode:?}");
        assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).own_actors().count(), usize::from(hauls), "{mode:?}");
    }
}

/// An enemy hauler the server carries but this team never saw nor was told of is not an actor
/// in its view; once a bot saw it, it is (`Seen`), and it stops being one when the knowledge drops it.
#[test]
fn an_enemy_hauler_the_team_never_saw_is_not_an_actor() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
    s.human(1, 1, Vec3::new(60.0, 0.0, 30.0)).carried = Carried::Battery(3);
    let objective = Mode::Teams(TeamMode::Batteries).objective();
    // The enemy's `carried` is in the view, as the tracker infers it; the team's view of the
    // objective does not read it.
    assert_eq!(s.view.places[1].carried, Carried::Battery(3));
    assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().count(), 0);
    // The other team's own hauler is its own actor, and not ours.
    assert_eq!(objective.for_team(&s.view, &s.team, Side::SECOND).own_actors().count(), 1);
    assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).own_actors().count(), 0);

    s.team.saw_carrying(1, 3, Vec3::new(60.0, 0.0, 30.0), 290_000);
    let actors: Vec<_> = objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().collect();
    assert_eq!(actors, [Known::Seen { what: Actor::Hauler { place: 1, battery: 3 }, at: 290_000 }]);

    // Told by the HUD's theft, a thief of ours is known too.
    s.team.stolen.thefts.push(Theft { battery: 5, at: Vec3::ZERO, time: 295_000, thief: Some(2) });
    let actors: Vec<_> = objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().collect();
    assert_eq!(actors.len(), 2);
    assert_eq!(actors[1], Known::Told { what: Actor::Hauler { place: 2, battery: 5 }, at: 295_000 });

    // The knowledge forgets: so does the view.
    s.team.forget_old(295_000 + 61_000);
    assert_eq!(objective.for_team(&s.view, &s.team, Side::FIRST).enemy_actors().count(), 0);
}

#[test]
fn team_deathmatch_has_no_enemy_actors() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.team.saw_carrying(1, 3, Vec3::ZERO, 290_000);
    assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().for_team(&s.view, &s.team, Side::FIRST).enemy_actors().count(), 0);
}

/// A rule started at 2 s with a 10 s period, no battery come: the first is due at 12 s, give or take 1 s.
fn clock_at_12s() -> super::super::view::BatteryClock {
    super::super::view::BatteryClock { start: 2_000, every_ms: 10_000, give_ms: 1_000, placed: 0, total: 10 }
}

#[test]
fn the_clock_is_the_timed_modes_alone() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::Batteries));
    s.view.battery_clock = Some(clock_at_12s());
    for (mode, want) in [
        (Mode::Teams(TeamMode::Batteries), ObjectiveClock::Never),
        (Mode::Teams(TeamMode::TeamDeathmatch), ObjectiveClock::Never),
        (Mode::Teams(TeamMode::TimedBatteries), ObjectiveClock::Next { at_ms: 12_000, give_ms: 1_000 }),
    ] {
        assert_eq!(mode.objective().clock(&s.view), want, "{mode:?}");
    }
    // The marks go by the batteries come, not by when the last came; none after the last.
    s.view.battery_clock = Some(super::super::view::BatteryClock { placed: 3, ..clock_at_12s() });
    assert_eq!(Mode::Teams(TeamMode::TimedBatteries).objective().clock(&s.view), ObjectiveClock::Next { at_ms: 42_000, give_ms: 1_000 });
    s.view.battery_clock = Some(super::super::view::BatteryClock { placed: 10, ..clock_at_12s() });
    assert_eq!(Mode::Teams(TeamMode::TimedBatteries).objective().clock(&s.view), ObjectiveClock::Never);
    s.view.battery_clock = None;
    assert_eq!(Mode::Teams(TeamMode::TimedBatteries).objective().clock(&s.view), ObjectiveClock::Awaited);
}

#[test]
fn tickets_count_a_tenth_in_the_gap() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.view.standing.set_points([30, 10]);
    assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap(&s.view, Side::FIRST), Some(2.0));
    assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap(&s.view, Side::SECOND), Some(-2.0));
    assert_eq!(Mode::Teams(TeamMode::Batteries).objective().score_gap(&s.view, Side::FIRST), Some(20.0));
    assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().tickets(&s.view, Side::SECOND), Some(10));
    assert_eq!(Mode::Teams(TeamMode::Batteries).objective().tickets(&s.view, Side::SECOND), None);
}

/// [fix-team 4] With `tdm.gap_full_tickets` the tickets read so that that many are fully behind; batteries as before.
#[test]
fn tickets_read_full_at_the_tdm_full_tickets() {
    let mut s = Scenario::field(Mode::Teams(TeamMode::TeamDeathmatch));
    s.view.standing.set_points([30, 35]);
    let full = crate::v026g::bots::signals::BEHIND_FULL;
    assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::FIRST, TICKETS_5), Some(-full));
    assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::SECOND, TICKETS_5), Some(full));
    assert_eq!(Mode::Teams(TeamMode::TeamDeathmatch).objective().score_gap_full_at(&s.view, Side::FIRST, GapFull::default()), Some(-0.5));
    assert_eq!(Mode::Teams(TeamMode::Batteries).objective().score_gap_full_at(&s.view, Side::FIRST, TICKETS_5), Some(-5.0));
}

/// No mode of two teams names a quarry, whoever carries; a lone rule names who is winning by its own act: the artefact's carrier,
/// the nearer to its goal the more, and every body with Arms Race's battery, one strike from it.
#[test]
fn only_a_lone_rule_names_a_quarry() {
    use super::super::view::{ArtefactOnMap, TakeRule};
    let quarries = |s: &Scenario| [0, 1, 2, 3].map(|place| s.view.objective().quarry(&s.view, place).map(Progress::share));
    for mode in [Mode::Teams(TeamMode::Batteries), Mode::Teams(TeamMode::TeamDeathmatch), Mode::Lone(LoneMode::FreeForAll)] {
        let mut s = Scenario::field(mode);
        s.human(1, 1, Vec3::new(60.0, 0.0, 30.0)).carried = Carried::Battery(3);
        assert_eq!(quarries(&s), [None; 4], "{mode:?}");
    }
    let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
    let mut catch = |artefact| {
        s.view.standing = Standing::Lone(LoneShown::catch_for_test(artefact, &[(1, 90), (2, 170)]));
        quarries(&s)
    };
    assert_eq!(catch(Some(ArtefactOnMap::Carried { by: 1 })), [None, Some(0.5), None, None]);
    assert_eq!(catch(Some(ArtefactOnMap::Lying { at: Vec3::ZERO, until: 9_000, take: TakeRule::for_test() })), [None; 4]);
    let mut s = Scenario::field(Mode::Lone(LoneMode::ArmsRace));
    s.view.standing = Standing::Lone(LoneShown::Race { to_battery: 30, ladder_kills: vec![30, 29, 30, 0] });
    let a_strike_off = Some(30.0 / 31.0);
    assert_eq!(quarries(&s), [a_strike_off, None, a_strike_off, None]);
}

/// A lone mode's answer to every question of the objective: nothing of a team's (items, homes, tickets, a gap, a number by
/// team mode, an actor), its dead always come back, its enemies are never spent, and nobody is a quarry before a world.
#[test]
fn a_lone_mode_answers_every_question() {
    for lone in LoneMode::ALL {
        let mut s = Scenario::field(Mode::Lone(lone));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0));
        s.human(1, 0, Vec3::new(60.0, 0.0, 30.0));
        s.view.battery_clock = Some(clock_at_12s());
        let (objective, side) = (Mode::Lone(lone).objective(), Side::Lone(0));
        let body = &s.view.places[0];
        assert_eq!(body.side, side);
        assert!(!objective.has_items() && !objective.refills_on_a_clock(), "{lone:?}");
        assert_eq!(objective.score(), None, "{lone:?}");
        assert_eq!(objective.by_mode(ByMode { tdm: 1, batteries: 2, timed: 3, research: 4, hunt: 5 }), None, "{lone:?}");
        assert!(objective.home_spots(&s.tactics.world.map).is_empty(), "{lone:?}");
        assert!(!objective.carries(body) && !objective.keeps_way(body), "{lone:?}");
        assert!(!objective.shaky_slot(body) && !objective.escorted(body), "{lone:?}");
        assert_eq!(objective.clock(&s.view), ObjectiveClock::Never, "{lone:?}");
        assert_eq!(objective.tickets(&s.view, side), None, "{lone:?}");
        assert_eq!(objective.score_gap(&s.view, side), None, "{lone:?}");
        assert_eq!(objective.score_gap_full_at(&s.view, side, TICKETS_5), None, "{lone:?}");
        assert!(objective.may_respawn(&s.view, side), "{lone:?}");
        assert!(!objective.last_stand(&s.view, side), "{lone:?}");
        assert_eq!(objective.enemy_back_at(&s.view, Side::Lone(1), 5_000, 8_000), Some(13_000), "{lone:?}");
        assert_eq!(objective.quarry(&s.view, 0), None, "{lone:?}");
        let with_battery = PlaceView { carried: Carried::Battery(0), ..body.clone() };
        assert!(!objective.wins_by_strike(body), "{lone:?}");
        assert_eq!(objective.wins_by_strike(&with_battery), lone == LoneMode::ArmsRace, "{lone:?}");
    }
}

/// A mission's answer to every question of the objective: nothing is scored, brought home, held or on a clock; whoever falls is counted out
/// on every side, and nobody can say when one is back; the dial goes by nothing. Its fights are weighed as Team Deathmatch's.
#[test]
fn a_mission_answers_every_question() {
    let mut s = Scenario::field(Mode::Mission);
    s.bot(0, 1, Vec3::new(20.0, 0.0, 30.0));
    s.human(1, 0, Vec3::new(60.0, 0.0, 30.0));
    s.view.battery_clock = Some(clock_at_12s());
    let (objective, body) = (Mode::Mission.objective(), &s.view.places[0]);
    let (side, players) = (Side::party(1), Side::party(0));
    assert_eq!((body.side, s.view.places[1].side), (side, players));
    assert!(!objective.has_items() && !objective.refills_on_a_clock() && !objective.prize_is_held());
    assert_eq!((objective.score(), objective.home()), (None, None));
    assert_eq!(objective.by_mode(ByMode { tdm: 1, batteries: 2, timed: 3, research: 4, hunt: 5 }), Some(1));
    assert!(objective.home_spots(&s.tactics.world.map).is_empty());
    let with_battery = PlaceView { carried: Carried::Battery(0), ..body.clone() };
    for body in [body, &with_battery] {
        assert!(!objective.carries(body) && !objective.keeps_way(body) && !objective.shaky_slot(body) && !objective.escorted(body));
        assert!(!objective.walk_is_objective(body) && !objective.wins_by_strike(body));
        assert_eq!(objective.busy_with_objective(&s.view, body, None::<&crate::v026g::bots::plays::Running>), None);
    }
    assert_eq!(objective.clock(&s.view), ObjectiveClock::Never);
    assert_eq!((objective.tickets(&s.view, side), objective.score_gap_full_at(&s.view, side, TICKETS_5)), (None, None));
    assert_eq!(objective.jobs(&s.view, Scope::whole(side), &JobsTable::default()), None);
    assert!(!objective.may_respawn(&s.view, side) && objective.last_stand(&s.view, side));
    assert_eq!(objective.enemy_back_at(&s.view, players, 5_000, 8_000), None);
    assert_eq!((objective.progress(&s.view, 0), objective.quarry(&s.view, 0)), (None, None));
    assert_eq!(objective.dial_reads(), Some(DialReads::Duels(Sides::Teams)));
    assert!(objective.may_wait_at(&s.view, side, body.feet));
}

/// A mission has no numbers of its map's, and its bots walk Team Deathmatch's routes of the level, as the table has none for it.
#[test]
fn a_mission_reads_no_number_of_its_map() {
    let map = survarium::v026g::maps::missions().next().expect("the test data has a mission's map");
    let rules = ModeRules::of(map).expect("the bots play it");
    assert_eq!((rules.mode(), rules.items(), rules.respawn_ms(), rules.rounds_to_win()), (Mode::Mission, None, None, None));
    assert_eq!(Mode::Mission.routes_of(), RuleMode::TeamDeathmatch);
}

/// The prize is held in Catch the Artifact alone: in every other mode it is brought somewhere or used, or there is none.
#[test]
fn the_prize_is_held_in_catch_the_artifact_alone() {
    let held: Vec<Mode> = Mode::ALL.into_iter().filter(|mode| mode.objective().prize_is_held()).collect();
    assert_eq!(held, [Mode::Lone(LoneMode::CatchTheBattery)]);
}

/// Busy with a lone objective: Catch the Artifact's holder by the artefact's dot, an Arms Race body by its ladder kills (every
/// gun's made: the battery is in its hands), nobody in the plain free-for-all.
#[test]
fn a_lone_modes_holder_is_busy_with_the_objective() {
    use crate::v026g::bots::plays::Running;
    use crate::v026g::bots::view::{ArtefactOnMap, TakeRule};
    let holders = |s: &Scenario| {
        let busy = |body: &PlaceView| s.view.objective().busy_with_objective(&s.view, body, None::<&Running>);
        [0, 1].map(|place| busy(&s.view.places[place]) == Some(ObjectiveBusy::Carrying))
    };
    let field = |lone| {
        let mut s = Scenario::field(Mode::Lone(lone));
        s.bot(0, 0, Vec3::new(20.0, 0.0, 30.0)).kills = 40;
        s.bot(1, 0, Vec3::new(30.0, 0.0, 30.0));
        s
    };
    assert_eq!(holders(&field(LoneMode::FreeForAll)), [false, false]);

    let mut s = field(LoneMode::CatchTheBattery);
    for (shown, want) in [
        (None, [false, false]),
        (Some(ArtefactOnMap::Lying { at: Vec3::ZERO, until: 60_000, take: TakeRule::for_test() }), [false, false]),
        (Some(ArtefactOnMap::Carried { by: 1 }), [false, true]),
    ] {
        let Standing::Lone(LoneShown::Catch { artefact, .. }) = &mut s.view.standing else { panic!("not its picture") };
        *artefact = shown;
        assert_eq!(holders(&s), want, "{shown:?}");
    }

    let mut s = field(LoneMode::ArmsRace);
    for (kills, want) in [(29, [false, false]), (30, [true, false])] {
        let Standing::Lone(LoneShown::Race { ladder_kills, .. }) = &mut s.view.standing else { panic!("not its picture") };
        ladder_kills[0] = kills;
        assert_eq!(holders(&s), want, "{kills} ladder kills");
    }
}

/// Each place's way to the goal is the Tab list's: kills, held time, ladder kills with the battery's strike the last. A place
/// the match has not and a team mode have none.
#[test]
fn a_places_progress_is_the_tab_lists() {
    let progress = |s: &Scenario, place| s.view.objective().progress(&s.view, place);
    let mut s = Scenario::field(Mode::Lone(LoneMode::FreeForAll));
    s.bot(0, 0, Vec3::ZERO).kills = 12;
    assert_eq!(progress(&s, 0), Some(Progress { done: 12, goal: 30 }));
    assert_eq!(progress(&s, 0).map(Progress::share), Some(0.4));
    assert_eq!(progress(&s, 7), None);

    let mut s = Scenario::field(Mode::Lone(LoneMode::CatchTheBattery));
    s.bot(0, 0, Vec3::ZERO).kills = 12;
    assert_eq!(progress(&s, 0), Some(Progress { done: 0, goal: 180_000 }));
    let Standing::Lone(LoneShown::Catch { held_ms, .. }) = &mut s.view.standing else { panic!("not its picture") };
    held_ms[0] = 45_000;
    assert_eq!(progress(&s, 0).map(Progress::share), Some(0.25));

    let mut s = Scenario::field(Mode::Lone(LoneMode::ArmsRace));
    s.bot(0, 0, Vec3::ZERO).kills = 12;
    assert_eq!(progress(&s, 0), Some(Progress { done: 0, goal: 31 }));
    let Standing::Lone(LoneShown::Race { to_battery, ladder_kills }) = &mut s.view.standing else { panic!("not its picture") };
    assert_eq!(*to_battery, arms_race_rule::BATTERY_PROGRESS);
    ladder_kills[0] = *to_battery;
    assert_eq!(progress(&s, 0), Some(Progress { done: 30, goal: 31 }));

    for team in TeamMode::ALL {
        let mut s = Scenario::field(Mode::Teams(team));
        s.bot(0, 0, Vec3::ZERO);
        assert_eq!(progress(&s, 0), None, "{team:?}");
        assert_eq!(s.view.objective().quarry(&s.view, 0), None, "{team:?}");
    }
}

/// A lone mode's goal is its map's number: the free-for-alls of the test data, a map with none refused by name; the ladder is
/// the rule's own.
#[test]
fn a_lone_modes_goal_is_its_maps() {
    let map = survarium::v026g::maps::playable_in(GameMode::FreeForAll).next().expect("a free-for-all in the test data");
    let respawn_ms = map.respawn_time * 1000;
    let kills = LoneGoal::Kills { to_win: map.kills_to_win };
    assert_eq!(ModeRules::of(map), Ok(ModeRules::Lone { mode: LoneMode::FreeForAll, goal: kills, respawn_ms }));
    let bare = MapMode { kills_to_win: 0, ..*map };
    assert_eq!(ModeRules::of(&bare), Err(ModeError::NoRule(GameMode::FreeForAll)));
    let catch = MapMode { mode: GameMode::CatchTheBattery, catch_battery: None, ..*map };
    assert_eq!(ModeRules::of(&catch), Err(ModeError::NoRule(GameMode::CatchTheBattery)));
    let race = MapMode { mode: GameMode::ArmsRace, ..*map };
    let ladder = LoneGoal::Ladder { guns: 15, kills_a_gun: 2 };
    assert_eq!(ModeRules::of(&race), Ok(ModeRules::Lone { mode: LoneMode::ArmsRace, goal: ladder, respawn_ms }));
}
