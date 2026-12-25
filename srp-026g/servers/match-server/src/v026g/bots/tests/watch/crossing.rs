//! The quiet guide's promise, played: nobody who sets out when he says "now" is noticed. He leads two players from one wall to the
//! next, past two men who walk up and down before the walls, and each of the many games is another by its chances. In every second game
//! calm men overlook the guide, and the players come up to him from far behind: they alone could be noticed, and only once they are there.

use std::time::{Duration, Instant};

use super::super::rng::Rng;
use super::guided::{BEHIND_X, FAR_BEHIND_Z, GUIDES_Z, PLAYERS_Z, Squad, quiet, stop};
use super::*;

const GAMES: u32 = 50;
/// In so many of them at the least both players hear his "now": he holds it for one who is still coming up.
const BOTH_GO: usize = 45;
/// Each man's round, there and back.
const ROUNDS: [(Place, [[f32; 2]; 2]); 2] = [(GUARD, [[8.0, 6.0], [8.0, 34.0]]), (FAR, [[4.0, 10.0], [4.0, 34.0]])];
/// The guide finds a gap long before this.
const LONGEST_MS: u32 = 300_000;
/// Nobody notices them where they have come to for so long.
const AFTER_MS: u32 = 2_000;

/// What came of one game.
#[derive(Debug)]
struct Crossing {
    /// From the guide's "wait" to his "now", ms. Zero: he had none of them wait.
    waited_ms: u32,
    /// Who noticed one of them, and when after "now".
    noticed: Option<(Place, u32)>,
    both_went: bool,
    /// The longest that the match took for one step.
    slowest: Duration,
}

fn begins(seed: u32) -> Squad {
    let come_up = seed.is_multiple_of(2);
    let way = GUIDES_Z.map(|z| stop([BEHIND_X, z]));
    let mut squad = Squad::begins(seed, if come_up { FAR_BEHIND_Z } else { PLAYERS_Z[0] }, quiet(way.into()));
    squad.game.bots.treat(MATE, Treated { unnoticed: come_up, ..Treated::default() });
    for (man, round) in ROUNDS {
        let [starts, turns] = round.map(at);
        // Where on his round he is as the guide begins is another in each game.
        let gone = Rng::new((seed * 2 + man as u32).into()).range(0.0, 1.0);
        squad.game.stands_at(man, starts + (turns - starts) * gone);
        let wait = Some(Span { low: 3.0, high: 6.0 });
        let way = round.map(|place| Leg::Stop(Stop { at: at(place), wait, looks: Vec::new() }));
        squad.game.bots.give_duty(man, Some(Duty::Round(Round { way: way.into(), order: Order::ThereAndBack, behind: None })));
    }
    squad
}

fn cross(seed: u32) -> Crossing {
    let mut squad = begins(seed);
    let mut slowest = Duration::ZERO;
    let mut there = None;
    loop {
        let begun = Instant::now();
        squad.step();
        slowest = slowest.max(begun.elapsed());
        let clock = squad.game.clock;
        let [waits_since, now] = [Bark::GuideWait, Bark::GuideNow].map(|word| squad.first_said(word));
        if there.is_none() && now.is_some() && squad.players.iter().all(|player| !player.is_told() || player.has_come(&squad.game)) {
            there = Some(clock);
        }
        let since_now = clock - now.unwrap_or(clock);
        let noticed = [GUARD, FAR].into_iter().find(|&man| squad.game.level(man) != Alert::Calm).map(|man| (man, since_now));
        if noticed.is_some() || there.is_some_and(|there| clock >= there + AFTER_MS) {
            let waited_ms = waits_since.map_or(0, |since| now.unwrap_or(clock) - since);
            return Crossing { waited_ms, noticed, both_went: squad.players.iter().all(|player| player.is_told()), slowest };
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
