//! A shooting range's setup (`docs/notes/shooting-range.md`): what the real server hands the
//! player's own PC so that its local host (`srp_offline range`) makes the one range match, and
//! what the offline server makes its range match from. One type, one encoding: [`RangeSetup`],
//! [`RangeSetup::encode`], [`RangeSetup::decode`].
//!
//! It holds the match's id (fresh: the game ignores a match whose id is its last one's), the
//! match session (what the game sends in its `0xD8`), the range's map and the player's whole
//! match profile: name, kits, items (the tested gun as weapon 1, no weapon 2), skills. The eight
//! targets are not in it: the code that makes the match adds them
//! (`lobby_server::v026g::range_match`), for the offline lobby and the local host alike.
//!
//! The bytes, little-endian, [`VERSION`] first:
//!
//! ```text
//! u8 version | u32 match id | u32 match session | u16 map id | profile
//! profile: u8 team | str name | str clan tag | u32 protection | u8 squad | u8 face | u8 notice
//!          | u8 kits, each kit | u16 items, each item
//! kit:     u8 state | u32 id | str name | PROFILE_SLOTS × (u8 0, or u8 1 u16 index u16 count)
//!          | MODIFIERS × f32 | u32 quick keys (`quick_order::Order::code`)
//! item:    u32 instance | u16 dict | u32 condition or stack | u32 repair time | u32 reroll time
//!          | u8 n, n × (u32 id, u8 defect) | u8 n, n × (u32 id, u32, u64, u8 param)
//! str:     u16 length | UTF-8 bytes
//! ```
//!
//! [`RangeSetup::decode`] reads exactly that, at most [`MAX_BYTES`], and refuses anything else
//! (another version, a field cut short, bytes left over, a kit slot naming no item, a face or a
//! quick-key code that is none). It checks the shape only: what the match server checks of any
//! profile (the items against the game data) it checks of this one too.

#![forbid(unsafe_code)]

use quick_order::Order;
use survarium::v026g::dictionary::{MapId, PROFILE_SLOTS};
use survarium::v026g::faces::{Faces, MAX_FACES};
use survarium::v026g::match_msgs::static_info::{
    MAX_KITS, MatchItem, MatchKit, MatchProfile, Notice, Upgrade,
};
use survarium::v026g::skills::MODIFIERS;

/// The encoding's version: the first byte. A setup of another version is refused.
pub const VERSION: u8 = 1;

/// The most bytes a setup may have (the web page serves at most this, docs/notes/shooting-range.md).
pub const MAX_BYTES: usize = 65_536;

/// The most items a profile may name (the client's account table, three kits of 23 slots).
const MAX_ITEMS: usize = 69;

/// One shooting range match, as the local host makes it.
#[derive(Clone, Debug, PartialEq)]
pub struct RangeSetup {
    /// The match's id: what the lobby's `82` names, and the id the host's static info carries.
    pub match_id: u32,
    /// The session the game signs its match connection with (`0xD8`): the `82`'s.
    pub match_session: u32,
    /// The range's map (the one map whose data has stations).
    pub map: MapId,
    /// The player as the match shows it, on team 0: one loaded kit with the tested gun.
    pub profile: MatchProfile,
}

/// Why bytes are no setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadSetup {
    /// Empty, or over [`MAX_BYTES`].
    Size,
    /// The first byte is not [`VERSION`].
    Version(u8),
    /// A field runs past the end.
    Short,
    /// Bytes after the profile.
    Trailing,
    /// A field's value is none it may have (named).
    Value(&'static str),
}

impl std::fmt::Display for BadSetup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Size => write!(f, "empty or over {MAX_BYTES} bytes"),
            Self::Version(version) => write!(f, "version {version}, this program reads {VERSION}"),
            Self::Short => f.write_str("cut short"),
            Self::Trailing => f.write_str("bytes after its end"),
            Self::Value(what) => write!(f, "a bad {what}"),
        }
    }
}

impl std::error::Error for BadSetup {}

impl RangeSetup {
    /// Its bytes ([`Self::decode`] reads them back). A profile larger than the client can hold
    /// (over 255 modifications, upgrades or kits, 65 535 items, a name over 65 535 bytes) is cut
    /// there; the lobby never makes one.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer(Vec::with_capacity(4096));
        out.u8(VERSION);
        out.u32(self.match_id);
        out.u32(self.match_session);
        out.u16(self.map.get());
        let profile = &self.profile;
        out.u8(profile.team);
        out.str(&profile.name);
        out.str(&profile.clan_tag);
        out.u32(profile.protection);
        out.u8(profile.squad);
        out.u8(profile.face.index());
        out.u8(match profile.notice {
            Notice::Skipped => 0,
            Notice::Shown => 1,
        });
        let kits = &profile.kits[..profile.kits.len().min(usize::from(u8::MAX))];
        out.u8(kits.len() as u8);
        for kit in kits {
            out.u8(kit.state);
            out.u32(kit.id);
            out.str(&kit.name);
            for slot in &kit.slots {
                match slot {
                    Some((index, count)) => {
                        out.u8(1);
                        out.u16(*index);
                        out.u16(*count);
                    }
                    None => out.u8(0),
                }
            }
            for modifier in &kit.modifiers {
                out.u32(modifier.to_bits());
            }
            out.u32(kit.quick_order.code());
        }
        let items = &profile.items[..profile.items.len().min(usize::from(u16::MAX))];
        out.u16(items.len() as u16);
        for item in items {
            out.u32(item.instance_id);
            out.u16(item.dict_id);
            out.u32(item.condition_or_stack);
            out.u32(item.repair_time);
            out.u32(item.reroll_time);
            let modifications = &item.modifications[..item.modifications.len().min(usize::from(u8::MAX))];
            out.u8(modifications.len() as u8);
            for &(id, defect) in modifications {
                out.u32(id);
                out.u8(u8::from(defect));
            }
            let upgrades = &item.upgrades[..item.upgrades.len().min(usize::from(u8::MAX))];
            out.u8(upgrades.len() as u8);
            for upgrade in upgrades {
                out.u32(upgrade.id);
                out.u32(upgrade.unknown_4);
                out.u64(upgrade.unknown_8);
                out.u8(upgrade.param);
            }
        }
        out.0
    }

    /// The setup `bytes` are, or why they are none.
    pub fn decode(bytes: &[u8]) -> Result<Self, BadSetup> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(BadSetup::Size);
        }
        let mut read = Reader(bytes);
        let version = read.u8()?;
        if version != VERSION {
            return Err(BadSetup::Version(version));
        }
        let match_id = read.u32()?;
        let match_session = read.u32()?;
        let map = MapId::new(read.u16()?);
        let team = read.u8()?;
        if team > 1 {
            return Err(BadSetup::Value("team"));
        }
        let name = read.str()?;
        let clan_tag = read.str()?;
        let protection = read.u32()?;
        let squad = read.u8()?;
        // Any face the lobby can choose (`lobby::faces`): the game data's list is the match server's to hold it to.
        let faces = Faces::of_count(usize::from(MAX_FACES)).map_err(|_| BadSetup::Value("face"))?;
        let face = faces.face(u32::from(read.u8()?)).ok_or(BadSetup::Value("face"))?;
        let notice = match read.u8()? {
            0 => Notice::Skipped,
            1 => Notice::Shown,
            _ => return Err(BadSetup::Value("notice")),
        };
        let kit_count = usize::from(read.u8()?);
        if kit_count == 0 || kit_count > MAX_KITS {
            return Err(BadSetup::Value("kit count"));
        }
        let mut kits = Vec::with_capacity(kit_count);
        for _ in 0..kit_count {
            let state = read.u8()?;
            let id = read.u32()?;
            let name = read.str()?;
            let mut slots = [None; PROFILE_SLOTS];
            for slot in &mut slots {
                *slot = match read.u8()? {
                    0 => None,
                    1 => Some((read.u16()?, read.u16()?)),
                    _ => return Err(BadSetup::Value("kit slot")),
                };
            }
            let mut modifiers = [0.0; MODIFIERS];
            for modifier in &mut modifiers {
                *modifier = f32::from_bits(read.u32()?);
                if !modifier.is_finite() {
                    return Err(BadSetup::Value("modifier"));
                }
            }
            let quick_order = Order::of_code(read.u32()?).ok_or(BadSetup::Value("quick keys"))?;
            kits.push(MatchKit {
                state,
                id,
                name,
                slots,
                modifiers,
                quick_order,
            });
        }
        let item_count = usize::from(read.u16()?);
        if item_count > MAX_ITEMS {
            return Err(BadSetup::Value("item count"));
        }
        let mut items = Vec::with_capacity(item_count);
        for _ in 0..item_count {
            let instance_id = read.u32()?;
            let dict_id = read.u16()?;
            let condition_or_stack = read.u32()?;
            let repair_time = read.u32()?;
            let reroll_time = read.u32()?;
            let mut modifications = Vec::new();
            for _ in 0..read.u8()? {
                let id = read.u32()?;
                let defect = match read.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(BadSetup::Value("defect flag")),
                };
                modifications.push((id, defect));
            }
            let mut upgrades = Vec::new();
            for _ in 0..read.u8()? {
                upgrades.push(Upgrade {
                    id: read.u32()?,
                    unknown_4: read.u32()?,
                    unknown_8: read.u64()?,
                    param: read.u8()?,
                });
            }
            items.push(MatchItem {
                instance_id,
                dict_id,
                condition_or_stack,
                repair_time,
                reroll_time,
                modifications,
                upgrades,
            });
        }
        if !read.0.is_empty() {
            return Err(BadSetup::Trailing);
        }
        // Every kit slot names an item of the table: the client would look a missing one up.
        let named = kits
            .iter()
            .flat_map(|kit| kit.slots.iter().flatten())
            .all(|&(index, _)| usize::from(index) < items.len());
        if !named {
            return Err(BadSetup::Value("kit slot's item"));
        }
        Ok(Self {
            match_id,
            match_session,
            map,
            profile: MatchProfile {
                team,
                name,
                clan_tag,
                protection,
                kits,
                items,
                squad,
                face,
                notice,
            },
        })
    }
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u16(&mut self, value: u16) {
        self.0.extend(value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.0.extend(value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.0.extend(value.to_le_bytes());
    }

    fn str(&mut self, text: &str) {
        let mut end = text.len().min(usize::from(u16::MAX));
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        self.u16(end as u16);
        self.0.extend(&text.as_bytes()[..end]);
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], BadSetup> {
        let (head, rest) = self.0.split_first_chunk::<N>().ok_or(BadSetup::Short)?;
        self.0 = rest;
        Ok(*head)
    }

    fn u8(&mut self) -> Result<u8, BadSetup> {
        Ok(self.take::<1>()?[0])
    }

    fn u16(&mut self) -> Result<u16, BadSetup> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Result<u32, BadSetup> {
        self.take().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, BadSetup> {
        self.take().map(u64::from_le_bytes)
    }

    fn str(&mut self) -> Result<String, BadSetup> {
        let length = usize::from(self.u16()?);
        if self.0.len() < length {
            return Err(BadSetup::Short);
        }
        let (text, rest) = self.0.split_at(length);
        self.0 = rest;
        String::from_utf8(text.to_vec()).map_err(|_| BadSetup::Value("text"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use survarium::v026g::match_msgs::static_info::{KIT_NOT_LOADED, KIT_USABLE, NO_PROTECTION};

    /// A setup with something in every field: two kits (one not loaded), an item with
    /// modifications, a defect and upgrades, quick keys, a face, a notice.
    fn setup() -> RangeSetup {
        let mut slots = [None; PROFILE_SLOTS];
        slots[0] = Some((1, 1));
        slots[7] = Some((0, 1));
        slots[8] = Some((2, 90));
        let mut modifiers = [0.0; MODIFIERS];
        modifiers[5] = 10.0;
        modifiers[MODIFIERS - 1] = -0.25;
        let keys = Order::of_code(3 + 14 * 5).expect("a code of two keys");
        RangeSetup {
            match_id: 0x1234_5678,
            match_session: 0xDEAD_BEEF,
            map: MapId::new(251),
            profile: MatchProfile {
                team: 0,
                name: "Стрілець".to_owned(),
                clan_tag: "SKH".to_owned(),
                protection: NO_PROTECTION,
                kits: vec![
                    MatchKit {
                        state: KIT_USABLE,
                        id: 2,
                        name: "Tested".to_owned(),
                        slots,
                        modifiers,
                        quick_order: keys,
                    },
                    MatchKit::new(KIT_NOT_LOADED, 3, String::new(), [None; PROFILE_SLOTS], [0.0; MODIFIERS]),
                ],
                items: vec![
                    MatchItem {
                        instance_id: 77,
                        dict_id: 106,
                        condition_or_stack: 1_000_000,
                        repair_time: 0,
                        reroll_time: 12,
                        modifications: vec![(1064, false), (31, true)],
                        upgrades: vec![
                            Upgrade { id: 9, unknown_4: 400, unknown_8: 0x11, param: 0 },
                            Upgrade { id: 10, unknown_4: 362, unknown_8: u64::MAX, param: 3 },
                        ],
                    },
                    MatchItem { instance_id: 78, dict_id: 500, condition_or_stack: 1_000_000, ..MatchItem::default() },
                    MatchItem { instance_id: 79, dict_id: 90, condition_or_stack: 900, ..MatchItem::default() },
                ],
                squad: 0,
                face: Faces::of_count(5).unwrap().face(3).unwrap(),
                notice: Notice::Shown,
            },
        }
    }

    #[test]
    fn a_setup_reads_back_as_it_was_written() {
        let setup = setup();
        let bytes = setup.encode();
        assert_eq!(bytes[0], VERSION);
        assert_eq!(&bytes[1..5], &0x1234_5678_u32.to_le_bytes());
        assert_eq!(RangeSetup::decode(&bytes), Ok(setup.clone()));
        // A setup of the stock account's profile too, with no kit name and no item modification.
        let mut plain = setup;
        plain.profile.kits.truncate(1);
        plain.profile.kits[0].name.clear();
        plain.profile.items.iter_mut().for_each(|item| item.modifications.clear());
        plain.profile.clan_tag.clear();
        assert_eq!(RangeSetup::decode(&plain.encode()), Ok(plain));
    }

    #[test]
    fn bad_bytes_are_refused_and_never_panic() {
        let bytes = setup().encode();
        assert_eq!(RangeSetup::decode(&[]), Err(BadSetup::Size));
        assert_eq!(RangeSetup::decode(&vec![VERSION; MAX_BYTES + 1]), Err(BadSetup::Size));
        let mut other = bytes.clone();
        other[0] = 2;
        assert_eq!(RangeSetup::decode(&other), Err(BadSetup::Version(2)));
        // Every cut is short, never a panic or another setup.
        for end in 1..bytes.len() {
            assert!(RangeSetup::decode(&bytes[..end]).is_err(), "cut at {end}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(RangeSetup::decode(&longer), Err(BadSetup::Trailing));
        // Every single byte changed: a setup or a refusal, never a panic.
        for at in 0..bytes.len() {
            for value in [0x00, 0x02, 0x7F, 0xFF] {
                let mut changed = bytes.clone();
                changed[at] = value;
                let _ = RangeSetup::decode(&changed);
            }
        }
        // A kit slot that names no item of the table is refused: the client would read past its table.
        let mut setup = setup();
        setup.profile.kits[0].slots[9] = Some((3, 1));
        assert_eq!(RangeSetup::decode(&setup.encode()), Err(BadSetup::Value("kit slot's item")));
        // No kit, a team of none, a face past every list: refused.
        let mut no_kit = self::setup();
        no_kit.profile.kits.clear();
        assert_eq!(RangeSetup::decode(&no_kit.encode()), Err(BadSetup::Value("kit count")));
        let mut team = self::setup();
        team.profile.team = 2;
        assert_eq!(RangeSetup::decode(&team.encode()), Err(BadSetup::Value("team")));
    }
}
