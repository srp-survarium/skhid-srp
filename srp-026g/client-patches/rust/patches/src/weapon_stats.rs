//! Patch 165: what each place did with each weapon in the match (the owner,
//! 2026-11-20; docs/notes/kill_weapon.md), and who killed whom (the owner,
//! 2026-12-14: "passing who killed whom").
//!
//! The game counts a kill, a shot and a hit per place and kit and drops the
//! weapon it is told at each. This keeps a table beside the statistics: per
//! place, per weapon (its dict id), the kills (and of them those by a
//! headshot, through cover and by a ricochet), deaths with it in the hands,
//! bullets fired, hits, the pain taken off enemies, the kills' distances and
//! the time it was held. Each count the statistics have too is made where
//! they make theirs and under their tests, so a place's weapons add up to
//! its record.
//!
//! A second table keeps every death by its victim and the place the game
//! credits with it (nobody: the world, or its own hand), with how it was
//! dealt: by a headshot, by a gun's stock, by a grenade. It is counted at
//! the same call as the record's death, so a victim's deaths and a place's
//! kills add up to their records too.
//!
//! The tables are the statistics' in every way: they begin where their
//! records are zeroed, are saved after their tail and loaded with them, so a
//! rollback, a resync and a late joiner have them as every game does, and the
//! match server reads them from a trusted world. A world without them (an
//! older game's) leaves the statistics uncounted: this game then writes none
//! either.

#![forbid(unsafe_code)]

use srp_validate::world::weapon_block::{encode, MAX_BLOCK};
use srp_validate::world::{death_block, Counted, Deaths, PlaceWeapons, Weapons};

use crate::vostok::weapon_stats::{self as game, Fired, Held, Hit, Killed, Loading, Saving, Statistics, PLACES};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread, WeaponStatsOnKilledExit};

/// Whether the live statistics' events are counted per weapon too.
enum Counting {
    /// Not since they were last zero: they came from a world without the
    /// table (or no statistics were made yet).
    Uncounted,
    /// Since `of`'s records were zero, or from a world that had the tables.
    Counted { of: Statistics, places: [PlaceWeapons; PLACES], deaths: death_block::Table },
}

/// What happens to the statistics.
enum Event<'a> {
    /// Their records are all zero: made, or reset between matches.
    Zeroed(Statistics),
    /// They were loaded from a world; its tables, if it had them.
    Loaded(Statistics, Option<(Weapons<'a>, Deaths<'a>)>),
    Hit(Hit),
    Fired(Fired),
    Held(Held),
}

impl Counting {
    fn apply(&mut self, event: Event<'_>) {
        match event {
            Event::Zeroed(of) => {
                *self = Counting::Counted { of, places: [PlaceWeapons::NONE; PLACES], deaths: death_block::Table::NONE }
            }
            Event::Loaded(of, None) => {
                // Another statistics' load says nothing of the ones counted.
                if self.places(of).is_some() {
                    *self = Counting::Uncounted;
                }
            }
            Event::Loaded(of, Some((weapons, deaths))) => {
                let mut places = [PlaceWeapons::NONE; PLACES];
                for (place, weapons) in places.iter_mut().zip(weapons.places()) {
                    *place = weapons;
                }
                *self = Counting::Counted { of, places, deaths: death_block::Table::of(&deaths) };
            }
            Event::Hit(hit) => {
                let Some(place) = self.places(hit.of).and_then(|places| places.get_mut(hit.place)) else { return };
                place.count(hit.weapon, |counts| {
                    if hit.counted {
                        counts.hit();
                    }
                    counts.hurt(hit.pain);
                });
            }
            Event::Fired(fired) => {
                let Some(place) = self.places(fired.of).and_then(|places| places.get_mut(fired.place)) else { return };
                place.count(fired.weapon, |counts| counts.fire(fired.count));
            }
            Event::Held(held) => {
                let Some(place) = self.places(held.of).and_then(|places| places.get_mut(held.place)) else { return };
                place.count(held.weapon, |counts| counts.hold());
            }
        }
    }

    /// A death, and the kill if an enemy did it.
    fn killed(&mut self, Killed { of, death, kill }: Killed) {
        let Some((places, deaths)) = self.tables(of) else { return };
        if let Some(death) = death {
            if let Some(place) = places.get_mut(death.place.index()) {
                place.count(death.weapon, |counts| counts.death());
            }
            deaths.count(death.place, death.dealt);
        }
        if let Some((kill, place)) = kill.and_then(|kill| Some((kill, places.get_mut(kill.place)?))) {
            place.count(kill.weapon, |counts| counts.kill(kill.killing));
        }
    }

    /// What follows `of`'s tail in a world, while they are counted: the
    /// weapons' block, then the deaths'.
    fn blocks<'b>(&self, of: Statistics, out: &'b mut Blocks) -> Option<[&'b [u8]; 2]> {
        match self {
            Counting::Counted { of: counted, places, deaths } if *counted == of => {
                Some([encode(places, &mut out.weapons), death_block::encode(deaths.places(), &mut out.deaths)])
            }
            _ => None,
        }
    }

    /// The tables of `of`, while it is the statistics counted.
    fn tables(&mut self, of: Statistics) -> Option<(&mut [PlaceWeapons; PLACES], &mut death_block::Table)> {
        match self {
            Counting::Counted { of: counted, places, deaths } if *counted == of => Some((places, deaths)),
            _ => None,
        }
    }

    /// The weapons' table of `of`, while it is the statistics counted.
    fn places(&mut self, of: Statistics) -> Option<&mut [PlaceWeapons; PLACES]> {
        Some(self.tables(of)?.0)
    }
}

/// Room for the two blocks a save writes.
struct Blocks {
    weapons: [u8; MAX_BLOCK],
    deaths: [u8; death_block::MAX_BLOCK],
}

impl Blocks {
    const fn new() -> Self {
        Self { weapons: [0; MAX_BLOCK], deaths: [0; death_block::MAX_BLOCK] }
    }
}

static COUNTING: Lock<Counting> = Lock::new(Counting::Uncounted);

fn apply(ctx: &Context<'_>, event: Option<Event<'_>>) -> Flow<NoExit> {
    if let Some(event) = event {
        COUNTING.with(ctx.thread(), |counting| counting.apply(event));
    }
    Flow::Continue
}

/// The handler's on_player_killed, before the statistics count the kill.
pub fn on_killed(ctx: &mut Context<'_>) -> Flow<WeaponStatsOnKilledExit> {
    if let Some(killed) = Killed::at(ctx) {
        count(ctx.thread(), killed);
    }
    Flow::Continue
}

/// A death is counted that the statistics are told of.
pub fn count(thread: &Thread, killed: Killed) {
    COUNTING.with(thread, |counting| counting.killed(killed));
}

/// generate_hit_event, before the handler's on_player_damaged.
pub fn on_hit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    apply(ctx, Hit::at(ctx).map(Event::Hit))
}

/// on_fire, before the handler's on_player_weapon_firing.
pub fn on_fired(ctx: &mut Context<'_>) -> Flow<NoExit> {
    apply(ctx, Fired::at(ctx).map(Event::Fired))
}

/// base_player::tick: a tick of whatever a live player holds.
pub fn on_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    apply(ctx, Held::at(ctx).map(Event::Held))
}

/// The statistics' constructor.
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    apply(ctx, game::made(ctx).map(Event::Zeroed))
}

/// The statistics' reset between matches.
pub fn on_reset(ctx: &mut Context<'_>) -> Flow<NoExit> {
    apply(ctx, game::reset(ctx).map(Event::Zeroed))
}

/// The statistics serialized: the tables after their tail, while they are
/// counted.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(saving) = Saving::at(ctx) {
        let mut out = Blocks::new();
        let of = saving.of();
        // The engine's append runs outside the lock.
        let lens = COUNTING.with(ctx.thread(), |counting| Some(counting.blocks(of, &mut out)?.map(<[u8]>::len)));
        if let Some([weapons, deaths]) = lens {
            for block in [out.weapons.get(..weapons), out.deaths.get(..deaths)].into_iter().flatten() {
                saving.write(block);
            }
        }
    }
    Flow::Continue
}

/// The tables in what followed a world's tail; none for a world without the
/// two, and for blocks that do not read.
fn loaded(rest: &[u8]) -> Option<(Weapons<'_>, Deaths<'_>)> {
    let counted = Counted::read(rest, PLACES).ok()??;
    Some((counted.weapons(), counted.deaths()?))
}

/// The statistics deserialized: the tables that followed their tail.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    apply(ctx, Loading::at(ctx).map(|loading| Event::Loaded(loading.of(), loaded(loading.rest()))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::weapon_stats::{Death, Kill};
    use srp_validate::Place;
    use srp_validate::world::{Decimetres, DictId, Killing, WeaponCounts};

    const MATCH: Statistics = Statistics::numbered(1);
    const OTHER: Statistics = Statistics::numbered(2);
    /// Two tables of no entries, each the version, the length, twenty
    /// counts of 0.
    const EMPTY: [u8; 46] = {
        let mut blocks = [0; 46];
        (blocks[0], blocks[1], blocks[23], blocks[24]) = (1, 20, 1, 20);
        blocks
    };

    fn fired(of: Statistics, place: usize, weapon: u16, count: u16) -> Event<'static> {
        Event::Fired(Fired { of, place, weapon: DictId::new(weapon), count })
    }

    fn hit(place: usize, weapon: u16, counted: bool, pain: f32) -> Event<'static> {
        Event::Hit(Hit { of: MATCH, place, weapon: DictId::new(weapon), counted, pain })
    }

    fn killed(victim: u8, in_hands: u16, killer: Option<(usize, u16, bool, f32)>) -> Killed {
        Killed {
            of: MATCH,
            death: Some(Death {
                place: Place::new(victim).unwrap(),
                weapon: DictId::new(in_hands),
                dealt: srp_validate::world::Death {
                    killer: killer.and_then(|(place, ..)| Place::new(place as u8)),
                    headshot: killer.is_some_and(|(_, _, headshot, _)| headshot),
                    ..Default::default()
                },
            }),
            kill: killer.map(|(place, weapon, headshot, metres)| Kill {
                place,
                weapon: DictId::new(weapon),
                killing: Killing { headshot, ricochet: !headshot, distance: Decimetres::of_metres(metres), ..Killing::default() },
            }),
        }
    }

    /// The blocks as the save writes them.
    fn block(counting: &mut Counting, of: Statistics) -> Option<Vec<u8>> {
        counting.blocks(of, &mut Blocks::new()).map(|blocks| blocks.concat())
    }

    /// Place `place`'s weapons in a save's blocks.
    fn counts(blocks: &[u8], place: usize) -> Vec<WeaponCounts> {
        loaded(blocks).unwrap().0.places().nth(place).unwrap().counts().to_vec()
    }

    #[test]
    fn nothing_is_counted_until_the_statistics_are_zero() {
        let mut counting = Counting::Uncounted;
        counting.apply(fired(MATCH, 0, 21, 3));
        assert_eq!(block(&mut counting, MATCH), None);
        counting.apply(Event::Zeroed(MATCH));
        assert_eq!(block(&mut counting, MATCH).as_deref(), Some(&EMPTY[..]));
        assert_eq!(block(&mut counting, OTHER), None);
    }

    #[test]
    fn each_event_is_counted_for_its_place_and_weapon() {
        let mut counting = Counting::Uncounted;
        counting.apply(Event::Zeroed(MATCH));
        counting.apply(fired(MATCH, 1, 21, 30));
        counting.apply(fired(MATCH, 1, 300, 8));
        counting.apply(fired(OTHER, 1, 300, 8));
        counting.apply(hit(1, 21, true, 0.25));
        counting.apply(hit(1, 21, false, 0.5));
        counting.apply(hit(1, 0, true, 0.125));
        counting.killed(killed(0, 44, Some((1, 21, true, 31.26))));
        counting.killed(killed(0, 0, Some((1, 500, false, 2.0))));
        counting.killed(killed(1, 21, None));
        for weapon in [21, 21, 0] {
            counting.apply(Event::Held(Held { of: MATCH, place: 1, weapon: DictId::new(weapon) }));
        }
        let saved = block(&mut counting, MATCH).unwrap();
        let victim = counts(&saved, 0);
        assert_eq!(victim.iter().map(|c| (c.dict_id(), c.deaths())).collect::<Vec<_>>(), [(0, 1), (44, 1)]);
        let shooter = counts(&saved, 1);
        assert_eq!(shooter.iter().map(WeaponCounts::dict_id).collect::<Vec<_>>(), [0, 21, 300, 500]);
        let rifle = shooter[1];
        assert_eq!((rifle.shots(), rifle.hits(), rifle.damage()), (30, 1, 7500));
        assert_eq!((rifle.kills(), rifle.headshots(), rifle.deaths()), (1, 1, 1));
        assert_eq!((rifle.wall_kills(), rifle.ricochet_kills(), shooter[3].ricochet_kills()), (0, 0, 1));
        assert_eq!((rifle.held_ms(), shooter[0].held_ms()), (100, 50));
        assert_eq!((rifle.kill_distance(), rifle.longest_kill()), (313, 313));
        assert_eq!((shooter[0].hits(), shooter[0].damage()), (1, 1250));
        assert_eq!((shooter[2].shots(), shooter[3].kills(), shooter[3].longest_kill()), (8, 1, 20));
        assert!(counts(&saved, 19).is_empty());
        // Who killed whom: place 0 twice at place 1's hand, once by a
        // headshot; place 1 once at nobody's.
        let deaths: Vec<_> = loaded(&saved).unwrap().1.places().collect();
        let by_shooter = deaths[0].by(Place::new(1));
        assert_eq!((by_shooter.deaths(), by_shooter.headshots()), (2, 1));
        assert_eq!(deaths[1].hands().map(|(by, counts)| (by, counts.deaths())).collect::<Vec<_>>(), [(None, 1)]);
    }

    #[test]
    fn a_load_gives_the_worlds_table() {
        let mut source = Counting::Uncounted;
        source.apply(Event::Zeroed(MATCH));
        source.apply(fired(MATCH, 0, 21, 5));
        let world = block(&mut source, MATCH).unwrap();
        // A rollback: what was counted since the world is gone.
        source.apply(fired(MATCH, 0, 300, 9));
        source.apply(fired(MATCH, 1, 300, 9));
        source.killed(killed(0, 21, Some((1, 300, true, 5.0))));
        source.apply(Event::Loaded(MATCH, loaded(&world)));
        assert_eq!(block(&mut source, MATCH).unwrap(), world);
        // A game that counted nothing has the world's table from its load on.
        let mut joiner = Counting::Uncounted;
        joiner.apply(Event::Loaded(OTHER, loaded(&world)));
        joiner.apply(fired(OTHER, 0, 21, 1));
        assert_eq!(counts(&block(&mut joiner, OTHER).unwrap(), 0)[0].shots(), 6);
    }

    #[test]
    fn a_world_without_the_table_leaves_the_statistics_uncounted() {
        let mut counting = Counting::Uncounted;
        counting.apply(Event::Zeroed(MATCH));
        counting.apply(fired(MATCH, 0, 21, 5));
        // Another statistics' load changes nothing of this one's.
        counting.apply(Event::Loaded(OTHER, None));
        assert!(block(&mut counting, MATCH).is_some());
        counting.apply(Event::Loaded(MATCH, None));
        counting.apply(fired(MATCH, 0, 21, 5));
        assert_eq!(block(&mut counting, MATCH), None);
        // Until they are zero again.
        counting.apply(Event::Zeroed(MATCH));
        assert_eq!(block(&mut counting, MATCH).as_deref(), Some(&EMPTY[..]));
        // A world with the weapons' block alone (an older game's) is one
        // without.
        assert!(loaded(&EMPTY).is_some() && loaded(&EMPTY[..23]).is_none());
    }
}
