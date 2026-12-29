//! Who killed whom since the last world, as every player's kill feed says it (`HUD-LEDGER.md`, `KillFeed`): a [`KillFeed`] reads
//! the [`Kill`]s out of each trusted world.
//!
//! The games count it (exe patch 165's table, [`PlaceDeaths`]): each place's deaths by the hand that dealt them, over the whole
//! match. What the table rose by since the last world is the kills in between ([`rise`]).

use srp_validate::world::PlaceDeaths;

use super::super::counters;
use super::{Place, PlaceState, WorldFacts};

/// One death since the last world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kill {
    pub(crate) victim: Place,
    pub(crate) by: Hand,
    /// When, if the statistics tell: they have the time of each place's last kill of an enemy.
    pub(super) time: Option<u32>,
}

/// The hand that dealt a death.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hand {
    /// Another player's, a teammate's too.
    Of(Place),
    /// No other player's: the world's, or the victim's own.
    NoOthers,
}

/// Whose hands a player died at since the last world ([`killers_of`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::v026g::bots) enum Killers {
    /// These places', each once: one, or several (he died more than once).
    Places(Vec<Place>),
    /// No other player's.
    NoOthers,
    /// The feed does not say: a world without the table.
    Untold,
}

impl Killers {
    /// The players among them.
    pub(in crate::v026g::bots) fn places(&self) -> &[Place] {
        match self {
            Self::Places(places) => places,
            Self::NoOthers | Self::Untold => &[],
        }
    }
}

/// The worlds' own table of who killed whom, here the last one read, empty before the first. A world without it names nobody: its
/// deaths are told, once a world has the table again, with those since.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::v026g::bots) struct KillFeed(Vec<PlaceDeaths>);

impl KillFeed {
    /// The kills since the last world, at `last_world`, by victim; `places` as it left them.
    pub(super) fn read(&mut self, facts: &WorldFacts, places: &[PlaceState], last_world: u32) -> Vec<Kill> {
        if !facts.stats.is_empty() {
            counters::here(|c| c.kill_tables[usize::from(facts.kills.is_none())].add(1));
        }
        let Some(now) = &facts.kills else {
            return Vec::new();
        };
        let mut kills = rise(&self.0, now);
        self.0.clone_from(now);
        date(&mut kills, places, |place| facts.kill_times.get(place).copied().filter(|&at| at > last_world && at <= facts.time));
        kills
    }
}

/// Whose hands `victim` died at in `kills`. Each once: a feed gives a victim's kills hand by hand, so those of one hand are
/// neighbours.
pub(in crate::v026g::bots) fn killers_of(kills: &[Kill], victim: Place) -> Killers {
    let hands = || kills.iter().filter(|kill| kill.victim == victim).map(|kill| kill.by);
    let of = |hand| if let Hand::Of(place) = hand { Some(place) } else { None };
    let mut places: Vec<Place> = hands().filter_map(of).collect();
    places.dedup();
    if !places.is_empty() {
        Killers::Places(places)
    } else if hands().any(|hand| hand == Hand::NoOthers) {
        Killers::NoOthers
    } else {
        Killers::Untold
    }
}

/// What the table rose by from `was` to `now`: a kill a death, by victim, then by hand (the places rising, then nobody). A victim
/// not in `was` had none; a count that fell (another match's table) is no kill.
fn rise(was: &[PlaceDeaths], now: &[PlaceDeaths]) -> Vec<Kill> {
    let mut kills = Vec::new();
    for (victim, now) in now.iter().enumerate() {
        let was = was.get(victim).copied().unwrap_or_default();
        for (by, counts) in now.hands() {
            let rose = counts.deaths().saturating_sub(was.by(by).deaths());
            let by = by.map_or(Hand::NoOthers, |by| Hand::Of(by.index()));
            let kill = Kill { victim, by, time: None };
            kills.extend(std::iter::repeat_n(kill, usize::from(rose)));
        }
    }
    kills
}

/// The times of `kills` that can be told: a death at an enemy's hand, the victim's only one and that enemy's only kill of an
/// enemy, was at his `last_kill` (of several kills it is the last one's, and nothing tells which that was).
fn date(kills: &mut [Kill], places: &[PlaceState], last_kill: impl Fn(Place) -> Option<u32>) {
    let side = |place: Place| places.get(place).map(|state| state.side);
    let enemy = |kill: &Kill| match kill.by {
        Hand::Of(by) => Some(by).filter(|&by| side(by) != side(kill.victim)),
        Hand::NoOthers => None,
    };
    let enemies: Vec<Option<Place>> = kills.iter().map(enemy).collect();
    for i in 0..kills.len() {
        let Some(by) = enemies[i] else { continue };
        let deaths = kills.iter().filter(|kill| kill.victim == kills[i].victim).count();
        let his = enemies.iter().filter(|&&enemy| enemy == Some(by)).count();
        if deaths == 1 && his == 1 {
            kills[i].time = last_kill(by);
        }
    }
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

    /// The table's kills as the deaths it was made of.
    fn named(kills: &[Kill]) -> Vec<(Place, Option<Place>)> {
        let by = |kill: &Kill| match kill.by {
            Hand::Of(by) => Some(by),
            Hand::NoOthers => None,
        };
        kills.iter().map(|kill| (kill.victim, by(kill))).collect()
    }

    /// For 2 to 10 single players: the kills of a world are the deaths since the last one, each once and by its own hand, however
    /// many fell in between.
    #[test]
    fn the_kills_are_what_the_table_rose_by() {
        for n in 2..=10usize {
            let states = places(&(0..n).map(Side::Lone).collect::<Vec<_>>());
            let mut rng = Rng::new(n as u64);
            let (mut feed, mut deaths) = (KillFeed::default(), Vec::new());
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
        let mut feed = KillFeed::default();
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
            let kills = KillFeed::default().read(&world(3_000, 4, deaths, kill_times), &states, 1_000);
            kills.iter().map(|kill| (kill.victim, kill.time)).collect()
        };
        let one_each = [(2, Some(0)), (1, Some(3))];
        assert_eq!(times(&one_each, &[1_200, 0, 0, 2_900]), [(1, Some(2_900)), (2, Some(1_200))]);
        assert_eq!(times(&one_each, &[1_000, 0, 0, 3_001]), [(1, None), (2, None)], "not since the last world");
        assert_eq!(times(&[(2, Some(0)), (3, Some(0))], &[1_200, 0, 0, 0]), [(2, None), (3, None)], "one of two");
        assert_eq!(times(&[(2, Some(0)), (1, Some(0))], &[1_200, 0, 0, 0]), [(1, None), (2, Some(1_200))], "a teammate's");
        assert_eq!(times(&[(2, Some(0)), (2, None)], &[1_200, 0, 0, 0]), [(2, None), (2, None)], "two deaths of his");
    }

    /// A player's killers, each once: two deaths by one hand, a death by the world beside a player's, the world alone, a feed that
    /// does not say.
    #[test]
    fn the_killers_of_a_player_are_named_once_and_nobodys_hand_is_told_from_an_unknown_one() {
        let states = places(&(0..4).map(Side::Lone).collect::<Vec<_>>());
        let deaths = [(0, Some(2)), (0, Some(1)), (0, Some(2)), (1, None), (1, Some(3)), (2, None)];
        let kills = KillFeed::default().read(&world(1_000, 4, &deaths, &[]), &states, 0);
        let killers = [0, 1, 2, 3].map(|victim| killers_of(&kills, victim));
        assert_eq!(killers, [Killers::Places(vec![1, 2]), Killers::Places(vec![3]), Killers::NoOthers, Killers::Untold]);
    }
}
