//! The HUD's tasks beside the converted panels: every message of theirs,
//! one to three tasks of each kind, what they ask for with Tab, and the
//! kill feed that moves under them. The full comparison is owed (HC12 in
//! `docs/notes/native-ui/hud-core.md`).
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Start},
    Region,
    Step::{self, Advance, Call, Resize},
    hud_area,
};
use skhid_ui::{Movie, Value};

/// The tasks with their texts, and the feed under three of them, right of
/// the Tab list's columns, which are not written.
fn regions(screen: (u32, u32)) -> Vec<Region> {
    vec![
        hud_area(screen, (End(-700.), 700.), (Start(0.), 330.)),
        hud_area(screen, (End(-280.), 280.), (Start(330.), 150.)),
    ]
}

fn object(fields: &[(&str, Value)]) -> Value {
    Value::Object(
        fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

fn flag(path: &'static str, on: bool) -> Step {
    Call(path, vec![on.into()])
}

/// Icon, how far, how far it must be, whether that is a share, and what it
/// asks for.
type Task = (u32, f32, f32, bool, &'static str);

fn tasks(tasks: &[Task]) -> Step {
    let rows: Vec<Value> = tasks
        .iter()
        .map(|&(icon, done, of, share, goal)| {
            object(&[
                ("faction_id", 1u32.into()),
                ("quest_icon", icon.into()),
                ("current_progress", Value::Number(done.into())),
                ("required", Value::Number(of.into())),
                ("is_ratio", share.into()),
                ("tasks", vec![object(&[("text", goal.into())])].into()),
            ])
        })
        .collect();
    Call("root.set_quests_progress", vec![rows.into()])
}

fn suicide() -> Step {
    let number = |n: u32| Value::from(n);
    Call(
        "root.add_log_message",
        vec![object(&[
            ("action_id", number(2)),
            ("who_name", "Hunter".into()),
            ("who_team", number(1)),
            ("victim_name", "".into()),
            ("victim_team", number(1)),
            ("object_icon", number(11)),
            ("extra_icon", number(3)),
            ("mastery_icon", number(0)),
            ("penetration_icon", number(0)),
            ("ricochet_icon", number(0)),
            ("pain_icon", number(0)),
        ])],
    )
}

const HEADSHOTS: &str = "Убити ворогів пострілом у голову: 6";
const RATIO: &str = "Виграти бій, маючи співвідношення убивств до смертей не менш як 1.1";
const ACCURACY: &str = "Win a match with accuracy rate higher than 15%";

fn smoke() -> Vec<Step> {
    let tab = |held| flag("root.show_player_list", held);
    vec![
        // The movie lays its parts out at its first frame.
        Advance(37),
        Call("root.reset", vec![]),
        suicide(),
        // Hidden by the setting they move the feed all the same.
        tasks(&[(6, 0., 6., false, HEADSHOTS)]),
        tab(true),
        tab(false),
        flag("root.show_quests_progress", true),
        Call("root.set_quests_alpha", vec![Value::Number(0.8)]),
        Advance(37),
        tasks(&[(6, 1., 6., false, HEADSHOTS)]),
        tasks(&[(6, 6., 6., false, HEADSHOTS), (1, 0., 1.1, true, RATIO)]),
        Advance(37),
        tab(true),
        tasks(&[
            (6, 4., 6., false, HEADSHOTS),
            (1, 2. / 3., 1.1, true, RATIO),
            (8, 100. / 14., 15., true, ACCURACY),
        ]),
        Advance(37),
        suicide(),
        tasks(&[
            (3, 1., 1., false, "Win a match without losing batteries "),
            (1, 3., 1.1, true, RATIO),
            (8, 100. / 3., 15., true, ACCURACY),
        ]),
        tab(false),
        Advance(37),
        Resize(1280, 720),
        tab(true),
        Advance(37),
        tab(false),
        Resize(1920, 1080),
        flag("root.hide_interface", true),
        tasks(&[(10, 7., 15., false, "Убити ворогів за бій: 15")]),
        flag("root.hide_interface", false),
        Call("root.set_quests_alpha", vec![Value::Number(1.)]),
        tasks(&[]),
        tab(true),
        tab(false),
        tasks(&[(14, 2., 3., false, "Kill enemies using melee: 3")]),
        // The next match begins with the last one's.
        Call("root.reset", vec![]),
        Advance(37),
    ]
}

#[test]
fn the_tasks_answer_every_message_as_the_movies() {
    let sizes = [(1920, 1080)];
    let outcome = compare::against_panels_in(Movie::Hud, &sizes, regions, compare::silent, smoke);
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, smoke().len());
}
