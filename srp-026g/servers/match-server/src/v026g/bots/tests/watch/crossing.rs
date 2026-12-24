//! The quiet guide's promise, played: nobody who sets out when he says "now" is noticed. He leads two players from one wall to the
//! next, past two men who walk up and down before the walls, and each of the many games is another by its chances. In every second game
//! calm men overlook the guide, and the players come up to him from far behind: they alone could be noticed, and only once they are there.

use std::time::{Duration, Instant};

use super::super::body::tests::wall_x;
use super::super::encode::{Decision, Encoder};
use super::super::geom::yaw_to;
use super::super::kin::wrap;
use super::super::rng::Rng;
use super::standin_sneak::queue;
use super::*;

const GAMES: u32 = 50;
/// In so many of them at the least both players hear his "now": he holds it for one who is still coming up.
const BOTH_GO: usize = 45;
/// The walls stand at this x, each from one z to another. From anywhere on the men's rounds they hide the row of friends behind them.
const WALL_X: f32 = 26.0;
const WALLS_Z: [[f32; 2]; 2] = [[0.0, 16.6], [30.0, 37.0]];
/// The second one is no higher than it has to be for somebody who crouches, metres.
const LOW_M: f32 = 1.4;
const BEHIND_X: f32 = 27.3;
/// Where each stands behind the first wall, and behind the second.
const GUIDES_Z: [f32; 2] = [15.0, 34.5];
const PLAYERS: [Place; 2] = [PLAYER, SECOND];
const PLAYERS_Z: [[f32; 2]; 2] = [[14.0, 13.1], [33.5, 32.5]];
/// From where they come up to the guide: he tells nothing to anybody so far off.
const FAR_BEHIND_Z: [f32; 2] = [2.0, 0.9];
/// When they do, ms.
const COME_UP_MS: u32 = 5_000;
/// Each man's round, there and back.
const ROUNDS: [(Place, [[f32; 2]; 2]); 2] = [(GUARD, [[8.0, 6.0], [8.0, 34.0]]), (FAR, [[4.0, 10.0], [4.0, 34.0]])];
/// The guide finds a gap long before this.
const LONGEST_MS: u32 = 300_000;
/// Nobody notices them where they have come to for so long.
const AFTER_MS: u32 = 2_000;

/// A player who does what the guide says: he waits behind the wall, and goes to the next one, crouched, when he hears "now".
struct Follower {
    place: Place,
    /// Where he is, or goes to at `goes_at`.
    to: Vec3,
    next: Vec3,
    is_told: bool,
    /// He answers a word after so long, ms.
    answers_ms: u32,
    goes_at: u32,
    encoder: Encoder,
}

impl Follower {
    /// The guide says "now", which is heard by those who are this near to him.
    fn hears_now(&mut self, within_m: f32, game: &Match) {
        let [him, guide] = [self.place, MATE].map(|place| game.game.bodies[place].feet);
        if (him - guide).length() <= within_m {
            (self.to, self.is_told, self.goes_at) = (self.next, true, game.clock + self.answers_ms);
        }
    }

    fn has_come(&self, game: &Match) -> bool {
        /// He is there when so near, metres.
        const THERE_M: f32 = 0.35;
        game.game.bodies[self.place].feet.distance_xz(self.to) <= THERE_M
    }

    /// What he does at this tick of the game, and the men's match hears of it as of every player.
    fn plays(&mut self, tick: u32, game: &mut Match) {
        let goes = tick >= self.goes_at && !self.has_come(game);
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
    both_went: bool,
    /// The longest that the bots took for one poll.
    slowest: Duration,
}

/// Whether the players come up to a guide whom calm men overlook.
fn come_up(seed: u32) -> bool {
    seed.is_multiple_of(2)
}

fn begins(seed: u32) -> Match {
    let mut solids = WALLS_Z.map(|[from, to]| wall_x(WALL_X, from, to));
    let of_second = solids[1].iter_mut().flat_map(|triangle| &mut triangle.v);
    of_second.for_each(|corner| corner.y = corner.y.min(LOW_M));
    let solids = solids.concat();
    let starts_z = if come_up(seed) { FAR_BEHIND_Z } else { PLAYERS_Z[0] };
    let [first, second] = starts_z.map(|z| [BEHIND_X, z]);
    let setup = Setup { friend: Some(MATE), second: Some(second), solids, seed, ..Setup::with_player_at(first) };
    let mut game = setup.begins();
    game.bots.treat(MATE, Treated { unnoticed: come_up(seed), ..Treated::default() });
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
    let mut players = [0, 1].map(|n| Follower {
        place: PLAYERS[n],
        to: at([BEHIND_X, PLAYERS_Z[0][n]]),
        next: at([BEHIND_X, PLAYERS_Z[1][n]]),
        is_told: false,
        answers_ms: chances.range(300.0, 1_400.0) as u32,
        goes_at: COME_UP_MS,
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
        for did in game.bots.take_done().into_iter().filter(|did| did.by == MATE) {
            match did.what {
                Bark::GuideWait => waits_since = Some(clock),
                Bark::GuideNow => {
                    now = Some(clock);
                    let within_m = did.within_m.expect("a word for those beside him");
                    players.iter_mut().for_each(|player| player.hears_now(within_m, &game));
                }
                _ => {}
            }
        }
        if there.is_none() && now.is_some() && players.iter().all(|player| !player.is_told || player.has_come(&game)) {
            there = Some(clock);
        }
        let since_now = |clock: u32| clock - now.unwrap_or(clock);
        let noticed = [GUARD, FAR].into_iter().find(|&man| game.level(man) != Alert::Calm).map(|man| (man, since_now(clock)));
        if noticed.is_some() || there.is_some_and(|there| clock >= there + AFTER_MS) {
            let waited_ms = waits_since.map_or(0, |since| now.unwrap_or(clock) - since);
            return Crossing { waited_ms, noticed, both_went: players.iter().all(|player| player.is_told), slowest };
        }
        assert!(clock < LONGEST_MS, "game {seed}: they do not get there; \"now\" came at {now:?}");
    }
}

#[test]
fn nobody_who_sets_out_when_the_guide_says_now_is_noticed() {
    let games: Vec<Crossing> = (1..=GAMES).map(cross).collect();
    let mut waits: Vec<u32> = games.iter().map(|game| game.waited_ms).collect();
    waits.sort_unstable();
    let waited = waits.iter().filter(|&&ms| ms > 0).count();
    let slowest = games.iter().map(|game| game.slowest).max();
    let both = games.iter().filter(|game| game.both_went).count();
    println!("both went in {both} of {GAMES}");
    println!("{waited} of {GAMES} had to wait: half of all up to {} ms, the longest {} ms; the slowest step {slowest:?}", waits[waits.len() / 2], waits[waits.len() - 1]);
    let noticed: Vec<_> = games.iter().zip(1..).filter(|(game, _)| game.noticed.is_some()).map(|(game, seed)| (seed, game)).collect();
    assert!(noticed.is_empty(), "{noticed:?}");
    assert!(both >= BOTH_GO, "both players went in {both} games only");
}
