//! Client-report kind 5, system info: which hardware and Windows builds our
//! players run, for performance work (client patch 227,
//! `docs/notes/memory-report.md`). Once a match connection, when its first
//! world is in: the CPU, GPU, RAM, monitors, Windows build, Wine, language
//! and time zone, hashed hardware identifiers (a per-PC id) and the game
//! install's own id, logged with the match connection; the raw values are
//! not sent.
//!
//! One fixed layout, every value a [`Reading`]: a tag byte (0 read, 1
//! absent, 2 not readable), then the value's bytes, zeros where it was not
//! read. A text is UTF-8 in a fixed field, zero-padded; a list is its count
//! (1 to its most), then its items, the unused ones zeros.

use core::fmt;

/// The body's bytes: every value at its most.
pub(crate) const SIZE: usize = 7 * <Reading<Hash>>::SIZE
    + <Reading<List<Hash, MACS>>>::SIZE
    + <Reading<Text<CPU>>>::SIZE
    + <Reading<u16>>::SIZE
    + <Reading<u32>>::SIZE
    + <Reading<Text<DISPLAY>>>::SIZE
    + <Reading<Monitors>>::SIZE
    + <Reading<Version>>::SIZE
    + <Reading<bool>>::SIZE
    + <Reading<u16>>::SIZE
    + <Reading<Text<LOCALE>>>::SIZE
    + <Reading<List<u32, LAYOUTS>>>::SIZE
    + <Reading<Text<ZONE>>>::SIZE
    + <Reading<i32>>::SIZE;

/// Network adapters told at most.
pub const MACS: usize = 4;
/// Keyboard layouts told at most.
pub const LAYOUTS: usize = 8;
/// Monitors whose size is told at most.
pub const MONITORS: usize = 4;
/// The CPU's brand string: cpuid's 48 bytes.
pub const CPU: usize = 48;
pub const DISPLAY: usize = 64;
pub const LOCALE: usize = 24;
pub const ZONE: usize = 64;

/// One value the game read of its computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading<T> {
    Read(T),
    /// Not there, or a placeholder a maker leaves (an all-zero UUID, "To be
    /// filled by O.E.M.").
    Absent,
    /// The call that reads it failed.
    Unread,
}

impl<T> Reading<T> {
    /// `Read` of a value there, `Absent` of none.
    pub fn of(value: Option<T>) -> Self {
        value.map_or(Self::Absent, Self::Read)
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Reading<U> {
        match self {
            Self::Read(value) => Reading::Read(f(value)),
            Self::Absent => Reading::Absent,
            Self::Unread => Reading::Unread,
        }
    }
}

/// A value of the layout: its fixed bytes.
trait Field: Sized {
    const SIZE: usize;
    fn put(&self, out: &mut [u8]) -> Option<()>;
    fn parse(bytes: &[u8]) -> Option<Self>;
}

/// The bytes ahead, written a field at a time.
struct Writer<'a>(&'a mut [u8]);

impl Writer<'_> {
    fn put<T: Field>(&mut self, value: &T) -> Option<()> {
        let (head, rest) = core::mem::take(&mut self.0).split_at_mut_checked(T::SIZE)?;
        self.0 = rest;
        value.put(head)
    }
}

/// The bytes ahead, read a field at a time.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn parse<T: Field>(&mut self) -> Option<T> {
        let (head, rest) = self.0.split_at_checked(T::SIZE)?;
        self.0 = rest;
        T::parse(head)
    }
}

fn zeros(bytes: &[u8]) -> bool {
    bytes.iter().all(|&byte| byte == 0)
}

impl<T: Field> Field for Reading<T> {
    const SIZE: usize = 1 + T::SIZE;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        let (tag, value) = out.split_first_mut()?;
        match self {
            Self::Read(read) => {
                *tag = 0;
                read.put(value)?;
            }
            Self::Absent => *tag = 1,
            Self::Unread => *tag = 2,
        }
        Some(())
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        let (&tag, value) = bytes.split_first()?;
        match tag {
            0 => T::parse(value).map(Self::Read),
            1 if zeros(value) => Some(Self::Absent),
            2 if zeros(value) => Some(Self::Unread),
            _ => None,
        }
    }
}

macro_rules! words {
    ($($ty:ty),*) => {$(
        impl Field for $ty {
            const SIZE: usize = core::mem::size_of::<$ty>();
            fn put(&self, out: &mut [u8]) -> Option<()> {
                out.get_mut(..Self::SIZE)?.copy_from_slice(&self.to_le_bytes());
                Some(())
            }
            fn parse(bytes: &[u8]) -> Option<Self> {
                Some(<$ty>::from_le_bytes(bytes.try_into().ok()?))
            }
        }
    )*};
}
words!(u16, u32, i32);

impl Field for bool {
    const SIZE: usize = 1;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        *out.first_mut()? = u8::from(*self);
        Some(())
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        }
    }
}

/// A hashed hardware identifier as told: the first 8 bytes of a SHA-256
/// (the game's `system_report`: a prefix of its own, the identifier's kind, its bytes).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Hash([u8; 8]);

impl Hash {
    pub fn new(bytes: [u8; 8]) -> Self {
        Self(bytes)
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Field for Hash {
    const SIZE: usize = 8;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        out.get_mut(..8)?.copy_from_slice(&self.0);
        Some(())
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        Some(Self(bytes.try_into().ok()?))
    }
}

/// A plain text: 1 to `N` bytes of UTF-8, no control characters, no
/// leading or trailing space.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Text<const N: usize> {
    bytes: [u8; N],
    len: u8,
}

impl<const N: usize> Text<N> {
    /// `chars` with a control character as `?`, the spaces around it
    /// dropped, cut at a character where `N` bytes are full. `None`: nothing
    /// is left.
    pub fn of_chars(chars: impl Iterator<Item = char>) -> Option<Self> {
        let mut text = Self { bytes: [0; N], len: 0 };
        let mut used = 0usize;
        for c in chars.skip_while(|c| c.is_whitespace()) {
            let c = if c.is_control() { '?' } else { c };
            let mut room = [0; 4];
            let encoded = c.encode_utf8(&mut room).as_bytes();
            let Some(place) = text.bytes.get_mut(used..used.checked_add(encoded.len())?) else { break };
            place.copy_from_slice(encoded);
            used = used.checked_add(encoded.len())?;
        }
        let trimmed = core::str::from_utf8(text.bytes.get(..used)?).ok()?.trim_end().len();
        text.bytes.get_mut(trimmed..)?.fill(0);
        text.len = u8::try_from(trimmed).ok().filter(|&len| len > 0)?;
        Some(text)
    }

    /// From UTF-16 (up to its first NUL), an unpaired surrogate U+FFFD.
    pub fn of_utf16(units: &[u16]) -> Option<Self> {
        let end = units.iter().position(|&unit| unit == 0).unwrap_or(units.len());
        Self::of_chars(char::decode_utf16(units.get(..end)?.iter().copied()).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)))
    }

    pub fn as_str(&self) -> &str {
        self.bytes.get(..usize::from(self.len)).and_then(|bytes| core::str::from_utf8(bytes).ok()).unwrap_or_default()
    }
}

impl<const N: usize> fmt::Debug for Text<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl<const N: usize> Field for Text<N> {
    const SIZE: usize = N;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        out.get_mut(..N)?.copy_from_slice(&self.bytes);
        Some(())
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        let bytes: [u8; N] = bytes.try_into().ok()?;
        let len = bytes.iter().position(|&byte| byte == 0).unwrap_or(N);
        let (text, rest) = bytes.split_at_checked(len)?;
        let text = core::str::from_utf8(text).ok()?;
        let fine = !text.is_empty() && text.trim() == text && !text.chars().any(char::is_control) && zeros(rest);
        fine.then_some(Self { bytes, len: u8::try_from(len).ok()? })
    }
}

/// 1 to `N` items.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct List<T, const N: usize> {
    items: [T; N],
    len: u8,
}

impl<T: Copy + Default, const N: usize> List<T, N> {
    /// The first `N` of `items`; `None`: there are none.
    pub fn of(items: &[T]) -> Option<Self> {
        let mut list = Self { items: [T::default(); N], len: 0 };
        let len = items.len().min(N);
        list.items.get_mut(..len)?.copy_from_slice(items.get(..len)?);
        list.len = u8::try_from(len).ok().filter(|&len| len > 0)?;
        Some(list)
    }
}

impl<T, const N: usize> List<T, N> {
    pub fn as_slice(&self) -> &[T] {
        self.items.get(..usize::from(self.len)).unwrap_or_default()
    }
}

impl<T: fmt::Debug, const N: usize> fmt::Debug for List<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<T: Field + Copy + Default, const N: usize> Field for List<T, N> {
    const SIZE: usize = 1 + N * T::SIZE;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        let (count, rest) = out.split_first_mut()?;
        *count = self.len;
        let mut items = Writer(rest);
        self.as_slice().iter().try_for_each(|item| items.put(item))
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        let (&count, rest) = bytes.split_first()?;
        let len = usize::from(count);
        if len == 0 || len > N {
            return None;
        }
        let mut list = Self { items: [T::default(); N], len: count };
        let mut items = Reader(rest);
        for item in list.items.get_mut(..len)? {
            *item = items.parse()?;
        }
        zeros(items.0).then_some(list)
    }
}

/// A monitor's size in pixels (its current mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Size {
    pub width: u16,
    pub height: u16,
}

impl Field for Size {
    const SIZE: usize = 4;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        let mut out = Writer(out);
        out.put(&self.width)?;
        out.put(&self.height)
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut cursor = Reader(bytes);
        Some(Self { width: cursor.parse()?, height: cursor.parse()? })
    }
}

/// The monitors of the desktop: how many, and the first [`MONITORS`]' sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Monitors {
    count: u8,
    sizes: List<Size, MONITORS>,
}

impl Monitors {
    /// `count` monitors, the first of them `sizes`; `None`: none, or more
    /// sizes than monitors, or fewer than there is room for.
    pub fn new(count: u8, sizes: &[Size]) -> Option<Self> {
        let sizes = List::of(sizes)?;
        (usize::from(count).min(MONITORS) == sizes.as_slice().len()).then_some(Self { count, sizes })
    }

    pub fn count(&self) -> u8 {
        self.count
    }

    pub fn sizes(&self) -> &[Size] {
        self.sizes.as_slice()
    }
}

impl Field for Monitors {
    const SIZE: usize = 1 + <List<Size, MONITORS>>::SIZE;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        let mut out = Writer(out);
        out.put(&self.count)?;
        out.put(&self.sizes)
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        let (&count, sizes) = bytes.split_first()?;
        let sizes = <List<Size, MONITORS>>::parse(sizes)?;
        Self::new(count, sizes.as_slice())
    }
}

impl Field for u8 {
    const SIZE: usize = 1;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        *out.first_mut()? = *self;
        Some(())
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [byte] => Some(*byte),
            _ => None,
        }
    }
}

/// Windows' version (RtlGetVersion's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub build: u32,
}

impl Field for Version {
    const SIZE: usize = 12;
    fn put(&self, out: &mut [u8]) -> Option<()> {
        let mut out = Writer(out);
        out.put(&self.major)?;
        out.put(&self.minor)?;
        out.put(&self.build)
    }
    fn parse(bytes: &[u8]) -> Option<Self> {
        let mut cursor = Reader(bytes);
        Some(Self { major: cursor.parse()?, minor: cursor.parse()?, build: cursor.parse()? })
    }
}

/// What the game read of its PC. The hardware's hashes together are its
/// per-PC id; `game_install` is the game folder's, whichever PC it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemInfo {
    /// The Windows install: HKLM's `Cryptography\MachineGuid`.
    pub install: Reading<Hash>,
    /// SMBIOS type 1's UUID.
    pub system_uuid: Reading<Hash>,
    /// SMBIOS type 1's serial number.
    pub system_serial: Reading<Hash>,
    /// SMBIOS type 2's (the motherboard's) serial number.
    pub board_serial: Reading<Hash>,
    /// The system drive's volume serial.
    pub volume: Reading<Hash>,
    /// The game's own id, kept under HKCU.
    pub own: Reading<Hash>,
    /// The game install's own id, kept in a file beside the exe.
    pub game_install: Reading<Hash>,
    /// The physical Ethernet and Wi-Fi adapters' addresses, sorted.
    pub adapters: Reading<List<Hash, MACS>>,
    pub cpu: Reading<Text<CPU>>,
    /// Logical processors.
    pub cpus: Reading<u16>,
    /// Physical memory, MiB.
    pub ram_mib: Reading<u32>,
    /// The primary display adapter's name.
    pub display: Reading<Text<DISPLAY>>,
    pub monitors: Reading<Monitors>,
    pub version: Reading<Version>,
    /// Whether it runs under Wine (ntdll has `wine_get_version`).
    pub wine: Reading<bool>,
    /// The user's UI language (a LANGID).
    pub ui_language: Reading<u16>,
    /// The user's locale name (`ru-RU`).
    pub locale: Reading<Text<LOCALE>>,
    /// The installed keyboard layouts (HKLs), sorted.
    pub layouts: Reading<List<u32, LAYOUTS>>,
    /// The time zone's key name (`Russian Standard Time`).
    pub time_zone: Reading<Text<ZONE>>,
    /// Its bias, minutes (UTC = local + bias).
    pub bias: Reading<i32>,
}

impl SystemInfo {
    /// Every value `Unread`.
    pub const UNREAD: SystemInfo = SystemInfo {
        install: Reading::Unread,
        system_uuid: Reading::Unread,
        system_serial: Reading::Unread,
        board_serial: Reading::Unread,
        volume: Reading::Unread,
        own: Reading::Unread,
        game_install: Reading::Unread,
        adapters: Reading::Unread,
        cpu: Reading::Unread,
        cpus: Reading::Unread,
        ram_mib: Reading::Unread,
        display: Reading::Unread,
        monitors: Reading::Unread,
        version: Reading::Unread,
        wine: Reading::Unread,
        ui_language: Reading::Unread,
        locale: Reading::Unread,
        layouts: Reading::Unread,
        time_zone: Reading::Unread,
        bias: Reading::Unread,
    };

    pub(crate) fn write(&self, body: &mut [u8]) -> Option<usize> {
        let mut out = Writer(body.get_mut(..SIZE)?);
        out.put(&self.install)?;
        out.put(&self.system_uuid)?;
        out.put(&self.system_serial)?;
        out.put(&self.board_serial)?;
        out.put(&self.volume)?;
        out.put(&self.own)?;
        out.put(&self.game_install)?;
        out.put(&self.adapters)?;
        out.put(&self.cpu)?;
        out.put(&self.cpus)?;
        out.put(&self.ram_mib)?;
        out.put(&self.display)?;
        out.put(&self.monitors)?;
        out.put(&self.version)?;
        out.put(&self.wine)?;
        out.put(&self.ui_language)?;
        out.put(&self.locale)?;
        out.put(&self.layouts)?;
        out.put(&self.time_zone)?;
        out.put(&self.bias)?;
        out.0.is_empty().then_some(SIZE)
    }

    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let mut at = Reader(body);
        let info = Self {
            install: at.parse()?,
            system_uuid: at.parse()?,
            system_serial: at.parse()?,
            board_serial: at.parse()?,
            volume: at.parse()?,
            own: at.parse()?,
            game_install: at.parse()?,
            adapters: at.parse()?,
            cpu: at.parse()?,
            cpus: at.parse()?,
            ram_mib: at.parse()?,
            display: at.parse()?,
            monitors: at.parse()?,
            version: at.parse()?,
            wine: at.parse()?,
            ui_language: at.parse()?,
            locale: at.parse()?,
            layouts: at.parse()?,
            time_zone: at.parse()?,
            bias: at.parse()?,
        };
        at.0.is_empty().then_some(info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Body, Carrier, Report, carrier_len};

    fn info() -> SystemInfo {
        fn text<const N: usize>(s: &str) -> Text<N> {
            Text::of_chars(s.chars()).unwrap()
        }
        SystemInfo {
            install: Reading::Read(Hash::new([1, 2, 3, 4, 5, 6, 7, 8])),
            system_uuid: Reading::Absent,
            system_serial: Reading::Unread,
            board_serial: Reading::Read(Hash::new([0xff; 8])),
            volume: Reading::Read(Hash::new([0; 8])),
            own: Reading::Read(Hash::new([9; 8])),
            game_install: Reading::Read(Hash::new([7; 8])),
            adapters: Reading::of(List::of(&[Hash::new([3; 8]), Hash::new([4; 8])])),
            cpu: Reading::Read(text("AMD Ryzen 7 5800X 8-Core Processor")),
            cpus: Reading::Read(16),
            ram_mib: Reading::Read(32_691),
            display: Reading::Read(text("NVIDIA GeForce RTX 3070")),
            monitors: Reading::of(Monitors::new(5, &[Size { width: 2560, height: 1440 }; 4])),
            version: Reading::Read(Version { major: 10, minor: 0, build: 19045 }),
            wine: Reading::Read(false),
            ui_language: Reading::Read(0x419),
            locale: Reading::Read(text("ru-RU")),
            layouts: Reading::of(List::of(&[0x0409_0409, 0x0419_0419])),
            time_zone: Reading::Read(text("Russian Standard Time")),
            bias: Reading::Read(-180),
        }
    }

    #[test]
    fn one_part_round_trips_at_a_fixed_length() {
        for info in [info(), SystemInfo::UNREAD] {
            let report = Report::System(info);
            assert_eq!(report.parts(), 1);
            let (mut bytes, len) = report.part(7, 0).unwrap();
            let carrier = Carrier::parse(&bytes[..len]).unwrap();
            assert_eq!(carrier.body, Body::System(info));
            assert_eq!(carrier.key(), (5, 0, 0));
            let mut joined = bytes[..len].to_vec();
            joined.push(0xe1);
            assert_eq!(carrier_len(&joined), Some(len));
            assert!((0..len).all(|cut| Carrier::parse(&bytes[..cut]).is_none()));
            assert!(Carrier::parse(&bytes[..len + 1]).is_none());
            assert!(report.part(7, 1).is_none());
            bytes[14] = 2;
            assert!(Carrier::parse(&bytes[..len]).is_none());
        }
    }

    #[test]
    fn only_canonical_bytes_parse() {
        let report = Report::System(info());
        let (bytes, len) = report.part(7, 0).unwrap();
        let body = 15;
        let reparsed = |at: usize, value: u8| {
            let mut bad = bytes[..len].to_vec();
            bad[at] = value;
            Carrier::parse(&bad)
        };
        // the system UUID is absent: its tag, then 8 zeros
        let uuid = body + 9;
        assert!(reparsed(uuid, 3).is_none(), "a tag of no reading");
        assert!(reparsed(uuid + 1, 1).is_none(), "an absent value's bytes");
        // the adapters' count, and a list item past it
        let adapters = body + 7 * 9 + 1;
        assert!(reparsed(adapters, 0).is_none());
        assert!(reparsed(adapters, MACS as u8 + 1).is_none());
        assert!(reparsed(adapters + 1 + 2 * 8, 1).is_none());
        // the CPU's text: a control character, a byte after its end, no UTF-8
        let cpu = adapters + 1 + MACS * 8 + 1;
        assert!(reparsed(cpu + 2, b'\n').is_none());
        assert!(reparsed(cpu + CPU - 1, b'x').is_none());
        assert!(reparsed(cpu, 0xff).is_none());
        assert!(reparsed(cpu, b' ').is_none(), "a leading space");
        assert!(reparsed(cpu, b'Z').is_some());
    }

    #[test]
    fn texts_are_trimmed_cut_and_never_empty() {
        let wide = |s: &str| s.encode_utf16().collect::<std::vec::Vec<u16>>();
        assert_eq!(Text::<8>::of_utf16(&wide("  ru-RU \0junk")).unwrap().as_str(), "ru-RU");
        assert_eq!(Text::<8>::of_utf16(&wide("a\tb")).unwrap().as_str(), "a?b");
        assert_eq!(Text::<5>::of_utf16(&wide("abcdяz")).unwrap().as_str(), "abcd");
        assert_eq!(Text::<6>::of_utf16(&wide("abcdяz")).unwrap().as_str(), "abcdя");
        assert_eq!(Text::<8>::of_utf16(&[0xd800, 0x41]).unwrap().as_str(), "\u{fffd}A");
        assert_eq!(Text::<8>::of_utf16(&wide("   ")), None);
        assert_eq!(Text::<8>::of_utf16(&[]), None);
        assert_eq!(Text::<4>::of_chars("ab  cd".chars()).unwrap().as_str(), "ab");
    }

    #[test]
    fn monitors_tell_their_count_and_the_first_sizes() {
        let size = Size { width: 1920, height: 1080 };
        assert_eq!(Monitors::new(2, &[size, size]).map(|m| (m.count(), m.sizes().len())), Some((2, 2)));
        assert_eq!(Monitors::new(6, &[size; 6]).map(|m| (m.count(), m.sizes().len())), Some((6, 4)));
        assert_eq!(Monitors::new(3, &[size; 2]), None);
        assert_eq!(Monitors::new(1, &[size; 2]), None);
        assert_eq!(Monitors::new(0, &[]), None);
    }
}
