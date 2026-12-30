//! Which part hears of what: the screen itself over the movie's art, told
//! what the game tells it. The parts that draw are compared with the old
//! movie in `tests/`.
use super::modes::tests::calls;
use super::read::testing::numbers;
use super::unwritten::{Unwritten, told};
use crate::{Callbacks, Movie, Stage, Value, Viewport, support};
use Unwritten::{Chat, HeldParts, ModeLine, ModeMarks, ModeRows, ModeTabList, Notices};
use std::{cell::RefCell, rc::Rc, time::Duration};

type Call = (String, Vec<Value>);

/// What the HUD asked of the game, which answers nothing.
#[derive(Clone, Default)]
struct Asked(Rc<RefCell<Vec<Call>>>);

impl Callbacks for Asked {
    fn call(&self, name: &str, args: &[Value]) -> Value {
        self.0.borrow_mut().push((name.to_owned(), args.to_vec()));
        Value::Undefined
    }
}

struct Game(Stage, Asked);

impl Game {
    fn open() -> Self {
        let bytes = &support::live_movies(&[Movie::Hud])[&Movie::Hud];
        let size = Viewport::new(1280, 720).unwrap();
        let asked = Asked::default();
        let stage = Stage::open_in_work(Movie::Hud, bytes, size, asked.clone()).unwrap();
        Self(stage, asked)
    }

    /// The missing parts it reached and what each was told.
    fn call(&mut self, path: &str, args: Vec<Value>) -> crate::Result<Vec<(Unwritten, String)>> {
        told::take();
        self.0.invoke(&format!("root.{path}"), args)?;
        Ok(told::take())
    }

    fn tell(&mut self, path: &str, args: Vec<Value>) -> Vec<(Unwritten, String)> {
        self.call(path, args)
            .unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    fn start(&mut self, game_type: f64) {
        self.tell("reset", vec![]);
        self.tell("set_game_type", numbers(&[game_type]));
        self.tell("show_game_info", vec![true.into()]);
    }

    /// A second of the movie.
    fn wait(&mut self) -> Vec<(Unwritten, String)> {
        told::take();
        for _ in 0..25 {
            self.0.advance(Duration::from_millis(40)).unwrap();
        }
        told::take()
    }
}

fn parts(told: &[(Unwritten, String)]) -> Vec<Unwritten> {
    told.iter().map(|&(part, _)| part).collect()
}

#[test]
fn what_a_mode_changes_reaches_the_parts_that_show_it() {
    let mut game = Game::open();
    for (game_type, path, reached, content) in [
        (4., "set_parameterized_message", &[Notices][..], "Welcome"),
        (5., "research_update", &[ModeRows, ModeMarks], "units"),
        (
            13.,
            "artefact_hunt_update",
            &[ModeRows, ModeMarks, Notices],
            "Waves",
        ),
        (19., "catch_battery_held", &[ModeTabList], "Seconds(9)"),
        (12., "freeze_tag_rows", &[ModeTabList, ModeMarks], "Places"),
        (12., "freeze_tag_reveal", &[Notices], "Enemy"),
        (
            2.,
            "force_interface_hidden",
            &[HeldParts, ModeMarks, ModeTabList, Notices],
            "Blackout)",
        ),
    ] {
        game.start(game_type);
        let (_, args) = calls().into_iter().find(|call| call.0 == path).unwrap();
        let told = game.tell(path, args);
        assert_eq!(parts(&told), reached, "{path}");
        let said = told.iter().any(|(_, said)| said.contains(content));
        assert!(said, "{path}: {told:?}");
    }
}

#[test]
fn a_freeze_asks_for_its_sound_and_a_rounds_end_draws_its_black() {
    let mut game = Game::open();
    game.start(12.);
    let frozen = [1., 0., 0., 0., 4000., 120_000., 0.];
    let told = game.tell("freeze_tag_update", numbers(&frozen));
    assert_eq!(parts(&told), [ModeLine]);
    let sound = vec![Value::Number(12.)];
    assert_eq!(game.1.0.take(), [("sound_play".to_owned(), sound)]);
    assert!(told[0].1.contains("alone: Millis(120000)"), "{told:?}");
    let half = [0., 0., 7., 500., 4000., 0., 1000.];
    let told = game.tell("freeze_tag_update", numbers(&half));
    assert!(told.contains(&(Notices, "0.5".into())), "{told:?}");
}

#[test]
fn another_match_ends_the_last_ones_mode_and_draws_every_part() {
    let mut game = Game::open();
    game.start(12.);
    let rows = || numbers(&[5.]);
    assert!(game.call("freeze_tag_rows", rows()).is_ok());
    let every = [ModeRows, ModeMarks, ModeTabList, ModeLine, Notices, Chat];
    let reset = game.tell("reset", vec![]);
    assert!(game.call("freeze_tag_rows", rows()).is_err());
    for told in [reset, game.tell("set_game_type", numbers(&[12.]))] {
        for part in every {
            assert!(parts(&told).contains(&part), "{part:?}: {told:?}");
        }
    }
}

#[test]
fn the_modes_hear_the_texts_and_each_frame() {
    let mut game = Game::open();
    let paragraph = |game: &mut Game| {
        game.start(12.);
        game.tell("mode_notice", vec![true.into()]);
        let told = game.tell("show_pregame", vec![true.into()]);
        told.contains(&(Notices, "Some(FreezeTag)".into()))
    };
    assert!(!paragraph(&mut game), "it waits for the texts");
    let texts = Value::Object([("st_srp_hud_freeze_start".to_owned(), "Freeze".into())].into());
    let told = game.tell("set_localization_data", vec![texts]);
    // Every part that is written again is written.
    assert!(parts(&told).is_empty());
    assert!(paragraph(&mut game));

    let said = ["Active".into(), 33u32.into(), 20u32.into(), 1500u32.into()];
    game.tell("set_parameterized_message", said.to_vec());
    assert_eq!(game.wait(), []);
    // Its hold and its fade are over within the third second.
    let over = [game.wait(), game.wait()].concat();
    assert_eq!(over, [(Notices, "None".to_owned())]);
}

#[test]
fn the_kits_name_the_own_faction_to_the_modes_parts() {
    let mut game = Game::open();
    game.start(2.);
    game.tell("force_interface_hidden", vec![true.into(), true.into()]);
    let kit = [
        ("name", "st_srp_hud_border_faction".into()),
        ("level", 1u32.into()),
        ("state", 0u32.into()),
        ("item_slots", 1u32.into()),
        ("artifact_slots", 0u32.into()),
        ("items", Value::List(vec![])),
    ];
    let kit = Value::Object(kit.map(|(key, value)| (key.to_owned(), value)).into());
    let told = game.tell("setup_player_profiles", vec![Value::List(vec![kit])]);
    assert_eq!(parts(&told), [ModeTabList, Unwritten::Kits]);
}

#[test]
fn a_held_interface_leaves_the_bars_time_alone() {
    let mut game = Game::open();
    game.start(2.);
    let shown = |game: &Game, part: &str| {
        let node = format!("interface.match_bar.bar.{part}");
        game.0.node(&node).expect("a part of the bar").visible
    };
    let others = [
        "art_teams",
        "team_1_progress",
        "team_2_progress",
        "respawn_time",
    ];
    for held in [false, true, false] {
        game.tell("force_interface_hidden", vec![held.into()]);
        assert!(shown(&game, "match_time_2"));
        for part in others {
            assert_eq!(shown(&game, part), !held, "{part}");
        }
    }
}
