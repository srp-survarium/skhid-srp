//! The quiet guide's promise, played: nobody who sets out when he says "now" is noticed. He leads two players from one wall to the
//! next, past two men who walk up and down before the walls, and each of the many games is another by its chances.

use std::time::{Duration, Instant};

use super::super::body::tests::wall_x;
use super::super::encode::{Decision, Encoder};
use super::super::geom::yaw_to;
use super::super::kin::wrap;
use super::super::rng::Rng;
use super::standin_sneak::queue;
use super::*;

const GAMES: u32 = 50;
/// The walls stand at this x, each from one z to another. From anywhere on the men's rounds they hide the row of friends behind them.
const WALL_X: f32 = 26.0;
const WALLS_Z: [[f32; 2]; 2] = [[4.4, 11.4], [21.8, 28.0]];
const BEHIND_X: f32 = 27.3;
/// Where each stands behind the first wall, and behind the second. Every man has room beside the next.
const GUIDES_Z: [f32; 2] = [8.6, 26.2];
const PLAYERS: [(Place, [f32; 2]); 2] = [(PLAYER, [7.6, 25.2]), (SECOND, [6.7, 24.2])];
/// Each man's round, there and back.
const ROUNDS: [(Place, [[f32; 2]; 2]); 2] = [(GUARD, [[8.0, 6.0], [8.0, 34.0]]), (FAR, [[4.0, 10.0], [4.0, 34.0]])];
/// The guide finds a gap long before this.
const LONGEST_MS: u32 = 300_000;
/// Nobody notices them where they have come to for so long.
const AFTER_MS: u32 = 2_000;

/// A player who does what the guide says: he waits behind the wall, and goes to the next one, crouched, when he hears "now".
struct Follower {
    place: Place,
    to: Vec3,
    /// He answers a word after so long, ms.
    answers_ms: u32,
    goes_at: Option<u32>,
    encoder: Encoder,
}

impl Follower {
    fn has_come(&self, game: &Match) -> bool {
        /// He is there when so near, metres.
        const THERE_M: f32 = 0.35;
        game.game.bodies[self.place].feet.distance_xz(self.to) <= THERE_M
    }

    /// What he does at this tick of the game, and the men's match hears of it as of every player.
    fn plays(&mut self, tick: u32, game: &mut Match) {
        let goes = self.goes_at.is_some_and(|at| tick >= at) && !self.has_come(game);
        let body = &game.game.bodies[self.place];
        let turn = (wrap(yaw_to(body.feet, self.to) - body.yaw), 0.0);
        let decision = Decision { keys: if goes { key::CROUCH | key::FORWARD } else { key::CROUCH }, turn };
        if let Some(input) = self.encoder.encode(tick, decision).0 {
            queue(&mut game.game, self.place, tick, &input);
            game.bots.input(self.place, tick, 0, &input);
        }
    }
}

/// What came of one game.
#[derive(Debug)]
struct Crossing {
    /// From the guide's "wait" to his "now", ms. Zero: he had none of them wait.
    waited_ms: u32,
    /// Who noticed one of them, and when after "now".
    noticed: Option<(Place, u32)>,
    /// The longest that the bots took for one poll.
    slowest: Duration,
}

fn begins(seed: u32) -> Match {
    let solids = WALLS_Z.map(|[from, to]| wall_x(WALL_X, from, to)).concat();
    let [first, second] = PLAYERS.map(|(_, [z, _])| [BEHIND_X, z]);
    let setup = Setup { friend: Some(MATE), second: Some(second), solids, seed, ..Setup::with_player_at(first) };
    let mut game = setup.begins();
    let stop = |at: Vec3, wait| Leg::Stop(Stop { at, wait, looks: Vec::new() });
    for (man, round) in ROUNDS {
        let [starts, turns] = round.map(at);
        // Where on his round he is as the guide begins is another in each game.
        let gone = Rng::new((seed * 2 + man as u32).into()).range(0.0, 1.0);
        game.stands_at(man, starts + (turns - starts) * gone);
        let way = [starts, turns].map(|at| stop(at, Some(Span { low: 3.0, high: 6.0 })));
        game.bots.give_duty(man, Some(Duty::Round(Round { way: way.into(), order: Order::ThereAndBack, behind: None })));
    }
    let way = GUIDES_Z.map(|z| at([BEHIND_X, z]));
    game.stands_at(MATE, way[0]);
    let lead = Lead { way: way.map(|at| stop(at, None)).into(), how: How::Quiet, keeps: Keeps::default(), told: Told::ToCome };
    game.bots.give_duty(MATE, Some(Duty::Lead(lead)));
    game
}

fn cross(seed: u32) -> Crossing {
    let mut game = begins(seed);
    let mut chances = Rng::new(seed.into());
    let mut players = PLAYERS.map(|(place, [_, z])| Follower {
        place,
        to: at([BEHIND_X, z]),
        answers_ms: chances.range(300.0, 1_400.0) as u32,
        goes_at: None,
        encoder: Encoder::default(),
    });
    let (mut waits_since, mut now, mut there) = (None, None, None);
    let mut slowest = Duration::ZERO;
    loop {
        let tick = game.game.tick + TICK_MS;
        if tick <= game.clock + 25 {
            players.iter_mut().for_each(|player| player.plays(tick, &mut game));
        }
        let begun = Instant::now();
        game.step(MATE);
        slowest = slowest.max(begun.elapsed());
        let clock = game.clock;
        for word in game.bots.take_done().into_iter().filter(|did| did.by == MATE).map(|did| did.what) {
            match word {
                Bark::GuideWait => waits_since = Some(clock),
                Bark::GuideNow => {
                    now = Some(clock);
                    players.iter_mut().for_each(|player| player.goes_at = Some(clock + player.answers_ms));
                }
                _ => {}
            }
        }
        if there.is_none() && players.iter().all(|player| player.has_come(&game)) {
            there = Some(clock);
        }
        let since_now = |clock: u32| clock - now.unwrap_or(clock);
        let noticed = [GUARD, FAR].into_iter().find(|&man| game.level(man) != Alert::Calm).map(|man| (man, since_now(clock)));
        if noticed.is_some() || there.is_some_and(|there| clock >= there + AFTER_MS) {
            let waited_ms = waits_since.map_or(0, |since| now.unwrap_or(clock) - since);
            return Crossing { waited_ms, noticed, slowest };
        }
        assert!(clock < LONGEST_MS, "game {seed}: they do not get there; \"now\" came at {now:?}");
    }
}

/// The guide is no careful friend here, whom calm men would overlook: he is seen as the players are.
#[test]
fn nobody_who_sets_out_when_the_guide_says_now_is_noticed() {
    let games: Vec<Crossing> = (1..=GAMES).map(cross).collect();
    let mut waits: Vec<u32> = games.iter().map(|game| game.waited_ms).collect();
    waits.sort_unstable();
    let waited = waits.iter().filter(|&&ms| ms > 0).count();
    let slowest = games.iter().map(|game| game.slowest).max();
    println!("{waited} of {GAMES} had to wait: half of all up to {} ms, the longest {} ms; the slowest step {slowest:?}", waits[waits.len() / 2], waits[waits.len() - 1]);
    let noticed: Vec<_> = games.iter().zip(1..).filter(|(game, _)| game.noticed.is_some()).map(|(game, seed)| (seed, game)).collect();
    assert!(noticed.is_empty(), "{noticed:?}");
}
