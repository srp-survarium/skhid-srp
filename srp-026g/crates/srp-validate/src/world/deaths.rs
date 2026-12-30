//! Who killed whom: each place's deaths by the place that killed it, and
//! how (exe patch 165, `weapon_stats`; kill_weapon.md section 4.5), written
//! after the per-weapon counts in the statistics section:
//!
//! ```text
//! u8  version            1
//! u16 length             the bytes after it
//! per roster place, the victim:
//!     u8 n               at most 20
//!     n x  u8  killer         rising: another place, or 0xFF (last) for
//!                             nobody: the world, or its own hand
//!          u16 deaths         its deaths at that hand, over 0
//!          u16 headshots      of them, by a headshot
//!          u16 melee          of them, by a gun's own stock
//!          u16 grenade        of them, by a grenade
//! ```
//!
//! This type is the block's one definition: the game keeps its table in it
//! ([`Table::count`]), writes it with [`encode`] and loads it with
//! [`Deaths::read`]; the servers read it with the same.
//!
//! The domains:
//!
//! - the version is 1, the length that of the places' entries;
//! - a victim has at most 20 entries, their killers rising (none twice): a
//!   place of the match other than the victim, or 0xFF;
//! - an entry has a death, and its headshots, its melee and its grenade
//!   deaths are deaths of it (while a place dies under 65536 times at one
//!   hand in a match: the counts wrap as the game's own u16 do);
//! - the sums are the records', as far as they say ([`Record`]): a victim's
//!   deaths over its killers are its event 2 over the three kits, a place's
//!   kills over its victims its events 0 and 4 (an enemy's and a teammate's),
//!   each modulo 256 (the record carries a byte a kit, snapshot_rules.md 3.1).
//!
//! Open: how a death was dealt, beyond that it is one. The game counts a
//! headshot, a stock's blow and a grenade for an enemy's kill alone (events
//! 15, 13 and 25), and the table for a teammate's and for its own hand too.

use super::weapons::{Fault, Writer};
use crate::reader::{Reader, Short};
use crate::{MAX_PLAYERS, Place};

/// The block's version.
pub const VERSION: u8 = 1;
/// An entry's bytes.
const ENTRY: usize = 9;
/// The bytes before the places: the version and the length.
const HEAD: usize = 3;
/// The hands a place dies at: each place's, then nobody's.
const HANDS: usize = MAX_PLAYERS + 1;
/// The most bytes a block has: twenty victims of twenty entries (the
/// nineteen other places and nobody).
pub const MAX_BLOCK: usize = HEAD + MAX_PLAYERS * (1 + MAX_PLAYERS * ENTRY);

/// A death, as the game's kill call tells it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Death {
    /// The place the kill is credited to; none: the world's.
    pub killer: Option<Place>,
    pub headshot: bool,
    /// By a gun's own stock.
    pub melee: bool,
    pub grenade: bool,
}

/// A place's deaths at one hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeathCounts {
    deaths: u16,
    headshots: u16,
    melee: u16,
    grenade: u16,
}

impl DeathCounts {
    const NONE: Self = Self {
        deaths: 0,
        headshots: 0,
        melee: 0,
        grenade: 0,
    };

    pub fn deaths(&self) -> u16 {
        self.deaths
    }

    /// Of the deaths, those by a headshot.
    pub fn headshots(&self) -> u16 {
        self.headshots
    }

    /// Of the deaths, those by a gun's own stock.
    pub fn melee(&self) -> u16 {
        self.melee
    }

    /// Of the deaths, those by a grenade.
    pub fn grenade(&self) -> u16 {
        self.grenade
    }

    fn count(&mut self, death: Death) {
        self.deaths = self.deaths.wrapping_add(1);
        for (count, counted) in [
            (&mut self.headshots, death.headshot),
            (&mut self.melee, death.melee),
            (&mut self.grenade, death.grenade),
        ] {
            *count = count.wrapping_add(u16::from(counted));
        }
    }

    fn read(reader: &mut Reader) -> Result<Self, Short> {
        Ok(Self {
            deaths: reader.u16()?,
            headshots: reader.u16()?,
            melee: reader.u16()?,
            grenade: reader.u16()?,
        })
    }

    /// What of the entry is out of its domain.
    fn fault(&self) -> Option<&'static str> {
        if self.deaths == 0 {
            Some("deaths (0)")
        } else if self.headshots > self.deaths {
            Some("headshots (over its deaths)")
        } else if self.melee > self.deaths {
            Some("melee (over its deaths)")
        } else if self.grenade > self.deaths {
            Some("grenade (over its deaths)")
        } else {
            None
        }
    }
}

/// A place's counts in its record's own events, over the three kits, as far
/// as the record carries them (a byte a kit): what the table's sums are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// Event 2.
    pub deaths: u8,
    /// Events 0 and 4: its kills of enemies and of teammates.
    pub kills: u8,
}

/// Where the deaths at `by`'s hand are kept: the place's index, nobody's
/// after the places.
fn hand(by: Option<Place>) -> usize {
    by.map_or(MAX_PLAYERS, Place::index)
}

/// One place's deaths, by the hand it died at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceDeaths {
    hands: [DeathCounts; HANDS],
}

impl Default for PlaceDeaths {
    fn default() -> Self {
        Self::NONE
    }
}

impl PlaceDeaths {
    pub const NONE: Self = Self {
        hands: [DeathCounts::NONE; HANDS],
    };

    /// Its deaths at `by`'s hand; none: the world's and its own.
    pub fn by(&self, by: Option<Place>) -> DeathCounts {
        self.hands.get(hand(by)).copied().unwrap_or_default()
    }

    /// The hands it died at, as the block has them: the places rising, then
    /// nobody.
    pub fn hands(&self) -> impl Iterator<Item = (Option<Place>, DeathCounts)> + '_ {
        Place::all()
            .map(Some)
            .chain([None])
            .zip(&self.hands)
            .filter(|(_, counts)| counts.deaths != 0)
            .map(|(by, counts)| (by, *counts))
    }

    /// `victim`'s entries at `reader`, of a match of `places` places.
    fn read(reader: &mut Reader, victim: usize, places: usize) -> Result<Self, Fault> {
        let field = |field| Fault::Field { place: victim, field };
        let len = reader.u8()?;
        if usize::from(len) > MAX_PLAYERS {
            return Err(field("n (over 20)"));
        }
        let mut read = Self::NONE;
        let mut before = None;
        for _ in 0..len {
            let killer = reader.u8()?;
            let counts = DeathCounts::read(reader)?;
            if before.is_some_and(|before| before >= killer) {
                return Err(field("killer (not rising)"));
            }
            before = Some(killer);
            let by = Place::or_none(killer)
                .filter(|by| by.is_none_or(|by| by.index() != victim && by.index() < places))
                .ok_or(field("killer (no other place of the match, nor nobody)"))?;
            if let Some(fault) = counts.fault() {
                return Err(field(fault));
            }
            *read.hands.get_mut(hand(by)).ok_or(Fault::Unread)? = counts;
        }
        Ok(read)
    }

    fn write(&self, out: &mut Writer) {
        // `as`: at most the 21 hands.
        out.put(&[self.hands().count() as u8]);
        for (by, counts) in self.hands() {
            out.put(&[by.map_or(u8::MAX, Place::get)]);
            for count in [counts.deaths, counts.headshots, counts.melee, counts.grenade] {
                out.put(&count.to_le_bytes());
            }
        }
    }
}

/// A match's deaths as a game counts them: every place's, by victim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table {
    places: [PlaceDeaths; MAX_PLAYERS],
}

impl Table {
    pub const NONE: Self = Self {
        places: [PlaceDeaths::NONE; MAX_PLAYERS],
    };

    /// The table a world's block holds.
    pub fn of(deaths: &Deaths) -> Self {
        let mut table = Self::NONE;
        for (place, read) in table.places.iter_mut().zip(deaths.places()) {
            *place = read;
        }
        table
    }

    /// `victim` died. A death the victim is credited with itself is at its
    /// own hand: nobody's.
    pub fn count(&mut self, victim: Place, death: Death) {
        let by = death.killer.filter(|&killer| killer != victim);
        let counts = self
            .places
            .get_mut(victim.index())
            .and_then(|place| place.hands.get_mut(hand(by)));
        if let Some(counts) = counts {
            counts.count(death);
        }
    }

    /// The places' deaths, by victim.
    pub fn places(&self) -> &[PlaceDeaths; MAX_PLAYERS] {
        &self.places
    }
}

impl DeathCounts {
    /// The counts a table held in other rows says.
    pub const fn of(deaths: u16, headshots: u16, melee: u16, grenade: u16) -> Self {
        Self { deaths, headshots, melee, grenade }
    }
}

impl PlaceDeaths {
    /// With `counts` at the hand of `by`.
    #[must_use]
    pub fn with(mut self, by: Option<Place>, counts: DeathCounts) -> Self {
        if let Some(at) = self.hands.get_mut(hand(by)) {
            *at = counts;
        }
        self
    }

    /// The bytes it takes of the block.
    pub fn block_len(&self) -> usize {
        self.hands().count().saturating_mul(ENTRY).saturating_add(1)
    }

    /// Its count and its entries, as [`encode`] writes a place: into a section being written.
    pub fn write_into(&self, out: &mut crate::writer::Writer<'_>) -> Result<(), crate::writer::NoRoom> {
        let mut bytes = [0u8; 1 + HANDS * ENTRY];
        let mut writer = Writer::after(&mut bytes, 0);
        self.write(&mut writer);
        let end = writer.at();
        out.bytes(bytes.get(..end).unwrap_or_default())
    }
}

/// The block's head, its entries taking `length` bytes: into a section being written.
pub fn write_head(out: &mut crate::writer::Writer<'_>, length: usize) -> Result<(), crate::writer::NoRoom> {
    out.u8(VERSION)?;
    out.u16(u16::try_from(length).unwrap_or(u16::MAX))
}

/// The block of `places`' deaths, by victim (at most 20 are written), as a
/// game writes it after the per-weapon counts.
pub fn encode<'b>(places: &[PlaceDeaths], out: &'b mut [u8; MAX_BLOCK]) -> &'b [u8] {
    let mut writer = Writer::after(out.as_mut_slice(), HEAD);
    for place in places.iter().take(MAX_PLAYERS) {
        place.write(&mut writer);
    }
    let end = writer.at();
    let length = u16::try_from(end.saturating_sub(HEAD)).unwrap_or(u16::MAX);
    let mut head = Writer::after(out.as_mut_slice(), 0);
    head.put(&[VERSION]);
    head.put(&length.to_le_bytes());
    let written: &'b [u8] = out;
    written.get(..end).unwrap_or_default()
}

/// A world's deaths block, its places' entries borrowed from the world: each
/// read (and its domains held) by [`Deaths::read`], handed out one victim at
/// a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deaths<'a> {
    places: usize,
    entries: &'a [u8],
}

impl<'a> Deaths<'a> {
    /// The block at the start of `bytes`, what follows the per-weapon
    /// counts, of a match of `places` places, and the bytes after it.
    /// `Ok(None)`: no bytes, the world of a game that keeps no such table.
    pub fn read(bytes: &'a [u8], places: usize) -> Result<Option<(Self, &'a [u8])>, Fault> {
        if bytes.is_empty() {
            return Ok(None);
        }
        let mut reader = Reader::new(bytes, 0);
        let version = reader.u8()?;
        if version != VERSION {
            return Err(Fault::Version(version));
        }
        let length = usize::from(reader.u16()?);
        let entries = reader.take(length)?;
        if places > MAX_PLAYERS {
            return Err(Fault::Unread);
        }
        let mut walk = Reader::new(entries, 0);
        for victim in 0..places {
            PlaceDeaths::read(&mut walk, victim, places)?;
        }
        if !walk.is_done() {
            return Err(Fault::Unread);
        }
        Ok(Some((Self { places, entries }, reader.rest())))
    }

    /// The places' deaths, by victim.
    pub fn places(&self) -> impl Iterator<Item = PlaceDeaths> + 'a {
        let (mut reader, places) = (Reader::new(self.entries, 0), self.places);
        (0..places).map_while(move |victim| PlaceDeaths::read(&mut reader, victim, places).ok())
    }

    /// Whether every place's sums are its record's (by place); else the
    /// first that is not.
    pub fn agree(&self, records: &[Record]) -> Result<(), Fault> {
        let mut kills = [0u16; MAX_PLAYERS];
        for (victim, (deaths, record)) in self.places().zip(records).enumerate() {
            let mut died = 0u16;
            for (by, counts) in deaths.hands() {
                died = died.wrapping_add(counts.deaths);
                if let Some(kills) = by.and_then(|by| kills.get_mut(by.index())) {
                    *kills = kills.wrapping_add(counts.deaths);
                }
            }
            // `as`: the record's byte, the count modulo 256.
            if died as u8 != record.deaths {
                return Err(Fault::Field {
                    place: victim,
                    field: "deaths (not the record's event 2)",
                });
            }
        }
        for (killer, (kills, record)) in kills.iter().zip(records).enumerate() {
            if *kills as u8 != record.kills {
                return Err(Fault::Field {
                    place: killer,
                    field: "kills (not the record's events 0 and 4)",
                });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn place(place: u8) -> Place {
        Place::new(place).unwrap()
    }

    fn by(killer: u8) -> Death {
        Death {
            killer: Some(place(killer)),
            ..Death::default()
        }
    }

    fn block(table: &Table) -> Vec<u8> {
        encode(table.places(), &mut [0; MAX_BLOCK]).to_vec()
    }

    /// Place 0's entries, each `(killer, [deaths, headshots, melee,
    /// grenade])`, as the block of a match of `places` places.
    fn entries(entries: &[(u8, [u16; 4])], places: usize) -> Vec<u8> {
        let mut body = Vec::from([entries.len() as u8]);
        for &(killer, counts) in entries {
            body.push(killer);
            body.extend(counts.iter().flat_map(|count| count.to_le_bytes()));
        }
        body.resize(body.len() + places - 1, 0);
        let mut bytes = Vec::from([VERSION]);
        bytes.extend((body.len() as u16).to_le_bytes());
        bytes.extend(body);
        bytes
    }

    #[test]
    fn a_death_is_counted_at_the_hand_that_dealt_it() {
        let mut table = Table::NONE;
        table.count(place(1), Death { headshot: true, ..by(0) });
        table.count(place(1), Death { grenade: true, ..by(0) });
        table.count(place(1), Death { melee: true, ..by(3) });
        // The world's, and its own hand: nobody's.
        table.count(place(1), Death::default());
        table.count(place(1), Death { grenade: true, ..by(1) });
        let victim = table.places()[1];
        let hands: Vec<_> = victim.hands().map(|(by, counts)| (by.map(Place::get), counts.deaths())).collect();
        assert_eq!(hands, [(Some(0), 2), (Some(3), 1), (None, 2)]);
        let alice = victim.by(Some(place(0)));
        assert_eq!((alice.headshots(), alice.melee(), alice.grenade()), (1, 0, 1));
        assert_eq!(victim.by(Some(place(3))).melee(), 1);
        assert_eq!(victim.by(None).grenade(), 1);
        assert_eq!(victim.by(Some(place(1))), DeathCounts::NONE);
        assert_eq!(table.places()[0], PlaceDeaths::NONE);
    }

    #[test]
    fn a_block_reads_as_it_was_written() {
        let mut table = Table::NONE;
        table.count(place(1), Death { headshot: true, ..by(0) });
        table.count(place(2), by(0));
        table.count(place(0), Death::default());
        let bytes = block(&table);
        assert_eq!(bytes.len(), 3 + 20 + 3 * ENTRY);
        assert_eq!(&bytes[..3], &[1, 47, 0]);
        // Place 0's entry: nobody's, one death.
        assert_eq!(&bytes[3..13], &[1, 0xFF, 1, 0, 0, 0, 0, 0, 0, 0]);
        let (read, _) = Deaths::read(&bytes, MAX_PLAYERS).unwrap().unwrap();
        assert_eq!(Table::of(&read), table);
        // An empty table is a block too; no bytes are no block.
        assert_eq!(block(&Table::NONE).len(), 3 + 20);
        assert_eq!(Deaths::read(&[], 3), Ok(None));
        // Short, long, of other places, of another version.
        for len in 1..bytes.len() {
            assert!(Deaths::read(&bytes[..len], MAX_PLAYERS).is_err(), "{len}");
        }
        // What follows it is the next block's.
        let longer = [&bytes[..], &[7]].concat();
        assert_eq!(Deaths::read(&longer, MAX_PLAYERS).unwrap().unwrap(), (read, &[7][..]));
        assert_eq!(Deaths::read(&bytes, 19), Err(Fault::Unread));
        let mut other = bytes.clone();
        other[0] = 2;
        assert_eq!(Deaths::read(&other, MAX_PLAYERS), Err(Fault::Version(2)));
        // Every victim killed by every other place and by nobody.
        let mut full = Table::NONE;
        for victim in Place::all() {
            full.count(victim, Death::default());
            for killer in Place::all() {
                full.count(victim, Death { killer: Some(killer), ..Death::default() });
            }
        }
        let bytes = block(&full);
        assert_eq!(bytes.len(), MAX_BLOCK);
        let (read, _) = Deaths::read(&bytes, MAX_PLAYERS).unwrap().unwrap();
        assert_eq!(read.places().next().unwrap().by(None).deaths(), 2);
    }

    #[test]
    fn the_domains_are_held() {
        let of = |entries_: &[(u8, [u16; 4])], places| match Deaths::read(&entries(entries_, places), places) {
            Err(Fault::Field { place: 0, field }) => Some(field),
            Ok(Some(_)) => None,
            other => panic!("{other:?}"),
        };
        let field = |entries_: &[(u8, [u16; 4])]| of(entries_, MAX_PLAYERS);
        assert_eq!(field(&[(1, [2, 1, 1, 2]), (19, [1, 0, 0, 0]), (0xFF, [1, 0, 0, 1])]), None);
        assert_eq!(field(&[(3, [1, 0, 0, 0]), (3, [1, 0, 0, 0])]), Some("killer (not rising)"));
        assert_eq!(field(&[(0xFF, [1, 0, 0, 0]), (3, [1, 0, 0, 0])]), Some("killer (not rising)"));
        let no_killer = Some("killer (no other place of the match, nor nobody)");
        assert_eq!(field(&[(0, [1, 0, 0, 0])]), no_killer);
        assert_eq!(field(&[(20, [1, 0, 0, 0])]), no_killer);
        // A match of four places: place 3 kills, place 4 is none of it.
        assert_eq!(of(&[(3, [1, 0, 0, 0])], 4), None);
        assert_eq!(of(&[(4, [1, 0, 0, 0])], 4), no_killer);
        assert_eq!(field(&[(1, [0, 0, 0, 0])]), Some("deaths (0)"));
        assert_eq!(field(&[(1, [1, 2, 0, 0])]), Some("headshots (over its deaths)"));
        assert_eq!(field(&[(1, [1, 0, 2, 0])]), Some("melee (over its deaths)"));
        assert_eq!(field(&[(1, [1, 0, 0, 2])]), Some("grenade (over its deaths)"));
        let many: Vec<_> = (1..=21).map(|killer| (killer, [1, 0, 0, 0])).collect();
        assert_eq!(field(&many), Some("n (over 20)"));
    }

    #[test]
    fn the_sums_are_the_records_as_far_as_they_say() {
        let mut table = Table::NONE;
        // Place 0 kills place 1 three hundred times; place 1 kills its
        // teammate 2 once and dies once at its own hand.
        for _ in 0..300 {
            table.count(place(1), by(0));
        }
        table.count(place(2), by(1));
        table.count(place(1), by(1));
        let bytes = block(&table);
        let (read, _) = Deaths::read(&bytes, MAX_PLAYERS).unwrap().unwrap();
        let mut records = [Record::default(); MAX_PLAYERS];
        records[0].kills = 44;
        records[1] = Record { deaths: 45, kills: 1 };
        records[2].deaths = 1;
        assert_eq!(read.agree(&records), Ok(()));
        for (place, wrong, field) in [
            (1, Record { deaths: 44, kills: 1 }, "deaths (not the record's event 2)"),
            (0, Record { deaths: 0, kills: 45 }, "kills (not the record's events 0 and 4)"),
            (1, Record { deaths: 45, kills: 0 }, "kills (not the record's events 0 and 4)"),
        ] {
            let mut records = records;
            records[place] = wrong;
            assert_eq!(read.agree(&records), Err(Fault::Field { place, field }));
        }
    }
}
