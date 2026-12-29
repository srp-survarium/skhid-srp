//! The match bar and the countdown beside the converted panels, through
//! matches of all nine game types as the game tells them. The rows under
//! the bar, with the countdown and the respawn line under them, are not
//! written yet: their modes are compared above that.
//!
//! The scripts leave out what is another on purpose (the engine plan's
//! Differences).
#![forbid(unsafe_code)]
#[path = "support/compare.rs"]
mod compare;
mod support;

use compare::{
    From::{Middle, Start},
    Region,
    Step::{self, Advance, AtOnce, Call, Resize, Set},
    hud_area,
};
use skhid_ui::{Movie, Value};

const SIZES: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1080)];

fn numbers(values: &[f64]) -> Vec<Value> {
    values.iter().map(|&v| Value::Number(v)).collect()
}

fn counts(path: &'static str, values: &[u32]) -> Step {
    Call(path, values.iter().map(|&v| v.into()).collect())
}

fn flag(path: &'static str, flag: bool) -> Step {
    Call(path, vec![flag.into()])
}

#[derive(Clone, Copy, PartialEq)]
enum Clock {
    /// Seconds to the start, and seconds left.
    Countdown(u32),
    Play(u32),
}

/// What the game knows for the bar. Research's units and the hunt's state
/// are sent apart.
#[derive(Clone, Copy)]
struct Now {
    clock: Clock,
    points: [u32; 2],
    /// Alive and all, own and enemy.
    heads: [u32; 4],
    respawn: u32,
}

/// The game tells these only when they differ from what it told last, in
/// whatever match that was (0xACFC1C to 0xACFC30, 0x2260AAD, 0x2261880).
#[derive(Default)]
struct Told {
    counting: Option<bool>,
    countdown: Option<u32>,
    points: Option<[u32; 2]>,
    heads: Option<[u32; 4]>,
    respawn: Option<u32>,
}

fn differs<T: PartialEq + Copy>(told: &mut Option<T>, now: T) -> bool {
    told.replace(now) != Some(now)
}

fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

struct Game {
    told: Told,
    game_type: u32,
    /// The map's, which the movie takes only when they are not fewer than
    /// the match's before.
    slots: u32,
    steps: Vec<Step>,
    now: Now,
    /// Milliseconds of the last step of the clock. Never round.
    pace: u64,
}

impl Game {
    fn open() -> Self {
        // The movie lays its parts out at its first frame.
        let texts = [
            ("st_srp_hud_border_faction", "Прикордоння"),
            ("st_srp_hud_scavengers_faction", "Scavengers"),
        ];
        let texts = texts.map(|(key, text)| (key.to_owned(), text.into()));
        Self {
            told: Told::default(),
            game_type: 0,
            slots: 10,
            steps: vec![
                Advance(37),
                Call(
                    "root.set_localization_data",
                    vec![Value::Object(texts.into())],
                ),
            ],
            now: Now {
                clock: Clock::Countdown(20),
                points: [0; 2],
                heads: [0; 4],
                respawn: 0,
            },
            pace: 0,
        }
    }

    /// The bar's part of a refresh of the HUD (0x23B307 to 0x23B405).
    fn refresh(&mut self) -> Vec<Step> {
        let now = self.now;
        let mut steps = Vec::new();
        let counting = matches!(now.clock, Clock::Countdown(_));
        if differs(&mut self.told.counting, counting) {
            steps.push(flag("root.show_pregame", counting));
        }
        match now.clock {
            Clock::Countdown(left) => {
                if differs(&mut self.told.countdown, left) {
                    let text = format!("Awaiting match start: {}", clock(left));
                    steps.push(Call("root.set_pregame", vec![text.into()]));
                }
            }
            Clock::Play(left) => {
                let text = if left == 0 {
                    String::new()
                } else {
                    clock(left)
                };
                steps.push(Call("root.set_match_time", vec![text.into()]));
            }
        }
        if differs(&mut self.told.points, now.points) {
            steps.push(counts("root.set_game_progress", &now.points));
        }
        if self.game_type == 5 {
            steps.push(research(now.points));
        }
        if self.game_type == 4 && differs(&mut self.told.heads, now.heads) {
            steps.push(counts("root.set_last_players", &now.heads));
        }
        if differs(&mut self.told.respawn, now.respawn) {
            let text = if now.respawn == 0 {
                String::new()
            } else {
                // The stop keeps the death view open, which is not written
                // yet: it reads the seconds off the text's end.
                format!("Respawn in {}.", clock(now.respawn))
            };
            steps.push(Call("root.set_respawn_time", vec![text.into()]));
        }
        steps
    }

    /// The mode's own calls of a frame, before the refresh.
    fn own_calls(&self) -> Vec<Step> {
        let [own, enemy] = self.now.points;
        match self.game_type {
            8 => vec![counts("root.set_ffa_progress", &[own, own.max(enemy), 30])],
            12 => vec![counts("root.freeze_tag_score", &[own, enemy, 5])],
            13 => vec![hunt(self.now, Hunt::Waves)],
            19 => vec![Call("root.catch_battery_update", numbers(&CATCH))],
            20 => vec![counts("root.arms_race_kills", &[own; 20])],
            _ => vec![],
        }
    }

    fn wait(&mut self) {
        self.pace = match self.pace {
            41 => 17,
            17 => 23,
            _ => 41,
        };
        self.steps.push(Advance(self.pace));
    }

    /// `initialize_match` and the frame after it. The game draws the bar at
    /// most a few frames before it told what the bar shows.
    fn start(&mut self, game_type: u32, force: &[bool], now: Now) {
        self.game_type = game_type;
        self.now = now;
        let name = |path, name: &str| Set(path, name.into());
        let mut steps = vec![
            Call("root.reset", vec![]),
            name("root.player_list.players.team1.text", "Ours"),
            name("root.player_list.players.team2.text", "Theirs"),
            counts("root.set_game_type", &[game_type]),
        ];
        steps.extend(match game_type {
            2 | 3 => Some(counts("root.set_artifacts_required", &[self.slots])),
            4 => Some(counts("root.set_tickets_required", &[150])),
            _ => None,
        });
        steps.extend([
            flag("root.mode_notice", false),
            flag("root.show_game_info", true),
            Call(
                "root.force_interface_hidden",
                force.iter().map(|&flag| flag.into()).collect(),
            ),
        ]);
        steps.extend(self.own_calls());
        steps.extend(self.refresh());
        steps.push(Advance(16));
        self.steps.push(AtOnce(steps));
        self.wait();
    }

    /// A change, told call by call, and the clock's next step.
    fn next(&mut self, change: impl FnOnce(&mut Now)) {
        change(&mut self.now);
        let own = self.own_calls();
        self.steps.extend(own);
        let refresh = self.refresh();
        self.steps.extend(refresh);
        self.wait();
    }

    fn time(&mut self, seconds: u32) {
        self.next(|now| now.clock = Clock::Play(seconds));
    }
}

/// One unit nobody holds, told with the points.
fn research([own, enemy]: [u32; 2]) -> Step {
    let points = [own, enemy].map(f64::from);
    let unit = [0., 10., 20., 2., 2., 0., 0., 0., 0.];
    let mut values = vec![0., points[0], points[1], 100., 1.];
    values.extend(unit);
    values.push(0.);
    Call("root.research_update", numbers(&values))
}

#[derive(Clone, Copy)]
enum Hunt {
    /// The artefact has not come, and respawn waves do.
    Waves,
    /// Nobody respawns.
    SuddenDeath,
    /// Between two rounds nothing is counted down beside the time.
    Delivered,
}

/// The hunt's thirty numbers (`artefact_hunt.md`, "HUD calls").
fn hunt(now: Now, stage: Hunt) -> Step {
    let [own, enemy] = now.points.map(f64::from);
    let heads = now.heads.map(f64::from);
    let mut values = [
        0., own, enemy, 5., 2., 0., 0., 0., 512_000., 900_000., 0., 0., heads[1], 0., heads[3], 0.,
        0., 0., 255., 2., 0., 0., 0., 2., 0., -60., 20., 1., 80., -60.,
    ];
    match stage {
        Hunt::Waves => (values[21], values[22]) = (8600., 20_000.),
        Hunt::SuddenDeath => (values[10], values[11], values[13]) = (2., heads[0], heads[2]),
        Hunt::Delivered => (values[4], values[5], values[6], values[7]) = (6., 3000., 3000., 2.),
    }
    Call("root.artefact_hunt_update", numbers(&values))
}

/// Before play: one artefact lies and none returns.
const CATCH: [f64; 18] = [
    0., 0., 180., 1., 0., 10., -20., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.,
];

/// The countdown is under the row in these, and its clip's box, a black of
/// hardly any alpha, over half the bar.
fn has_row(game_type: u32) -> bool {
    matches!(game_type, 5 | 13 | 19)
}

/// A match from its first call to the next one's `root.reset`. One with a
/// row is joined while it runs.
fn whole_match(game: &mut Game, game_type: u32) {
    let points = if game_type == 4 { [150; 2] } else { [0; 2] };
    let mut now = Now {
        clock: Clock::Countdown(20),
        points,
        heads: [10, 10, 10, 10],
        respawn: 0,
    };
    if has_row(game_type) {
        now.clock = Clock::Play(6001);
        game.start(game_type, &[false], now);
    } else {
        game.start(game_type, &[false], now);
        for left in [19, 11, 10, 1] {
            game.next(|now| now.clock = Clock::Countdown(left));
        }
    }
    // Through an hour's edge, and minutes'.
    for left in [6000, 5999, 3600, 3599, 840, 839] {
        game.time(left);
    }
    // Both sides' points, one at a time and together.
    let scores: &[[u32; 2]] = match game_type {
        4 => &[
            [149, 150],
            [149, 148],
            [76, 75],
            [20, 2],
            [12, 1],
            [12, 0],
            [3, 0],
            [0, 0],
        ],
        5 => &[[1, 0], [1, 2], [33, 50], [99, 98], [100, 98]],
        2 => &[[1, 0], [1, 1], [4, 2], [9, 0], [10, 0]],
        3 => &[[0, 1], [2, 1], [3, 4], [0, 7]],
        _ => &[[1, 0], [1, 1], [2, 4], [5, 4]],
    };
    for &score in scores {
        game.next(|now| now.points = score);
    }
    game.next(|now| now.respawn = 11);
    for (left, heads) in [(10, [9, 10, 8, 10]), (9, [2, 10, 1, 9]), (1, [0, 9, 1, 9])] {
        game.next(|now| (now.respawn, now.heads) = (left, heads));
    }
    game.next(|now| (now.respawn, now.clock) = (0, Clock::Play(600)));

    // The key, with changes under it.
    game.steps.push(flag("root.hide_interface", true));
    game.time(599);
    game.steps.push(flag("root.hide_interface", false));
    game.wait();
    for size in [(1024, 768), (3440, 1440), (1997, 1080)] {
        game.steps.push(Resize(size.0, size.1));
        game.wait();
    }
    game.time(60);
    if game_type == 13 {
        for stage in [Hunt::Delivered, Hunt::SuddenDeath, Hunt::Waves] {
            game.steps.push(hunt(game.now, stage));
            game.wait();
        }
    }
    game.time(59);
    game.time(9);
    game.time(0);
}

/// The bar and the countdown over it. Under a row's modes only as far down
/// as the row begins, and without the hunt's wave beside the time.
fn region(game_type: u32) -> impl Fn((u32, u32)) -> Vec<Region> {
    move |screen| {
        let part =
            |x: f64, width: f64, down: f64| hud_area(screen, (Middle(x), width), (Start(0.), down));
        match game_type {
            13 => vec![part(-400., 418., 68.), part(48., 352., 68.)],
            5 | 19 => vec![part(-400., 800., 68.)],
            _ => vec![part(-400., 800., 200.)],
        }
    }
}

fn compare_match(game_type: u32) {
    let script = || {
        let mut game = Game::open();
        game.slots = if game_type == 3 { 7 } else { 10 };
        whole_match(&mut game, game_type);
        game.slots = 10;
        // Into the same mode again, and into one of the other picture. There
        // the movie's respawn line stands left of the middle.
        match_begins(&mut game, game_type);
        game.next(|now| now.respawn = 5);
        match_begins(&mut game, if game_type == 2 { 4 } else { 2 });
        game.steps
    };
    let outcome = compare::against_panels_in(
        Movie::Hud,
        &SIZES,
        region(game_type),
        compare::silent,
        script,
    );
    eprintln!(
        "type {game_type}: {} frames, {} drawn",
        outcome.frames, outcome.drawn
    );
    assert_eq!(outcome.frames, SIZES.len() * script().len());
}

/// The start of a match that others follow.
fn match_begins(game: &mut Game, game_type: u32) {
    let points = if game_type == 4 { [150; 2] } else { [0; 2] };
    let now = Now {
        clock: if has_row(game_type) {
            Clock::Play(900)
        } else {
            Clock::Countdown(7)
        },
        points,
        heads: [8, 8, 7, 7],
        respawn: 0,
    };
    game.start(game_type, &[false], now);
    if !has_row(game_type) {
        game.next(|now| now.clock = Clock::Countdown(6));
    }
    game.time(899);
    game.next(|now| now.points = [2, 1]);
}

macro_rules! matches_of {
    ($($name:ident $game_type:literal;)*) => {$(
        #[test]
        fn $name() {
            compare_match($game_type);
        }
    )*};
}

matches_of! {
    a_protective_devices_match 2;
    a_charging_stations_match 3;
    a_team_deathmatch 4;
    a_research_match 5;
    a_free_for_all 8;
    a_freeze_tag_match 12;
    an_artifact_hunt 13;
    a_catch_the_artifact_match 19;
    an_arms_race 20;
}

/// Each mode after each other, by a walk through all their pairs.
fn mode_after_mode() -> Vec<Step> {
    const TYPES: [u32; 9] = [2, 3, 4, 5, 8, 12, 13, 19, 20];
    let mut game = Game::open();
    for (at, first) in TYPES.into_iter().enumerate() {
        for second in TYPES.into_iter().skip(at) {
            match_begins(&mut game, first);
            match_begins(&mut game, second);
        }
    }
    game.steps
}

#[test]
fn a_match_of_each_mode_follows_one_of_each_other() {
    // What is left of the regions of all.
    let outcome = compare::against_panels_in(
        Movie::Hud,
        &[SIZES[0]],
        region(13),
        compare::silent,
        mode_after_mode,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, mode_after_mode().len());
}

/// The countdown of a mode with a row, as far as its box leaves the bar to
/// be seen.
fn countdown_under_a_row() -> Vec<Step> {
    let mut game = Game::open();
    for game_type in [5, 13, 19, 5] {
        let now = Now {
            clock: Clock::Countdown(20),
            points: [0; 2],
            heads: [5; 4],
            respawn: 0,
        };
        game.start(game_type, &[false], now);
        game.next(|now| now.clock = Clock::Countdown(9));
        game.next(|now| now.points = [3, 1]);
    }
    game.steps
}

#[test]
fn a_countdown_under_a_row_leaves_the_bar_as_it_is() {
    let outcome = compare::against_panels_in(
        Movie::Hud,
        &SIZES,
        |screen| {
            let part = |x: f64, width: f64, from: f64, down: f64| {
                hud_area(screen, (Middle(x), width), (Start(from), down))
            };
            vec![
                part(-400., 418., 0., 34.),
                part(48., 352., 0., 34.),
                part(-400., 95., 34., 34.),
                part(110., 290., 34., 34.),
            ]
        },
        compare::silent,
        countdown_under_a_row,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, SIZES.len() * countdown_under_a_row().len());
}

fn kits(name: &str) -> Step {
    let kit = [
        ("name", name.into()),
        ("level", 1u32.into()),
        ("state", 0u32.into()),
        ("item_slots", 1u32.into()),
        ("artifact_slots", 0u32.into()),
        ("items", Value::List(vec![])),
    ];
    let kit = Value::Object(kit.map(|(key, value)| (key.to_owned(), value)).into());
    Call("root.setup_player_profiles", vec![Value::List(vec![kit])])
}

/// Blackout and Faction Wars leave the countdown, with the own faction over
/// it, and with the Tab list the time.
fn held_by_a_mode(list: bool) -> Vec<Step> {
    let mut game = Game::open();
    for force in [&[true][..], &[true, true]] {
        let now = Now {
            clock: Clock::Countdown(20),
            points: [0; 2],
            heads: [0; 4],
            respawn: 0,
        };
        game.start(2, force, now);
        if force == [true, true] {
            let teams = counts("root.srp_faction_wars_teams", &[4, 1]);
            game.steps.push(teams);
        }
        for name in ["Own kit", "st_srp_hud_border_faction"] {
            game.steps.push(kits(name));
            game.next(|now| now.clock = Clock::Countdown(9));
            game.next(|now| now.clock = Clock::Countdown(20));
        }
        for left in [899, 600] {
            game.time(left);
            game.steps.push(flag("root.show_player_list", list));
            game.next(|now| (now.points, now.respawn) = ([1, 2], 4));
            game.time(left - 1);
            game.steps.push(flag("root.show_player_list", false));
            game.wait();
        }
    }
    match_begins(&mut game, 2);
    game.steps
}

/// The Tab list, which is not written yet, begins at 90.
fn compare_held(list: bool, down: f64) {
    let script = || held_by_a_mode(list);
    let outcome = compare::against_panels_in(
        Movie::Hud,
        &SIZES,
        |screen| vec![hud_area(screen, (Middle(-400.), 800.), (Start(0.), down))],
        compare::silent,
        script,
    );
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, SIZES.len() * script().len());
}

#[test]
fn a_mode_that_holds_the_interface_leaves_the_countdown() {
    compare_held(false, 200.);
}

#[test]
fn a_mode_that_holds_the_interface_leaves_the_time_with_the_tab_list() {
    compare_held(true, 88.);
}
