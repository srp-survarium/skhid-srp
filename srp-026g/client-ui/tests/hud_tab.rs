//! The HUD's Tab list beside the converted panels: the teams' names, a full
//! team and a small one, scores that change the order and that are equal, the
//! own name after the rows and before them, who leaves, names alone, and a
//! smaller match after it. The full comparison is owed (HC7 in
//! `docs/notes/native-ui/hud-core.md`).
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::Middle,
    Region,
    Step::{self, Advance, AtOnce, Call, Resize, Set},
    hud_area,
};
use skhid_ui::{Callbacks, Movie, Stage, Value, Viewport};

/// Both columns with their heads and the map's square, over the chat.
fn region(screen: (u32, u32)) -> Vec<Region> {
    vec![hud_area(
        screen,
        (Middle(-680.), 1360.),
        (Middle(-340.), 580.),
    )]
}

fn object(fields: &[(&str, Value)]) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

fn call<const N: usize>(path: &'static str, args: [Value; N]) -> Step {
    Call(path, args.into())
}

/// Place, team (1 the own one), squad and name.
type Player = (u32, u32, u32, &'static str);

const OWN: &str = "[SKH] Hunter";

/// A full team, and four against it.
const FIRST: [Player; 14] = [
    (0, 1, 0, "Wolf"),
    (1, 1, 2, "[SKH] Кіт Баюн"),
    (2, 1, 1, "Łódź"),
    (3, 1, 0, "WWWWWWWWWWWWWWWWWWWWWWWW"),
    (4, 1, 2, OWN),
    (5, 1, 1, "Ящерица с очень длинным именем"),
    (6, 1, 0, "[BOT] Adam"),
    (7, 1, 0, "[ab] i"),
    (8, 1, 0, "zed"),
    (9, 1, 0, "[AB] a name of a clan's player"),
    (10, 2, 0, "Raven"),
    (11, 2, 3, "[xy] Fox"),
    (12, 2, 3, "Крук"),
    (13, 2, 7, "[] odd"),
];

/// Fewer in both.
const SECOND: [Player; 5] = [
    (0, 2, 0, "Raven"),
    (1, 1, 0, OWN),
    (2, 1, 4, "Wolf"),
    (3, 2, 5, "Fox"),
    (4, 2, 0, "WWWWWWWWWWWWWWWWWWWWWWWW"),
];

fn list(players: &[Player]) -> Step {
    let rows: Vec<Value> = players
        .iter()
        .map(|&(id, team, squad, name)| {
            object(&[
                ("id", id.into()),
                ("team", team.into()),
                ("ping", 66u32.into()),
                ("rank", 0u32.into()),
                ("artifacts", 0u32.into()),
                ("name", name.into()),
                ("squad_id", squad.into()),
                ("squad_state", u32::from(squad != 0).into()),
            ])
        })
        .collect();
    call("root.list_set_players", [rows.into()])
}

fn score(id: u32, points: f64, kills: u32, deaths: u32) -> Step {
    let row = object(&[
        ("id", id.into()),
        ("kills", kills.into()),
        ("deaths", deaths.into()),
        ("rank", Value::Number(points)),
        ("ping", 66u32.into()),
        ("artifacts", 0u32.into()),
    ]);
    call("root.list_update_player", [row])
}

fn online(name: &str, online: bool) -> Step {
    call("root.set_online_player", [name.into(), online.into()])
}

fn tab(held: bool) -> Step {
    call("root.show_player_list", [held.into()])
}

/// All but "Hide player scores" as they are by default.
fn scores_hidden(hidden: bool) -> Step {
    let [on, off] = [u32::from(hidden), 0].map(Value::from);
    call(
        "root.srp_hud_options",
        [off.clone(), on, off.clone(), off.clone(), off],
    )
}

fn names(ours: &str, theirs: &str) -> [Step; 3] {
    [
        Set("root.player_list.players.team1.text", ours.into()),
        Set("root.player_list.players.team2.text", theirs.into()),
        Set(
            "root.player_list.players.team2.textColor",
            0xC8_3232u32.into(),
        ),
    ]
}

fn start(players: &[Player], ours: &str, theirs: &str) -> Step {
    let mut steps = vec![Call("root.reset", vec![])];
    steps.extend(names(ours, theirs));
    steps.push(list(players));
    AtOnce(steps)
}

/// What hides or shows the scores, and a score in each team after it. The
/// movie's names are a hair too narrow until their rows are drawn a second
/// time.
fn settled(word: Step, ours: Step, theirs: Step) -> Step {
    AtOnce(vec![word, Advance(37), ours, theirs])
}

/// Each word of the game with the movie's frame after it, as the game draws
/// them: the movie writes a row's name one frame after the rest of the row.
fn smoke() -> Vec<Step> {
    let words = [
        // The movie lays its parts out at its first frame.
        Advance(37),
        start(&FIRST, "Команда \"Альфа\"", "Omega"),
        // Ten equal rows, before the own name came.
        tab(true),
        call("root.set_local_player", [OWN.into()]),
        // To the top, and an equal one after it.
        score(5, 120., 3, 1),
        score(2, 120., 3, 1),
        // Of equal points the kills say it, then the deaths.
        score(4, 120., 4, 0),
        score(8, 120., 3, 2),
        score(8, 120., 3, 2),
        score(0, -40., 0, 11),
        score(12, 65., 2, 0),
        score(13, 65., 2, 0),
        online("[SKH] Кіт Баюн", false),
        online("Raven", false),
        online("Raven", true),
        // Whoever left still has a score.
        score(1, 1500., 31, 12),
        settled(
            scores_hidden(true),
            score(6, 10., 0, 0),
            score(11, 10., 0, 1),
        ),
        score(9, 2000., 40, 3),
        settled(
            scores_hidden(false),
            score(6, 90., 1, 0),
            score(10, 5., 0, 0),
        ),
        Resize(1280, 720),
        score(3, 90., 1, 1),
        Resize(1920, 1080),
        tab(false),
        // The own name is known now, and more than half the rows are empty.
        start(&SECOND, "Ours", "Theirs"),
        tab(true),
        score(2, 5., 0, 0),
        score(4, 5., 1, 0),
        call("root.hide_interface", [true.into()]),
        call("root.hide_interface", [false.into()]),
    ];
    words
        .into_iter()
        .map(|word| AtOnce(vec![word, Advance(37)]))
        .collect()
}

#[test]
fn the_tab_list_answers_every_message_as_the_movies() {
    let sizes = [(1920, 1080)];
    let outcome = compare::against_panels_in(Movie::Hud, &sizes, region, compare::silent, smoke);
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, smoke().len());
}

struct Silent;

impl Callbacks for Silent {
    fn call(&self, _: &str, _: &[Value]) -> Value {
        Value::Undefined
    }
}

/// Not compared: the movie's names differ by hairs in Blackout (HC7 in the
/// notes).
#[test]
fn blackout_shows_names_only_whatever_the_setting() {
    let bytes = &support::live_movies(&[Movie::Hud])[&Movie::Hud];
    let size = Viewport::new(1920, 1080).unwrap();
    let mut screen = Stage::open_in_work(Movie::Hud, bytes, size, Silent).unwrap();
    let mut shows_scores = |word: Step| {
        let Call(path, args) = word else {
            panic!("not a call");
        };
        screen.invoke(path, args).unwrap();
        let row = "interface.tab_list.art.players.team1list.rows.row";
        ["ui_rank", "ui_kills", "ui_deaths"].map(|column| {
            let column = screen.node(&format!("{row}.{column}")).unwrap();
            column.visible
        })
    };
    let blackout = |on: bool| call("root.force_interface_hidden", [on.into()]);
    assert_eq!(shows_scores(list(&FIRST)), [true; 3]);
    assert_eq!(shows_scores(blackout(true)), [false; 3]);
    assert_eq!(shows_scores(scores_hidden(false)), [false; 3]);
    assert_eq!(shows_scores(blackout(false)), [true; 3]);
    shows_scores(scores_hidden(true));
    assert_eq!(shows_scores(blackout(false)), [false; 3]);
}
