use match_place::Place;

use super::*;
use crate::tables::Point;
use crate::{Command, Layout, PointRow, Scenery, SceneryKind, SceneryRow, Tables};

/// A moonlit night, a dark one and a day, by the knobs a level reads.
fn rows() -> [LightRow; 3] {
    let night = |blue: f32, probes: f32, turn: f32| {
        LightRow::default()
            .with(Knob::MoonBlue, blue)
            .and_then(|row| row.with(Knob::MoonGreen, blue * 0.6))
            .and_then(|row| row.with(Knob::MoonRed, blue * 0.4))
            .and_then(|row| row.with(Knob::MoonStrength, 2.0))
            .and_then(|row| row.with(Knob::Probes, probes))
            .and_then(|row| row.with(Knob::MoonTurn, turn))
            .unwrap()
    };
    let day = night(1.0, 1.0, 68.0).with(Knob::MoonRed, 1.0).and_then(|row| row.with(Knob::MoonGreen, 0.92)).unwrap();
    [night(0.11, 0.22, 141.0), night(0.0, 0.03, 200.0), day]
}

fn tables() -> Tables {
    let lamp = Point::at([10.0, 1.0, 0.0], 0.0).unwrap();
    let scenery = [Scenery { point: PointRow::default(), kind: SceneryKind::Lamp, starts_second: false }];
    Tables::of(Default::default(), &[lamp], &[Default::default()], &[])
        .and_then(|tables| tables.with_scenery(&scenery))
        .and_then(|tables| tables.with_lights(&rows()))
        .unwrap()
}

const DARK: Relight = Relight { to: LightIndex(1), over_s: 45 };
const DAY: Relight = Relight { to: LightIndex(2), over_s: 10 };

fn send(state: &mut State, tables: &Tables, at: u32, command: Command) {
    for value in command.values() {
        state.step(tables, at, Place::new(0).unwrap(), value);
    }
}

#[test]
fn a_moon_under_the_horizon_is_kept_as_written_and_no_knob_goes_past_its_range() {
    let under = LightRow::default().with(Knob::MoonHeight, -1.5).unwrap();
    assert_eq!(under.get(Knob::MoonHeight), -1.5);
    assert_eq!(LightRow::decode(&under.encode()), Some(under));
    assert_eq!(LightRow::default().with(Knob::MoonHeight, -30.1), None);
    assert_eq!(LightRow::default().with(Knob::MoonBlue, -0.001), None);
}

#[test]
fn a_world_begins_with_the_first_light_and_a_mission_without_lights_has_the_maps_own_sky() {
    let tables = tables();
    assert_eq!(State::EMPTY.sky(&tables, 1_000), Some(Sky::of(rows()[0])));
    assert_eq!(State::EMPTY.light(), None);
    let none = Tables::of(Default::default(), &[Default::default()], &[Default::default()], &[]).unwrap();
    assert_eq!(State::EMPTY.sky(&none, 1_000), None);
    assert_eq!(State::EMPTY.light_at(&none, &[], 1_000, [0.0; 3]).sky, DAY_LEVEL);
}

#[test]
fn a_fade_goes_evenly_over_its_time_at_every_tick_length() {
    let tables = tables();
    for tick in [20, 25] {
        let mut state = State::EMPTY;
        send(&mut state, &tables, 5_000, Command::Light(DARK));
        let mut before = sky_level(&state.sky(&tables, 5_000).unwrap());
        assert!(before > MOONLIT_LEVEL);
        let mut now = 5_000;
        while now < 50_000 {
            now += tick;
            let level = sky_level(&state.sky(&tables, now).unwrap());
            // never brighter again, and no step that an eye would see
            assert!(level <= before && before - level < 0.001, "at {now} ms: {before} to {level}");
            before = level;
        }
        assert_eq!(state.sky(&tables, 50_000), Some(Sky::of(rows()[1])));
        assert!(before < MOONLIT_LEVEL);
    }
}

#[test]
fn what_the_engine_reckons_anew_changes_at_once_and_an_amount_of_light_evenly_in_its_root() {
    let tables = tables();
    let mut state = State::EMPTY;
    send(&mut state, &tables, 0, Command::Light(DARK));
    let half = state.sky(&tables, 22_500).unwrap();
    // the air is reckoned anew: the other's from the first frame
    assert_eq!(half.get(Knob::Air), Sky::of(rows()[1]).get(Knob::Air));
    assert!((half.get(Knob::MoonBlue) - 0.055).abs() < 1e-3);
    let root = (0.22_f32.sqrt() + 0.03_f32.sqrt()) / 2.0;
    assert!((half.get(Knob::Probes) - root * root).abs() < 1e-3);
}

#[test]
fn a_moon_goes_to_its_new_place_evenly_and_the_shorter_way_round() {
    let at = |height: f32, turn: f32| {
        Sky::of(LightRow::default().with(Knob::MoonHeight, height).and_then(|row| row.with(Knob::MoonTurn, turn)).unwrap())
    };
    let place = |sky: Sky| (sky.get(Knob::MoonHeight), sky.get(Knob::MoonTurn));
    let (dark, dawn) = (at(35.0, 141.0), at(-2.0, 180.0));
    assert_eq!(place(dark.toward(dawn, 0.0)), (35.0, 141.0));
    assert_eq!(place(dark.toward(dawn, 0.5)), (16.5, 160.5));
    assert_eq!(place(dark.toward(dawn, 1.0)), (-2.0, 180.0));
    // no step of the way is larger than its share of the whole
    let mut before = dark;
    for step in 1..=255 {
        let sky = dark.toward(dawn, step as f32 / 255.0);
        assert!((sky.get(Knob::MoonHeight) - before.get(Knob::MoonHeight)).abs() < 0.15);
        assert!((sky.get(Knob::MoonTurn) - before.get(Knob::MoonTurn)).abs() < 0.16);
        before = sky;
    }
    // over north, not back through the south
    assert_eq!(place(at(10.0, 350.0).toward(at(10.0, 30.0), 0.5)).1, 10.0);
    assert_eq!(place(at(10.0, 30.0).toward(at(10.0, 350.0), 0.25)).1, 20.0);
    assert_eq!(place(at(10.0, 30.0).toward(at(10.0, 350.0), 0.75)).1, 0.0);
}

#[test]
fn a_fade_that_is_left_goes_on_from_where_it_was() {
    let tables = tables();
    let mut state = State::EMPTY;
    send(&mut state, &tables, 0, Command::Light(DARK));
    let there = state.sky(&tables, 18_000).unwrap();
    send(&mut state, &tables, 18_000, Command::Light(DAY));
    let after = state.sky(&tables, 18_000).unwrap();
    for knob in [Knob::MoonBlue, Knob::Probes, Knob::MoonStrength] {
        assert!((after.get(knob) - there.get(knob)).abs() < 2e-3, "{knob:?}");
    }
    assert_eq!(state.sky(&tables, 28_000), Some(Sky::of(rows()[2])));
}

#[test]
fn the_light_is_kept_in_the_world_and_a_restart_takes_it_back_to_the_first() {
    let tables = tables();
    let mut state = State::EMPTY;
    send(&mut state, &tables, 1_000, Command::Light(DARK));
    assert!(state.has(Command::Light(DARK)) && !state.has(Command::Light(DAY)));
    // the same light told again goes on as it went
    send(&mut state, &tables, 9_000, Command::Light(DARK));
    assert_eq!(state.sky(&tables, 46_000), Some(Sky::of(rows()[1])));
    let came_back = State::decode(Layout::NOW, &state.encode()).unwrap();
    assert_eq!(came_back, state);
    send(&mut state, &tables, 50_000, Command::Restart { nth: 1, from: PointRow::FIRST });
    assert_eq!(state.light(), None);
    // and the server says which stood at the checkpoint, with no fade
    let stood = Relight { over_s: 0, ..DARK };
    send(&mut state, &tables, 50_100, Command::Light(stood));
    assert_eq!(state.sky(&tables, 50_100), Some(Sky::of(rows()[1])));
}

#[test]
fn only_the_maps_own_lights_that_a_player_sees_light_a_man() {
    // The mission's lamp stands at x 10 and its fire at x 30.
    let lamp = Point::at([10.0, 1.0, 0.0], 0.0).unwrap();
    let fire = Point::at([30.0, 0.0, 0.0], 0.0).unwrap();
    let scenery = [(0, SceneryKind::Lamp), (1, SceneryKind::Fire)].map(|(point, kind)| Scenery {
        point: PointRow::new(point).unwrap(),
        kind,
        starts_second: false,
    });
    let tables = Tables::of(Default::default(), &[lamp, fire], &[Default::default()], &[])
        .and_then(|tables| tables.with_scenery(&scenery))
        .unwrap();
    let map = |x, source| MapLight { at: [x, 1.0, 0.0], reach_m: 6.0, source };
    // The map's lamp at the mission's, another far off, a hearth at the fire, and one with no fire by it.
    let map = [
        map(10.5, LightSource::Lamp(0)),
        map(50.0, LightSource::Lamp(1)),
        map(30.0, LightSource::Hearth(0)),
        map(70.0, LightSource::Hearth(1)),
    ];
    let mut state = State::EMPTY;
    let at = |state: &State, x: f32| state.light_at(&tables, &map, 0, [x, 1.0, 0.0]).lamps;
    assert!(at(&state, 10.5) > 0.99 && at(&state, 30.0) > 0.99 && at(&state, 50.0) > 0.99);
    // A fire lights to its real range, 6 m, and a hearth without a fire not at all.
    assert!(at(&state, 35.0) > 0.0 && at(&state, 36.5) == 0.0 && at(&state, 70.0) == 0.0);
    for row in [0, 1] {
        state.turn(SceneryRow::new(row).unwrap(), true);
    }
    assert_eq!([10.5, 30.0].map(|x| at(&state, x)), [0.0; 2], "switched off and put out");
    assert!(at(&state, 50.0) > 0.99, "the other lamp is on");
}

#[test]
fn a_light_comes_through_the_options_and_a_value_out_of_its_range_is_refused() {
    let tables = tables();
    let mut run = Vec::new();
    tables.write(|bytes| run.extend_from_slice(bytes));
    assert_eq!(Tables::read(&run).map(|(tables, _)| tables), Some(tables));
    let row = rows()[0].encode();
    assert_eq!(LightRow::decode(&row), Some(rows()[0]));
    assert_eq!(LightRow::decode(&row[..row.len() - 2]), None);
    assert_eq!(LightRow::decode(&[0xFF; LightRow::BYTES]), None);
    assert_eq!(LightRow::default().with(Knob::FogDensity, 1.5), None);
    assert_eq!(LightRow::default().with(Knob::Stars, f32::NAN), None);
}

fn around(probes: f32, shine: f32) -> Option<Black> {
    let row = LightRow::default().with(Knob::Probes, probes).and_then(|row| row.with(Knob::Shine, shine));
    black_fault(&Sky::of(row.unwrap()))
}

#[test]
fn a_light_that_would_print_dull_things_black_or_leave_the_shine_alone_has_a_fault() {
    assert_eq!(around(LEAST_PROBES, 0.016), None);
    assert_eq!(around(0.029, 0.016), Some(Black::TooLittleAround));
    assert_eq!(around(0.04, 0.028), None);
    assert_eq!(around(0.04, 0.03), Some(Black::ShineAlone));
    // By day the map's own shine stands as high as its matt light.
    assert_eq!(around(1.0, 1.0), None);
}

#[test]
fn a_mist_takes_the_hours_fog_colour_and_is_never_brighter_than_the_map_has_it() {
    let own = [0.44, 0.65, 0.62];
    assert_eq!(mist_colour(own, [0.005, 0.008, 0.015]), [0.005, 0.008, 0.015]);
    assert_eq!(mist_colour(own, [f32::INFINITY; 3]), own);
    assert_eq!(mist_colour(own, [1.0, 0.5, 0.7]), [0.44, 0.5, 0.62]);
}

#[test]
fn a_sheet_of_mist_takes_the_fog_colour_lifted_and_is_never_brighter_than_the_map_has_it() {
    let own = [0.52, 0.626, 0.634];
    let fog = [0.001, 0.002, 0.004];
    for kind in [SheetKind::Mist, SheetKind::Danger] {
        assert_eq!(sheet_colour(own, [f32::INFINITY; 3], kind), own);
        assert_eq!(sheet_colour(own, [1.0, 0.5, 0.01], kind), [own[0], own[1], 0.01 * SHEET_LIFT]);
    }
    assert_eq!(sheet_colour(own, fog, SheetKind::Mist), fog.map(|colour| colour * SHEET_LIFT));
}

#[test]
fn a_sign_of_danger_is_never_under_its_least_colour_and_a_lighter_hour_is_above_it() {
    let own = [0.52, 0.626, 0.634];
    assert_eq!(sheet_colour(own, [0.0; 3], SheetKind::Danger), DANGER_LEAST);
    assert_eq!(sheet_colour(own, [0.0; 3], SheetKind::Mist), [0.0; 3]);
    let moonlit = [0.0042, 0.0046, 0.0071];
    assert_eq!(sheet_colour(own, moonlit, SheetKind::Danger), sheet_colour(own, moonlit, SheetKind::Mist));
}

#[test]
fn water_has_as_much_light_as_the_hour_has_of_the_maps() {
    let map = Around { shine: 1.0, probes: 2.0 };
    assert_eq!(water_light(map, map), [1.0; 4]);
    let night = Around { shine: 0.023, probes: 0.042 };
    assert_eq!(water_light(map, night), [0.023, 0.023, 0.023, 0.021]);
    // A light brighter than the map's does not make the water brighter than the map has it.
    assert_eq!(water_light(map, Around { shine: 3.0, probes: 5.0 }), [1.0; 4]);
    // The reflection of a darker hour than the moonlit one is reckoned by the moonlit sky's light, the colour is not.
    let dark = Around { shine: 0.0085, probes: 0.042 };
    assert_eq!(water_light(map, dark), [WATER_LEAST_SHINE, WATER_LEAST_SHINE, WATER_LEAST_SHINE, 0.021]);
    // A map with no light around says nothing about how much less the hour has.
    assert_eq!(water_light(Around { shine: 0.0, probes: 0.0 }, night), [1.0; 4]);
}
