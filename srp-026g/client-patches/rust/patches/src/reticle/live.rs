//! Live cosmetics have their own lifetime. The table owns personal edits.
//! Each installed pickup gets a separate key, even when it replaces an
//! identical model. Remember the last holder's key at death so a late
//! ordered update can still reach a drop after a respawn.
#![forbid(unsafe_code)]

use weapon_kit::{Held, Logical, Slot};
use weapon_pickup::{Ms, PLACES, Place, WeaponSlot};
use weapon_pickup::reticle::{Acquired, CopyId, Location, Mark, Sight};

use super::table::{self, Fitted};
use crate::vostok::attachments::{self, WeaponId};
use crate::vostok::parse::Reader;
use crate::vostok::world::{GameWorld, NetworkClient, Playback, Player};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};

const SEATS: usize = PLACES as usize;
const HISTORY: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key {
    seed: u32,
    place: Place,
    copy: CopyId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Borrowed {
    key: Key,
    sight: Sight,
    dict: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Own(table::Scope),
    Borrowed(Borrowed),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Design {
    dict: u16,
    numbers: [u8; 4],
}

#[derive(Clone, Copy)]
struct Entry {
    key: Key,
    inherited: Option<Key>,
    designs: [Option<Design>; 2],
}

#[derive(Clone, Copy)]
struct Seat {
    held: Option<(WeaponId, Key)>,
    drop: Option<(Ms, Key)>,
    reported_drop: Option<Key>,
    history: [Option<Entry>; HISTORY],
}

impl Seat {
    const EMPTY: Self = Self { held: None, drop: None, reported_drop: None, history: [None; HISTORY] };
}

struct Match {
    seats: [Seat; SEATS],
    // Last successful publication per local slot and sight.
    sent: [[Option<(u32, Mark)>; 2]; 3],
}

impl Match {
    const EMPTY: Self = Self { seats: [Seat::EMPTY; SEATS], sent: [[None; 2]; 3] };

    fn seat(&mut self, place: Place) -> &mut Seat {
        &mut self.seats[usize::from(place.get())]
    }

    /// Keep a drop and the other installed slot even if this player
    /// repeatedly swaps one slot. A borrower may outlive the donor's
    /// entire history. Before evicting its source, copy the final marks
    /// into any such borrower's unedited sights.
    fn entry(&mut self, key: Key) -> &mut Entry {
        let seat = self.seat(key.place);
        if let Some(i) = seat.history.iter().position(|row| row.is_some_and(|entry| entry.key == key)) {
            return self.seat(key.place).history[i].as_mut().unwrap();
        }
        let other = seat.history.iter().flatten().find(|row| row.key.copy.slot != key.copy.slot).map(|row| row.key);
        let last = seat.history.iter().rposition(|row| row.is_none_or(|row| {
            Some(row.key) != other && Some(row.key) != seat.reported_drop
                && Some(row.key) != seat.drop.map(|(_, source)| source)
                && Some(row.key) != seat.held.map(|(_, held)| held)
        })).expect("eight entries and at most four protected");
        if let Some(old) = seat.history[last] {
            let final_marks = Sight::BOTH.map(|sight| self.lookup(old.key, sight));
            for child in self.seats.iter_mut().flat_map(|seat| seat.history.iter_mut().flatten()) {
                if child.inherited == Some(old.key) {
                    for (own, source) in child.designs.iter_mut().zip(final_marks) {
                        *own = own.or(source);
                    }
                    child.inherited = None;
                }
            }
        }
        let history = &mut self.seat(key.place).history;
        history[..=last].rotate_right(1);
        history[0].insert(Entry { key, inherited: None, designs: [None; 2] })
    }

    fn design(&self, key: Key, sight: Sight, dict: u16) -> Option<Design> {
        self.lookup(key, sight).filter(|design| design.dict == dict)
    }

    fn lookup(&self, mut key: Key, sight: Sight) -> Option<Design> {
        // A chain can include re-drops before the original mark arrives.
        // Each transfer points to an earlier acquisition. Bound the walk
        // even across rollback and eviction.
        for _ in 0..SEATS * HISTORY {
            let seat = &self.seats[usize::from(key.place.get())];
            let entry = seat.history.iter().flatten().find(|row| row.key == key)?;
            if let Some(design) = entry.designs[sight as usize] {
                return Some(design);
            }
            key = entry.inherited?;
        }
        None
    }

    fn update(&mut self, key: Key, sight: Sight, design: Design) {
        self.entry(key).designs[sight as usize] = Some(design);
    }

    fn pick(&mut self, key: Key, donor: Place, life: Option<u32>) {
        let seat = self.seat(donor);
        let source = match life {
            Some(life) => seat.drop.filter(|(spawn, _)| spawn.0 == life).map(|(_, source)| source),
            None => seat.reported_drop.or_else(|| seat.drop.map(|(_, source)| source)),
        };
        if let Some(source) = source && source.seed == key.seed {
            self.entry(key).inherited = Some(source);
        }
    }

    fn sent(&mut self, mark: Mark) -> &mut Option<(u32, Mark)> {
        let slot = match mark.location {
            Location::Held => usize::from(mark.copy.slot == WeaponSlot::Second),
            Location::Dropped => 2,
        };
        &mut self.sent[slot][mark.sight as usize]
    }
}

static MATCH: Lock<Match> = Lock::new(Match::EMPTY);

pub(super) fn clear(thread: &Thread) {
    MATCH.with(thread, |game| {
        game.seats.fill(Seat::EMPTY);
        game.sent = [[None; 2]; 3];
    });
}

pub fn dropped(thread: &Thread, seed: u32, place: Place, life: u32, slot: WeaponSlot, acquired: Acquired) {
    let source = Key { seed, place, copy: CopyId { slot, acquired } };
    MATCH.with(thread, |game| game.seat(place).drop = Some((Ms(life), source)));
}

pub fn picked(thread: &Thread, seed: u32, place: Place, copy: CopyId, donor: Place, life: Option<u32>) {
    MATCH.with(thread, |game| game.pick(Key { seed, place, copy }, donor, life));
}

pub(super) fn receive(thread: &Thread, mut body: Reader<'_>) -> Option<()> {
    let seed = body.u32()?;
    let place = Place::new(body.u8()?)?;
    let mark = Mark::decode(body.remaining())?;
    table::shared(thread, mark.dict, Some(mark.numbers))?;
    let key = Key { seed, place, copy: mark.copy };
    MATCH.with(thread, |game| {
        if mark.location == Location::Dropped {
            game.seat(place).reported_drop = Some(key);
        }
        game.update(key, mark.sight, Design { dict: mark.dict, numbers: mark.numbers });
    });
    Some(())
}

pub(super) fn held(thread: &Thread, gun: WeaponId) -> Option<Key> {
    MATCH.with(thread, |game| game.seats.iter().find_map(|seat| {
        let (weapon, key) = seat.held?;
        (weapon == gun).then_some(key)
    }))
}

impl Key {
    pub(super) fn place(self) -> usize {
        usize::from(self.place.get())
    }

    fn numbers(self, thread: &Thread, sight: Sight, dict: u16) -> Option<[u8; 4]> {
        MATCH.with(thread, |game| game.design(self, sight, dict).map(|d| d.numbers))
    }

    pub(super) fn drawn(self, thread: &Thread, sight: Sight, dict: u16) -> Option<table::Drawn> {
        table::shared(thread, dict, self.numbers(thread, sight, dict))
    }

    pub(super) fn borrowed(self, sight: Sight, dict: u16) -> Option<Target> {
        match self.copy.acquired {
            Acquired::Pickup(_) => Some(Target::Borrowed(Borrowed { key: self, sight, dict })),
            Acquired::Spawn(_) => None,
        }
    }
}

pub(super) fn step(thread: &Thread, target: Borrowed, step: table::Step) {
    let Borrowed { key, sight, dict } = target;
    let before = key.numbers(thread, sight, dict);
    if let Some(numbers) = table::borrowed_step(thread, dict, before, step) {
        MATCH.with(thread, |game| game.update(key, sight, Design { dict, numbers }));
    }
}

pub(super) fn fitted(weapon: u32, kit: &Logical, dict: u16, sight: Sight) -> Option<Fitted> {
    let slot = match sight {
        Sight::Main => Slot::Scope,
        Sight::Second => Slot::SecondSight,
    };
    let held = kit.get(slot)?;
    if held.dict() != u32::from(dict) {
        return None;
    }
    Some(match held {
        Held::Item { id, .. } => Fitted::Item(id),
        Held::Named(..) => Fitted::SecondOf(weapon),
    })
}

fn holder(player: &Player<'_>, seed: u32) -> Option<(WeaponId, Key)> {
    let (gun, slot) = player.held_reticle()?;
    let place = Place::new(player.place())?;
    let acquired = crate::weapon_pickup::acquired(player, slot)?;
    Some((gun, Key { seed, place, copy: CopyId { slot, acquired } }))
}

/// Initial choices and edits travel the same way. Read both mounts even
/// while the local view is unaimed. No renderer thread performs network I/O.
pub(super) fn publish(client: &NetworkClient<'_>, player: &Player<'_>, seed: u32) -> Option<()> {
    let thread = player.thread();
    let (gun, key) = holder(player, seed)?;
    let named = attachments::kept(thread, gun)?.named;
    let kit = match key.copy.acquired {
        Acquired::Spawn(_) => {
            let (id, upgrades) = player.fitted_profile(key.copy.slot, named.gun.get())?;
            Some((id, Logical::unpack(upgrades.as_slice()).ok()?))
        }
        Acquired::Pickup(_) => None,
    };
    let sights = [(Sight::Main, named.wanted.scope), (Sight::Second, named.wanted.second_sight.map(|s| s.0))];
    for (sight, dict) in sights {
        let Some(dict) = dict.map(|d| d.get()) else { continue };
        let numbers = match &kit {
            Some((id, kit)) => fitted(*id, kit, dict, sight).and_then(|f| table::owned(thread, dict, f)),
            None => key.numbers(thread, sight, dict),
        };
        let Some(numbers) = numbers else { continue };
        let mark = Mark { copy: key.copy, location: Location::Held, sight, dict, numbers };
        if MATCH.with(thread, |game| *game.sent(mark) == Some((seed, mark))) {
            continue;
        }
        if kit.is_some() {
            MATCH.with(thread, |game| game.update(key, sight, Design { dict, numbers }));
        }
        if client.share_mark(seed, mark) {
            MATCH.with(thread, |game| *game.sent(mark) = Some((seed, mark)));
        }
    }
    Some(())
}

/// A late join can load a drop without having observed its death. Preserve
/// the last holder's key on the server independently of their next life.
fn publish_drop(thread: &Thread, client: &NetworkClient<'_>, place: u8, seed: u32) -> Option<()> {
    let place = Place::new(place)?;
    let (_, key) = MATCH.with(thread, |game| game.seat(place).drop)?;
    if key.seed != seed {
        return None;
    }
    for sight in Sight::BOTH {
        let next = MATCH.with(thread, |game| {
            let Design { dict, numbers } = game.lookup(key, sight)?;
            let mark = Mark { copy: key.copy, location: Location::Dropped, sight, dict, numbers };
            (*game.sent(mark) != Some((seed, mark))).then_some(mark)
        });
        if let Some(mark) = next && client.share_mark(seed, mark) {
            MATCH.with(thread, |game| *game.sent(mark) = Some((seed, mark)));
        }
    }
    Some(())
}

pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(client) = GameWorld::at_after_move(ctx).and_then(|world| world.network_client())
        && client.playback() == Playback::Match
        && let (Some(seed), Some(local)) = (client.match_id(), client.local_player())
    {
        let seed = seed.get();
        let team = local.reticle_team();
        let mut held = [None; SEATS];
        for (i, slot) in held.iter_mut().enumerate().take(client.places() as usize) {
            if i == usize::from(local.place()) {
                *slot = holder(&local, seed);
            } else if let Some(team) = team && let Some(other) = client.player(i as u32)
                && other.reticle_team() == Some(team)
            {
                *slot = holder(&other, seed);
            }
        }
        MATCH.with(ctx.thread(), |game| {
            for (seat, current) in game.seats.iter_mut().zip(held) {
                seat.held = current;
            }
        });
        publish_drop(ctx.thread(), &client, local.place(), seed);
        publish(&client, &local, seed);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(place: u8, acquired: Acquired) -> Key {
        Key { seed: 1, place: Place::new(place).unwrap(), copy: CopyId { slot: WeaponSlot::First, acquired } }
    }

    #[test]
    fn late_colour_then_a_borrowers_edit_and_a_second_drop() {
        let mut game = Match::EMPTY;
        let original = key(0, Acquired::Spawn(Ms(10)));
        let borrower = key(1, Acquired::Pickup(Ms(20)));
        let next = key(2, Acquired::Pickup(Ms(50)));
        let green = Design { dict: 5, numbers: [2, 1, 1, 7] };
        let red = Design { dict: 5, numbers: [0, 0, 0, 6] };
        game.seat(original.place).drop = Some((Ms(10), original));
        game.pick(borrower, original.place, Some(10));
        game.update(original, Sight::Main, green);
        game.update(original, Sight::Second, red);
        game.update(key(0, Acquired::Spawn(Ms(30))), Sight::Main, red);
        game.update(key(1, Acquired::Spawn(Ms(10))), Sight::Main, red);
        assert_eq!(game.design(borrower, Sight::Main, 5), Some(green));
        assert_eq!(game.design(borrower, Sight::Second, 5), Some(red));
        assert_eq!(game.design(borrower, Sight::Main, 6), None);
        game.update(borrower, Sight::Main, red);
        game.seat(borrower.place).drop = Some((Ms(10), borrower));
        game.pick(next, borrower.place, Some(10));
        assert_eq!(game.design(next, Sight::Main, 5), Some(red));
        assert_eq!(game.design(original, Sight::Main, 5), Some(green));
        let joiner = key(3, Acquired::Pickup(Ms(60)));
        game.seat(borrower.place).drop = None;
        game.seat(borrower.place).reported_drop = Some(borrower);
        game.pick(joiner, borrower.place, None);
        assert_eq!(game.design(joiner, Sight::Main, 5), Some(red));
        assert_eq!(game.design(Key { seed: 2, ..next }, Sight::Main, 5), None);
        game.seat(original.place).drop = None;
        for i in 0..=HISTORY {
            game.update(key(0, Acquired::Spawn(Ms(100 + i as u32))), Sight::Second, green);
        }
        assert_eq!(game.design(next, Sight::Second, 5), Some(red));
    }
}
