use super::*;

/// Alice (0) against Bob (1), each with a bot (2 is Bob's mate, 3 Alice's).
const FIGHTERS: [Fighter; 4] = [
    Fighter::Human { side: 0 },
    Fighter::Human { side: 1 },
    Fighter::Bot { side: 1 },
    Fighter::Bot { side: 0 },
];

/// A place's counters so far, on its kit 0.
#[derive(Clone, Copy, Default)]
struct Seen {
    kills: u16,
    headshots: u16,
    deaths: u16,
    suicides: u16,
}

fn seen(kills: u16, deaths: u16) -> Seen {
    Seen {
        kills,
        deaths,
        ..Seen::default()
    }
}

fn statistics(places: [Seen; 4]) -> Statistics {
    Statistics {
        players: places
            .iter()
            .map(|place| {
                let mut player = PlayerStatistics::default();
                player.events[event::KILL][0] = place.kills;
                player.events[event::HEADSHOT_KILL][0] = place.headshots;
                player.events[event::DEATH][0] = place.deaths;
                player.events[event::SUICIDE][0] = place.suicides;
                player
            })
            .collect(),
        ..Statistics::default()
    }
}

/// The tally of these worlds in turn.
fn tally(worlds: &[[Seen; 4]]) -> Tally {
    let mut tally = Tally::default();
    for &world in worlds {
        tally.observe(&statistics(world), &FIGHTERS);
    }
    tally
}

/// The brief's match: Alice kills Bob twice (once by a headshot) and Bob's
/// bot five times; Bob's bot kills her once, Bob kills her bot. Alice counts
/// 2 kills and no death, Bob 2 deaths, and nothing of the bots is in either.
#[test]
fn a_human_counts_the_humans_it_killed_and_died_to_never_the_bots() {
    let mut worlds = Vec::new();
    let [mut alice, mut bob, mut bobs_bot, mut alices_bot] = [Seen::default(); 4];
    // Alice kills Bob by a headshot.
    alice.kills = 1;
    alice.headshots = 1;
    bob.deaths = 1;
    worlds.push([alice, bob, bobs_bot, alices_bot]);
    // Alice kills Bob's bot five times, in two worlds.
    for killed in [2, 3] {
        alice.kills += killed;
        bobs_bot.deaths += killed;
        worlds.push([alice, bob, bobs_bot, alices_bot]);
    }
    // Alice kills Bob again.
    alice.kills += 1;
    bob.deaths += 1;
    worlds.push([alice, bob, bobs_bot, alices_bot]);
    // Bob's bot kills Alice; Bob kills Alice's bot.
    bobs_bot.kills += 1;
    alice.deaths += 1;
    bob.kills += 1;
    alices_bot.deaths += 1;
    worlds.push([alice, bob, bobs_bot, alices_bot]);

    let tally = tally(&worlds);
    let alice = AgainstHumans {
        kills: 2,
        headshots: 1,
        ..AgainstHumans::default()
    };
    let bob = AgainstHumans {
        deaths: 2,
        ..AgainstHumans::default()
    };
    assert_eq!((tally.of(0), tally.of(1)), (Some(alice), Some(bob)));
    assert_eq!((tally.of(2), tally.of(3)), (None, None));
}

/// Between two worlds a kill is of a human only when every enemy that died
/// was one, and a death at a human's hand only when every enemy that killed
/// was one and every death was an enemy's kill. What cannot be told counts
/// for neither.
#[test]
fn kills_and_deaths_that_cannot_be_told_count_for_neither() {
    let kills_of = |tally: &Tally, place| tally.of(place).map(|fights| fights.kills);
    let deaths_of = |tally: &Tally, place| tally.of(place).map(|fights| fights.deaths);

    // Alice kills Bob and Bob's bot: her kills are of a human and a bot,
    // which is which not known. Bob died at hers, the one killer.
    let mixed = tally(&[[seen(2, 0), seen(0, 1), seen(0, 1), seen(0, 0)]]);
    assert_eq!((mixed.of(0), deaths_of(&mixed, 1)), (None, Some(1)));

    // Alice kills Bob as her own bot dies to the world: her kill is Bob's,
    // but Bob's death could be the world's.
    let fell = tally(&[[seen(1, 0), seen(0, 1), seen(0, 0), seen(0, 1)]]);
    assert_eq!((kills_of(&fell, 0), fell.of(1)), (Some(1), None));

    // Alice kills Bob's bot, which kills her, and Bob kills her bot: a human
    // and a bot of her enemies killed, a human and a bot of his died. Her
    // death and his kill are not known; her kill was a bot's.
    let traded = tally(&[[seen(1, 1), seen(1, 0), seen(1, 1), seen(0, 1)]]);
    assert_eq!((traded.of(0), traded.of(1)), (None, None));

    // A suicide is no death at another's hand, nor does it hide one.
    let bob = Seen {
        suicides: 1,
        ..seen(0, 2)
    };
    let suicide = tally(&[[seen(1, 0), bob, seen(0, 0), seen(0, 0)]]);
    assert_eq!(deaths_of(&suicide, 1), Some(1));
}
