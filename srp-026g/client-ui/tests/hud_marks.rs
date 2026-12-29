//! A smoke test of what the modes mark on the HUD's corner map and Tab map:
//! each mode's marks once, beside the converted panels, over the regions of
//! the two maps. The full comparison is owed (HM5 in the notes).
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Middle, Start},
    Region,
    Step::{self, Advance, Call, Resize},
    hud_area,
};
use skhid_ui::{Movie, Value};

const SIZE: (u32, u32) = (1920, 1080);

/// Kept off the movie's picture. The use prompt lies over the Tab map and is
/// not written yet. The rest is the dot of the player whose view it is, which
/// has no picture but the artefact's ring, drawn there a second time 4 units
/// beside the one on the arrow. The screen draws one.
const UNSEEN: [&str; 3] = [
    "contextInfo",
    "minimap._objects.5",
    "player_list.minimap._objects.5",
];

fn row(fields: &[(&str, Value)]) -> Value {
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

fn told(path: &'static str, values: &[f64]) -> Step {
    Call(path, values.iter().map(|&v| Value::Number(v)).collect())
}

/// The match's players: a place, where they stand, and the name. The first
/// two lie over one another, and place 5 is the player whose view it is.
const PLAYERS: [(u32, f64, f64, &str); 5] = [
    (1, -8., 32., "Wolf"),
    (2, -5.5, 33.6, "Lynx"),
    (3, 26., 12., "Łódź"),
    (5, 9., 24., "Hunter"),
    (11, 33.3, 37., "Fox"),
];

fn roster() -> Step {
    let rows = PLAYERS.map(|(id, _, _, name)| {
        row(&[
            ("id", id.into()),
            ("team", (if id < 10 { 1u32 } else { 2 }).into()),
            ("ping", 66.into()),
            ("rank", 30.into()),
            ("artifacts", 0.into()),
            ("name", name.into()),
            ("squad_id", 0.into()),
            ("squad_state", 0.into()),
        ])
    });
    call("root.list_set_players", [Value::List(rows.into())])
}

/// A match of this type with Tab held, `marks`, and a tick of the game: the
/// own player, then everyone.
fn a_match(game_type: u32, marks: impl IntoIterator<Item = Step>) -> Vec<Step> {
    let players = PLAYERS.map(|(id, x, y, _)| {
        row(&[
            ("player_id", id.into()),
            ("team", u32::from(id >= 10).into()),
            ("player_pos_x", Value::Number(x)),
            ("player_pos_y", Value::Number(y)),
            ("player_rotation_in_rad", Value::Number(0.3)),
            ("is_local_player", (id == 5).into()),
            ("is_carrying_item", false.into()),
            ("is_squad_player", (id == 3).into()),
        ])
    });
    let mut steps = vec![
        Call("root.reset", vec![]),
        call("root.set_game_type", [game_type.into()]),
        call(
            "root.set_minimap_props",
            [row(&[("map", "level_01".into())])],
        ),
        call("root.show_player_list", [true.into()]),
    ];
    steps.extend(marks);
    steps.extend([
        told("root.update_local_player", &[9., 24., 0.6, 0.]),
        call("root.update_players", [Value::List(players.into())]),
        Advance(37),
    ]);
    steps
}

/// Three units: taken by the own team, the enemy's and past the corner map's
/// edge, and the own one that the enemy drains.
const UNITS: [f64; 35] = [
    0., 12., 30., 100., 3., //
    0., -12., 7., 2., 0., 63., 1., 0., 0., //
    1., 95., -51., 1., 1., 100., 0., 0., 0., //
    2., -9., 13., 0., 1., 47., 0., 2., 0., //
    7000., 0., 5000.,
];

/// The viewed player has the artefact.
const HUNT: [f64; 30] = [
    0., 1., 2., 5., 4., 0., 0., 0., 512_000., 900_000., 0., 0., 5., 0., 4., 2., 0., 0., 5., 0., 1.,
    8600., 20_000., 2., 0., -26., 22., 1., 80., -46.,
];

/// One lies near, one past the edge, and an enemy has the third.
const CATCH: [f64; 18] = [
    12., 40., 180., 2., 60_000., 20., 21., 45_500., 90., 99., 30_500., 0., 0., 0., 1., 11., 0., 0.,
];

fn session() -> Vec<Step> {
    let mut steps = vec![
        Advance(37),
        call("root.set_minimap_position", [1.into()]),
        told("root.srp_hud_options", &[0., 0., 0., 1., 1.]),
        roster(),
    ];
    steps.extend(a_match(5, [told("root.research_update", &UNITS)]));
    steps.extend(a_match(13, [told("root.artefact_hunt_update", &HUNT)]));
    steps.extend([Resize(1280, 720), Advance(37), Resize(SIZE.0, SIZE.1)]);
    steps.extend(a_match(19, [told("root.catch_battery_update", &CATCH)]));
    // Places 1, 5 and 11 are frozen, and the enemy among them is revealed.
    let frozen = call("root.freeze_tag_rows", [0b1000_0010_0010.into()]);
    let revealed = call("root.freeze_tag_revealed", [0b1000_0000_0000.into()]);
    steps.extend(a_match(12, [frozen, revealed]));
    let war = call("root.force_interface_hidden", [true.into(), true.into()]);
    steps.extend(a_match(2, [war]));
    steps
}

/// The corner map with what stands on its edge, left of the Tab list, and the
/// Tab map between the list's two columns.
fn maps(screen: (u32, u32)) -> Vec<Region> {
    vec![
        hud_area(screen, (Start(0.), 298.), (End(-380.), 380.)),
        hud_area(screen, (Middle(-237.), 497.), (Middle(-262.), 522.)),
    ]
}

#[test]
fn each_modes_marks_are_the_movies() {
    let outcome = compare::against_panels_without(
        Movie::Hud,
        &UNSEEN,
        &[SIZE],
        maps,
        compare::silent,
        session,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, session().len());
}
