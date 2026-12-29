//! The HUD's body figure, stamina, hit marks and ammunition beside the
//! converted panels.
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{End, Middle},
    Region,
    Step::{self, Advance, Call, Resize},
    around, hud_area, within,
};
use skhid_ui::{Movie, Value};
use std::f64::consts::PI;

const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1080)];

/// The block at the bottom right, and the ring of the marks without the
/// boxes of the prompt and the chat, which their art fills with a black
/// next to nothing.
fn regions(screen: (u32, u32)) -> Vec<Region> {
    let block = hud_area(screen, (End(-380.), 380.), (End(-360.), 360.));
    let ring = hud_area(screen, (Middle(-300.), 600.), (Middle(-300.), 600.));
    let others = [
        hud_area(screen, (Middle(-50.), 520.), (Middle(-50.), 100.)),
        hud_area(screen, (Middle(-275.), 550.), (End(-280.), 135.)),
    ];
    let mut regions = within(ring, &around(screen, &others));
    regions.push(block);
    regions
}

fn compare(script: fn() -> Vec<Step>) {
    let outcome = compare::against_panels_in(Movie::Hud, &SIZES, regions, compare::silent, script);
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, SIZES.len() * script().len());
}

fn numbers(path: &'static str, values: &[f64]) -> Step {
    Call(path, values.iter().map(|&v| Value::Number(v)).collect())
}

fn shown(path: &'static str, shown: bool) -> Step {
    Call(path, vec![shown.into()])
}

/// The game works its shares out as `f32`.
fn single(value: f64) -> f64 {
    f64::from(value as f32)
}

fn health(part: u32, health: f64, breaks_at: f64) -> Step {
    numbers(
        "root.set_body_part_hp",
        &[part.into(), single(health), single(breaks_at)],
    )
}

fn stamina(points: f64) -> Step {
    numbers("root.set_stamina", &[single(points * 0.01)])
}

fn turned(radians: f64) -> Step {
    numbers(
        "root.update_local_player",
        &[-20., 14.5, single(radians), 0.],
    )
}

fn hit(radians: f64) -> Step {
    numbers("root.hit_player", &[single(radians), 1.])
}

/// Longer than a frame of the movie. No frame falls on the middle of a
/// tab's motion: there the movie's seconds in floating point can be a
/// twentieth of a unit short.
fn frames(count: usize) -> impl Iterator<Item = Step> {
    (0..count).map(|_| Advance(37))
}

/// The movie counts every motion of its tweens from its last frame, but
/// the very first one from the moment it is asked for. A speaker's name
/// that starts to fade is that one here.
fn opened() -> Vec<Step> {
    vec![
        Call("root.srp_voice_talking", vec!["Wolf".into(), "mate".into()]),
        Call("root.srp_voice_talking", vec![]),
        Advance(40),
    ]
}

/// As the game tells a match's first state.
fn spawned() -> Vec<Step> {
    let mut steps = opened();
    steps.push(Call("root.reset", vec![]));
    steps.extend((1..=6).map(|part| health(part, 1., 0.5)));
    steps.extend([shown("root.show_stamina", true), stamina(100.), Advance(37)]);
    steps
}

fn body_and_stamina() -> Vec<Step> {
    let mut steps = spawned();
    for (part, breaks_at) in [(1, 0.5), (2, 0.5), (3, 0.4), (4, 0.3), (5, 0.99), (6, 0.25)] {
        for left in [
            0.99, 0.8, 0.52, 0.5, 0.49, 0.31, 0.2, 0.04, 0., 0.45, 0.9, 1.,
        ] {
            steps.push(health(part, left, breaks_at));
        }
        steps.push(Advance(37));
    }
    // All hurt at once, the last one healed takes the figure away.
    steps.extend((1..=6).map(|part| health(part, 0.1 * f64::from(part), 0.35)));
    steps.push(Advance(37));
    steps.extend((1..=6).map(|part| health(part, 1., 0.35)));
    steps.push(Advance(37));

    // A fall flashes for its whole length, another one begins it again.
    steps.push(stamina(80.));
    steps.extend(frames(45));
    for points in [71.5, 63.25, 40., 12., 0.] {
        steps.push(stamina(points));
        steps.extend(frames(7));
    }
    steps.extend(frames(34));
    for points in [0., 0.4, 33.3, 33.3, 90., 100.] {
        steps.extend([stamina(points), Advance(37)]);
    }
    // It goes on unseen.
    steps.extend([
        stamina(55.),
        Advance(37),
        shown("root.show_stamina", false),
        Advance(37),
        shown("root.show_stamina", true),
        Advance(37),
        shown("root.hide_interface", true),
        stamina(50.),
        health(6, 0.3, 0.5),
        Advance(37),
        shown("root.hide_interface", false),
        Advance(37),
    ]);
    // The next match: the body keeps its colours, the bar waits.
    steps.extend([
        Call("root.reset", vec![]),
        Advance(37),
        shown("root.show_stamina", true),
        Advance(37),
        Call("root.reset_damage_indicator", vec![]),
        health(6, 1., 0.5),
        Advance(37),
    ]);
    steps
}

#[test]
fn the_body_and_the_stamina_are_the_movies() {
    compare(body_and_stamina);
}

fn hits() -> Vec<Step> {
    let mut steps = spawned();
    // From every side, each to its end, and four at once.
    steps.push(turned(0.7));
    for direction in [0., PI / 2., PI, -PI / 2.] {
        steps.extend([hit(direction), Advance(37)]);
    }
    steps.extend(frames(52));
    // The player turns under them, on the spot and round, and hardly.
    let mut turn = 0.7;
    for step in 0..12 {
        steps.extend([hit(f64::from(step) * 0.61 - 3.), Advance(37)]);
        turn += 0.23;
        steps.extend([turned(turn), Advance(37), turned(turn), Advance(16)]);
        steps.push(turned(turn + 0.00005));
    }
    for _ in 0..30 {
        turn -= 0.41;
        steps.extend([turned(turn), Advance(37)]);
    }
    steps.extend([turned(-3.1), turned(3.1), Advance(37)]);
    steps.extend(frames(40));
    // Hidden they go on.
    steps.extend([
        hit(1.1),
        Advance(37),
        shown("root.hide_interface", true),
        hit(2.2),
        turned(2.9),
        Advance(37),
        shown("root.hide_interface", false),
        Advance(37),
    ]);
    // A death takes them away, and so does a match's start.
    steps.extend([
        Call("root.reset_damage_indicator", vec![]),
        Advance(37),
        turned(0.1),
        hit(0.4),
        hit(0.4),
        Advance(37),
        turned(0.5),
        Call("root.reset", vec![]),
        Advance(37),
        hit(-2.),
        Advance(37),
        turned(1.5),
        Advance(37),
    ]);
    // A mark stays where it is until the player turns.
    for (at, size) in [(1024, 768), (3440, 1440), (1366, 768), (1920, 1080)]
        .into_iter()
        .enumerate()
    {
        let turn = 1.5 + 0.2 * at as f64;
        steps.extend([
            hit(-0.8),
            Advance(37),
            Resize(size.0, size.1),
            Advance(37),
            turned(turn),
            Advance(37),
        ]);
    }
    steps.extend(frames(50));
    steps
}

#[test]
fn the_marks_of_hits_are_the_movies() {
    compare(hits);
}

/// An icon, a name and a count.
type Kind = (u32, &'static str, u32);

struct Weapon {
    kinds: &'static [Kind],
    loaded: u32,
    chosen: u32,
    fire_mode: u32,
    rounds: u32,
}

impl Weapon {
    fn told(&self, shown: bool, spread: f64) -> Step {
        let kinds = self
            .kinds
            .iter()
            .map(|&(icon, name, count)| {
                let fields: [(&str, Value); 3] = [
                    ("icon", icon.into()),
                    ("name", name.into()),
                    ("count", count.into()),
                ];
                Value::Object(fields.map(|(key, value)| (key.to_owned(), value)).into())
            })
            .collect();
        Call(
            "root.update_current_player_weapon_stats",
            vec![
                Value::List(kinds),
                self.loaded.into(),
                self.fire_mode.into(),
                shown.into(),
                self.rounds.into(),
                false.into(),
                Value::Number(single(spread)),
                self.chosen.into(),
            ],
        )
    }

    /// The game's word and so many frames, with it again each other frame
    /// as while the crosshair moves.
    fn moving(&self, count: usize) -> Vec<Step> {
        let mut steps = vec![self.told(true, 1.)];
        for at in 0..count {
            steps.push(Advance(37));
            if at % 2 == 1 {
                steps.push(self.told(true, 1. + 0.1 * at as f64));
            }
        }
        steps
    }

    /// The same without a word after the first.
    fn still(&self, count: usize) -> Vec<Step> {
        std::iter::once(self.told(true, 1.))
            .chain(frames(count))
            .collect()
    }
}

const RIFLE: &[Kind] = &[(0, "5.45 FMJ", 120), (1, "5.45 AP", 60), (2, "5.45 HP", 7)];
const SHOTGUN: &[Kind] = &[(3, "Картеч 12к", 42), (5, "Slug", 0)];
const PISTOL: &[Kind] = &[(8, "9x18", 1234)];
const LONG: &[Kind] = &[
    (4, "Reinforced buckshot, twelve gauge", 31),
    (6, "Reinforced dart, twelve gauge", 5),
    (7, "Reinforced slug, twelve gauge, long", 999),
];

const fn weapon(kinds: &'static [Kind], fire_mode: u32, rounds: u32) -> Weapon {
    Weapon {
        kinds,
        loaded: 0,
        chosen: 0,
        fire_mode,
        rounds,
    }
}

const AUTOMATIC: u32 = 255;

fn ammunition() -> Vec<Step> {
    let mut steps = spawned();
    let rifle = weapon(RIFLE, AUTOMATIC, 30);
    steps.extend(rifle.moving(18));
    // The rounds are 0 while the player changes to another kind.
    for (chosen, count) in [(1, 18), (2, 4), (0, 9), (1, 2), (2, 1), (1, 18)] {
        steps.extend(
            Weapon {
                chosen,
                rounds: 0,
                ..rifle
            }
            .moving(count),
        );
    }
    steps.extend(
        Weapon {
            loaded: 1,
            chosen: 1,
            ..rifle
        }
        .moving(2),
    );
    for fire_mode in [1, 2, 3, 2, 1, 4, 2, AUTOMATIC, 2, 0, 5] {
        steps.extend(weapon(RIFLE, fire_mode, 29).still(1));
    }
    // Without a word the tabs open and shut where they stand.
    steps.extend(Weapon { chosen: 2, ..rifle }.still(16));
    steps.extend(rifle.still(16));
    // Another weapon: fewer kinds, other names, then more again.
    for (weapon, count) in [
        (weapon(SHOTGUN, 1, 8), 5),
        (weapon(PISTOL, 1, 0), 16),
        (weapon(SHOTGUN, 2, 2), 16),
        (weapon(RIFLE, 3, 101), 16),
    ] {
        steps.extend(weapon.moving(count));
    }
    // For a tick the choice is the other weapon's.
    steps.extend(
        Weapon {
            chosen: 2,
            ..weapon(PISTOL, 1, 8)
        }
        .moving(3),
    );
    for count in [0, 1, 9, 10, 99, 100, 65535] {
        let kinds: &'static [Kind] = Vec::leak(vec![(0, "7.62", count)]);
        steps.extend(weapon(kinds, 1, count).still(1));
    }
    steps
}

#[test]
fn the_ammunition_is_the_movies() {
    compare(ammunition);
}

/// Around the ammunition: hidden, dead, between matches, at other sizes,
/// and so wide that the whole block moves.
fn ammunition_in_a_match() -> Vec<Step> {
    let mut steps = spawned();
    let rifle = weapon(RIFLE, AUTOMATIC, 30);
    steps.extend(rifle.moving(4));
    steps.push(shown("root.hide_interface", true));
    steps.extend(Weapon { chosen: 1, ..rifle }.moving(4));
    steps.push(shown("root.hide_interface", false));
    steps.extend(frames(12));
    // A dead player has no weapon.
    steps.extend([
        weapon(&[], 0, 0).told(false, 0.),
        Advance(37),
        Call("root.reset_damage_indicator", vec![]),
        shown("root.show_stamina", false),
        Advance(37),
    ]);
    steps.extend(rifle.moving(6));
    steps.extend([
        rifle.told(false, 0.),
        Advance(37),
        Call("root.reset", vec![]),
        Advance(37),
    ]);
    steps.extend(rifle.moving(3));
    // Shorter steps than a frame move nothing.
    steps.push(Weapon { chosen: 2, ..rifle }.told(true, 1.));
    steps.extend((0..44).map(|_| Advance(12)));
    for size in [(1024, 768), (3440, 1440), (1366, 768), (1920, 1080)] {
        steps.push(Resize(size.0, size.1));
        steps.extend(rifle.moving(3));
        steps.extend(Weapon { chosen: 1, ..rifle }.moving(3));
    }
    // Names this long push the first tabs out of the block's left side,
    // and the block follows when the screen is laid out again.
    steps.extend(weapon(LONG, 1, 4).moving(18));
    steps.extend([Resize(1280, 720), Advance(37), Resize(1920, 1080)]);
    steps.extend(
        Weapon {
            chosen: 2,
            ..weapon(LONG, 1, 4)
        }
        .moving(18),
    );
    steps.extend([Resize(1280, 720), Advance(37)]);
    steps.extend(rifle.moving(3));
    steps
}

#[test]
fn the_ammunition_follows_the_match_as_the_movies() {
    compare(ammunition_in_a_match);
}
