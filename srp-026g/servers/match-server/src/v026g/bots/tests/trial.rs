//! The trials of a mission (its `tests/run.kdl`) played in a real match: by test players with bodies ([`player`]), among the server's bots
//! ([`acted`]).

use std::collections::BTreeSet;
use std::time::Duration;

use mission::trial::{Act, Hint, Pick, Trial};
use mission::words::{Never, TestResult};
use mission::{Mission, Name, Spot, Whereabouts};
use mission_rule::Verdict;
use survarium::v026g::maps::MapId;

use super::maps::{AtLoad, Maps};
use super::*;
use crate::v026g::missions::Folder;
use mission_run::meadow::{Bell, name, with_a_foe};
use crate::v026g::tests::mission::{missions_map, open_floor, walled_floor};

mod acted;
mod crossings;
mod eyes;
mod fight;
mod hand;
mod lasting;
mod player;
mod sneak;
mod squad;
mod talk;
mod walk;
mod words;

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
    /// The stages that the story was in.
    stages: BTreeSet<Name>,
    restarts_used: u32,
    /// Whether each condition that the trial expects held at the end, in the order of its lines.
    holds: Vec<bool>,
    /// The longest that the story went with no other stage and no task ticked.
    standstill: Duration,
    /// How many of the mission's men the match had no body for.
    never_came: usize,
    commands_lost: usize,
    /// The server's thread time: of its longest poll, and of its dearest second of play.
    longest_poll: Duration,
    worst_second: Duration,
}

/// The story stands still once so long has passed with no other stage and no task ticked.
const STUCK_AFTER: Duration = Duration::from_secs(120);
/// No poll of a mission's match may take more of its thread's time, and no second of play more than a full room of bots costs and
/// a fifth.
const POLL_BUDGET: Duration = Duration::from_millis(30);
const SECOND_BUDGET: Duration = Duration::from_micros(54_600);

/// Plays this trial of the mission on this map.
fn play(map: MapId, mission: Mission, trial: &Trial, maps: Arc<Maps>) -> Outcome {
    play_with(map, mission, trial, maps, |_| ())
}

/// The same, where `meanwhile` sees the match before each look of the players, and may change it.
fn play_with(map: MapId, mut mission: Mission, trial: &Trial, maps: Arc<Maps>, mut meanwhile: impl FnMut(&mut Acted)) -> Outcome {
    let humans = trial.humans as usize;
    if let Some(from) = &trial.from {
        // A mission begins in its first stage.
        mission.head.stages.sort_by_key(|stage| stage != from);
    }
    let limit_s = trial.expect.iter().filter_map(|expect| expect.within).map(|within| within.0).fold(mission.head.time_limit.0, f64::min);
    let mut game = Acted::begins(map, mission, trial, maps);
    let asks = game.trial().expect.iter().filter_map(|expect| expect.holds.clone()).collect();
    game.watches_for(asks);
    let mut players: Vec<Player> = (0..humans).map(|place| Player::new(place, game.trial().stages.clone())).collect();
    let mut voices = vec![Voice::default(); humans];
    let mut diary = Diary::default();
    let mut acts = game.trial().acts.clone();
    let mut began = None;
    loop {
        // Each waits until whom it is done to is there, and the players have had a look at the story.
        if began.is_some() {
            acts.retain(|act| !done(act, &mut game));
        }
        meanwhile(&mut game);
        game.step(|game, place, tick| players[place].plays(tick, game));
        for (place, (voice, player)) in voices.iter_mut().zip(&mut players).enumerate() {
            if game.is_away(place) {
                *voice = Voice::default();
            } else {
                voice.says(place, player.says.take(), &mut game);
            }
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
            return outcome(&game, verdict, after_s, deaths, gave_up);
        }
        assert!(began.is_some() || clock < 60_000, "the story does not begin");
    }
}

/// Does this to the world, if whom it is done to is there: whether it is done.
fn done(act: &Act, game: &mut Acted) -> bool {
    match act {
        Act::Kill(name) => game.kills(name),
        Act::KillHumans => game.kills_players(),
        Act::Hurt { character, to } => game.hurts(character, to.0),
        Act::Disconnect { player, away } => {
            game.goes_away(usize::from(*player) - 1, away.duration().as_millis() as u32);
            true
        }
    }
}

fn outcome(game: &Acted, verdict: Option<Verdict>, after_s: f64, deaths: u32, gave_up: Option<String>) -> Outcome {
    let (watched, never_came, commands_lost) = game.watched();
    Outcome {
        verdict,
        after_s,
        deaths,
        gave_up,
        stages: watched.stages.clone(),
        restarts_used: watched.restarts_used,
        holds: watched.holds.clone(),
        standstill: watched.standstill,
        never_came,
        commands_lost,
        longest_poll: game.longest_poll(),
        worst_second: game.worst_second,
    }
}

/// Whether it came out as the trial expects.
fn is_met(trial: &Trial, outcome: &Outcome) -> bool {
    let mut holds = outcome.holds.iter();
    trial.expect.iter().all(|expect| {
        let is_so = expect.result.is_none_or(|result| match result {
            TestResult::Won => outcome.verdict == Some(Verdict::Won),
            TestResult::Lost => outcome.verdict == Some(Verdict::Lost),
        });
        let is_in_time = expect.within.is_none_or(|within| outcome.after_s <= within.0);
        let are_few = expect.deaths.is_none_or(|most| i64::from(outcome.deaths) <= most);
        let is_reached = expect.stage.as_ref().is_none_or(|stage| outcome.stages.contains(stage));
        let restarted = expect.restarts_used.is_none_or(|used| i64::from(outcome.restarts_used) == used);
        let never = expect.never.is_none_or(|never| !happened(never, outcome));
        let condition = expect.holds.is_none() || holds.next() == Some(&true);
        is_so && is_in_time && are_few && is_reached && restarted && never && condition
    })
}

/// Whether what must not happen did.
fn happened(never: Never, outcome: &Outcome) -> bool {
    match never {
        Never::ShortageOfBodies => outcome.never_came > 0,
        Never::Stuck => outcome.standstill >= STUCK_AFTER,
        Never::CommandLost => outcome.commands_lost > 0,
        Never::OverBudget => outcome.longest_poll > POLL_BUDGET || outcome.worst_second > SECOND_BUDGET,
    }
}

/// What a player's panel has said to the server: his language first, before which it is told nothing.
#[derive(Clone, Default)]
struct Voice {
    said: u16,
}

impl Voice {
    fn says(&mut self, player: Place, line: Option<String>, game: &mut Acted) {
        let language = (self.said == 0 && !game.panel(player).is_empty()).then(|| "L en".to_owned());
        for line in language.into_iter().chain(line) {
            game.says(player, self.said, &line);
            self.said += 1;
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
        for line in lines[self.lines..].iter().filter(|line| !line.starts_with("N ")) {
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
    let trial = trial_of(&mission, 1, hints);
    play(missions_map(), mission, &trial, open_floor())
}

/// A trial of so many players, who all do this in the mission's stage on the open floor.
fn trial_of(mission: &Mission, humans: i64, hints: Vec<Hint>) -> Trial {
    let level = mission.head.difficulties[0].clone();
    let stages = vec![(name("yard"), hints)];
    Trial { humans, level, seed: 1, draws: Vec::new(), lies: Vec::new(), from: None, acts: Vec::new(), posts: Vec::new(), routes: Vec::new(), stages, expect: Vec::new() }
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

/// The baker is asked who he is, the player reads the job's brief, thinks better of it, and takes it when he reads it again.
#[test]
fn a_player_answers_in_a_talk() {
    // A speaker whom no game shows yet is heard by nobody: the talk opens once he and the player are shown.
    let begins = "\n    on entered {\n        timer greet 3\n    }\n    on timer=greet {\n        talk chat\n    }\n    on when=\"took == 1\" {\n        win\n    }";
    let chat = "
    greet {
        say baker \"Ring it for me.\"
    }
    topic who \"Who are you?\" {
        say baker \"The baker.\"
        say baker \"And you?\"
    }
    job take \"I will ring it.\" {
        brief {
            say baker \"Mind the rope.\"
            row where \"The old tower\"
        }
        start \"Start\" {
            set took 1
        }
        back \"Back\"
    }
    leave \"Not now.\"";
    let mission = Bell { head: "fact took 0 min=0 max=1", stages: &[("yard", begins)], talk: Some(("chat", chat)), ..Bell::default() }.compiled();
    let asks = |topic: &str| Hint::Answer(Pick::Topic(name(topic)));
    let outcome = plays_in_the_yard(mission, vec![asks("who"), asks("take"), Hint::Back, asks("take"), Hint::Start]);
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

/// The baker's plan has him call for help at the bell once he fights, and the story waits for the call: the whole way from
/// his errand in the match to the steps that the call's task holds. The search for a win counts on this call being made.
#[test]
fn a_call_for_help_that_a_man_makes_in_a_match_fires_the_rule_that_waits_for_it() {
    let plan = "\n    task hold prio=1 {\n        hold area=bank\n    }\n    task caller prio=5 count=1 while=\"alert(villagers) >= fighting and called == 0\" {\n        call-help at=bridge seconds=6\n        done {\n            set called 1\n        }\n    }";
    let yard = "\n    on entered {\n        encounter plan\n    }\n    on when=\"called == 1\" {\n        win\n    }";
    let bell = Bell { head: "fact called 0 min=0 max=1", encounter: Some(("plan", plan)), stages: &[("yard", yard)], ..Bell::default() };
    let mut mission = with_a_foe(bell.compiled());
    // A man runs for a radio only while he searches and fights nobody. So the players begin behind a wall: one comes round
    // it to them, and his next life begins behind it again.
    let begin = mission.map.points.get_mut(&name("tree")).expect("where the players begin");
    (begin.position.x, begin.position.z) = (-10.0, -10.0);
    let trial = trial_of(&mission, 1, vec![walks(), Hint::Idle(mission::Seconds(60.0))]);
    let outcome = play(missions_map(), mission, &trial, walled_floor());
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
}

/// A man puts a thing down for good in one stage: the next one, which only then waits for its delivery, finds it done as it
/// begins. The search for a win counts on both, that it is given and that a stage looks back at it.
#[test]
fn a_stage_that_begins_looks_back_at_a_thing_that_a_man_delivered_before() {
    let things = "thing box carried at=\"tree\" carriers=\"baker\"";
    let yard = "\n    on entered {\n        order baker {\n            carry thing=box to=bridge\n        }\n    }\n    on delivered=box {\n        timer later 3\n    }\n    on timer=later {\n        goto barn\n    }";
    let barn = "\n    on delivered=box {\n        win\n    }";
    let bell = Bell { things, stages: &[("yard", yard), ("barn", barn)], ..Bell::default() };
    let mission = bell.compiled();
    let trial = trial_of(&mission, 1, vec![Hint::Idle(mission::Seconds(60.0))]);
    let outcome = play_with(missions_map(), mission, &trial, open_floor(), Acted::takes_the_thing);
    assert_eq!(outcome.verdict, Some(Verdict::Won), "{outcome:?}");
    assert_eq!(outcome.stages, ["yard", "barn"].map(name).into(), "{outcome:?}");
}

/// Every trial of the compiled missions in the folder `SRP_MISSIONS`, on the game's own maps; `SRP_TRIAL_SEEDS` times each, once if that is
/// not set. The first has the trial's own seed, each more the next number.
#[test]
#[ignore = "needs SRP_MISSIONS (compiled missions), SRP_GAME_DATA, SRP_MAPDATA_DIR and SRP_MAPDATA_BUILT (their built maps); run alone"]
fn every_trial_of_these_missions_comes_out_as_it_says() {
    let maps = real_maps::dir().expect("SRP_MAPDATA_DIR");
    let built = std::env::var("SRP_MAPDATA_BUILT").expect("SRP_MAPDATA_BUILT");
    let maps = crate::v026g::bot_maps(maps, 1, 1, Some(built.into()), &Tuning::default(), AtLoad::Refuse);
    let folder = Folder::from_env(|_, _| Ok(()));
    assert!(folder.faults.is_empty(), "missions that a server refuses: {:?}", folder.faults);
    let seeds: u64 = std::env::var("SRP_TRIAL_SEEDS").map_or(1, |seeds| seeds.parse().expect("a number of runs"));
    let mut otherwise = Vec::new();
    for (map, mission) in folder.missions.by_map() {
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
