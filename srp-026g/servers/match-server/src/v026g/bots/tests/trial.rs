//! The trials of a mission (its `tests/run.kdl`) played in a real match: by test players with bodies ([`player`]), among the server's bots
//! ([`acted`]).

use mission::trial::{Act, Hint, Trial};
use mission::words::TestResult;
use mission::{Mission, Name, Spot, Whereabouts};
use mission_rule::Verdict;
use survarium::v026g::maps::MapId;

use super::maps::{AtLoad, Maps};
use super::*;
use crate::v026g::missions::Missions;
use crate::v026g::missions::meadow::{Bell, name, with_a_foe};
use crate::v026g::tests::mission::{missions_map, open_floor};

mod acted;
mod eyes;
mod fight;
mod hand;
mod player;
mod sneak;
mod walk;

use acted::Acted;
use player::Player;

/// How a played trial came out.
#[derive(Debug)]
struct Outcome {
    /// None: the mission was not over when the time was.
    verdict: Option<Verdict>,
    /// How long it was played, in the match's seconds.
    after_s: f64,
    /// Of all players.
    deaths: u32,
    /// Why a player went no further.
    gave_up: Option<String>,
}

/// Plays this trial of the mission on this map.
fn play(map: MapId, mut mission: Mission, trial: &Trial, maps: Arc<Maps>) -> Outcome {
    let humans = trial.humans as usize;
    if let Some(from) = &trial.from {
        // A mission begins in its first stage.
        mission.head.stages.sort_by_key(|stage| stage != from);
    }
    let limit_s = trial.expect.iter().filter_map(|expect| expect.within).map(|within| within.0).fold(mission.head.time_limit.0, f64::min);
    let mut game = Acted::begins(map, mission, trial, maps);
    let mut players: Vec<Player> = (0..humans).map(|place| Player::new(place, game.trial().stages.clone())).collect();
    let mut answers = vec![Answers::default(); humans];
    let mut diary = Diary::default();
    let acts = game.trial().acts.clone();
    let mut acts = acts.as_slice();
    let mut began = None;
    loop {
        if let [Act::Kill(name), rest @ ..] = acts
            && game.kills(name)
        {
            acts = rest;
        }
        game.step(|game, place, tick| players[place].plays(tick, game));
        for (player, answers) in answers.iter_mut().enumerate() {
            answers.goes_on(player, &mut game);
        }
        diary.notes(&game);
        let clock = game.clock();
        if game.story().1.is_some() {
            began.get_or_insert(clock);
        }
        let after_s = f64::from(clock - began.unwrap_or(clock)) / 1000.0;
        let verdict = game.verdict();
        let gave_up = players.iter().find_map(|player| player.gave_up.clone());
        if verdict.is_some() || gave_up.is_some() || after_s > limit_s {
            game.assert_no_faults();
            let deaths = players.iter().map(|player| player.deaths).sum();
            return Outcome { verdict, after_s, deaths, gave_up };
        }
        assert!(began.is_some() || clock < 60_000, "the story does not begin");
    }
}

/// Whether it came out as the trial expects.
fn is_met(trial: &Trial, outcome: &Outcome) -> bool {
    trial.expect.iter().all(|expect| {
        let is_so = expect.result.is_none_or(|result| match result {
            TestResult::Won => outcome.verdict == Some(Verdict::Won),
            TestResult::Lost => outcome.verdict == Some(Verdict::Lost),
        });
        let is_in_time = expect.within.is_none_or(|within| outcome.after_s <= within.0);
        is_so && is_in_time && expect.deaths.is_none_or(|most| i64::from(outcome.deaths) <= most)
    })
}

/// A player's panel, which is told nothing before it has said its language.
#[derive(Clone, Default)]
struct Answers {
    is_asked: bool,
}

impl Answers {
    fn goes_on(&mut self, player: Place, game: &mut Acted) {
        if !self.is_asked && !game.panel(player).is_empty() {
            self.is_asked = true;
            game.says(player, 0, "L en");
        }
    }
}

/// What the players' panels show and where everybody is, for whoever reads a run.
#[derive(Default)]
struct Diary {
    lines: usize,
    next: u32,
}

impl Diary {
    fn notes(&mut self, game: &Acted) {
        let clock = game.clock();
        let lines = game.panel(0);
        for line in lines[self.lines..].iter().filter(|line| !line.starts_with("T ")) {
            eprintln!("{clock} ms: the panel is told {line:?}");
        }
        self.lines = lines.len();
        if clock >= self.next {
            self.next = clock + 1_000;
            let bodies = game.game.bodies.iter().enumerate().filter(|(_, body)| body.alive);
            let bodies: Vec<String> = bodies.map(|(place, body)| Self::of(game, place, body)).collect();
            eprintln!("{clock} ms, {} worlds refused: {}", game.worlds_refused(0), bodies.join(" | "));
        }
    }

    /// His place, where he is, where he looks and how much of him is left; how alert a bot is and at whom it aims; what he has shot and hit.
    fn of(game: &Acted, place: Place, body: &Body) -> String {
        let bot = game.bots().and_then(|bots| bots.bots[place].as_ref());
        let mind = bot.map(|bot| {
            let level = bot.features.alert.level().map_or("Unmoved".into(), |level| format!("{level:?}"));
            let target = bot.reflex.target().map_or(String::new(), |target| format!(" aims at {target}"));
            format!(" {level}{target}")
        });
        let Vec3 { x, y, z } = body.feet;
        let (yaw, health) = (body.yaw.to_degrees(), body.health * 100.0);
        let (shots, hits) = game.game.shots_hits[place];
        format!("{place} {x:.1} {y:.1} {z:.1} yaw {yaw:.0} {health:.0} % {hits}/{shots}{}", mind.unwrap_or_default())
    }
}

/// Where the bell is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hangs {
    BeforeHim,
    OnGround,
    /// The mission's files say of it that it lies there.
    OnGroundWithPin,
}

/// On the open floor a player comes from the tree to the bell, as the hint says, and rings it.
fn rings_a_bell(hangs: Hangs, comes: Hint) -> Outcome {
    let rings = "\n    on use=bridge prompt=\"Ring\" {\n        win\n    }";
    let mut mission = Bell { stages: &[("yard", rings)], ..Bell::default() }.compiled();
    let point = mission.map.points.get_mut(&bell()).expect("the bell");
    point.position.y = if hangs == Hangs::BeforeHim { 0.9 } else { 0.0 };
    point.on_ground = hangs == Hangs::OnGroundWithPin;
    plays_in_the_yard(mission, vec![comes, Hint::Use(Whereabouts::At(Spot::Point(bell())))])
}

/// One player does this in the only stage of a mission on the open floor.
fn plays_in_the_yard(mission: Mission, hints: Vec<Hint>) -> Outcome {
    let stages = vec![(name("yard"), hints)];
    let level = mission.head.difficulties[0].clone();
    let trial = Trial { humans: 1, level, seed: 1, draws: Vec::new(), from: None, acts: Vec::new(), posts: Vec::new(), routes: Vec::new(), stages, expect: Vec::new() };
    play(missions_map(), mission, &trial, open_floor())
}

fn walks() -> Hint {
    Hint::Walk { to: bell(), avoid: None }
}

fn bell() -> Name {
    name("bridge")
}

#[test]
fn a_player_rings_the_bell_that_he_sees() {
    let outcome = rings_a_bell(Hangs::BeforeHim, walks());
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

/// The server would let him: the use key asks where he looks, and nobody looks there.
#[test]
fn a_player_does_not_find_what_lies_at_his_feet() {
    let outcome = rings_a_bell(Hangs::OnGround, walks());
    assert!(outcome.verdict.is_none() && outcome.gave_up.is_some(), "{outcome:?}");
}

#[test]
fn a_player_finds_on_the_ground_what_a_pin_shows_him() {
    let outcome = rings_a_bell(Hangs::OnGroundWithPin, walks());
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

/// The bell is out of everybody's sight, and nobody is there who could notice him.
#[test]
fn a_player_sneaks_where_nobody_is() {
    let outcome = rings_a_bell(Hangs::BeforeHim, Hint::Sneak { to: bell() });
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

/// The baker, who stands at the bell, is a foe here, armed as he is.
#[test]
fn a_player_fights_until_none_of_them_is_left() {
    let left = "\n    on when=\"left(villagers) == 0\" {\n        win\n    }";
    let mission = with_a_foe(Bell { stages: &[("yard", left)], ..Bell::default() }.compiled());
    let outcome = plays_in_the_yard(mission, vec![Hint::Clear(name("villagers"))]);
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

/// Every trial of the compiled missions in the folder `SRP_MISSIONS`, on the game's own maps; `SRP_TRIAL_SEEDS` times each, once if that is
/// not set. The first has the trial's own seed, each more the next number.
#[test]
#[ignore = "needs SRP_MISSIONS (compiled missions), SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (their built maps); run alone"]
fn every_trial_of_these_missions_comes_out_as_it_says() {
    let maps = real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
    let maps = crate::v026g::bot_maps(maps, 1, 1, Some(built.into()), &Tuning::default(), AtLoad::Refuse);
    let missions = Missions::from_env().expect("missions that a server takes");
    let seeds: u64 = std::env::var("SRP_TRIAL_SEEDS").map_or(1, |seeds| seeds.parse().expect("a number of runs"));
    let mut otherwise = Vec::new();
    for (map, mission) in missions.by_map() {
        for (name, trial) in &mission.trials {
            for seed in (trial.seed..).take(seeds as usize) {
                let trial = &Trial { seed, ..trial.clone() };
                let started = std::time::Instant::now();
                let outcome = play(map, Mission::clone(mission), trial, maps.clone());
                let title = format!("{} {name}, seed {seed}", mission.head.name);
                eprintln!("{title}: {outcome:?}, played in {:.1} s", started.elapsed().as_secs_f32());
                if !is_met(trial, &outcome) {
                    otherwise.push(format!("{title}: {outcome:?}, and it expects {:?}", trial.expect));
                }
            }
        }
    }
    assert!(otherwise.is_empty(), "{}", otherwise.join("\n"));
}
