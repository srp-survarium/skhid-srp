//! Patch 227, system info: which hardware and Windows builds our players
//! run, for performance work (`srp_validate::system_report`,
//! `docs/notes/memory-report.md`): the CPU, GPU, RAM, monitors, Windows
//! build, Wine, language and time zone, hashed hardware identifiers (a
//! per-PC id) and the game install's own id, logged with the match
//! connection; the raw values are not sent. The PC is read once a run on a thread of its own, started when the
//! lobby is first shown (`vostok::system_report`); each match connection
//! tells it once, at its first world or, while the read is not done or the
//! packet pool has no room, at a frame after, as long as the connection
//! lasts. The server only logs it.
#![forbid(unsafe_code)]
use crate::vostok::log::{Piece::*, line};
use crate::vostok::packet_recovery::Connection;
use crate::vostok::system_report::{self as read, LINKS, Link, Survey};
use crate::vostok::{Context, Flow, GameCell, NoExit, Thread};
use sign_in_cipher::Sha256;
use srp_validate::report::Report;
use srp_validate::system_report::{CPU, Hash, List, MACS, Reading, SystemInfo, Text};

/// A match connection: its client and match seed.
type Key = (usize, u32);

/// Each hashed identifier's kind, in its hash: one kind's bytes never hash as another's.
#[derive(Clone, Copy)]
enum Id {
    Install = 1,
    SystemUuid = 2,
    SystemSerial = 3,
    BoardSerial = 4,
    Volume = 5,
    Adapter = 6,
    Own = 7,
    GameInstall = 8,
}

/// What every hash starts with: this report's, of no other use.
const DOMAIN: &[u8] = b"skhid system report 1\0";

fn hash(id: Id, bytes: &[u8]) -> Hash {
    let mut sha = Sha256::new();
    sha.update(DOMAIN);
    sha.update(&[id as u8]);
    sha.update(bytes);
    let digest = sha.finish();
    let mut short = [0; 8];
    short.copy_from_slice(&digest[..8]);
    Hash::new(short)
}

/// SMBIOS type 1's UUID and serial number and type 2's serial number, as
/// `RawSMBIOSData` holds them (8 bytes of header, its `Length` the table's
/// bytes, then the structures: type, length, handle, the formatted part,
/// the strings each NUL-terminated, a NUL after the last). The first of
/// each type; a placeholder is absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Firmware {
    system_uuid: Reading<Hash>,
    system_serial: Reading<Hash>,
    board_serial: Reading<Hash>,
}

fn smbios(data: &[u8]) -> Firmware {
    let mut out = Firmware { system_uuid: Reading::Absent, system_serial: Reading::Absent, board_serial: Reading::Absent };
    let (mut system, mut board) = (false, false);
    let Some(length) = data.get(4..8).map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize) else {
        return out;
    };
    let table = data.get(8..).unwrap_or_default();
    let table = table.get(..length.min(table.len())).unwrap_or_default();
    let mut at = 0;
    while let (Some(&kind), Some(&len)) = (table.get(at), table.get(at + 1)) {
        let len = usize::from(len);
        let Some(formatted) = table.get(at..at + len).filter(|_| len >= 4) else { break };
        let strings = table.get(at + len..).unwrap_or_default();
        let Some(end) = strings.windows(2).position(|pair| pair == [0, 0]) else { break };
        let text = |index: Option<&u8>| -> Option<&[u8]> {
            let index = usize::from(*index?);
            let n = index.checked_sub(1)?;
            strings.get(..end)?.split(|&byte| byte == 0).nth(n)
        };
        match kind {
            1 if !system => {
                system = true;
                out.system_serial = serial(Id::SystemSerial, text(formatted.get(7)));
                out.system_uuid = Reading::of(formatted.get(8..24).filter(|uuid| !placeholder_uuid(uuid)).map(|uuid| hash(Id::SystemUuid, uuid)));
            }
            2 if !board => {
                board = true;
                out.board_serial = serial(Id::BoardSerial, text(formatted.get(7)));
            }
            127 => break,
            _ => {}
        }
        at += len + end + 2;
    }
    out
}

/// A UUID no board has of its own: all zeros, all ones, or the one many
/// makers leave (Windows shows it as 03000200-0400-0500-0006-000700080009).
fn placeholder_uuid(uuid: &[u8]) -> bool {
    const COMMON: [u8; 16] = [0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 7, 0, 8, 0, 9];
    uuid.iter().all(|&byte| byte == 0) || uuid.iter().all(|&byte| byte == 0xFF) || uuid == COMMON
}

/// A serial number's text, its spaces around dropped: absent where there
/// is none or a maker's placeholder (one character over and over, or one of
/// the usual texts).
fn serial(id: Id, text: Option<&[u8]>) -> Reading<Hash> {
    const PLACEHOLDERS: [&[u8]; 18] = [
        b"to be filled by o.e.m.",
        b"to be filled by oem",
        b"default string",
        b"system serial number",
        b"base board serial number",
        b"chassis serial number",
        b"not specified",
        b"not applicable",
        b"not available",
        b"none",
        b"n/a",
        b"oem",
        b"o.e.m.",
        b"invalid",
        b"unknown",
        b"serial",
        b"123456789",
        b"1234567890",
    ];
    let Some(text) = text.map(|text| text.trim_ascii()) else { return Reading::Absent };
    let repeated = text.first().is_none_or(|&first| text.iter().all(|&byte| byte == first));
    if repeated || PLACEHOLDERS.iter().any(|placeholder| text.eq_ignore_ascii_case(placeholder)) {
        return Reading::Absent;
    }
    Reading::Read(hash(id, text))
}

/// MachineGuid's text, its letters lowercased.
fn install(guid: &[u16]) -> Hash {
    let mut bytes = [0u8; 256];
    let mut len = 0;
    for c in char::decode_utf16(guid.iter().copied()).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER).to_ascii_lowercase()) {
        let mut room = [0; 4];
        let encoded = c.encode_utf8(&mut room).as_bytes();
        let Some(place) = bytes.get_mut(len..len + encoded.len()) else { break };
        place.copy_from_slice(encoded);
        len += encoded.len();
    }
    hash(Id::Install, &bytes[..len])
}

/// The physical Ethernet and Wi-Fi adapters' addresses: 6 bytes, a
/// maker's (not locally administered, as a random Wi-Fi address or most
/// virtual adapters' are), not a group's; sorted, the first [`MACS`].
fn adapters(links: &[Link]) -> Reading<List<Hash, MACS>> {
    const ETHERNET: u32 = 6;
    const WIFI: u32 = 71;
    let mut found = [[0u8; 6]; LINKS];
    let mut count = 0;
    for link in links {
        let mut address = [0; 6];
        address.copy_from_slice(&link.address[..6]);
        let physical = matches!(link.kind, ETHERNET | WIFI) && link.len == 6 && address != [0; 6] && address[0] & 0x03 == 0;
        if physical && !found[..count].contains(&address) {
            found[count] = address;
            count += 1;
        }
    }
    let found = &mut found[..count];
    found.sort_unstable();
    let mut hashes = [Hash::default(); MACS];
    for (out, address) in hashes.iter_mut().zip(found.iter()) {
        *out = hash(Id::Adapter, address);
    }
    Reading::of(List::of(&hashes[..count.min(MACS)]))
}

/// Everything, read now: on the reading thread (`vostok::system_report`'s
/// worker), never the game's.
pub(crate) fn read_all() -> SystemInfo {
    let firmware = read::firmware(smbios);
    let (display, monitors) = read::displays();
    let (version, wine) = read::version();
    let (time_zone, bias) = read::time_zone();
    SystemInfo {
        install: read::install().map(|guid| install(guid.as_slice())),
        system_uuid: firmware.map_or(Reading::Unread, |f| f.system_uuid),
        system_serial: firmware.map_or(Reading::Unread, |f| f.system_serial),
        board_serial: firmware.map_or(Reading::Unread, |f| f.board_serial),
        volume: read::volume().map(|serial| hash(Id::Volume, &serial.to_le_bytes())),
        own: read::own().map(|id| hash(Id::Own, &id)),
        game_install: read::game_install().map(|id| hash(Id::GameInstall, &id)),
        adapters: read::adapters().map_or(Reading::Unread, |(links, count)| adapters(&links[..count])),
        cpu: read::cpu_brand().map_or(Reading::Unread, |brand| {
            let text = brand.iter().take_while(|&&byte| byte != 0).map(|&byte| char::from(byte));
            Reading::of(Text::<CPU>::of_chars(text))
        }),
        cpus: read::cpus(),
        ram_mib: read::ram_mib(),
        display,
        monitors,
        version,
        wine,
        ui_language: read::ui_language(),
        locale: read::locale(),
        layouts: read::layouts(),
        time_zone,
        bias,
    }
}

/// The report of a connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Nothing,
    /// Not gone yet: the read is not done, or the packet pool had no room.
    Waiting(Key),
    /// Told, or nothing to tell (the read could not run).
    Done(Key),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    WorldLoaded(Key),
    /// A frame of the game's match, `None` when it has none.
    Frame(Option<Key>),
}

/// The next state; `send` tries the report and says whether it is done. A
/// world after the connection's first (a resync's) tells nothing again; a
/// report not done is tried again each frame of its connection.
fn step(state: State, event: Event, send: impl FnOnce() -> bool) -> State {
    let tell = |key| if send() { State::Done(key) } else { State::Waiting(key) };
    match (state, event) {
        (State::Waiting(seen) | State::Done(seen), Event::WorldLoaded(key)) if seen == key => state,
        (_, Event::WorldLoaded(key)) => tell(key),
        (State::Waiting(seen), Event::Frame(Some(key))) if seen == key => tell(key),
        (State::Waiting(_), Event::Frame(_)) => State::Nothing,
        (_, Event::Frame(_)) => state,
    }
}

static STATE: GameCell<State> = GameCell::new(State::Nothing);

fn apply(thread: &Thread, connection: Option<&Connection<'_>>, event: Event) {
    let send = || {
        let Some(connection) = connection else { return false };
        match read::survey(thread) {
            Survey::Pending => false,
            Survey::Unavailable => true,
            Survey::Ready { info, took_ms } => {
                let told = connection.tell(&Report::System(info));
                if told {
                    line(&[
                        Text("system info: read in "),
                        Dec(took_ms),
                        Text(" ms on its own thread, told the server, match "),
                        Hex(connection.match_id()),
                    ]);
                }
                told
            }
        }
    };
    STATE.set(thread, step(STATE.get(thread), event, send));
}

/// The lobby shown (at the start, and back from each match): the read starts, the first time.
pub fn on_lobby(ctx: &mut Context<'_>) -> Flow<NoExit> {
    read::start(ctx.thread());
    Flow::Continue
}

pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(connection) = Connection::at_loaded(ctx) {
        apply(ctx.thread(), Some(&connection), Event::WorldLoaded(connection.key()));
    }
    Flow::Continue
}

pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if matches!(STATE.get(ctx.thread()), State::Waiting(_)) {
        let connection = Connection::at_game_tick(ctx);
        let key = connection.as_ref().map(Connection::key);
        apply(ctx.thread(), connection.as_ref(), Event::Frame(key));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_tells_once_and_retries_while_it_lasts() {
        let (a, b) = ((0x1000, 7), (0x1000, 8));
        let mut sends = 0;
        let mut state = State::Nothing;
        for (event, room) in [
            (Event::WorldLoaded(a), false), // no room
            (Event::Frame(Some(a)), false),
            (Event::Frame(Some(a)), true), // goes
            (Event::Frame(Some(a)), true),
            (Event::WorldLoaded(a), true), // a resync's world
            (Event::WorldLoaded(b), false), // the next match
            (Event::Frame(None), true),     // its connection gone
            (Event::Frame(Some(b)), true),
        ] {
            state = step(state, event, || {
                sends += 1;
                room
            });
        }
        assert_eq!(sends, 4);
        assert_eq!(state, State::Nothing);
        assert_eq!(step(State::Nothing, Event::WorldLoaded(a), || true), State::Done(a));
    }

    /// A structure: its type, the formatted part after the 4-byte head, the strings.
    fn structure(kind: u8, formatted: &[u8], strings: &[&str]) -> std::vec::Vec<u8> {
        let mut out = std::vec![kind, 4 + formatted.len() as u8, 0, 0];
        out.extend(formatted);
        for text in strings {
            out.extend(text.as_bytes());
            out.push(0);
        }
        if strings.is_empty() {
            out.push(0);
        }
        out.push(0);
        out
    }

    fn table(structures: &[std::vec::Vec<u8>]) -> std::vec::Vec<u8> {
        let body: std::vec::Vec<u8> = structures.concat();
        let mut data = std::vec![0, 3, 4, 0];
        data.extend((body.len() as u32).to_le_bytes());
        data.extend(body);
        data
    }

    #[test]
    fn smbios_gives_the_system_and_board_ids() {
        let uuid: std::vec::Vec<u8> = (1..=16).collect();
        let mut system = std::vec![1, 2, 3, 4]; // manufacturer, product, version, serial (string 4)
        system.extend(&uuid);
        system.push(6); // wake-up type
        let data = table(&[
            structure(0, &[1, 2, 0, 3], &["BIOS maker", "1.0", "01/01/2020"]),
            structure(1, &system, &["Maker", "Model", "1.0", "  SN-1234  "]),
            structure(2, &[1, 2, 3, 4], &["Maker", "Board", "1.0", "BOARD-77"]),
            structure(2, &[1, 2, 3, 4], &["Maker", "Board", "1.0", "SECOND"]),
            structure(127, &[], &[]),
        ]);
        let found = smbios(&data);
        assert_eq!(found.system_uuid, Reading::Read(hash(Id::SystemUuid, &uuid)));
        assert_eq!(found.system_serial, Reading::Read(hash(Id::SystemSerial, b"SN-1234")));
        assert_eq!(found.board_serial, Reading::Read(hash(Id::BoardSerial, b"BOARD-77")));
        assert_ne!(hash(Id::SystemSerial, b"X"), hash(Id::BoardSerial, b"X"));
    }

    #[test]
    fn placeholders_and_cut_tables_are_absent() {
        let mut system = std::vec![0, 0, 0, 1];
        system.extend([0u8; 16]);
        let data = table(&[
            structure(1, &system, &["To Be Filled By O.E.M."]),
            structure(2, &[0, 0, 0, 1], &["0000000000"]),
        ]);
        let absent = Firmware { system_uuid: Reading::Absent, system_serial: Reading::Absent, board_serial: Reading::Absent };
        assert_eq!(smbios(&data), absent);
        // no strings at all, a string index past them, a cut table
        let data = table(&[structure(2, &[0, 0, 0, 0], &[]), structure(1, &[0, 0, 0, 9], &["x"])]);
        assert_eq!(smbios(&data), absent);
        for cut in 0..data.len() {
            smbios(&data[..cut]);
        }
        assert!(placeholder_uuid(&[0xff; 16]));
        assert!(placeholder_uuid(&[0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 7, 0, 8, 0, 9]));
        assert_eq!(serial(Id::BoardSerial, Some(b" Default string ")), Reading::Absent);
        assert_eq!(serial(Id::BoardSerial, Some(b"   ")), Reading::Absent);
        assert_eq!(serial(Id::BoardSerial, None), Reading::Absent);
    }

    #[test]
    fn only_makers_physical_addresses_count_sorted() {
        let link = |kind, address: [u8; 6]| {
            let mut padded = [0; 8];
            padded[..6].copy_from_slice(&address);
            Link { kind, address: padded, len: 6 }
        };
        let wifi = [0x10, 1, 2, 3, 4, 5];
        let ethernet = [0x04, 1, 2, 3, 4, 5];
        let links = [
            link(71, wifi),
            link(6, ethernet),
            link(6, ethernet),               // listed twice
            link(6, [0x02, 1, 2, 3, 4, 5]), // locally administered
            link(24, [0x08, 1, 2, 3, 4, 5]), // loopback
            link(6, [0; 6]),
            Link { kind: 6, address: [0x08, 1, 2, 3, 4, 5, 6, 7], len: 8 },
        ];
        let Reading::Read(list) = adapters(&links) else { panic!() };
        assert_eq!(list.as_slice(), [hash(Id::Adapter, &ethernet), hash(Id::Adapter, &wifi)]);
        let many: std::vec::Vec<Link> = (0..6).rev().map(|n| link(6, [0, 0, 0, 0, 0, n + 1])).collect();
        let Reading::Read(list) = adapters(&many) else { panic!() };
        assert_eq!(list.as_slice().len(), MACS);
        assert_eq!(list.as_slice()[0], hash(Id::Adapter, &[0, 0, 0, 0, 0, 1]));
        assert_eq!(adapters(&links[3..6]), Reading::Absent);
    }

    #[test]
    fn the_install_id_ignores_case() {
        let wide = |text: &str| text.encode_utf16().collect::<std::vec::Vec<u16>>();
        assert_eq!(install(&wide("ABCDEF01-2345")), install(&wide("abcdef01-2345")));
        assert_eq!(install(&wide("abcdef01-2345")), hash(Id::Install, b"abcdef01-2345"));
    }
}
