//! The modes' state over whole matches, by the calls the game makes.
use super::hunt::tests::values as hunt;
use super::values::Millis;
use super::*;
use crate::Value;
use crate::native::hud::{ids::Place, read::testing::numbers};

pub(super) fn ms(at: u64) -> Moment {
    Moment::at(Duration::from_millis(at))
}

const PLAY: [f64; 7] = [0., 0., 0., 0., 4000., 0., 0.];
/// One unit, taken by the first team alone, five seconds from its capture.
const RESEARCH: [f64; 15] = [
    1., 0., 0., 100., 1., 0., 10., 20., 2., 0., 50., 1., 0., 0., 5000.,
];
/// One artefact lies and returns within a minute.
const CATCH: [f64; 18] = [
    0., 0., 180., 1., 60_000., 10., -20., 45_000., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.,
];

struct Game {
    modes: Modes,
    at: u64,
}

impl Game {
    fn new() -> Self {
        Self {
            modes: Modes::new(),
            at: 0,
        }
    }

    fn step(&mut self, event: Event) -> Reply<Vec<Effect>> {
        self.modes.step(event, Duration::from_millis(self.at))
    }

    fn call(&mut self, path: &str, args: &[Value]) -> Reply<Vec<Effect>> {
        self.step(Event::Told(
            Message::parse(path, args).expect("a mode's call")?,
        ))
    }

    fn tell(&mut self, path: &str, values: &[f64]) -> Vec<Effect> {
        self.call(path, &numbers(values)).unwrap()
    }

    fn say(&mut self, path: &str, value: impl Into<Value>) -> Vec<Effect> {
        self.call(path, &[value.into()]).unwrap()
    }

    /// What `initialize_match` sends of the modes', in its order.
    fn start(&mut self, game_type: u32) {
        self.step(Event::Reset).unwrap();
        self.tell("set_game_type", &[game_type.into()]);
        match game_type {
            2 | 3 => self.tell("set_artifacts_required", &[3.]),
            4 => self.tell("set_tickets_required", &[150.]),
            _ => Vec::new(),
        };
        self.say("mode_notice", true);
        self.say("show_game_info", true);
    }

    fn bar(&self) -> Bar {
        self.modes.bar().expect("a bar")
    }

    fn frame(&mut self, at: u64) -> Vec<Effect> {
        self.at = at;
        self.step(Event::Frame).unwrap()
    }
}

/// A mode's own calls with arguments it takes.
fn own_calls() -> Vec<(u32, &'static str, Vec<f64>)> {
    vec![
        (2, "set_artifacts_required", vec![3.]),
        (4, "set_tickets_required", vec![150.]),
        (5, "research_update", RESEARCH.to_vec()),
        (8, "set_ffa_progress", vec![1., 2., 30.]),
        (12, "freeze_tag_score", vec![1., 2., 5.]),
        (12, "freeze_tag_update", PLAY.to_vec()),
        (12, "freeze_tag_rows", vec![3.]),
        (12, "freeze_tag_revealed", vec![3.]),
        (12, "freeze_tag_reveal", vec![0., 0., 3., 15_000.]),
        (13, "artefact_hunt_update", hunt(&[])),
        (19, "catch_battery_update", CATCH.to_vec()),
        (19, "catch_battery_held", vec![9.; 20]),
        (20, "arms_race_kills", vec![9.; 20]),
    ]
}

/// One good call of each of the modes' 25 methods, as its sender makes it.
pub(in crate::native::hud) fn calls() -> Vec<(&'static str, Vec<Value>)> {
    let own = own_calls()
        .into_iter()
        .map(|(_, path, values)| (path, numbers(&values)));
    let said = ["Welcome".into(), 33u32.into(), 20u32.into(), 6000u32.into()];
    own.chain([
        ("set_game_type", numbers(&[4.])),
        ("show_game_info", vec![true.into()]),
        ("show_pregame", vec![true.into()]),
        ("set_pregame", vec!["Awaiting match start: 00:05".into()]),
        ("set_match_time", vec!["14:59".into()]),
        ("set_respawn_time", vec!["Respawn in 00:03".into()]),
        ("set_game_progress", numbers(&[2., 1.])),
        ("set_last_players", numbers(&[2., 5., 3., 4.])),
        ("set_parameterized_message", said.to_vec()),
        ("force_interface_hidden", vec![true.into()]),
        ("srp_faction_wars_teams", numbers(&[3., 1.])),
        ("mode_notice", vec![true.into()]),
    ])
    .collect()
}

#[test]
fn a_modes_call_in_another_match_is_refused_and_changes_nothing() {
    for (mode, path, values) in own_calls() {
        let mut game = Game::new();
        assert_eq!(game.call(path, &numbers(&values)), Err(Fault::Target));
        for game_type in [2, 3, 4, 5, 8, 12, 13, 19, 20] {
            game.start(game_type);
            let before = game.modes.clone();
            let taken = game.call(path, &numbers(&values));
            if game_type == mode || (game_type, mode) == (3, 2) {
                assert!(taken.is_ok(), "{path} in {game_type}");
            } else {
                assert_eq!(taken, Err(Fault::Target), "{path} in {game_type}");
                assert_eq!(game.modes, before, "{path} in {game_type}");
            }
        }
    }
}

#[test]
fn nothing_of_a_mode_is_left_in_the_next_match_of_it() {
    for (mode, ..) in own_calls() {
        let mut fresh = Game::new();
        fresh.start(mode);
        let mut game = Game::new();
        game.start(mode);
        for (_, path, values) in own_calls().iter().filter(|(of, ..)| *of == mode) {
            game.tell(path, values);
        }
        game.at = 5000;
        assert_eq!(
            game.step(Event::Reset),
            Ok(vec![Effect::Draw(Part::All)]),
            "{mode}"
        );
        assert_eq!((game.modes.mode(), game.modes.bar()), (None, None));
        assert_eq!(game.modes.black(Duration::ZERO), 0.);
        game.start(mode);
        assert_eq!(game.modes.mode(), fresh.modes.mode(), "{mode}");
    }
}

#[test]
fn a_reset_empties_the_times_and_leaves_what_the_game_does_not_repeat() {
    let mut game = Game::new();
    game.start(4);
    game.tell("set_game_progress", &[150., 150.]);
    game.tell("set_last_players", &[5., 5., 4., 4.]);
    game.say("show_pregame", true);
    game.say("set_pregame", "Awaiting match start: 00:05");
    game.say("set_match_time", "14:59");
    game.say("set_respawn_time", "Respawn in 00:03");
    let said = ["Welcome".into(), 33u32.into(), 20u32.into(), 6000u32.into()];
    game.call("set_parameterized_message", &said).unwrap();
    assert_eq!(
        game.modes.times().countdown(),
        Some("Awaiting match start: 00:05")
    );

    // Left at once, for another match with as many tickets.
    game.start(4);
    assert_eq!(*game.modes.times(), Times::default());
    assert_eq!(game.modes.times().countdown(), None);
    assert!(game.modes.said().is_some());
    assert_eq!(
        game.bar(),
        Bar::Teams {
            goal: Goal::new(150),
            own: Side::Points(150),
            enemy: Side::Points(150)
        }
    );
}

#[test]
fn a_team_without_tickets_shows_its_heads() {
    let mut game = Game::new();
    game.start(4);
    game.tell("set_game_progress", &[0., 12.]);
    let changed = game.tell("set_last_players", &[2., 5., 3., 4.]);
    assert_eq!(changed, [Effect::Draw(Part::Bar)]);
    assert_eq!(
        game.bar(),
        Bar::Teams {
            goal: Goal::new(150),
            own: Side::Heads(Heads { alive: 2, total: 5 }),
            enemy: Side::Points(12)
        }
    );
    // The enemy's heads do not show yet, but they widen the bar.
    let bar = game.bar();
    let changed = game.tell("set_last_players", &[2., 5., 1., 4.]);
    assert_eq!(changed, [Effect::Draw(Part::Bar)]);
    assert_eq!(game.bar(), bar);
    let heads = |alive, total| Heads { alive, total };
    assert_eq!(
        game.modes.standing(),
        Some(Standing {
            own: heads(2, 5),
            enemy: heads(1, 4)
        })
    );
    assert_eq!(game.tell("set_last_players", &[2., 5., 1., 4.]), []);
    // Told in a mode that shows none, they wait for the next that does.
    game.start(12);
    assert_eq!(game.tell("set_last_players", &[2., 5., 0., 4.]), []);
    assert_eq!(game.modes.standing(), None);
    game.start(4);
    assert_eq!(game.modes.standing().unwrap().enemy, heads(0, 4));
}

#[test]
fn points_the_game_has_not_told_are_not_made_up() {
    for (game_type, own_call) in [(4, None), (5, Some(("research_update", &RESEARCH[..])))] {
        let mut game = Game::new();
        game.start(game_type);
        if let Some((path, values)) = own_call {
            game.tell(path, values);
        }
        assert_eq!(game.bar(), Bar::Time, "{game_type}");
        game.tell("set_game_progress", &[87., 90.]);
        assert!(matches!(game.bar(), Bar::Teams { .. }), "{game_type}");
    }
    // Shown, the bar stays where it hangs.
    let mut game = Game::new();
    game.tell("set_game_type", &[4.]);
    assert_eq!(game.say("show_game_info", true), draw(&[Part::Bar]));
}

#[test]
fn the_hud_hangs_anew_at_each_word_on_the_points() {
    let mut game = Game::new();
    game.start(4);
    let points = [150., 150.];
    let both = [Effect::Draw(Part::Bar), Effect::LayOut];
    assert_eq!(game.tell("set_game_progress", &points), both);
    // Also when they are the last ones: the countdown can have grown.
    assert_eq!(game.tell("set_game_progress", &points), [Effect::LayOut]);
    for quiet in ["set_match_time", "set_pregame", "set_respawn_time"] {
        assert_eq!(game.say(quiet, "00:05"), draw(&[Part::Times]), "{quiet}");
    }
}

#[test]
fn the_own_side_is_named_only_in_faction_wars() {
    let mut game = Game::new();
    let own = |own| Event::Own(own);
    game.start(2);
    assert_eq!(game.step(own(Some(Faction::Border))), Ok(vec![]));
    assert_eq!(game.modes.own_faction(), None);
    let war = [true.into(), true.into()];
    game.call("force_interface_hidden", &war).unwrap();
    assert_eq!(game.modes.own_faction(), Some(Faction::Border));
    assert_eq!(game.step(own(Some(Faction::Border))), Ok(vec![]));
    assert_eq!(
        game.step(own(Some(Faction::Scavengers))),
        Ok(draw(&[Part::Times, Part::TabList]))
    );
    game.say("force_interface_hidden", true);
    assert_eq!(game.modes.own_faction(), None);
}

#[test]
fn slots_and_freeze_tag_begin_at_none() {
    let mut game = Game::new();
    game.start(2);
    game.tell("set_game_progress", &[2., 1.]);
    game.start(3);
    assert_eq!(
        game.bar(),
        Bar::Slots {
            slots: 3,
            points: Points::default()
        }
    );
    game.tell("set_game_progress", &[2., 1.]);
    game.start(12);
    let teams = |goal, own, enemy| Bar::Teams {
        goal,
        own: Side::Points(own),
        enemy: Side::Points(enemy),
    };
    assert_eq!(game.bar(), teams(None, 0, 0));
    assert_eq!(
        game.tell("freeze_tag_score", &[1., 2., 5.]),
        [Effect::Draw(Part::Bar), Effect::LayOut]
    );
    assert_eq!(game.bar(), teams(Goal::new(5), 1, 2));
    // Told every frame, drawn at a change.
    assert_eq!(game.tell("freeze_tag_score", &[1., 2., 5.]), []);
}

#[test]
fn artifact_hunt_counts_its_own_points_and_heads_in_sudden_death() {
    let mut game = Game::new();
    game.start(13);
    game.tell("artefact_hunt_update", &hunt(&[]));
    let points = game.bar();
    assert_eq!(
        points,
        Bar::Teams {
            goal: Goal::new(5),
            own: Side::Points(1),
            enemy: Side::Points(2)
        }
    );
    assert_eq!(game.tell("set_game_progress", &[2., 1.]), [Effect::LayOut]);
    assert_eq!(game.bar(), points);

    let sudden = [(10, 2.), (11, 3.), (13, 1.), (21, 0.), (22, 0.)];
    game.tell("artefact_hunt_update", &hunt(&sudden));
    assert_eq!(
        game.bar(),
        Bar::Teams {
            goal: Goal::new(5),
            own: Side::Heads(Heads { alive: 3, total: 5 }),
            enemy: Side::Heads(Heads { alive: 1, total: 4 })
        }
    );
}

#[test]
fn a_solo_mode_has_the_time_alone_and_one_ranking() {
    for game_type in [2, 3, 4, 5, 8, 12, 13, 19, 20] {
        let mut game = Game::new();
        game.start(game_type);
        let solo = matches!(game_type, 8 | 19 | 20);
        assert_eq!(game.modes.mode().unwrap().solo(), solo, "{game_type}");
        if game_type == 13 {
            // Its points come with its own call.
            continue;
        }
        let changed = game.tell("set_game_progress", &[3., 1.]);
        let drawn = changed.contains(&Effect::Draw(Part::Bar));
        assert_eq!(drawn, !solo, "{game_type}");
        assert_eq!(game.bar() == Bar::Time, solo, "{game_type}");
    }
}

#[test]
fn the_rounds_black_runs_by_the_clock_only_where_the_game_tells_it_seldom() {
    let at = Duration::from_millis;
    let mut game = Game::new();
    game.start(13);
    let fade = [(4, 7.), (5, 1000.), (6, 1000.), (21, 0.), (22, 0.)];
    game.tell("artefact_hunt_update", &hunt(&fade));
    assert_eq!(game.modes.black(at(500)), 0.5);

    game.start(12);
    let fade = [0., 0., 7., 1000., 4000., 0., 1000.];
    // Another line, message or black: none yet.
    assert_eq!(game.tell("freeze_tag_update", &fade), []);
    assert_eq!(game.modes.black(at(500)), 0.);
    let half = [0., 0., 7., 500., 4000., 0., 1000.];
    assert_eq!(
        game.tell("freeze_tag_update", &half),
        [Effect::Draw(Part::Black)]
    );
    assert_eq!(game.modes.black(at(500)), 0.5);
}

#[test]
fn freeze_tag_draws_what_changed_and_sounds_a_freeze() {
    let mut game = Game::new();
    game.start(12);
    let frozen = [1., 0., 0., 0., 4000., 120_000., 0.];
    assert_eq!(
        game.tell("freeze_tag_update", &frozen),
        [Effect::FreezeSound, Effect::Draw(Part::Prompt)]
    );
    assert_eq!(game.tell("freeze_tag_update", &frozen), []);
    assert_eq!(
        game.tell("freeze_tag_rows", &[5.]),
        [Effect::Draw(Part::TabList), Effect::Draw(Part::Marks)]
    );
    assert_eq!(game.tell("freeze_tag_rows", &[5.]), []);
    assert_eq!(
        game.tell("freeze_tag_revealed", &[8.]),
        [Effect::Draw(Part::Marks)]
    );
    assert_eq!(game.tell("freeze_tag_revealed", &[8.]), []);
    let Some(Mode::FreezeTag(freeze)) = game.modes.mode() else {
        panic!("Freeze Tag")
    };
    let place = |id| Place::new(id).unwrap();
    assert!(freeze.frozen().has(place(2)) && !freeze.frozen().has(place(1)));
    assert!(freeze.revealed().has(place(3)));

    let popup = game.tell("freeze_tag_reveal", &[0., 0., 3., 15_000.]);
    assert_eq!(popup, [Effect::Draw(Part::FreezeMessage)]);
    assert_eq!(game.frame(4499), []);
    assert_eq!(game.frame(4500), [Effect::Draw(Part::FreezeMessage)]);
    assert_eq!(game.frame(4516), []);

    // The next match hears its first freeze again.
    game.start(12);
    let sound = game.tell("freeze_tag_update", &frozen);
    assert_eq!(sound.first(), Some(&Effect::FreezeSound));
}

#[test]
fn a_ranking_is_the_places_own() {
    let last = Place::new(19).unwrap();
    let mut values = [0.; 20];
    values[19] = 31.;
    let mut game = Game::new();
    game.start(20);
    let changed = game.tell("arms_race_kills", &values);
    assert_eq!(changed, [Effect::Draw(Part::TabList)]);
    match game.modes.mode() {
        Some(Mode::ArmsRace(ladder)) => assert_eq!(ladder.of(last), 31),
        mode => panic!("{mode:?}"),
    }
    game.start(19);
    game.tell("catch_battery_held", &values);
    game.tell("catch_battery_update", &CATCH);
    match game.modes.mode() {
        Some(Mode::CatchTheArtifact {
            field: Some(field),
            held,
        }) => {
            assert_eq!(held.of(last).get(), 31);
            assert_eq!(field.lying(ms(0)).count(), 1);
        }
        mode => panic!("{mode:?}"),
    }
}

#[test]
fn research_changes_the_bar_only_with_its_goal() {
    let mut game = Game::new();
    game.start(5);
    let parts = |parts: &[Part]| draw(parts);
    assert_eq!(
        game.tell("research_update", &RESEARCH),
        parts(&[Part::Bar, Part::Row, Part::Marks])
    );
    assert_eq!(
        game.tell("research_update", &RESEARCH),
        parts(&[Part::Row, Part::Marks])
    );
}

#[test]
fn a_forced_interface_outlives_the_reset_and_ends_with_the_next_matchs_word() {
    let mut game = Game::new();
    game.start(2);
    assert_eq!(
        game.call("srp_faction_wars_teams", &numbers(&[1., 2.])),
        Err(Fault::Target)
    );
    let told = game.call("force_interface_hidden", &[true.into(), true.into()]);
    assert_eq!(
        told.unwrap()[0],
        Effect::Force(Some(frame::Forced::FactionWars))
    );
    game.tell("srp_faction_wars_teams", &[3., 1.]);
    let war = game.modes.forced();
    assert!(matches!(war, Forced::FactionWars(Some(_))));

    game.start(2);
    assert_eq!(game.modes.forced(), war, "until the first frame");
    let told = game.say("force_interface_hidden", false);
    assert_eq!(told[0], Effect::Force(None));
    assert_eq!(game.modes.forced(), Forced::Free);
}

#[test]
fn a_modes_paragraph_comes_with_the_time_after_both_first_words() {
    let paragraph = |game_type: u32, force: &[bool]| {
        let mut game = Game::new();
        game.step(Event::Texts).unwrap();
        game.start(game_type);
        let force: Vec<_> = force.iter().map(|&flag| flag.into()).collect();
        game.call("force_interface_hidden", &force).unwrap();
        assert_eq!(game.modes.notice(), None);
        assert_eq!(
            game.say("show_pregame", true),
            draw(&[Part::Times, Part::Notice]),
        );
        game
    };
    for (game_type, force, subject) in [
        (12, &[false][..], Subject::FreezeTag),
        (19, &[false], Subject::CatchTheArtifact),
        (2, &[true], Subject::Blackout),
        (2, &[true, true], Subject::FactionWars),
    ] {
        let mut game = paragraph(game_type, force);
        assert_eq!(game.modes.notice(), Some(subject));
        assert_eq!(game.frame(60_000), []);
        // It stands under the times.
        let placed = draw(&[Part::Times, Part::Notice]);
        assert_eq!(game.say("show_pregame", false), placed);
        assert_eq!(game.say("set_match_time", "15:00"), placed);
        assert_eq!(game.frame(69_999), []);
        let end = if game_type == 12 { 80_000 } else { 70_000 };
        assert_eq!(game.frame(end), draw(&[Part::Notice]));
        assert_eq!(game.modes.notice(), None);
        let after = game.say("set_match_time", "10:00");
        assert_eq!(after, draw(&[Part::Times]));
        assert_eq!(game.modes.notice(), None, "one a match");
    }
}

#[test]
fn a_match_after_blackout_has_its_own_paragraph() {
    let mut game = Game::new();
    game.step(Event::Texts).unwrap();
    game.start(2);
    game.say("force_interface_hidden", true);
    game.say("show_pregame", true);
    assert_eq!(game.modes.notice(), Some(Subject::Blackout));
    // The interface is freed only after the new mode is told.
    game.start(12);
    game.say("force_interface_hidden", false);
    game.say("show_pregame", true);
    assert_eq!(game.modes.notice(), Some(Subject::FreezeTag));
}

#[test]
fn the_games_message_is_refreshed_and_ends_by_its_frame() {
    let mut game = Game::new();
    let message = |text: &str, hold: u32| [text.into(), 33u32.into(), 20u32.into(), hold.into()];
    game.call("set_parameterized_message", &message("one", 4000))
        .unwrap();
    game.at = 1000;
    game.call("set_parameterized_message", &message("two", 6000))
        .unwrap();
    let said = game.modes.said().unwrap();
    assert_eq!(said.content().text, "two");
    assert_eq!(said.content().hold, Some(Millis::new(6000)));
    assert_eq!(said.alpha(ms(1000)), 1.);
    assert_eq!(game.frame(7499), []);
    assert_eq!(game.frame(7500), draw(&[Part::Said]));
    assert!(game.modes.said().is_none());
}
