//! A smoke test of what the modes show under the match bar, with the
//! countdown and the respawn line under it: a match of each of the three
//! modes with a row, beside the converted panels. The full comparison is
//! owed (HM3 in the notes).
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{Middle, Start},
    Step::{self, Advance, AtOnce, Call, Resize},
    hud_area,
};
use skhid_ui::{Movie, Value};

const SIZE: (u32, u32) = (1920, 1080);

fn told(path: &'static str, values: &[f64]) -> Step {
    Call(path, values.iter().map(|&v| Value::Number(v)).collect())
}

fn says(path: &'static str, text: &str) -> Step {
    Call(path, vec![text.into()])
}

fn flag(path: &'static str, flag: bool) -> Step {
    Call(path, vec![flag.into()])
}

fn countdown(seconds: u32) -> Step {
    let text = format!("Awaiting match start: 00:{seconds:02}");
    says("root.set_pregame", &text)
}

/// The match's start, `now` the mode's word, and the movie's first frames of
/// it.
fn a_match(game_type: u32, clock: [Step; 2], now: Step) -> Step {
    let mut steps = vec![
        Call("root.reset", vec![]),
        Call("root.set_game_type", vec![game_type.into()]),
        flag("root.mode_notice", false),
        flag("root.show_game_info", true),
        flag("root.force_interface_hidden", false),
    ];
    steps.extend(clock);
    steps.extend([
        Call("root.set_game_progress", vec![0u32.into(), 0u32.into()]),
        now,
        Advance(16),
        Advance(41),
    ]);
    AtOnce(steps)
}

fn counted_down() -> [Step; 2] {
    [flag("root.show_pregame", true), countdown(20)]
}

fn plays() -> [Step; 2] {
    [
        flag("root.show_pregame", false),
        says("root.set_match_time", "14:59"),
    ]
}

/// The stop keeps the death view open: it reads the seconds off the end.
fn respawn(text: &str) -> Step {
    says("root.set_respawn_time", text)
}

/// The game's own team is the second. Three units: nobody's, the enemy's
/// and the own one.
fn research(units: [[f64; 6]; 3], left: [f64; 3]) -> Step {
    let mut values = vec![1., 12., 30., 100., 3.];
    for (id, unit) in units.into_iter().enumerate() {
        values.extend([id as f64, 10., 20.]);
        values.extend(unit);
    }
    values.extend(left);
    told("root.research_update", &values)
}

/// Owner, who takes it, how far, who is inside of both teams, the viewer.
fn units_in_turn() -> [Step; 3] {
    let quiet = [1., 1., 100., 0., 0., 0.];
    [
        research(
            [[2., 2., 0., 0., 0., 0.], [0., 0., 100., 1., 0., 0.], quiet],
            [0.; 3],
        ),
        // We take the first with the viewed player, and the enemy ours.
        research(
            [
                [2., 1., 37., 0., 2., 1.],
                [0., 0., 100., 1., 0., 0.],
                [1., 1., 63., 3., 0., 0.],
            ],
            [9000., 0., 65_000.],
        ),
        // The first is contested, and nobody is in ours any more.
        research(
            [[2., 1., 37., 1., 2., 1.], [0., 0., 100., 0., 0., 0.], quiet],
            [0.; 3],
        ),
    ]
}

/// The hunt's thirty numbers (`artefact_hunt.md`, "HUD calls"): none lies
/// and the next wave comes in 8.6 s, but for these.
fn hunt(changes: &[(usize, f64)]) -> Step {
    let mut values = [
        0., 1., 2., 5., 2., 0., 0., 0., 512_000., 900_000., 0., 0., 5., 0., 4., 0., 0., 0., 255.,
        2., 0., 8600., 20_000., 2., 0., -60., 20., 1., 80., -60.,
    ];
    for &(at, value) in changes {
        values[at] = value;
    }
    told("root.artefact_hunt_update", &values)
}

const NO_WAVE: [(usize, f64); 2] = [(21, 0.), (22, 0.)];

/// Two artefacts lie, or one that does not return.
const CATCH: [[f64; 18]; 2] = [
    [
        0., 0., 180., 1., 0., 10., -20., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.,
    ],
    [
        12., 40., 180., 2., 60_000., 10., -20., 45_500., -10., 5., 9020., 0., 0., 0., 1., 7., 0.,
        0.,
    ],
];

fn opened() -> Vec<Step> {
    let texts = [
        ("st_srp_hud_artefact_hunt_sudden_death", "Раптова смерть"),
        (
            "st_srp_hud_artefact_hunt_carrying",
            "You carry the artifact",
        ),
        ("st_round_restart_in", "Round restarts in"),
        ("st_final_countdown", "Match starts in"),
    ];
    let texts = texts.map(|(key, text)| (key.to_owned(), text.into()));
    vec![
        Advance(37),
        Call(
            "root.set_localization_data",
            vec![Value::Object(texts.into())],
        ),
    ]
}

/// Before the start, when nothing of the hunt shows.
fn hunt_before() -> Step {
    hunt(&[&NO_WAVE[..], &[(4, 0.)]].concat())
}

fn research_match() -> Vec<Step> {
    let mut steps = opened();
    let [quiet, taken, contested] = units_in_turn();
    steps.push(a_match(5, counted_down(), quiet));
    steps.extend([
        respawn("Respawn in 00:09."),
        Advance(41),
        taken,
        Advance(37),
    ]);
    steps.extend(plays());
    steps.extend([Advance(700), contested, Advance(37)]);
    steps.extend([Resize(1280, 720), Advance(37), Resize(SIZE.0, SIZE.1)]);
    // The next match has another row, joined while it runs.
    steps.push(a_match(13, plays(), hunt(&[])));
    steps
}

fn hunt_match() -> Vec<Step> {
    let mut steps = opened();
    steps.push(a_match(13, counted_down(), hunt_before()));
    steps.extend([countdown(9), Advance(37)]);
    steps.extend(plays());
    let lying = [(4, 3.), (5, 83_500.), (6, 120_000.), (15, 1.), (16, 25.)];
    steps.extend([hunt(&lying), respawn("Respawn in 00:08."), Advance(1000)]);
    let carried = |by: f64, team: f64, viewed: f64| {
        hunt(&[(4, 4.), (15, 2.), (18, by), (19, team), (20, viewed)])
    };
    steps.extend([carried(11., 1., 0.), carried(3., 0., 1.), Advance(41)]);
    let round = |changes: &[(usize, f64)]| hunt(&[&NO_WAVE[..], changes].concat());
    let delivered = [(4, 6.), (5, 2400.), (6, 3000.), (7, 2.), (10, 1.)];
    // Half a second into its countdown a round is not black any more.
    let sudden = [
        (4, 8.),
        (5, 4000.),
        (6, 5000.),
        (10, 2.),
        (11, 3.),
        (13, 1.),
    ];
    steps.extend([round(&delivered), Advance(37), round(&sudden), Advance(37)]);
    steps
}

fn catch_match() -> Vec<Step> {
    let mut steps = opened();
    let catch = |at: usize| told("root.catch_battery_update", &CATCH[at]);
    steps.push(a_match(19, counted_down(), catch(0)));
    steps.extend(plays());
    steps.extend([catch(1), respawn("Respawn in 00:07."), Advance(41)]);
    steps.push(respawn(""));
    // A mode without a row has the countdown and the line in their places.
    let score = [0u32, 0, 5].map(Value::from).to_vec();
    steps.push(a_match(
        12,
        counted_down(),
        Call("root.freeze_tag_score", score),
    ));
    steps.extend([respawn("Respawn in 00:06."), Advance(37)]);
    steps
}

/// Each on an interface just opened: only the first match with a row has its
/// countdown compared. In the next ones the movie hangs the box round that
/// text, a black of hardly any alpha, 194 units further right (the engine
/// plan's Differences).
fn compare_script(script: fn() -> Vec<Step>) {
    let outcome = compare::against_panels_in(
        Movie::Hud,
        &[SIZE],
        |screen| vec![hud_area(screen, (Middle(-400.), 800.), (Start(0.), 360.))],
        compare::silent,
        script,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, script().len());
}

#[test]
fn researchs_units_are_the_movies() {
    compare_script(research_match);
}

#[test]
fn the_hunts_artefact_is_the_movies() {
    compare_script(hunt_match);
}

#[test]
fn the_artefacts_to_catch_are_the_movies() {
    compare_script(catch_match);
}
