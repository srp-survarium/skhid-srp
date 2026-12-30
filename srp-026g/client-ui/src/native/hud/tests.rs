//! Which part hears of what: the screen itself over the movie's art, told
//! what the game tells it. The parts that draw are compared with the old
//! movie in `tests/`.
use super::modes::tests::calls;
use super::read::testing::numbers;
use super::unwritten::{Unwritten, told};
use crate::{Callbacks, Movie, Stage, Value, Viewport, support};
use Unwritten::{Chat, HeldParts, ModeTabList};
use std::{cell::RefCell, rc::Rc, time::Duration};

mod rows;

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

const PARAGRAPH: &str = "interface.mode_notice.words";
const SAID: &str = "interface.announcement.message";
const FREEZE: &str = "interface.freeze_result.message";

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

    fn node(&self, path: &str) -> crate::NodeView {
        self.0
            .node(path)
            .unwrap_or_else(|| panic!("no node {path}"))
    }

    /// The game's short message, at its usual size and place.
    fn say(&mut self, text: &str, ms: u32) {
        let said = vec![text.into(), 33u32.into(), 20u32.into(), ms.into()];
        self.tell("set_parameterized_message", said);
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
        (19., "catch_battery_held", &[ModeTabList][..], "Seconds(9)"),
        (12., "freeze_tag_rows", &[ModeTabList], "Places"),
        (
            2.,
            "force_interface_hidden",
            &[HeldParts, ModeTabList],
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
    assert_eq!(told, []);
    let sound = vec![Value::Number(12.)];
    assert_eq!(game.1.0.take(), [("sound_play".to_owned(), sound)]);
    for (left, alpha) in [(1000., 0.), (500., 0.5), (0., 1.)] {
        let fade = [0., 0., 7., left, 4000., 0., 1000.];
        assert_eq!(game.tell("freeze_tag_update", numbers(&fade)), []);
        let black = game.node("behind.black.plane");
        assert_eq!(black.visible, alpha > 0., "{left}");
        assert!(!black.visible || black.alpha == alpha, "{left}: {black:?}");
    }
    game.tell("reset", vec![]);
    assert!(!game.node("behind.black.plane").visible);
}

#[test]
fn another_match_ends_the_last_ones_mode_and_draws_every_part() {
    let mut game = Game::open();
    game.start(12.);
    let rows = || numbers(&[5.]);
    assert!(game.call("freeze_tag_rows", rows()).is_ok());
    let every = [ModeTabList, Chat];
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
        game.tell("show_pregame", vec![true.into()]);
        game.node(PARAGRAPH).visible
    };
    assert!(!paragraph(&mut game), "it waits for the texts");
    let texts = Value::Object([("st_srp_hud_freeze_start".to_owned(), "Freeze".into())].into());
    let told = game.tell("set_localization_data", vec![texts]);
    // Every part that is written again is written.
    assert!(parts(&told).is_empty());
    assert!(paragraph(&mut game));
    assert_eq!(game.node(PARAGRAPH).text.as_deref(), Some("Freeze"));

    game.say("Active", 1500);
    game.wait();
    assert_eq!(game.node(SAID).alpha, 1.);
    // Its hold and its fade are over within the third second.
    game.wait();
    assert!(game.node(SAID).visible);
    game.wait();
    assert!(!game.node(SAID).visible);
}

fn freeze_texts() -> Value {
    let texts = [
        ("st_srp_hud_freeze_start", "Freeze Tag\nFreeze them all."),
        ("st_srp_hud_freeze_frozen", "Frozen (%1$s)"),
        ("st_srp_hud_freeze_thawing", "Thawing teammate"),
        ("st_final_countdown", "Match starts in"),
        ("st_srp_hud_freeze_lose", "Defeat"),
        ("st_srp_hud_freeze_round_win", "Round won. Next in %1$s s."),
        ("st_srp_hud_freeze_reveal_enemy", "Last enemy in %1$s s"),
        ("st_srp_hud_freeze_revealed_self", "You are on the map"),
    ];
    Value::Object(
        texts
            .map(|(key, text)| (key.to_owned(), text.into()))
            .into(),
    )
}

#[test]
fn freeze_tag_says_its_state_in_the_prompt_and_in_its_own_message() {
    let mut game = Game::open();
    game.tell("set_localization_data", vec![freeze_texts()]);
    game.start(12.);
    // Frozen, thaw, status, left, thaw's length, own thaw, whole.
    for (state, line, bar) in [
        ([1., 0., 0., 0., 4000., 65_500., 0.], "Frozen (1:06)", false),
        ([1., 40., 0., 0., 4000., 900., 0.], "Frozen (0:01)", true),
        ([0., 10., 0., 0., 4000., 0., 0.], "Thawing teammate", false),
        ([0., 2000., 0., 0., 4000., 0., 0.], "Thawing teammate", true),
        (
            [0., 0., 8., 4200., 4000., 0., 5000.],
            "Match starts in 00:05",
            false,
        ),
        // The game's own line, of which there is none.
        ([0., 0., 0., 0., 4000., 0., 0.], "", false),
        ([0., 0., 7., 500., 4000., 0., 1000.], "", false),
    ] {
        game.tell("freeze_tag_update", numbers(&state));
        let prompt = game.node("interface.prompt.art.contextText");
        assert_eq!(prompt.text.as_deref(), Some(line));
        let shown = game.node("interface.prompt.art.progress_indicator");
        assert_eq!(shown.visible, bar, "{line}");
    }
    let message = |game: &Game| game.node(&format!("{FREEZE}.mc_text.contextText")).text;
    for (path, state, text) in [
        (
            "freeze_tag_update",
            &[0., 0., 4., 2200., 4000., 0., 3000.][..],
            "Round won. Next in 3 s.",
        ),
        (
            "freeze_tag_update",
            &[0., 0., 2., 0., 4000., 0., 0.],
            "Defeat",
        ),
        (
            "freeze_tag_reveal",
            &[1., 0., 3., 14_600.],
            "You are on the map\rLast enemy in 15 s",
        ),
    ] {
        game.tell(path, numbers(state));
        assert_eq!(message(&game).as_deref(), Some(text));
        assert!(game.node(FREEZE).visible);
    }
    game.start(4.);
    assert!(!game.node(FREEZE).visible);
}

#[test]
fn a_message_goes_under_what_is_above_it_and_stays_there() {
    let mut game = Game::open();
    game.tell("set_localization_data", vec![freeze_texts()]);
    // Where each stands down the screen, and how high its words are.
    let top = |game: &Game, slot: &str| game.node(&format!("interface.{slot}")).y;
    let said = |game: &Game| top(game, "announcement");
    let freeze = |game: &Game| top(game, "freeze_result");
    let end = |game: &Game, node: &str| {
        let node = game.node(node);
        node.y + node.height
    };
    game.start(12.);
    game.say("Alone", 1000);
    let alone = said(&game);
    game.tell("freeze_tag_reveal", numbers(&[0., 0., 3., 15_000.]));
    let under = freeze(&game);
    assert_eq!(said(&game), alone);
    assert!(under > alone + 20., "{under} under {alone}");
    // The game's ends, and the other keeps its place until it is told again.
    game.wait();
    game.wait();
    assert!(!game.node(SAID).visible && game.node(FREEZE).visible);
    assert_eq!(freeze(&game), under);
    game.tell(
        "freeze_tag_update",
        numbers(&[0., 0., 2., 0., 4000., 0., 0.]),
    );
    assert_eq!(freeze(&game), alone);

    // The paragraph comes over the held one and pushes it down.
    game.tell("mode_notice", vec![true.into()]);
    game.tell("show_pregame", vec![true.into()]);
    let pushed = freeze(&game);
    let paragraph = end(&game, PARAGRAPH);
    assert!(
        pushed > paragraph && pushed > alone,
        "{pushed}, {paragraph}"
    );
    // It goes up with the end of the countdown, alone.
    game.tell("show_pregame", vec![false.into()]);
    assert!(end(&game, PARAGRAPH) < paragraph - 50.);
    assert_eq!(freeze(&game), pushed);
    // Told anew, each takes the place there is now.
    game.say("Again", 1000);
    assert_eq!((said(&game), freeze(&game)), (alone, under));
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
    // The countdown's own line of it is written; the Tab list's waits.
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
