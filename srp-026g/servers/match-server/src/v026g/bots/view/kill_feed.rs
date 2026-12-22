//! Who killed whom since the last world, as every player's kill feed says it (`HUD-LEDGER.md`, `KillFeed`): a [`KillFeed`] reads
//! the [`Kill`]s out of each trusted world.
//!
//! The games count it (exe patch 165's table, [`PlaceDeaths`]): each place's deaths by the hand that dealt them, over the whole
//! match. What the table rose by since the last world is the kills in between ([`rise`]).

use srp_validate::world::PlaceDeaths;
use survarium::v026g::maps::Sides;

use super::super::counters;
use super::{Place, PlaceState, WorldFacts};

/// One death since the last world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kill {
    pub(crate) victim: Place,
    /// Whose kill it is, a teammate's too; none: the world's, or its own hand.
    pub(crate) by: Option<Place>,
    /// When, if the statistics tell: they have the time of each place's last kill of an enemy.
    pub(super) time: Option<u32>,
}

/// Where a match takes its kills from.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::v026g::bots) enum KillFeed {
    /// The worlds' own table; here the last one read, empty before the first. A world without it names nobody: its deaths are
    /// told, once a world has the table again, with those since.
    Table(Vec<PlaceDeaths>),
    /// The statistics: every enemy whose kills rose since the last world is taken for the killer of every death in it. Two teams
    /// with `skill.kills_from_table` off, the bench's OFF arm; it goes with the switch.
    RisenKills,
}

impl KillFeed {
    /// The feed of a match of `shape`. Every player alone always reads the table; two teams with `from_table`
    /// (`skill.kills_from_table`).
    pub(in crate::v026g::bots) fn of(shape: Sides, from_table: bool) -> Self {
        match shape {
            Sides::Own => Self::Table(Vec::new()),
            Sides::Teams if from_table => Self::Table(Vec::new()),
            Sides::Teams => Self::RisenKills,
        }
    }

    /// The kills since the last world, at `last_world`, by victim; `places` as it left them.
    pub(super) fn read(&mut self, facts: &WorldFacts, places: &[PlaceState], last_world: u32) -> Vec<Kill> {
        if !facts.stats.is_empty() {
            counters::here(|c| c.kill_tables[usize::from(facts.kills.is_none())].add(1));
        }
        let last_kill = |place: Place| facts.kill_times.get(place).copied().filter(|&at| at > last_world && at <= facts.time);
        match self {
            Self::Table(last) => {
                let Some(now) = &facts.kills else {
                    return Vec::new();
                };
                let mut kills = rise(last, now);
                last.clone_from(now);
                date(&mut kills, places, last_kill);
                kills
            }
            Self::RisenKills => risen_kills(facts, places, last_kill),
        }
    }
}

/// The hands `victim` died at in `kills`, each once.
pub(in crate::v026g::bots) fn killers_of(kills: &[Kill], victim: Place) -> Vec<Place> {
    let mut hands: Vec<Place> = kills.iter().filter(|kill| kill.victim == victim).filter_map(|kill| kill.by).collect();
    hands.dedup();
    hands
}

/// What the table rose by from `was` to `now`: a kill a death, by victim, then by hand (the places rising, then nobody). A victim
/// not in `was` had none; a count that fell (another match's table) is no kill.
fn rise(was: &[PlaceDeaths], now: &[PlaceDeaths]) -> Vec<Kill> {
    let mut kills = Vec::new();
    for (victim, now) in now.iter().enumerate() {
        let was = was.get(victim).copied().unwrap_or_default();
        for (by, counts) in now.hands() {
            let rose = counts.deaths().saturating_sub(was.by(by).deaths());
            let kill = Kill { victim, by: by.map(srp_validate::Place::index), time: None };
            kills.extend(std::iter::repeat_n(kill, usize::from(rose)));
        }
    }
    kills
}

/// The times of `kills` that can be told: a death at an enemy's hand, the victim's only one and that enemy's only kill of an
/// enemy, was at his `last_kill` (of several kills it is the last one's, and nothing tells which that was).
fn date(kills: &mut [Kill], places: &[PlaceState], last_kill: impl Fn(Place) -> Option<u32>) {
    let side = |place: Place| places.get(place).map(|state| state.side);
    let an_enemys: Vec<bool> = kills.iter().map(|kill| kill.by.is_some_and(|by| side(by) != side(kill.victim))).collect();
    for i in 0..kills.len() {
        let Kill { victim, by, .. } = kills[i];
        let deaths = kills.iter().filter(|kill| kill.victim == victim).count();
        let his = kills.iter().zip(&an_enemys).filter(|&(kill, &enemy)| enemy && kill.by == by).count();
        if an_enemys[i] && deaths == 1 && his == 1 {
            kills[i].time = by.and_then(&last_kill);
        }
    }
}

/// [`KillFeed::RisenKills`]: each death by every enemy whose kills rose, by nobody where none did; at the killer's `last_kill`
/// where one killer and one victim are all.
fn risen_kills(facts: &WorldFacts, places: &[PlaceState], last_kill: impl Fn(Place) -> Option<u32>) -> Vec<Kill> {
    let risen = |by: fn(&(u32, u32, u32)) -> u32| -> Vec<Place> {
        let stats = facts.stats.iter().zip(places).enumerate();
        stats.filter(|(_, (now, state))| by(now) > by(&state.stats)).map(|(place, _)| place).collect()
    };
    let (killers, victims) = (risen(|stats| stats.0), risen(|stats| stats.1));
    let time = match (&killers[..], &victims[..]) {
        ([killer], [_]) => last_kill(*killer),
        _ => None,
    };
    let mut kills = Vec::new();
    for victim in victims {
        let before = kills.len();
        let enemies = killers.iter().filter(|&&by| places[by].side != places[victim].side);
        kills.extend(enemies.map(|&by| Kill { victim, by: Some(by), time }));
        if kills.len() == before {
            kills.push(Kill { victim, by: None, time });
        }
    }
    kills
}

#[cfg(test)]
mod tests {
    use super::super::super::rng::Rng;
    use super::super::super::side::Side;
    use super::super::super::tests::kill_feed::table_of;
    use super::*;

    fn places(sides: &[Side]) -> Vec<PlaceState> {
        sides.iter().map(|&side| PlaceState::new(side, true)).collect()
    }

    /// A world at `time` with the table after `deaths`, and `kill_times` by place.
    fn world(time: u32, places: usize, deaths: &[(Place, Option<Place>)], kill_times: &[u32]) -> WorldFacts {
        let kills = Some(table_of(places, deaths));
        WorldFacts { time, stats: vec![(0, 0, 0); places], kills, kill_times: kill_times.to_vec(), ..WorldFacts::default() }
    }

    fn named(kills: &[Kill]) -> Vec<(Place, Option<Place>)> {
        kills.iter().map(|kill| (kill.victim, kill.by)).collect()
    }

    /// Every match of single players reads the table, whatever the switch says; two teams by the switch.
    #[test]
    fn single_players_always_read_the_table_and_two_teams_by_the_switch() {
        for on in [false, true] {
            assert_eq!(KillFeed::of(Sides::Own, on), KillFeed::Table(Vec::new()));
        }
        assert_eq!(KillFeed::of(Sides::Teams, true), KillFeed::Table(Vec::new()));
        assert_eq!(KillFeed::of(Sides::Teams, false), KillFeed::RisenKills);
    }

    /// For 2 to 10 single players: the kills of a world are the deaths since the last one, each once and by its own hand, however
    /// many fell in between.
    #[test]
    fn the_kills_are_what_the_table_rose_by() {
        for n in 2..=10usize {
            let states = places(&(0..n).map(Side::Lone).collect::<Vec<_>>());
            let mut rng = Rng::new(n as u64);
            let (mut feed, mut deaths) = (KillFeed::of(Sides::Own, false), Vec::new());
            for time in 1..=40u32 {
                let new: Vec<(Place, Option<Place>)> = (0..rng.below(5))
                    .map(|_| {
                        let (victim, by) = (rng.below(n), rng.below(n + 1));
                        (victim, Some(by).filter(|&by| by < n && by != victim))
                    })
                    .collect();
                deaths.extend(&new);
                let read = named(&feed.read(&world(time, n, &deaths, &[]), &states, time - 1));
                let sorted = |mut kills: Vec<(Place, Option<Place>)>| {
                    kills.sort_unstable();
                    kills
                };
                assert_eq!(sorted(read), sorted(new), "{n} players, world {time}");
            }
        }
    }

    /// A world without the table names nobody; the next one with it tells its deaths too. A table that starts again is no kill.
    #[test]
    fn a_world_without_the_table_names_nobody() {
        let states = places(&[Side::Lone(0), Side::Lone(1), Side::Lone(2)]);
        let mut feed = KillFeed::of(Sides::Own, false);
        assert_eq!(named(&feed.read(&world(1_000, 3, &[(1, Some(0))], &[]), &states, 0)), [(1, Some(0))]);
        let silent = WorldFacts { time: 2_000, stats: vec![(9, 9, 9); 3], ..WorldFacts::default() };
        assert_eq!(feed.read(&silent, &states, 1_000), []);
        let since = [(1, Some(0)), (2, Some(1)), (0, None)];
        assert_eq!(named(&feed.read(&world(3_000, 3, &since, &[]), &states, 2_000)), [(0, None), (2, Some(1))]);
        assert_eq!(feed.read(&world(4_000, 3, &[], &[]), &states, 3_000), []);
        assert_eq!(named(&feed.read(&world(5_000, 3, &[(1, Some(2))], &[]), &states, 4_000)), [(1, Some(2))]);
    }

    /// Two kills in one world each have their killer's own time; one of several by the same hand has none, nor has a teammate's
    /// (the game times kills of enemies), nor a time from before the last world.
    #[test]
    fn a_kill_is_dated_by_its_killers_only_kill() {
        let states = places(&[Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND]);
        let times = |deaths: &[(Place, Option<Place>)], kill_times: &[u32]| -> Vec<(Place, Option<u32>)> {
            let kills = KillFeed::of(Sides::Teams, true).read(&world(3_000, 4, deaths, kill_times), &states, 1_000);
            kills.iter().map(|kill| (kill.victim, kill.time)).collect()
        };
        let one_each = [(2, Some(0)), (1, Some(3))];
        assert_eq!(times(&one_each, &[1_200, 0, 0, 2_900]), [(1, Some(2_900)), (2, Some(1_200))]);
        assert_eq!(times(&one_each, &[1_000, 0, 0, 3_001]), [(1, None), (2, None)], "not since the last world");
        assert_eq!(times(&[(2, Some(0)), (3, Some(0))], &[1_200, 0, 0, 0]), [(2, None), (3, None)], "one of two");
        assert_eq!(times(&[(2, Some(0)), (1, Some(0))], &[1_200, 0, 0, 0]), [(1, None), (2, Some(1_200))], "a teammate's");
        assert_eq!(times(&[(2, Some(0)), (2, None)], &[1_200, 0, 0, 0]), [(2, None), (2, None)], "two deaths of his");
    }

    /// The switch off: every enemy whose kills rose is each death's killer, and one killer and one victim give the time.
    #[test]
    fn with_the_switch_off_the_killers_are_the_enemies_whose_kills_rose() {
        let states = places(&[Side::FIRST, Side::FIRST, Side::SECOND, Side::SECOND]);
        let read = |stats: [(u32, u32, u32); 4]| {
            let facts = WorldFacts { time: 2_000, stats: stats.to_vec(), kill_times: vec![1_500; 4], ..WorldFacts::default() };
            KillFeed::of(Sides::Teams, false).read(&facts, &states, 1_000)
        };
        let kill = |victim, by, time| Kill { victim, by, time };
        assert_eq!(read([(1, 0, 1), (0, 0, 0), (0, 1, 0), (0, 0, 0)]), [kill(2, Some(0), Some(1_500))]);
        assert_eq!(read([(0, 0, 0), (0, 0, 0), (0, 1, 0), (0, 0, 0)]), [kill(2, None, None)]);
        assert_eq!(
            read([(1, 0, 1), (1, 1, 0), (0, 1, 0), (1, 0, 1)]),
            [kill(1, Some(3), None), kill(2, Some(0), None), kill(2, Some(1), None)]
        );
    }
}
