//! One frame of each movie whose panels are gone, as a number: that it still
//! draws what it drew. The frames of whole scripts were equal to the panels'
//! before those were deleted (the work log, 2026-12-29). What a screen does
//! with its input and its calls is held by the unit tests and by
//! `tests/movies.rs`.
//!
//! With `SKHID_UI_SHOTS=<folder>` the frames are written there. A number is
//! taken anew after its frame was looked at.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::Step::{self, Advance, Call, Input, Set};
use skhid_ui::events::{KeyDescriptor, KeyLocation, LogicalKey, PhysicalKey, PlayerEvent};
use skhid_ui::{Movie, Value};

const SIZE: (u32, u32) = (1920, 1080);

fn draws(movie: Movie, script: Vec<Step>, expected: u64) {
    let digest = compare::last_frame(movie, SIZE, compare::silent, script);
    assert_eq!(digest, expected, "{movie:?}: {digest:#018x}");
}

fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(fields.map(|(key, value)| (key.to_owned(), value)).into())
}

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().map(|&v| Value::Number(v)).collect()
}

/// The form filled in by the game, under the question of leaving it.
#[test]
fn the_login_asks_before_it_exits() {
    let words = object([
        ("login_label", "Увійти".into()),
        ("save_password_str", "Запам'ятати мене".into()),
        ("login_default_text", "Нікнейм".into()),
        ("password_default_text", "Пароль".into()),
        (
            "st_srp_login_account_hint",
            "Обліковий запис створюється під час першого входу".into(),
        ),
        ("exit_game_confirm_text", "Exit the game?".into()),
        ("exit_game_confirm_accept", "Yes".into()),
        ("exit_game_confirm_cancel", "No".into()),
    ]);
    let mut script = vec![
        Advance(40),
        Set("root.login_input.text", "Гравець".into()),
        Set("root.password_input.text", "secret".into()),
        Set("root.save_checkbox.selected", true.into()),
        Call("root.set_localization_data", vec![words]),
        Call("root.set_status", vec!["Offline".into()]),
    ];
    script.extend((0..36).map(|_| Advance(40)));
    let key = KeyDescriptor {
        physical_key: PhysicalKey::Escape,
        logical_key: LogicalKey::Unknown,
        key_location: KeyLocation::Standard,
    };
    script.extend([Input(PlayerEvent::KeyDown { key }), Advance(40)]);
    draws(Movie::LoginMenu, script, 0xf79f6d7ab44eb3c1);
}

/// Three nameplates, one of them carrying, a trap, smoke and two of
/// Research's units.
#[test]
fn the_markers_stand_over_players_and_objects() {
    let mut script = vec![Advance(40)];
    for (id, kind, name, ty) in [
        (0., 0., "Viktor", 0.),
        (1., 0., "Команда", 4.),
        (37., 0., "Battery", 0.),
        (40., 1., "", 1.),
        (42., 1., "", 3.),
    ] {
        script.push(Call("root.create_player_icon", numbers(&[id, kind, 1.])));
        if kind == 0. {
            script.push(Call(
                "root.set_player_icon_name",
                vec![Value::Number(id), name.into()],
            ));
        }
        script.push(Call("root.set_player_icon_type", numbers(&[id, ty])));
    }
    let row = |id: u32, x: f64, rgb: u32| {
        object([
            ("id", id.into()),
            ("x", Value::Number(x)),
            ("y", Value::Number(300.25)),
            ("z", Value::Number(0.9375)),
            ("visible", true.into()),
            ("rgb", rgb.into()),
            ("a", 240u32.into()),
            ("name_visible", (id < 40).into()),
            ("modifier_visible", (id == 1).into()),
        ])
    };
    let rows = vec![
        row(0, 300.5, 0xffffff),
        row(1, 600.25, 0x80ff40),
        row(37, 900., 0x3399ff),
        row(40, 1200., 0xffffff),
        row(42, 1500., 0xffffff),
    ];
    script.push(Call("root.set_player_icons_props", vec![Value::List(rows)]));
    // Own side and the units: the point, on the screen, its place, metres,
    // owner, who captures, progress, the time left, the player inside.
    script.push(Call(
        "root.research_markers",
        numbers(&[
            0., 2., //
            0., 1., 500., 700., 42., 2., 2., 0., 0., 0., //
            1., 1., 1100.5, 680.25, 42., 0., 1., 37.5, 4000., 1.,
        ]),
    ));
    script.extend((0..16).map(|_| Advance(40)));
    draws(Movie::PlayerIcons, script, 0x2fe717a016f45605);
}
