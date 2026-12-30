//! The match bar and the countdown beside the converted panels, through
//! matches of all nine game types as the game tells them. The rows under
//! the bar, with the countdown and the respawn line under them, are not
//! written yet: their modes are compared above that.
//!
//! The scripts leave out what is another on purpose (the engine plan's
//! Differences). The game makes a HUD for each match; one goes through
//! several here.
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

const SIZE: (u32, u32) = (1920, 1080);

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

    /// `initialize_match` and the frame after it, up to the first word on the
    /// points: the game draws a few frames between them at most.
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
            2 | 3 => Some(counts("root.set_artifacts_required", &[10])),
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

fn compare_script(region: impl Fn((u32, u32)) -> Vec<Region>, script: fn() -> Vec<Step>) {
    let outcome = compare::against_panels_in(Movie::Hud, &[SIZE], region, compare::silent, script);
    eprintln!("{} frames, {} drawn", outcome.frames, outcome.drawn);
    assert_eq!(outcome.frames, script().len());
}

/// The top middle, so wide and from here so far down.
fn part(screen: (u32, u32), x: f64, width: f64, from: f64, down: f64) -> Region {
    hud_area(screen, (Middle(x), width), (Start(from), down))
}

fn at_the_start(clock: Clock, points: u32, heads: u32) -> Now {
    Now {
        clock,
        points: [points; 2],
        heads: [heads; 4],
        respawn: 0,
    }
}

/// The key with a change under it, and another size and back.
fn hidden_and_resized(game: &mut Game) {
    game.steps.push(flag("root.hide_interface", true));
    game.time(599);
    game.steps.push(flag("root.hide_interface", false));
    game.wait();
    for size in [(1024, 768), SIZE] {
        game.steps.push(Resize(size.0, size.1));
        game.wait();
    }
}

/// A match of each of them after the other: both pictures of the bar, and
/// each way from one to the other.
fn modes_without_a_row() -> Vec<Step> {
    let mut game = Game::open();
    // Left while it is counted down: the next one has no time yet, where
    // this has the art's own.
    game.start(12, &[false], at_the_start(Clock::Countdown(20), 0, 0));
    game.next(|now| now.clock = Clock::Countdown(19));
    game.start(4, &[false], at_the_start(Clock::Countdown(15), 150, 10));
    game.next(|now| now.clock = Clock::Countdown(9));
    // Over an hour, and over a minute's edge.
    game.time(3600);
    game.time(3599);
    game.next(|now| now.points = [149, 148]);
    // The enemy's heads, then both.
    game.next(|now| now.points = [12, 0]);
    game.next(|now| (now.heads, now.respawn) = ([9, 10, 7, 9], 11));
    game.next(|now| (now.points, now.respawn) = ([0, 0], 10));
    game.next(|now| (now.heads, now.respawn) = ([2, 10, 0, 9], 0));
    hidden_and_resized(&mut game);
    game.time(0);
    for game_type in [12, 20, 2, 3, 8] {
        let now = at_the_start(Clock::Countdown(7), 0, 0);
        game.start(game_type, &[false], now);
        game.time(899);
        game.next(|now| now.points = [4, 1]);
        game.next(|now| now.points = [4, 3]);
    }
    game.steps
}

#[test]
fn the_bar_and_the_countdown_are_the_movies() {
    compare_script(
        |screen| vec![part(screen, -400., 800., 0., 200.)],
        modes_without_a_row,
    );
}

/// Joined while they run. The countdown's clip under the row has a box of a
/// black of hardly any alpha over half the bar.
fn modes_with_a_row() -> Vec<Step> {
    let mut game = Game::open();
    for game_type in [5, 13, 19] {
        let now = at_the_start(Clock::Play(900), 0, 5);
        game.start(game_type, &[false], now);
        game.next(|now| now.points = [1, 0]);
        game.next(|now| now.points = [3, 4]);
        if game_type == 13 {
            for stage in [Hunt::Delivered, Hunt::SuddenDeath, Hunt::Waves] {
                game.steps.push(hunt(game.now, stage));
                game.wait();
            }
        }
    }
    hidden_and_resized(&mut game);
    game.steps
}

#[test]
fn the_bar_over_a_row_is_the_movies() {
    // Without the row, and the hunt's wave beside the time.
    compare_script(
        |screen| {
            vec![
                part(screen, -400., 418., 0., 68.),
                part(screen, 48., 352., 0., 68.),
            ]
        },
        modes_with_a_row,
    );
}

/// Joined again with the score it was left at. The game told that one last
/// and does not repeat it to the new HUD: until it changes the time is
/// alone, and in Team Deathmatch aside of the middle.
fn rejoined(game_type: u32) -> Vec<Step> {
    let mut game = Game::open();
    game.told.points = Some([87, 90]);
    let mut now = at_the_start(Clock::Play(500), 0, 5);
    now.points = [87, 90];
    game.start(game_type, &[false], now);
    game.time(499);
    // One refresh: the movie centres Research's bar at the units' call, which
    // follows the points'.
    game.now.points = [86, 90];
    let refresh = game.refresh();
    game.steps.push(AtOnce(refresh));
    game.wait();
    game.steps
}

#[test]
fn a_score_the_game_does_not_repeat_shows_when_the_movie_shows_it() {
    let region = |screen| vec![part(screen, -400., 800., 0., 68.)];
    compare_script(region, || rejoined(4));
    compare_script(region, || rejoined(5));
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

/// A protective device's match, the same in Blackout and in Faction Wars:
/// of the bar only the countdown is left, with the own faction over it, and
/// with the Tab list the time.
fn held_by_a_mode(list: bool) -> Vec<Step> {
    let mut game = Game::open();
    for force in [&[false][..], &[true], &[true, true]] {
        let now = at_the_start(Clock::Countdown(20), 0, 0);
        game.start(2, force, now);
        if force == [true, true] {
            let teams = counts("root.srp_faction_wars_teams", &[4, 1]);
            game.steps.push(teams);
            game.steps.push(kits("st_srp_hud_border_faction"));
            game.next(|now| now.clock = Clock::Countdown(9));
        }
        game.time(899);
        game.steps.push(flag("root.show_player_list", list));
        game.next(|now| (now.points, now.respawn) = ([1, 2], 4));
        game.steps.push(flag("root.show_player_list", false));
        game.next(|now| now.respawn = 0);
    }
    game.steps
}

#[test]
fn a_mode_that_holds_the_interface_leaves_the_countdown() {
    compare_script(
        |screen| vec![part(screen, -400., 800., 0., 200.)],
        || held_by_a_mode(false),
    );
}

#[test]
fn a_mode_that_holds_the_interface_leaves_the_time_with_the_tab_list() {
    // The Tab list, which is not written yet, begins at 90.
    compare_script(
        |screen| vec![part(screen, -400., 800., 0., 88.)],
        || held_by_a_mode(true),
    );
}
