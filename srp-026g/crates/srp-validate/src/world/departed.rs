//! What a place that is out of the match left behind (exe patch 425,
//! `departed`; client_patch.md), written after who killed whom in the
//! statistics section:
//!
//! ```text
//! u8  version            1
//! u16 length             the bytes after it: to the section's end
//! per roster place that left and is out, rising:
//!     u8  place
//!     u8  kit             the kit it was in
//!     29  weapon_pickup::Record   its last drop, open or taken; no more
//!     u8  n               the items of the place's profile, at most 69
//!     n x u32             each item's amount in store, or its condition in
//!                         millionths (over 1,000,000 is seen too)
//! ```
//!
//! The world has the state of the places that are in alone. A game that was
//! there when a player left keeps the rest of him, and gives it back when he
//! returns; a game that loaded the match meanwhile made him anew, and the
//! two were out of step at his return. So every game notes this at the
//! leave and gives it back at the entry, and the world carries it between.
//!
//! This type is the block's one definition: the game keeps its notes in it
//! ([`Table::note`], [`Table::take`]), writes it with [`encode`] and loads
//! it with [`Departed::read`]; the servers read it with the same.
//!
//! The domains:
//!
//! - the version is 1, the length the rest of the section;
//! - the places rise (none twice), each of the match;
//! - a kit is one of the three;
//! - a record is what a removal leaves of one: its drop, alone, or nothing;
//! - a place has at most 69 items.
//!
//! What the world says of it elsewhere is [`super::bad_note`]'s: such a
//! place has no state in the world, and its kit and its items are its
//! profile's.
//!
//! **A bad note refuses no world.** It is of a player who is away; a world
//! refused for it would keep everybody out of the match. A block that does
//! not read is [`Notes::Unread`], a value beside none and read, and the
//! statistics before it read as strictly as without it; the block is the
//! section's last, so nothing after it depends on its length. The match
//! server takes the world and logs what is wrong ([`BadNote`]); a game drops
//! the note, and goes on noting.

use weapon_pickup::{Kit, Record};

use super::weapons::{Fault, Writer};
use crate::reader::Reader;
use crate::{MAX_PLAYERS, Place, Places};

/// The block's version.
pub const VERSION: u8 = 1;
/// The most items a profile's table holds (`MAX_ITEMS`, static_info.md).
pub const MAX_ITEMS: usize = 69;
/// The bytes before the places: the version and the length.
const HEAD: usize = 3;
/// The most bytes a block has: twenty places of 69 items.
pub const MAX_BLOCK: usize = HEAD + MAX_PLAYERS * (2 + Record::BYTES + 1 + MAX_ITEMS * 4);

/// What a profile's items have in store, by item: a stack's amount or a
/// condition in millionths (the item's +8h, which a removal puts the kit back
/// into and a spawn takes it from).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stored {
    /// At most [`MAX_ITEMS`].
    len: u8,
    items: [u32; MAX_ITEMS],
}

impl Stored {
    /// The items' values, in order; `None` for more than a profile holds.
    pub fn of(values: impl IntoIterator<Item = u32>) -> Option<Self> {
        let mut stored = Self { len: 0, items: [0; MAX_ITEMS] };
        for value in values {
            *stored.items.get_mut(usize::from(stored.len))? = value;
            stored.len = stored.len.checked_add(1)?;
        }
        Some(stored)
    }

    pub fn items(&self) -> &[u32] {
        self.items.get(..usize::from(self.len)).unwrap_or_default()
    }
}

/// What is noted of a place that left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kept {
    kit: Kit,
    record: Record,
    stored: Stored,
}

impl Kept {
    /// Of `record` what a removal leaves: its drop.
    pub fn new(kit: Kit, record: Record, stored: Stored) -> Self {
        Self { kit, record: record.respawned(), stored }
    }

    /// The kit the place was in, which its next spawn is a change from.
    pub fn kit(&self) -> Kit {
        self.kit
    }

    /// The place's weapon-pickup record: its drop, no pick and no pickup
    /// waiting.
    pub fn record(&self) -> Record {
        self.record
    }

    /// What its profile's items had in store.
    pub fn stored(&self) -> &Stored {
        &self.stored
    }

    /// The next place's entry, after the place `before`.
    fn read(reader: &mut Reader, before: Option<Place>, places: usize) -> Result<(Place, Self), Fault> {
        let at = reader.u8()?;
        let field = |field| Fault::Field { place: usize::from(at), field };
        let place = Place::new(at)
            .filter(|place| place.index() < places)
            .ok_or(field("place (not of the match)"))?;
        if before.is_some_and(|before| before >= place) {
            return Err(field("place (not rising)"));
        }
        let kit = Kit::new(reader.u8()?).ok_or(field("kit (over 2)"))?;
        let record = Record::decode(reader.array()?)
            .filter(|record| record.respawned() == *record)
            .ok_or(field("record (not a drop alone)"))?;
        let len = reader.u8()?;
        let values = reader.take(usize::from(len).saturating_mul(4))?.as_chunks::<4>().0;
        let stored = Stored::of(values.iter().map(|value| u32::from_le_bytes(*value)))
            .ok_or(field("n (over 69)"))?;
        Ok((place, Self { kit, record, stored }))
    }

    fn write(&self, place: Place, out: &mut Writer) {
        out.put(&[place.get(), self.kit.get()]);
        out.put(&self.record.encode());
        out.put(&[self.stored.len]);
        for value in self.stored.items() {
            out.put(&value.to_le_bytes());
        }
    }
}

/// A match's notes as a game keeps them: one for each place that left and
/// is out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    places: [Option<Kept>; MAX_PLAYERS],
}

impl Table {
    pub const NONE: Self = Self { places: [None; MAX_PLAYERS] };

    /// The table a world's block holds.
    pub fn of(departed: &Departed) -> Self {
        let mut table = Self::NONE;
        for (place, kept) in departed.places() {
            table.note(place, kept);
        }
        table
    }

    /// `place` left. A place that is out already has what it left then: a
    /// game that loaded the match since has that from the world, and nothing
    /// of its own to note.
    pub fn note(&mut self, place: Place, kept: Kept) {
        if let Some(note @ None) = self.places.get_mut(place.index()) {
            *note = Some(kept);
        }
    }

    /// `place` entered: what it had left, which is noted no more.
    pub fn take(&mut self, place: Place) -> Option<Kept> {
        self.places.get_mut(place.index())?.take()
    }

    /// Forgets the notes of `places`; the first there was, if any.
    pub fn forget(&mut self, places: Places) -> Option<Place> {
        let mut first = None;
        for (note, place) in self.places.iter_mut().zip(Place::all()) {
            if places.contains(place) && note.take().is_some() {
                first = first.or(Some(place));
            }
        }
        first
    }

    /// The places that are out with what they left, rising.
    pub fn places(&self) -> impl Iterator<Item = (Place, &Kept)> {
        self.places.iter().zip(0u8..).filter_map(|(kept, place)| Some((Place::new(place)?, kept.as_ref()?)))
    }
}

impl Kept {
    /// The bytes it takes of the block.
    pub fn block_len(&self) -> usize {
        self.stored.items().len().saturating_mul(4).saturating_add(2 + Record::BYTES + 1)
    }

    /// `place`'s entry, as [`encode`] writes it: into a section being written.
    pub fn write_into(&self, place: Place, out: &mut crate::writer::Writer<'_>) -> Result<(), crate::writer::NoRoom> {
        let mut bytes = [0u8; 2 + Record::BYTES + 1 + MAX_ITEMS * 4];
        let mut writer = Writer::after(&mut bytes, 0);
        self.write(place, &mut writer);
        let end = writer.at();
        out.bytes(bytes.get(..end).unwrap_or_default())
    }
}

/// The block's head, its entries taking `length` bytes: into a section being written.
pub fn write_head(out: &mut crate::writer::Writer<'_>, length: usize) -> Result<(), crate::writer::NoRoom> {
    out.u8(VERSION)?;
    out.u16(u16::try_from(length).unwrap_or(u16::MAX))
}

/// The block of `table`, as a game writes it after who killed whom.
pub fn encode<'b>(table: &Table, out: &'b mut [u8; MAX_BLOCK]) -> &'b [u8] {
    let mut writer = Writer::after(out.as_mut_slice(), HEAD);
    for (place, kept) in table.places() {
        kept.write(place, &mut writer);
    }
    let end = writer.at();
    let length = u16::try_from(end.saturating_sub(HEAD)).unwrap_or(u16::MAX);
    let mut head = Writer::after(out.as_mut_slice(), 0);
    head.put(&[VERSION]);
    head.put(&length.to_le_bytes());
    let written: &'b [u8] = out;
    written.get(..end).unwrap_or_default()
}

/// A world's block of the places that are out, its entries borrowed from
/// the world: each read (and its domains held) by [`Departed::read`], handed
/// out one place at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Departed<'a> {
    places: usize,
    entries: &'a [u8],
}

impl<'a> Departed<'a> {
    /// The block in `bytes`, what follows who killed whom to the section's
    /// end, of a match of `places` places. `Ok(None)`: no bytes, the world
    /// of a game that notes nothing.
    pub fn read(bytes: &'a [u8], places: usize) -> Result<Option<Self>, Fault> {
        if bytes.is_empty() {
            return Ok(None);
        }
        let mut reader = Reader::new(bytes, 0);
        let version = reader.u8()?;
        if version != VERSION {
            return Err(Fault::Version(version));
        }
        let length = usize::from(reader.u16()?);
        let entries = reader.rest();
        if length != entries.len() || places > MAX_PLAYERS {
            return Err(Fault::Unread);
        }
        let mut before = None;
        while !reader.is_done() {
            before = Some(Kept::read(&mut reader, before, places)?.0);
        }
        Ok(Some(Self { places, entries }))
    }

    /// The places that are out with what they left, rising.
    pub fn places(&self) -> impl Iterator<Item = (Place, Kept)> + 'a {
        let (mut reader, places) = (Reader::new(self.entries, 0), self.places);
        core::iter::from_fn(move || Kept::read(&mut reader, None, places).ok())
    }
}

/// What a world says of the places that are out: what stands after who
/// killed whom, to the section's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notes<'a> {
    /// Nothing: the world of a game that notes nothing.
    None,
    Read(Departed<'a>),
    /// Something there that does not read. The world is a world all the
    /// same, without a note.
    Unread(Fault),
}

impl<'a> Notes<'a> {
    pub fn read(bytes: &'a [u8], places: usize) -> Self {
        match Departed::read(bytes, places) {
            Ok(None) => Self::None,
            Ok(Some(departed)) => Self::Read(departed),
            Err(fault) => Self::Unread(fault),
        }
    }

    /// The notes, where they read.
    pub fn departed(&self) -> Option<Departed<'a>> {
        match self {
            Self::Read(departed) => Some(*departed),
            Self::None | Self::Unread(_) => None,
        }
    }
}

/// What is wrong with a world's notes. It is said in a log, and the note is
/// dropped; no world is refused for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadNote {
    /// The block does not read: no note of it is one.
    Unread(Fault),
    /// The place's state is in the world.
    InTheWorld(Place),
    /// The place has no such kit.
    Kit(Place),
    /// The place's profile has another count of items.
    Items(Place),
}

impl core::fmt::Display for BadNote {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Unread(fault) => write!(f, "the notes do not read ({fault:?})"),
            Self::InTheWorld(place) => write!(f, "place {}'s, whose state is in the world", place.get()),
            Self::Kit(place) => write!(f, "place {}'s, of a kit it has not", place.get()),
            Self::Items(place) => write!(f, "place {}'s, not of its profile's count of items", place.get()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;
    use std::vec::Vec;
    use weapon_pickup::{Drop, Dropped, KitGun, Lying, PairReload, Recipe, WeaponSlot};

    fn place(place: u8) -> Place {
        Place::new(place).unwrap()
    }

    /// The record of a place whose second kit's first gun lies alone.
    fn dropped(by: u8) -> Record {
        let gun = KitGun { place: weapon_pickup::Place::new(by).unwrap(), kit: Kit::new(1).unwrap(), slot: WeaponSlot::First };
        let drop = Drop::Open(Dropped {
            recipe: Recipe::Kit(gun),
            held: WeaponSlot::First,
            lying: Lying::OnBody,
            reload: PairReload::Swap,
        });
        Record { drop, ..Record::EMPTY }.respawned()
    }

    #[test]
    fn what_does_not_read_is_a_value_beside_none_and_read() {
        let mut table = Table::NONE;
        table.note(place(1), kept(dropped(1), &[1, 2]));
        let bytes = block(&table);
        assert_eq!(Notes::read(&[], 20), Notes::None);
        assert_eq!(Notes::read(&bytes, 20).departed().map(|read| Table::of(&read)), Some(table));
        let cut = Notes::read(&bytes[..bytes.len() - 1], 20);
        assert_eq!((cut, cut.departed()), (Notes::Unread(Fault::Unread), None));
        assert_eq!(BadNote::Unread(Fault::Version(2)).to_string(), "the notes do not read (Version(2))");
        assert_eq!(BadNote::InTheWorld(place(3)).to_string(), "place 3's, whose state is in the world");
    }

    #[test]
    fn notes_of_places_that_are_in_are_forgotten() {
        let mut table = Table::NONE;
        for each in [2, 7, 19] {
            table.note(place(each), kept(Record::EMPTY, &[u32::from(each)]));
        }
        assert_eq!(table.forget(Places::EMPTY.with(place(1))), None);
        assert_eq!(table.forget(Places::EMPTY.with(place(1)).with(place(7)).with(place(19))), Some(place(7)));
        assert_eq!(table.places().map(|(place, _)| place.get()).collect::<Vec<_>>(), [2]);
    }

    fn kept(record: Record, items: &[u32]) -> Kept {
        Kept::new(Kit::new(1).unwrap(), record, Stored::of(items.iter().copied()).unwrap())
    }

    fn block(table: &Table) -> Vec<u8> {
        encode(table, &mut [0; MAX_BLOCK]).to_vec()
    }

    #[test]
    fn a_block_reads_as_it_was_written() {
        let mut table = Table::NONE;
        assert_eq!(block(&table), [1, 0, 0]);
        assert_eq!(Departed::read(&[1, 0, 0], 20).unwrap().unwrap().places().count(), 0);
        table.note(place(7), kept(dropped(7), &[100_000, 2_000_000, 0]));
        table.note(place(2), kept(Record::EMPTY, &[]));
        let bytes = block(&table);
        assert_eq!(bytes.len(), 3 + (2 + 29 + 1) + (2 + 29 + 1 + 12));
        assert_eq!((&bytes[..5], &bytes[3 + 32..][..2]), (&[1, 76, 0, 2, 1][..], &[7, 1][..]));
        let read = Departed::read(&bytes, 20).unwrap().unwrap();
        assert_eq!(Table::of(&read), table);
        assert_eq!(read.places().map(|(place, _)| place.get()).collect::<Vec<_>>(), [2, 7]);
        // The world of a game that notes nothing.
        assert_eq!(Departed::read(&[], 20), Ok(None));
    }

    #[test]
    fn the_largest_block_fits() {
        let mut table = Table::NONE;
        for each in 0..20 {
            table.note(place(each), kept(dropped(each), &[u32::MAX; MAX_ITEMS]));
        }
        let bytes = block(&table);
        assert_eq!(bytes.len(), MAX_BLOCK);
        assert_eq!(Table::of(&Departed::read(&bytes, 20).unwrap().unwrap()), table);
        assert_eq!(Stored::of([0; MAX_ITEMS + 1]), None);
    }

    #[test]
    fn a_place_leaves_once_and_takes_it_back_once() {
        let (first, second) = (kept(dropped(3), &[5]), kept(Record::EMPTY, &[9]));
        let mut table = Table::NONE;
        table.note(place(3), first);
        // Told again while it is out: what it left stands.
        table.note(place(3), second);
        assert_eq!(table.take(place(3)), Some(first));
        assert_eq!(table.take(place(3)), None);
        table.note(place(3), second);
        assert_eq!(table.take(place(3)), Some(second));
        assert_eq!(table, Table::NONE);
    }

    #[test]
    fn only_a_drop_is_kept_of_a_record() {
        let taken = weapon_pickup::Pick { recipe: dropped(1).drop.gun().unwrap().recipe, taken: weapon_pickup::Ms(50) };
        let held = weapon_pickup::Held { pick: taken, own: weapon_pickup::Wear::of(0.5) };
        let record = Record { picks: [Some(held), None], ..dropped(4) };
        assert_eq!(kept(record, &[]).record(), dropped(4));
        // Such a record in a world is refused.
        let mut bytes = block(&{
            let mut table = Table::NONE;
            table.note(place(4), kept(dropped(4), &[]));
            table
        });
        bytes[5..5 + 29].copy_from_slice(&record.encode());
        assert_eq!(Departed::read(&bytes, 20), Err(Fault::Field { place: 4, field: "record (not a drop alone)" }));
        bytes[5] = 0xEE;
        assert_eq!(Departed::read(&bytes, 20), Err(Fault::Field { place: 4, field: "record (not a drop alone)" }));
    }

    #[test]
    fn a_block_no_game_writes_is_refused() {
        let entry = |place: u8, items: usize| {
            let mut entry = Vec::from([place, 2]);
            entry.extend(Record::EMPTY.encode());
            entry.push(items as u8);
            entry.resize(entry.len() + 4 * items, 7);
            entry
        };
        let read = |entries: &[Vec<u8>], places| {
            let body = entries.concat();
            let mut bytes = Vec::from([VERSION]);
            bytes.extend((body.len() as u16).to_le_bytes());
            bytes.extend(body);
            Departed::read(&bytes, places).map(|read| read.unwrap().places().count())
        };
        let field = |place, field| Err(Fault::Field { place, field });
        assert_eq!(read(&[entry(0, 69), entry(9, 0)], 10), Ok(2));
        assert_eq!(read(&[entry(9, 0)], 9), field(9, "place (not of the match)"));
        assert_eq!(read(&[entry(20, 0)], 20), field(20, "place (not of the match)"));
        assert_eq!(read(&[entry(4, 1), entry(4, 1)], 10), field(4, "place (not rising)"));
        assert_eq!(read(&[entry(5, 1), entry(4, 1)], 10), field(4, "place (not rising)"));
        assert_eq!(read(&[entry(0, 70)], 10), field(0, "n (over 69)"));
        let mut fourth = entry(6, 1);
        fourth[1] = 3;
        assert_eq!(read(&[fourth], 10), field(6, "kit (over 2)"));
        // Every cut, a byte too many, another version.
        let mut table = Table::NONE;
        table.note(place(1), kept(dropped(1), &[1, 2]));
        let bytes = block(&table);
        for len in 1..bytes.len() {
            assert!(Departed::read(&bytes[..len], 20).is_err(), "{len}");
        }
        assert_eq!(Departed::read(&[&bytes[..], &[0]].concat(), 20), Err(Fault::Unread));
        let mut other = bytes;
        other[0] = 2;
        assert_eq!(Departed::read(&other, 20), Err(Fault::Version(2)));
    }
}
