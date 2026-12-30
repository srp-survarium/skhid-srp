//! The HUD's crosshair, hit marker and held key's charge, the effects over
//! the scene and the death view, beside the converted panels: every frame
//! of the interface and every plane the host composes with the game's own
//! picture (`Frame::effects`).
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{Middle, Start},
    Region,
    Step::{self, Advance, Call, Resize},
    around, hud_area,
};
use skhid_ui::{Callbacks, Movie, Stage, Value, Viewport};

const SIZES: [(u32, u32); 1] = [(1920, 1080)];

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().map(|&v| Value::Number(v)).collect()
}

fn told(path: &'static str, flag: bool) -> Step {
    Call(path, vec![flag.into()])
}

/// A value the game keeps as an `f32`.
fn single(value: f64) -> f64 {
    f64::from(value as f32)
}

/// So many of the game's frames. No two are of one length, and the movie's
/// own thirtieths of a second fall anywhere between them.
fn frames(count: usize) -> impl Iterator<Item = Step> {
    [16, 23, 9, 41, 17, 33, 12]
        .into_iter()
        .cycle()
        .take(count)
        .map(Advance)
}

/// Parts that are not written yet and lie over these.
const MISSING: [&str; 1] = ["chat"];

/// The movie lays its parts out at its first frame, not before.
fn opened() -> Vec<Step> {
    vec![Advance(40)]
}

fn new_match() -> Step {
    Call("root.reset", vec![])
}

fn aim(shown: bool, spread: f64) -> Step {
    let kind = [
        ("icon", Value::from(1u32)),
        ("name", "5,45х39 ПС".into()),
        ("count", 90u32.into()),
    ];
    let kind = Value::Object(kind.map(|(key, value)| (key.to_owned(), value)).into());
    Call(
        "root.update_current_player_weapon_stats",
        vec![
            vec![kind].into(),
            0u32.into(),
            3u32.into(),
            true.into(),
            30u32.into(),
            shown.into(),
            single(spread).into(),
            0u32.into(),
        ],
    )
}

fn hit(strength: f64) -> Step {
    Call(
        "root.crosshair_enemy_hit",
        vec![
            single(strength).into(),
            200u32.into(),
            false.into(),
            false.into(),
        ],
    )
}

fn kill() -> Step {
    Call(
        "root.crosshair_enemy_hit",
        vec![1u32.into(), 200u32.into(), true.into(), false.into()],
    )
}

fn charge(place: u32, permille: u32) -> Step {
    Call(
        "root.srp_hold_charge",
        numbers(&[place.into(), permille.into()]),
    )
}

fn options(markers: f64, crosshair_hidden: f64) -> Step {
    Call(
        "root.srp_hud_options",
        numbers(&[markers, 0., crosshair_hidden, 0., 0.]),
    )
}

/// The round of the widest lines, which are in screen pixels.
fn middle(screen: (u32, u32)) -> Vec<Region> {
    vec![hud_area(
        screen,
        (Middle(-410.), 820.),
        (Middle(-410.), 820.),
    )]
}

/// Past a marker's end: 200 ms of hold and 20 frames of the movie.
const MARKER: usize = 44;

fn lines() -> Vec<Step> {
    let mut steps = opened();
    steps.extend([options(0., 0.), Advance(16)]);
    for spread in [
        0., 0.02, 0.73, 1.9, 4.4, 8.25, 13., 19.97, 25.36, 25.390625, 31., 90., 2.2,
    ] {
        steps.extend([aim(true, spread), Advance(21)]);
    }
    steps.extend([
        aim(false, 3.),
        Advance(16),
        aim(false, 6.),
        aim(true, 6.5),
        Advance(16),
        // The setting hides them whatever the weapon does.
        options(0., 1.),
        Advance(16),
        aim(true, 2.),
        aim(false, 2.),
        aim(true, 9.),
        options(0., 0.),
        Advance(16),
        aim(false, 9.),
        options(0., 1.),
        options(0., 0.),
        Advance(16),
        aim(true, 4.),
        told("root.hide_interface", true),
        aim(true, 5.),
        Advance(16),
        told("root.hide_interface", false),
        Advance(16),
    ]);
    for (width, height) in [(1366, 768), (1997, 1080), (1024, 768), (3440, 1440)] {
        steps.extend([Resize(width, height), aim(true, 7.1), Advance(16)]);
    }
    steps.push(new_match());
    steps.extend([Advance(16), aim(false, 0.), Advance(16), aim(true, 3.3)]);
    steps
}

fn markers() -> Vec<Step> {
    let mut steps = opened();
    steps.push(aim(true, 3.));
    // The first comes while the art still plays its opening.
    for strength in [0.68, 0.04, 1. / 3., 0.34, 0.66, 1., 1.3] {
        steps.push(hit(strength));
        steps.extend(frames(MARKER));
    }
    // Over the hold of another, over its fade, and a blow of nothing.
    steps.push(hit(0.9));
    steps.extend(frames(5));
    steps.push(hit(0.2));
    steps.extend(frames(20));
    steps.push(hit(0.5));
    steps.extend(frames(3));
    steps.extend([hit(0.), Advance(9), Advance(33), hit(0.8)]);
    steps.extend(frames(18));
    // The bullet that kills is told as a hit too, before or after.
    steps.extend([hit(0.4), kill(), Advance(16), hit(1.), hit(0.1)]);
    steps.extend(frames(8));
    steps.push(hit(0.3));
    steps.extend(frames(12));
    steps.extend([hit(0.7), hit(0.), Advance(23)]);
    steps.extend(frames(24));
    steps.push(hit(0.5));
    steps.extend(frames(6));
    // A second kill over the first one's hold, a third over the fade.
    steps.push(kill());
    steps.extend(frames(4));
    steps.push(kill());
    steps.extend(frames(20));
    steps.push(kill());
    steps.extend(frames(MARKER));
    steps
}

fn marker_settings() -> Vec<Step> {
    let mut steps = opened();
    // Another choice takes the marker away, a kill's too. The same one does
    // nothing.
    for (from, to) in [(0., 1.), (1., 2.), (2., 0.), (0., 2.), (2., 1.), (1., 0.)] {
        steps.extend([options(from, 0.), hit(0.6), Advance(16), kill()]);
        steps.extend(frames(3));
        steps.push(options(from, 0.));
        steps.extend(frames(12));
        steps.extend([options(to, 0.), Advance(9), hit(0.9)]);
        steps.extend(frames(4));
        steps.push(kill());
        steps.extend(frames(20));
    }
    steps.extend([options(0., 0.), hit(0.9)]);
    // Unseen under the key, it goes on.
    steps.extend(frames(4));
    steps.push(told("root.hide_interface", true));
    steps.extend(frames(12));
    steps.push(told("root.hide_interface", false));
    steps.extend(frames(3));
    steps.push(told("root.force_interface_hidden", true));
    steps.extend([hit(1.), Advance(16)]);
    steps.extend([told("root.force_interface_hidden", false), Advance(16)]);
    // A match's start clears a hit's marker and lets a kill's end.
    steps.push(hit(0.9));
    steps.extend(frames(2));
    steps.push(new_match());
    steps.extend(frames(3));
    for before in [3, 17] {
        steps.push(kill());
        steps.extend(frames(before));
        steps.push(new_match());
        steps.extend(frames(4));
        steps.push(hit(0.9));
        steps.extend(frames(MARKER));
    }
    steps.extend([kill(), Resize(1600, 900), Advance(16)]);
    steps
}

/// Round the crosshair: a hold without a quick cell, and one whose cell has
/// no item.
const NO_CELL: u32 = 6;
const EMPTY_CELL: u32 = 2;

fn charges() -> Vec<Step> {
    let mut steps = opened();
    steps.extend([charge(NO_CELL, 0), Advance(16)]);
    for place in [NO_CELL, EMPTY_CELL] {
        for permille in [1, 20, 21, 167, 250, 417, 500, 777, 980, 999] {
            steps.extend([charge(place, permille), Advance(16)]);
        }
        // Let go before the hold: gone. Held: a flash that ends itself.
        steps.extend([charge(NO_CELL, 0), Advance(16), charge(place, 600)]);
        steps.push(charge(place, 1000));
        steps.push(charge(NO_CELL, 0));
        steps.extend(frames(24));
    }
    // A flash cut short by a new press, and one by another flash.
    steps.push(charge(NO_CELL, 1000));
    steps.extend(frames(5));
    steps.extend([charge(NO_CELL, 40), Advance(16), charge(NO_CELL, 0)]);
    steps.extend([Advance(40), charge(NO_CELL, 1000)]);
    steps.extend(frames(9));
    steps.push(charge(EMPTY_CELL, 1000));
    steps.extend(frames(6));
    // A match's start ends a charge, and a flash runs out.
    steps.push(new_match());
    steps.extend(frames(16));
    steps.extend([charge(NO_CELL, 300), Advance(16)]);
    steps.push(new_match());
    steps.extend([Advance(16), charge(NO_CELL, 640)]);
    // With the lines and a marker, at other sizes, and unseen.
    steps.extend([aim(true, 5.), hit(0.9), Advance(16)]);
    steps.extend([Resize(1366, 768), Advance(16), Resize(2560, 1440)]);
    steps.extend([charge(NO_CELL, 700), Advance(16)]);
    steps.extend([told("root.hide_interface", true), charge(NO_CELL, 1000)]);
    steps.extend(frames(5));
    steps.push(told("root.hide_interface", false));
    steps.extend(frames(18));
    steps
}

fn compared(
    name: &str,
    regions: fn((u32, u32)) -> Vec<Region>,
    script: fn() -> Vec<Step>,
) -> compare::Outcome {
    let outcome = compare::against_panels_without(
        Movie::Hud,
        &MISSING,
        &SIZES,
        regions,
        compare::silent,
        script,
    );
    let compare::Outcome {
        frames,
        drawn,
        planes,
    } = outcome;
    eprintln!("{name}: {frames} frames, {drawn} drawn, {planes} planes of the scene");
    assert_eq!(frames, SIZES.len() * script().len());
    outcome
}

#[test]
fn the_lines_spread_as_the_movies() {
    assert!(compared("lines", middle, lines).drawn > 0);
}

#[test]
fn a_hit_and_a_kill_are_marked_as_the_movies() {
    assert!(compared("markers", middle, markers).drawn > 0);
}

#[test]
fn the_markers_follow_the_setting_and_the_match() {
    assert!(compared("marker settings", middle, marker_settings).drawn > 0);
}

#[test]
fn a_held_key_charges_round_the_crosshair_as_the_movies() {
    assert!(compared("charges", middle, charges).drawn > 0);
}

fn whole(screen: (u32, u32)) -> Vec<Region> {
    vec![[0, 0, screen.0, screen.1]]
}

/// The effects by the game's numbers, with their priorities in its data
/// (`gameplay/effects`): the highest lies at the back.
const PAIN: (u32, u32) = (0, 0);
const BLOOD: [(u32, u32); 3] = [(1, 1), (2, 1), (3, 1)];
const GRENADE: (u32, u32) = (4, 2);

/// As the game's presenter begins one (0x2A98DA): always with a value.
fn begin((effect, priority): (u32, u32)) -> [Step; 2] {
    [
        Call("root.add_effect", vec![effect.into(), priority.into()]),
        update((effect, priority), 0.),
    ]
}

fn update((effect, _): (u32, u32), value: f64) -> Step {
    let args = vec![effect.into(), single(value).into()];
    Call("root.update_effect", args)
}

fn end((effect, _): (u32, u32)) -> Step {
    Call("root.remove_effect", vec![effect.into()])
}

/// The game's key frames of a drop: its frame at the start, the middle and
/// the end of the time.
fn drip_frame(gone: f64) -> f64 {
    if gone < 0.5 {
        172. * gone
    } else {
        86. + 48. * (gone - 0.5)
    }
}

/// Each effect through its whole life, a tick of the game at a time.
fn lives() -> Vec<Step> {
    let mut steps = opened();
    steps.extend(begin(PAIN));
    // It grows as the health falls and falls as that heals.
    for step in (0..=40).chain((0..40).rev()) {
        steps.extend([update(PAIN, f64::from(step) / 40.), Advance(40)]);
    }
    steps.extend([end(PAIN), Advance(40)]);
    for drip in BLOOD {
        steps.extend(begin(drip));
        for step in 0..=55 {
            steps.extend([update(drip, drip_frame(f64::from(step) / 55.)), Advance(33)]);
        }
        steps.extend([end(drip), Advance(16)]);
    }
    // From 1 to a half in 2 s and to nothing in 4.
    steps.extend(begin(GRENADE));
    for step in 0..=60 {
        steps.extend([update(GRENADE, 1. - f64::from(step) / 60.), Advance(40)]);
    }
    steps.extend([end(GRENADE), Advance(40)]);
    steps
}

/// All of them at once, in the orders the game can bring them.
fn together() -> Vec<Step> {
    let mut steps = opened();
    let all = [PAIN, BLOOD[0], BLOOD[1], BLOOD[2], GRENADE];
    for order in [[0, 1, 2, 3, 4], [4, 3, 0, 2, 1], [2, 4, 1, 0, 3]] {
        for (at, effect) in order.map(|at| (at, all[at])) {
            steps.extend(begin(effect));
            let value = if (1..=3).contains(&at) { 71.4 } else { 0.62 };
            steps.extend([update(effect, value), Advance(16)]);
        }
        steps.extend([update(PAIN, 0.88), update(GRENADE, 0.31), Advance(33)]);
        for effect in order.map(|at| all[at]).into_iter().rev() {
            steps.extend([end(effect), Advance(16)]);
        }
    }
    // The player's end takes them all, and what is told later is of no
    // effect.
    steps.extend([update(PAIN, 0.4), end(GRENADE), Advance(16)]);
    // A corrected world brings them back without a value: they are as the
    // art has them until the next tick.
    for effect in [GRENADE, BLOOD[0], PAIN] {
        let [add, _] = begin(effect);
        steps.push(add);
        steps.extend(frames(9));
        steps.extend([update(effect, 0.3), Advance(16)]);
    }
    // They are the scene's: the key, a mode and a match's start leave them.
    steps.extend([
        told("root.hide_interface", true),
        update(PAIN, 0.7),
        Advance(16),
        told("root.hide_interface", false),
        Advance(16),
        told("root.force_interface_hidden", true),
        update(BLOOD[0], 65.),
        Advance(16),
        told("root.force_interface_hidden", false),
    ]);
    steps.push(new_match());
    steps.push(Advance(40));
    for (width, height) in [(1366, 768), (1997, 1080), (1024, 768), (3440, 1440)] {
        steps.extend([Resize(width, height), update(GRENADE, 0.55), Advance(16)]);
    }
    steps.extend([end(BLOOD[0]), end(GRENADE), end(PAIN), Advance(16)]);
    steps
}

#[test]
fn every_effect_is_handed_to_the_scene_as_the_movies() {
    let outcome = compared("lives", whole, lives);
    assert!(outcome.planes > 0);
}

#[test]
fn the_effects_lie_over_each_other_as_the_movies() {
    let outcome = compared("together", whole, together);
    assert!(outcome.planes > 0);
}

struct Silent;

impl Callbacks for Silent {
    fn call(&self, _: &str, _: &[Value]) -> Value {
        Value::Undefined
    }
}

/// Not as the movie, which kept the first one's picture for good.
#[test]
fn an_effect_that_starts_while_it_runs_starts_over() {
    let bytes = &support::live_movies(&[Movie::Hud])[&Movie::Hud];
    let size = Viewport::new(1280, 720).unwrap();
    let mut screen = Stage::open_in_work(Movie::Hud, bytes, size, Silent).unwrap();
    let mut planes = |steps: &[Step]| {
        for step in steps {
            let Call(path, args) = step else {
                panic!("a call of the game");
            };
            screen.invoke(path, args.clone()).unwrap();
        }
        let frame = screen.render().unwrap();
        let strengths = frame.effects().iter().map(|plane| plane.opacity());
        strengths.collect::<Vec<_>>()
    };
    planes(&begin(GRENADE));
    assert_eq!(planes(&[update(GRENADE, 0.75)]), [0.75, 0.75]);
    assert_eq!(planes(&begin(GRENADE)), [0., 0.]);
    assert_eq!(planes(&[update(GRENADE, 0.5)]), [0.5, 0.5]);
    assert!(planes(&[end(GRENADE)]).is_empty());
    // The end of the first is the end of both, and nothing is left behind.
    assert!(planes(&[update(GRENADE, 0.5), end(GRENADE)]).is_empty());
}

fn respawn(seconds: u32) -> Step {
    let line = match seconds {
        0 => String::new(),
        _ => format!("Відродження {:02}:{:02}", seconds / 60, seconds % 60),
    };
    Call("root.set_respawn_time", vec![line.into()])
}

fn black(on: bool) -> Step {
    told("root.set_dead_black", on)
}

fn begin_match() -> [Step; 4] {
    [
        new_match(),
        Call("root.set_game_type", vec![4u32.into()]),
        told("root.show_game_info", true),
        Call("root.set_match_time", vec!["14:59".into()]),
    ]
}

fn deaths() -> Vec<Step> {
    let mut steps = opened();
    steps.extend(begin_match());
    steps.push(Advance(33));
    // A whole death: the count comes with it, the numbers follow a second
    // apart, and the last goes at the respawn.
    for left in (1..=5).rev() {
        steps.push(respawn(left));
        steps.extend([Advance(190), Advance(270), Advance(330), Advance(210)]);
    }
    steps.extend([respawn(0), Advance(16)]);
    // One of no whole seconds, with the pain under it and the corpse shot.
    steps.extend(begin(PAIN));
    steps.extend([update(PAIN, 0.8), respawn(4), Advance(410)]);
    steps.extend([respawn(3), Advance(7), black(true), Advance(300)]);
    steps.push(Call("root.set_match_time", vec!["14:41".into()]));
    // Between two frames of the movie: it draws at once, and again when the
    // clock of the next one says.
    steps.extend([Advance(6), black(false), Advance(6), Advance(300)]);
    steps.extend([Advance(260), respawn(2), Advance(500), black(true)]);
    steps.extend([
        end(PAIN),
        respawn(0),
        Advance(33),
        black(false),
        Advance(16),
    ]);
    // The world stops: the view waits for the next number, however late.
    steps.extend([respawn(3), Advance(600), Advance(499), Advance(2)]);
    steps.extend([Advance(700), Advance(40), respawn(2), Advance(300)]);
    // It is the scene's, at any size.
    steps.extend([told("root.hide_interface", true), Advance(90)]);
    steps.extend([Resize(1366, 768), Advance(80), Resize(1024, 768)]);
    steps.extend([black(true), Resize(1997, 1080), Advance(40)]);
    steps.extend([black(false), Advance(120)]);
    // Another match ends it all.
    steps.extend(begin_match());
    steps.extend([Advance(33), black(true), Advance(16), respawn(9)]);
    steps.push(Advance(350));
    steps.extend(begin_match());
    steps.push(Advance(33));
    steps
}

/// All but the match bar, which `hud_bar.rs` compares. The match here is
/// told in part, and the movie hangs its bar by what comes with the rest.
fn beside_the_bar(screen: (u32, u32)) -> Vec<Region> {
    let bar = hud_area(screen, (Middle(-450.), 900.), (Start(0.), 160.));
    around(screen, &[bar])
}

#[test]
fn the_view_of_a_dead_player_closes_as_the_movies() {
    let outcome = compared("deaths", beside_the_bar, deaths);
    assert!(outcome.drawn > 0 && outcome.planes > 0);
}
