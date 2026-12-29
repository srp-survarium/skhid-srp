//! The player markers' whole interface in one script. Its frames were equal
//! to the converted panels' before those were deleted (the work log,
//! 2026-12-29). The digests hold the picture still while the view under
//! the screens changes. They changed once: since the painter fades a picture
//! at its cut edges too (`Target::fade`), the edges of faded markers differ
//! by 2 of 255 at most.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::Step::{self, Advance, Call};
use skhid_ui::{Movie, Value};

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().map(|&v| Value::Number(v)).collect()
}

fn row(id: u32, fields: &[(&str, Value)]) -> Value {
    let mut map: std::collections::BTreeMap<String, Value> = fields
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect();
    map.insert("id".into(), id.into());
    Value::Object(map)
}

fn rows(list: Vec<Value>) -> Step {
    Call("root.set_player_icons_props", vec![Value::List(list)])
}

fn research(
    own: f64,
    units: &[[f64; 10]],
    contested: &[f64],
    aim: Option<f64>,
    advancing: &[f64],
) -> Step {
    let mut values = vec![own, units.len() as f64];
    for unit in units {
        values.extend(unit);
    }
    values.extend(contested);
    values.extend(aim);
    values.extend(advancing);
    Call("root.research_markers", numbers(&values))
}

fn script() -> Vec<Step> {
    let b = Value::Bool;
    let f = Value::Number;
    let s = |v: &str| Value::String(v.into());
    let place = |x: f64, y: f64, z: f64| vec![("x", f(x)), ("y", f(y)), ("z", f(z))];
    let full = |id: u32, x: f64, y: f64, rgb: u32, a: f64, name_visible: bool| {
        let mut fields = place(x, y, 0.9375);
        fields.extend([
            ("visible", b(true)),
            ("rgb", f(rgb.into())),
            ("a", f(a)),
            ("name_visible", b(name_visible)),
        ]);
        row(id, &fields)
    };
    let mut steps = vec![
        Advance(100),
        Call(
            "root.set_enemy_icon_ids",
            vec![Value::List(numbers(&[2., 3.]))],
        ),
        Call("root.srp_show_enemies", vec![b(false)]),
        Call("root.srp_show_carriers", vec![b(false)]),
    ];
    // Made in the game's order: the icon, its name, then its type.
    for (id, kind, scale, name, ty) in [
        (0u32, 0u32, 1., "Viktor", 0u32),
        (1, 0, 1., "Команда", 4),
        (2, 0, 1., "Player 3", 8),
        (3, 0, 0.5, "Ворог", 13),
        (37, 0, 1., "Battery", 0),
        (40, 1, 0.5, "", 0),
        (41, 1, 1., "", 1),
        (42, 1, 1., "", 3),
        (43, 1, 0.75, "", 4),
        (44, 1, 1., "", 2),
    ] {
        steps.push(Call(
            "root.create_player_icon",
            numbers(&[id.into(), kind.into(), scale]),
        ));
        if kind == 0 {
            steps.push(Call(
                "root.set_player_icon_name",
                vec![f(id.into()), s(name)],
            ));
        }
        steps.push(Call(
            "root.set_player_icon_type",
            numbers(&[id.into(), ty.into()]),
        ));
    }
    let all = |a: f64, name_visible: bool| {
        rows(
            [0u32, 1, 2, 3, 37, 40, 41, 42, 43, 44]
                .into_iter()
                .enumerate()
                .map(|(i, id)| {
                    full(
                        id,
                        116.25 + i as f64 * 110.,
                        186.5 + 35. * i as f64,
                        [0xffffff, 0x80ff40, 0x3399ff][i % 3],
                        a,
                        name_visible,
                    )
                })
                .collect(),
        )
    };
    steps.push(all(240., true));
    steps.extend((0..40).map(|_| Advance(17)));
    // Moves only, as most frames are.
    for k in 0..6 {
        let k = f64::from(k);
        steps.push(rows(
            [0u32, 1, 40, 42]
                .into_iter()
                .map(|id| {
                    let x = 200.5 + k * 13.3 + f64::from(id) * 9.;
                    row(id, &place(x, 300.25 + k * 7.1, 0.5 + k * 0.11))
                })
                .collect(),
        ));
        steps.push(Advance(8));
    }
    // Carry marks, and a name hidden and asked back before it went.
    steps.push(rows(vec![
        row(0, &[("modifier_visible", b(true))]),
        row(
            1,
            &[("modifier_visible", b(true)), ("name_visible", b(false))],
        ),
        row(37, &[("modifier_visible", b(true)), ("visible", b(false))]),
    ]));
    steps.push(Advance(200));
    steps.push(rows(vec![
        row(1, &[("name_visible", b(true))]),
        row(0, &[("name_visible", b(false))]),
    ]));
    steps.extend((0..8).map(|_| Advance(100)));
    steps.push(Call("root.srp_show_carriers", vec![b(true)]));
    steps.push(Advance(17));
    steps.push(rows(vec![
        row(37, &[("visible", b(true))]),
        row(0, &[("modifier_visible", b(false))]),
    ]));
    steps.push(Advance(17));
    steps.push(Call("root.srp_show_carriers", vec![b(false)]));
    steps.push(Advance(17));
    steps.push(Call("root.srp_show_carriers", vec![b(true)]));
    // Frozen places, a name set and a colour sent while frozen, thawed.
    steps.push(Call("root.freeze_tag_markers", numbers(&[3.])));
    steps.push(Advance(17));
    steps.push(Call(
        "root.set_player_icon_name",
        vec![f(1.), s("Frozen one")],
    ));
    steps.push(rows(vec![
        row(
            1,
            &[
                ("rgb", f(f64::from(0xff8800u32))),
                ("name", s("Перейменований")),
            ],
        ),
        row(0, &[("name_visible", b(true))]),
    ]));
    steps.extend((0..7).map(|_| Advance(100)));
    steps.push(Call("root.create_player_icon", numbers(&[5., 0., 1.])));
    steps.push(Call("root.set_player_icon_name", vec![f(5.), s("Late")]));
    steps.push(Call("root.set_player_icon_type", numbers(&[5., 0.])));
    steps.push(Call("root.freeze_tag_markers", numbers(&[34.])));
    steps.push(rows(vec![full(5, 900., 120., 0xffffff, 255., true)]));
    steps.extend((0..7).map(|_| Advance(100)));
    steps.push(Call("root.freeze_tag_markers", numbers(&[0.])));
    steps.push(Advance(17));
    // A replay: the enemies show, red.
    steps.push(Call("root.srp_show_enemies", vec![b(true)]));
    steps.push(all(200., true));
    steps.extend((0..8).map(|_| Advance(100)));
    steps.push(Call("root.srp_show_enemies", vec![b(false)]));
    steps.push(all(128., false));
    steps.push(Advance(300));
    steps.push(all(255., true));
    steps.push(Advance(300));
    // Smoke to grenade and back.
    steps.push(Call("root.set_player_icon_type", numbers(&[42., 0.])));
    steps.push(Call("root.set_player_icon_type", numbers(&[40., 4.])));
    steps.push(Call("root.set_player_icon_type", numbers(&[43., 3.])));
    steps.push(Advance(17));
    // Research: point, on screen, x, y, metres, owner, capturing,
    // progress, milliseconds left, inside.
    let unit = |point: f64, on: f64, x: f64, y: f64, rest: [f64; 5]| {
        let [owner, capturing, progress, left, inside] = rest;
        [
            point, on, x, y, 42., owner, capturing, progress, left, inside,
        ]
    };
    let three = [
        unit(0., 1., 301., 500., [2., 0., 66., 2500., 1.]),
        unit(1., 1., 520.5, 480.25, [0., 1., 80., 2000., 0.]),
        unit(2., 1., 700., 430., [1., 1., 100., 0., 0.]),
    ];
    steps.push(research(
        0.,
        &[
            unit(0., 1., 300., 500., [2., 2., 0., 0., 0.]),
            unit(1., 1., 520.5, 480.25, [0., 1., 37.5, 4000., 1.]),
            unit(2., 0., 0., 0., [1., 0., 0., 0., 0.]),
        ],
        &[],
        None,
        &[],
    ));
    steps.extend((0..5).map(|_| Advance(17)));
    steps.push(research(0., &three, &[1., 0., 0.], Some(0.), &[2., 1., 2.]));
    steps.extend((0..30).map(|_| Advance(33)));
    steps.push(research(0., &three, &[0., 1., 0.], Some(1.), &[0., 2., 2.]));
    steps.extend((0..7).map(|_| Advance(41)));
    // Reversed in the middle of its fade.
    steps.push(research(
        1.,
        &[
            unit(0., 1., 301., 500., [0., 1., 12., 100., 0.]),
            unit(1., 0., 0., 0., [0., 0., 0., 0., 0.]),
            unit(2., 1., 700., 430., [2., 0., 99., 10., 1.]),
        ],
        &[0., 0., 0.],
        Some(0.),
        &[1., 2., 0.],
    ));
    steps.extend((0..12).map(|_| Advance(41)));
    steps.push(research(
        2.,
        &[unit(0., 1., 301., 500., [0., 1., 12., 100., 0.])],
        &[0.],
        Some(1.),
        &[1.],
    ));
    steps.extend((0..12).map(|_| Advance(50)));
    // A mode takes the interface, the key, Faction Wars.
    for (call, args) in [
        ("root.hide_interface", vec![b(true)]),
        ("root.hide_interface", vec![b(false)]),
        ("root.force_interface_hidden", vec![b(true)]),
        ("root.hide_interface", vec![b(true)]),
        ("root.force_interface_hidden", vec![b(true), b(true)]),
        ("root.force_interface_hidden", vec![b(false), b(false)]),
        ("root.hide_interface", vec![b(true)]),
        ("root.force_interface_hidden", vec![b(false)]),
        ("root.hide_interface", vec![b(false)]),
    ] {
        steps.push(Call(call, args));
        steps.push(all(230., true));
        steps.push(Advance(120));
        steps.push(research(
            0.,
            &[unit(1., 1., 520.5, 480.25, [0., 1., 80., 2000., 1.])],
            &[1.],
            Some(0.),
            &[2.],
        ));
        steps.push(Advance(120));
    }
    steps.push(research(0., &[], &[], None, &[]));
    steps.push(Advance(17));
    steps
}

#[test]
fn the_markers_script_draws_what_it_drew() {
    assert_eq!(script().len(), 262);
    for (size, expected) in [
        ((1280, 720), 0x05cf_329a_c45a_68fbu64),
        ((1920, 1080), 0x45c8_934b_765b_68fbu64),
    ] {
        let digest = compare::digest(Movie::PlayerIcons, size, compare::silent, script());
        assert_eq!(digest, expected, "{size:?}: {digest:#018x}");
    }
}
