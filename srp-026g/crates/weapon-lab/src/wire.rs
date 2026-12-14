//! The lab's messages. All integers little endian; an entry is
//! `u16 weapon, u8 stat, u8 index, u32 f32 bits` ([`ENTRY`] bytes), entries in a
//! table's order. Index 0x80 with a zero payload clears a growth limit.
//! Every decode checks every byte and gives typed values.
//!
//! ```text
//! game -> server: 0xE0 carriers of the impossible prefix SAVE_MAGIC, resent until acked
//!   magic[8]  u32 match_id  u8 kind
//!     kind 1 save part: u32 save  u8 part  u8 parts  u8 count  count x entry
//!            parts 1..=16, part < parts, PER_PART entries in each but the last
//!     kind 2 holds:     u32 serial   (this game holds the table of that announcement)
//!     kind 3 reset:     u32 save     (an explicitly blank file resets the match)
//! server -> game: 0xE4 of MAGIC, kept until acked
//!   magic[4]  u32 match_id  u8 kind
//!     kind 1 table:  u32 serial  u32 version  u8 saver  u16 count  count x entry   (to every game)
//!     kind 2 switch: u32 serial  u32 version                                       (to the saver)
//!     kind 3 answer: u32 save  u8 answer  u16 weapon                               (to the saver)
//! ```
//!
//! `match_id` is the options' (the static id), as the other carriers'.

use crate::{Entry, Stat, Table, Version, WeaponId, MAX_ENTRIES};

/// An 0xE0 chunk never starts so (offset 0xFFFF past any total); the other
/// carriers have other bytes 6 (0, 1: the receipts; 3: the reports; 4: the
/// executable).
pub const SAVE_MAGIC: [u8; 8] = [255, 255, 255, 255, 255, 255, 5, 1];
/// Not a prefix of any other 0xE4: the game's own has no 0xFF first byte,
/// srp's others other second bytes (`LJ`, `EX`, `RC`).
pub const MAGIC: [u8; 4] = [255, b'W', b'L', 2];
/// srp's options entry of a lab match (the block after the options,
/// `static_info::SRPX_MAGIC`): this tag, one byte, 1.
pub const OPTIONS_TAG: u8 = 13;
pub const OPTIONS_ENTRY: [u8; 3] = [OPTIONS_TAG, 1, 1];
/// The profile input of the saver's place that switches every game to the
/// next version at its tick (`technical_skills::dead_mans_switch::ProfileInput`).
pub const INPUT: u8 = 0x81;

/// An entry's bytes.
pub const ENTRY: usize = 8;
/// A save part's entries at most; all but the last part hold this many.
pub const PER_PART: usize = 48;
/// The parts of a save at most: a whole table.
pub const MAX_PARTS: u8 = 16;
const _: () = assert!(PER_PART * MAX_PARTS as usize == MAX_ENTRIES);
/// An 0xE0 carrier's bytes at most.
pub const MAX_CARRIER: usize = 480;
const PART_HEAD: usize = 20;
const HOLDS_LEN: usize = 17;
const _: () = assert!(PART_HEAD + PER_PART * ENTRY <= MAX_CARRIER);
/// The places of a match (the game's place table).
pub const PLACES: u8 = 20;

/// A save's number, from its game: each save of a game in a match is a
/// higher one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SaveId(pub u32);

/// An announcement of a table to the games, numbered by the server, never 0.
/// A version that never switched is announced again under a new serial with
/// another table; a game keeps a version's table of the highest serial.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Serial(u32);

impl Serial {
    pub const FIRST: Serial = Serial(1);

    pub const fn new(serial: u32) -> Option<Self> {
        if serial == 0 { None } else { Some(Self(serial)) }
    }

    pub const fn get(self) -> u32 {
        self.0
    }

    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(next) => Some(Self(next)),
            None => None,
        }
    }
}

/// A roster place, under [`PLACES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place(u8);

impl Place {
    pub const fn new(place: u8) -> Option<Self> {
        if place < PLACES { Some(Self(place)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn half(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn put(out: &mut [u8], at: usize, bytes: &[u8]) -> Option<()> {
    out.get_mut(at..at.checked_add(bytes.len())?)?.copy_from_slice(bytes);
    Some(())
}

fn read_entry(bytes: &[u8]) -> Option<Entry> {
    let weapon = WeaponId::new(half(bytes, 0)?)?;
    let stat = Stat::from_byte(*bytes.get(2)?)?;
    match (*bytes.get(3)?, word(bytes, 4)?) {
        (0x80, 0) => Entry::unbounded(weapon, stat),
        (index, bits) => Entry::indexed(weapon, stat, index, f32::from_bits(bits)),
    }
}

fn write_entry(out: &mut [u8], entry: Entry) -> Option<()> {
    put(out, 0, &entry.weapon().get().to_le_bytes())?;
    let (index, bits) = match entry.value() {
        Some(value) => (entry.index(), value.to_bits()),
        None => (0x80, 0),
    };
    put(out, 2, &[entry.stat().byte(), index])?;
    put(out, 4, &bits.to_le_bytes())
}

/// `count` entries in a table's order (each after the one before), into `table`.
fn read_entries(bytes: &[u8], table: &mut Table) -> Option<()> {
    let (entries, rest) = bytes.as_chunks::<ENTRY>();
    if !rest.is_empty() {
        return None;
    }
    let mut last: Option<Entry> = None;
    for bytes in entries {
        let entry = read_entry(bytes)?;
        if last.is_some_and(|last| last.key() >= entry.key()) {
            return None;
        }
        last = Some(entry);
        table.insert(entry).ok()?;
    }
    Some(())
}

fn write_entries(out: &mut [u8], entries: &[Entry]) -> Option<usize> {
    let mut at = 0usize;
    for &entry in entries {
        write_entry(out.get_mut(at..)?, entry)?;
        at = at.checked_add(ENTRY)?;
    }
    Some(at)
}

/// A table with no overrides is still an edit of this player's file.
pub fn parts_of(table: &Table) -> u8 {
    u8::try_from(table.len().div_ceil(PER_PART).max(1)).unwrap_or(MAX_PARTS)
}

/// Carrier `part` of a save of `table` (the game's side), and its length.
pub fn save_part(table: &Table, match_id: u32, save: SaveId, part: u8) -> Option<([u8; MAX_CARRIER], usize)> {
    let parts = parts_of(table);
    if part >= parts {
        return None;
    }
    let start = usize::from(part).checked_mul(PER_PART)?;
    let end = start.checked_add(PER_PART)?.min(table.len());
    let entries = table.entries().get(start..end)?;
    let mut out = [0; MAX_CARRIER];
    put(&mut out, 0, &SAVE_MAGIC)?;
    put(&mut out, 8, &match_id.to_le_bytes())?;
    put(&mut out, 12, &[1])?;
    put(&mut out, 13, &save.0.to_le_bytes())?;
    put(&mut out, 17, &[part, parts, u8::try_from(entries.len()).ok()?])?;
    let len = PART_HEAD.checked_add(write_entries(out.get_mut(PART_HEAD..)?, entries)?)?;
    Some((out, len))
}

/// A blank file resets the whole match. A filled-in template with all
/// defaults is a normal edit, which can undo just one player's changes.
pub fn reset(match_id: u32, save: SaveId) -> Option<([u8; MAX_CARRIER], usize)> {
    let (mut out, _) = save_part(&Table::EMPTY, match_id, save, 0)?;
    put(&mut out, 12, &[3])?;
    Some((out, HOLDS_LEN))
}

/// The answer that this game holds the table of an announcement.
pub fn holds(match_id: u32, serial: Serial) -> [u8; HOLDS_LEN] {
    let mut out = [0; HOLDS_LEN];
    let _ = (|| {
        put(&mut out, 0, &SAVE_MAGIC)?;
        put(&mut out, 8, &match_id.to_le_bytes())?;
        put(&mut out, 12, &[2])?;
        put(&mut out, 13, &serial.get().to_le_bytes())
    })();
    out
}

/// The bytes of the carrier that starts `bytes`, more of a datagram possibly
/// after it (`udp-transport`'s joined E0s). Its length only.
pub fn carrier_len(bytes: &[u8]) -> Option<usize> {
    if bytes.get(..SAVE_MAGIC.len())? != SAVE_MAGIC {
        return None;
    }
    let len = match *bytes.get(12)? {
        1 => PART_HEAD.checked_add(usize::from(*bytes.get(19)?).checked_mul(ENTRY)?)?,
        2 | 3 => HOLDS_LEN,
        _ => return None,
    };
    (len <= MAX_CARRIER && bytes.len() >= len).then_some(len)
}

/// A save's part as the server reads it: its entries are a part of a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavePart {
    pub save: SaveId,
    pub part: u8,
    pub parts: u8,
    pub entries: Table,
}

/// A game's carrier as the server reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upload {
    Save(SavePart),
    Reset(SaveId),
    Holds(Serial),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carrier {
    pub match_id: u32,
    pub upload: Upload,
}

impl Carrier {
    /// Exactly a carrier.
    pub fn parse(bytes: &[u8]) -> Option<Carrier> {
        if carrier_len(bytes)? != bytes.len() {
            return None;
        }
        let match_id = word(bytes, 8)?;
        let upload = match *bytes.get(12)? {
            1 => {
                let &[part, parts, count] = bytes.get(17..20)? else { return None };
                let last = part.checked_add(1)? == parts;
                let count = usize::from(count);
                let fits = if last { count <= PER_PART && (count > 0 || parts == 1) } else { count == PER_PART };
                if parts == 0 || parts > MAX_PARTS || part >= parts || !fits {
                    return None;
                }
                let mut entries = Table::EMPTY;
                read_entries(bytes.get(PART_HEAD..)?, &mut entries)?;
                Upload::Save(SavePart { save: SaveId(word(bytes, 13)?), part, parts, entries })
            }
            2 => Upload::Holds(Serial::new(word(bytes, 13)?)?),
            3 => Upload::Reset(SaveId(word(bytes, 13)?)),
            _ => return None,
        };
        Some(Carrier { match_id, upload })
    }
}

/// The saves of one game, as the server gathers them: the newest save's
/// parts until it is whole. A part of an older save, or of the last whole
/// one (resent), is nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Saves {
    last_whole: Option<SaveId>,
    gathering: Option<Gathering>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Gathering {
    save: SaveId,
    parts: u8,
    /// Bit n: part n is in.
    got: u16,
    table: Table,
}

impl Saves {
    /// Resets participate in the same ordering and retransmission rules as saves.
    pub fn take_reset(&mut self, save: SaveId) -> bool {
        if self.last_whole.is_some_and(|id| id >= save) || self.gathering.is_some_and(|g| g.save >= save) {
            return false;
        }
        self.gathering = None;
        self.last_whole = Some(save);
        true
    }

    /// A part in; a save it makes whole.
    pub fn take(&mut self, part: &SavePart) -> Option<(SaveId, Table)> {
        if self.last_whole.is_some_and(|whole| part.save <= whole) {
            return None;
        }
        let gathering = match self.gathering.take() {
            Some(gathering) if gathering.save == part.save && gathering.parts == part.parts => gathering,
            Some(gathering) if gathering.save >= part.save => {
                self.gathering = Some(gathering);
                return None;
            }
            // A newer save, or the same one of another count: begun anew.
            _ => Gathering { save: part.save, parts: part.parts, got: 0, table: Table::EMPTY },
        };
        let mut gathering = gathering;
        let bit = 1u16.checked_shl(u32::from(part.part))?;
        if gathering.got & bit == 0 {
            for &entry in part.entries.entries() {
                if gathering.table.insert(entry).is_err() {
                    // Parts that overlap: no save of an honest game.
                    return None;
                }
            }
            gathering.got |= bit;
        }
        let all = u16::try_from(1u32.checked_shl(u32::from(gathering.parts))?.saturating_sub(1)).ok()?;
        if gathering.got == all {
            self.last_whole = Some(gathering.save);
            return Some((gathering.save, gathering.table));
        }
        self.gathering = Some(gathering);
        None
    }
}

/// Why the server does not number a save, or that it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// A change is under way: the save goes when it is done.
    Waits,
    /// A newer save took its place while it waited: it is not played.
    Replaced,
    /// The table names an item that is not a weapon of the server's data.
    NotAWeapon(WeaponId),
    /// Combining the players’ overrides would exceed the table capacity.
    Full,
}

/// What the server tells a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message {
    /// A version's table, to every game: hold it, and answer [`holds`].
    Table { serial: Serial, version: Version, saver: Place, table: Table },
    /// To the saver: every game holds the version; play [`INPUT`].
    Switch { serial: Serial, version: Version },
    /// To the saver, of its save.
    Answer { save: SaveId, answer: Answer },
}

/// An 0xE4 of the lab at most: a whole table and its head.
pub const MAX_MESSAGE: usize = 20 + MAX_ENTRIES * ENTRY;

impl Message {
    /// Its bytes and how many.
    pub fn encode(&self, match_id: u32) -> Option<([u8; MAX_MESSAGE], usize)> {
        let mut out = [0; MAX_MESSAGE];
        put(&mut out, 0, &MAGIC)?;
        put(&mut out, 4, &match_id.to_le_bytes())?;
        let len = match *self {
            Message::Table { serial, version, saver, table } => {
                if version == Version::GAME_DATA {
                    return None;
                }
                put(&mut out, 8, &[1])?;
                put(&mut out, 9, &serial.get().to_le_bytes())?;
                put(&mut out, 13, &version.get().to_le_bytes())?;
                put(&mut out, 17, &[saver.get()])?;
                put(&mut out, 18, &u16::try_from(table.len()).ok()?.to_le_bytes())?;
                20usize.checked_add(write_entries(out.get_mut(20..)?, table.entries())?)?
            }
            Message::Switch { serial, version } => {
                if version == Version::GAME_DATA {
                    return None;
                }
                put(&mut out, 8, &[2])?;
                put(&mut out, 9, &serial.get().to_le_bytes())?;
                put(&mut out, 13, &version.get().to_le_bytes())?;
                17
            }
            Message::Answer { save, answer } => {
                let (code, weapon) = match answer {
                    Answer::Waits => (0, 0),
                    Answer::Replaced => (1, 0),
                    Answer::NotAWeapon(weapon) => (2, weapon.get()),
                    Answer::Full => (3, 0),
                };
                put(&mut out, 8, &[3])?;
                put(&mut out, 9, &save.0.to_le_bytes())?;
                put(&mut out, 13, &[code])?;
                put(&mut out, 14, &weapon.to_le_bytes())?;
                16
            }
        };
        Some((out, len))
    }

    /// Exactly a message, and its match.
    pub fn decode(bytes: &[u8]) -> Option<(u32, Message)> {
        if bytes.get(..MAGIC.len())? != MAGIC {
            return None;
        }
        let match_id = word(bytes, 4)?;
        let serial_version = || Some((Serial::new(word(bytes, 9)?)?, Version::new(word(bytes, 13)?)));
        let message = match *bytes.get(8)? {
            1 => {
                let (serial, version) = serial_version()?;
                let saver = Place::new(*bytes.get(17)?)?;
                let count = usize::from(half(bytes, 18)?);
                let body = bytes.get(20..)?;
                if count > MAX_ENTRIES || body.len() != count.checked_mul(ENTRY)? || version == Version::GAME_DATA {
                    return None;
                }
                let mut table = Table::EMPTY;
                read_entries(body, &mut table)?;
                Message::Table { serial, version, saver, table }
            }
            2 if bytes.len() == 17 => {
                let (serial, version) = serial_version()?;
                if version == Version::GAME_DATA {
                    return None;
                }
                Message::Switch { serial, version }
            }
            3 if bytes.len() == 16 => {
                let save = SaveId(word(bytes, 9)?);
                let answer = match (*bytes.get(13)?, half(bytes, 14)?) {
                    (0, 0) => Answer::Waits,
                    (1, 0) => Answer::Replaced,
                    (2, weapon) => Answer::NotAWeapon(WeaponId::new(weapon)?),
                    (3, 0) => Answer::Full,
                    _ => return None,
                };
                Message::Answer { save, answer }
            }
            _ => return None,
        };
        Some((match_id, message))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clearing_a_growth_limit_has_its_own_checked_encoding() {
        let id = WeaponId::new(1).unwrap();
        let empty = Entry::unbounded(id, Stat::TopGrowthLimit).unwrap();
        let zero = Entry::new(id, Stat::TopGrowthLimit, 0.0).unwrap();
        let mut buf = [0; ENTRY];
        for entry in [zero, empty] {
            write_entry(&mut buf, entry).unwrap();
            assert_eq!(read_entry(&buf), Some(entry));
        }
        buf[4] = 1;
        assert!(read_entry(&buf).is_none());
        buf[4] = 0;
        buf[2] = Stat::SideLimit.byte();
        assert!(read_entry(&buf).is_none());
    }

    #[test]
    fn only_a_new_reset_clears_a_save() {
        let mut saves = Saves::default();
        let (bytes, len) = reset(7, SaveId(3)).unwrap();
        assert_eq!(Carrier::parse(&bytes[..len]), Some(Carrier { match_id: 7, upload: Upload::Reset(SaveId(3)) }));
        assert!(Carrier::parse(&bytes[..len + 1]).is_none());
        assert!(saves.take_reset(SaveId(3)));
        assert!(!saves.take_reset(SaveId(3)));
        let (bytes, len) = save_part(&Table::EMPTY, 7, SaveId(4), 0).unwrap();
        let Upload::Save(part) = Carrier::parse(&bytes[..len]).unwrap().upload else { panic!() };
        assert_eq!(saves.take(&part), Some((SaveId(4), Table::EMPTY)));
        assert!(!saves.take_reset(SaveId(3)));
    }

    use super::*;

    fn table(count: usize) -> Table {
        let mut table = Table::EMPTY;
        for n in 0..count {
            let weapon = WeaponId::new(1 + (n / Stat::ALL.len()) as u16).unwrap();
            let stat = Stat::ALL[n % Stat::ALL.len()];
            table.insert(Entry::new(weapon, stat, if stat.modifier().is_some() { 0.0 } else { 1.0 }).unwrap()).unwrap();
        }
        table
    }

    #[test]
    fn a_save_goes_in_parts_and_gathers_back_whatever_their_order() {
        for count in [0, 1, PER_PART, PER_PART + 1, 300, MAX_ENTRIES] {
            let table = table(count);
            let parts = parts_of(&table);
            assert_eq!(usize::from(parts), count.div_ceil(PER_PART).max(1));
            let mut saves = Saves::default();
            let mut whole = None;
            for part in (0..parts).rev() {
                let (bytes, len) = save_part(&table, 0x8000_0001, SaveId(3), part).unwrap();
                assert!(len <= MAX_CARRIER);
                let mut joined = bytes[..len].to_vec();
                joined.extend([0xE1, 0, 0]);
                assert_eq!(carrier_len(&joined), Some(len));
                assert!(Carrier::parse(&joined).is_none());
                assert!((0..len).all(|cut| Carrier::parse(&bytes[..cut]).is_none()));
                let carrier = Carrier::parse(&bytes[..len]).unwrap();
                assert_eq!(carrier.match_id, 0x8000_0001);
                let Upload::Save(part) = carrier.upload else { panic!() };
                assert!(whole.is_none());
                whole = saves.take(&part);
                // a resent part is nothing
                assert_eq!(saves.take(&part), None);
            }
            assert_eq!(whole, Some((SaveId(3), table)));
            assert_eq!(save_part(&table, 1, SaveId(3), parts), None);
        }
    }

    #[test]
    fn a_newer_save_replaces_one_half_gathered_and_an_older_is_nothing() {
        let big = table(100);
        let small = table(3);
        let part = |table: &Table, save, n| {
            let (bytes, len) = save_part(table, 1, SaveId(save), n).unwrap();
            let Upload::Save(part) = Carrier::parse(&bytes[..len]).unwrap().upload else { panic!() };
            part
        };
        let mut saves = Saves::default();
        assert_eq!(saves.take(&part(&big, 1, 0)), None);
        assert_eq!(saves.take(&part(&small, 2, 0)), Some((SaveId(2), small)));
        assert_eq!(saves.take(&part(&big, 1, 1)), None, "older than the last whole one");
        assert_eq!(saves.take(&part(&small, 2, 0)), None, "the whole one again");
    }

    #[test]
    fn a_carrier_is_refused_for_any_wrong_byte() {
        let table = table(70);
        let (bytes, len) = save_part(&table, 1, SaveId(1), 0).unwrap();
        let bytes = &bytes[..len];
        for at in [0, 6, 7, 12, 17, 18, 19] {
            let mut bad = bytes.to_vec();
            bad[at] ^= 0x40;
            assert!(Carrier::parse(&bad).is_none(), "byte {at}");
        }
        // a weapon 0, an entry not after the one before, a stat past the list, a number out of its domain
        let entry = PART_HEAD + ENTRY;
        for (at, value) in [(entry, 0u8), (entry + 2, 0), (entry + 2, 255), (entry + 3, 1), (entry + 7, 0x7F)] {
            let mut bad = bytes.to_vec();
            bad[at] = value;
            assert!(Carrier::parse(&bad).is_none(), "byte {at} = {value}");
        }
        // a part but the last that is not full
        let (short, len) = save_part(&table, 1, SaveId(1), 1).unwrap();
        let mut bad = short[..len].to_vec();
        bad[17] = 0;
        assert!(Carrier::parse(&bad).is_none());
        // an older server takes it for a chunk whose offset is past its total
        assert!(u16::from_le_bytes([bytes[4], bytes[5]]) >= u16::from_le_bytes([bytes[6], bytes[7]]));

        let holds = holds(9, Serial::new(4).unwrap());
        assert_eq!(carrier_len(&holds), Some(holds.len()));
        assert_eq!(Carrier::parse(&holds), Some(Carrier { match_id: 9, upload: Upload::Holds(Serial::new(4).unwrap()) }));
        let mut zero = holds;
        zero[13..17].fill(0);
        assert!(Carrier::parse(&zero).is_none());
    }

    #[test]
    fn messages_round_trip_and_every_cut_is_refused() {
        let serial = Serial::new(7).unwrap();
        let messages = [
            Message::Table { serial, version: Version::new(2), saver: Place::new(19).unwrap(), table: table(MAX_ENTRIES) },
            Message::Table { serial, version: Version::new(1), saver: Place::new(0).unwrap(), table: Table::EMPTY },
            Message::Switch { serial, version: Version::new(2) },
            Message::Answer { save: SaveId(5), answer: Answer::Waits },
            Message::Answer { save: SaveId(5), answer: Answer::Replaced },
            Message::Answer { save: SaveId(5), answer: Answer::Full },
            Message::Answer { save: SaveId(5), answer: Answer::NotAWeapon(WeaponId::new(300).unwrap()) },
        ];
        for message in messages {
            let (bytes, len) = message.encode(0x8123_4567).unwrap();
            assert_eq!(Message::decode(&bytes[..len]), Some((0x8123_4567, message)));
            assert!((0..len).all(|cut| Message::decode(&bytes[..cut]).is_none()));
            let mut longer = bytes[..len].to_vec();
            longer.push(0);
            assert!(Message::decode(&longer).is_none());
        }
        assert!(Message::Switch { serial, version: Version::GAME_DATA }.encode(1).is_none());
        let (mut bytes, len) = Message::Answer { save: SaveId(1), answer: Answer::Waits }.encode(1).unwrap();
        bytes[14] = 1;
        assert!(Message::decode(&bytes[..len]).is_none(), "a weapon with no meaning");
        assert!(Place::new(20).is_none());
    }
}
