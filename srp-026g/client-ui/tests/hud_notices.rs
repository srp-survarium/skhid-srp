//! The modes' notices beside the converted panels: the paragraph of a mode,
//! the game's short message, Freeze Tag's and its line in the use prompt, and
//! the black between two rounds, each state once. The full comparison is owed
//! (HM4 in `docs/notes/native-ui/hud-modes.md`).
//!
//! The viewed player never freezes here: the screen cannot ask the game for
//! the sound of it yet, and the panels do.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Middle},
    Region,
    Step::{self, Advance, AtOnce, Call, Resize},
    around, hud_area,
};
use skhid_ui::{Movie, Value};

const TEXTS: [(&str, &str); 10] = [
    (
        "st_srp_hud_freeze_start",
        "Freeze Tag\nA lethal hit freezes. Freeze the whole enemy team to win the round.\n\
         Stand next to a frozen teammate to thaw them.",
    ),
    (
        "st_srp_hud_blackout_start",
        "Блэкаут\nНесите батареи к устройству своей команды.\nИнтерфейс и маркеры попаданий \
         скрыты. Удерживайте Tab, чтобы увидеть боезапас и здоровье.",
    ),
    ("st_srp_hud_freeze_thawing", "Thawing teammate…"),
    ("st_final_countdown", "Awaiting match start:"),
    ("st_srp_hud_freeze_lose", "Defeat"),
    (
        "st_srp_hud_freeze_round_win",
        "Runda wygrana. Następna za %1$s s.",
    ),
    (
        "st_srp_hud_freeze_reveal_enemy",
        "Last enemy revealed in %1$s s",
    ),
    (
        "st_srp_hud_freeze_reveal_teammate",
        "Ваш последний союзник будет раскрыт через %1$s с",
    ),
    (
        "st_srp_hud_freeze_revealed_enemy",
        "Last enemy revealed on the map",
    ),
    (
        "st_srp_hud_freeze_revealed_teammate",
        "Your last teammate is revealed on the map",
    ),
];

/// All but the chat's box, whose art is never quite empty.
fn regions(screen: (u32, u32)) -> Vec<Region> {
    let chat = hud_area(screen, (Middle(-275.), 550.), (End(-280.), 135.));
    around(screen, &[chat])
}

fn numbers(path: &'static str, values: &[f64]) -> Step {
    Call(path, values.iter().map(|&n| Value::Number(n)).collect())
}

fn flag(path: &'static str, flag: bool) -> Step {
    Call(path, vec![flag.into()])
}

fn line(path: &'static str, text: &str) -> Step {
    Call(path, vec![text.into()])
}

fn say(text: &str, size: u32, down: u32, ms: u32) -> Step {
    let args = vec![text.into(), size.into(), down.into(), ms.into()];
    Call("root.set_parameterized_message", args)
}

/// Freeze Tag's state: the thaw under way, the round's status, and what is
/// left of its time.
fn freeze(thaw: f64, status: f64, left: f64, whole: f64) -> Step {
    let state = [0., thaw, status, left, 4000., 0., whole];
    numbers("root.freeze_tag_update", &state)
}

/// Each side's last one and the time until he is revealed.
fn reveal(own: [f64; 2], enemy: [f64; 2]) -> Step {
    numbers("root.freeze_tag_reveal", &[own, enemy].concat())
}

/// A match's start as the game tells it, counted down or joined late, to its
/// first picture.
fn start(game_type: f64, forced: bool, countdown: bool) -> Step {
    let mut steps = vec![
        Call("root.reset", vec![]),
        numbers("root.set_game_type", &[game_type]),
    ];
    match game_type {
        2. => steps.push(numbers("root.set_artifacts_required", &[3.])),
        4. => steps.push(numbers("root.set_tickets_required", &[150.])),
        _ => {}
    }
    steps.extend([
        flag("root.mode_notice", true),
        flag("root.show_game_info", true),
        flag("root.force_interface_hidden", forced),
    ]);
    if game_type == 12. {
        steps.push(numbers("root.freeze_tag_score", &[1., 2., 5.]));
        steps.push(freeze(0., 0., 0., 0.));
    }
    steps.push(flag("root.show_pregame", countdown));
    steps.push(if countdown {
        line("root.set_pregame", "Awaiting match start: 00:05")
    } else {
        line("root.set_match_time", "12:34")
    });
    let points = if game_type == 4. {
        [150., 149.]
    } else {
        [1., 2.]
    };
    steps.push(numbers("root.set_game_progress", &points));
    steps.push(Advance(37));
    AtOnce(steps)
}

fn play() -> Step {
    AtOnce(vec![
        flag("root.show_pregame", false),
        line("root.set_match_time", "15:00"),
    ])
}

/// The movie's frame comes before the clock of its step moves: what ends by
/// then goes with the next step.
fn seconds(count: usize) -> Step {
    AtOnce((0..count).map(|_| Advance(1000)).collect())
}

fn smoke() -> Vec<Step> {
    let texts = TEXTS.map(|(key, text)| (key.to_owned(), text.into()));
    let texts = Value::Object(texts.into());
    vec![
        // The movie lays its parts out at its first frame.
        Advance(37),
        Call("root.set_localization_data", vec![texts]),
        // The game's message alone, coming in and up.
        say("Free for All: first to 30 kills", 33, 20, 1000),
        Advance(259),
        Advance(370),
        // The paragraph comes under the countdown, over the message.
        start(12., false, true),
        Advance(37),
        say("Onyx: you take less damage for %s s.", 33, 20, 3000),
        Advance(518),
        // It goes up with the countdown's end, and the message stays.
        play(),
        Advance(37),
        // Freeze Tag's under the game's, and told over itself.
        reveal([0., 0.], [3., 15_000.]),
        Advance(259),
        reveal([2., 9000.], [3., 0.]),
        Advance(518),
        Resize(1280, 720),
        Advance(37),
        Resize(1920, 1080),
        Advance(37),
        // The game's is over, and Freeze Tag's keeps its place.
        seconds(4),
        // A round's verdict with its seconds.
        freeze(0., 4., 3000., 3000.),
        Advance(518),
        freeze(0., 4., 1900., 3000.),
        // The black falls while the verdict goes.
        freeze(0., 7., 700., 1000.),
        Advance(259),
        freeze(0., 7., 0., 1000.),
        freeze(0., 8., 4750., 5000.),
        freeze(0., 8., 4200., 5000.),
        // A thaw in the prompt, then the game's own line.
        freeze(2000., 0., 0., 0.),
        freeze(0., 0., 0., 0.),
        // The match's end, once the paragraph has been read.
        seconds(20),
        freeze(0., 2., 0., 0.),
        // The resynchronisation's, lower and larger.
        say("Time was resynchronized: %s s", 66, 50, 1500),
        Advance(518),
        // The next match has the game's message still, and nothing of
        // Freeze Tag's.
        start(4., false, false),
        seconds(3),
        // Joined late, with the interface held and the paragraph over it.
        start(2., true, false),
        say("The battery is charged!", 33, 20, 3000),
        Advance(518),
        seconds(11),
    ]
}

#[test]
fn the_notices_are_the_movies() {
    let sizes = [(1920, 1080)];
    let outcome = compare::against_panels_in(Movie::Hud, &sizes, regions, compare::silent, smoke);
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, smoke().len());
}
