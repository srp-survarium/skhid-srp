//! The lab's file (`weapon-lab.txt`, `weapon-lab.current.txt`): a weapon's
//! section, then `name = value` lines; `#` starts a comment.
//!
//! ```text
//! [wpn_ak74m]
//! damage = 0.42
//! rpm = 650
//! ```
//!
//! Only the saver's game reads text; the table it makes travels as bits.
//! Numbers are plain decimals (a sign, digits, a point, digits), read and
//! written here without `core::fmt` or `str::parse` (neither is linked in the
//! game's arena). [`number`] writes the shortest decimal that [`read_number`]
//! reads back to the same bits, for every finite f32: a template written from
//! the game data reads back as no override at all.

use crate::{Domain, Entry, InsertError, Low, Stat, Table, WeaponId};

/// What the file is read against: the game's own weapons and their values.
pub trait GameData {
    /// The weapon of a config name (`wpn_ak74m`).
    fn weapon(&self, name: &[u8]) -> Option<WeaponId>;
    /// The value the game data gives the weapon (before its gun's own
    /// modifications); `None`: this item or set has no such value.
    fn base(&self, weapon: WeaponId, stat: Stat) -> Option<f32>;
    fn profile(&self, _weapon: WeaponId) -> Option<crate::pattern::Profile> { None }
}

/// Why a file is not taken: its line (from 1) and the reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub line: u32,
    pub reason: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Neither a `[weapon]` section nor a `name = value` line.
    NotALine,
    /// A value before any section.
    NoWeapon,
    UnknownWeapon,
    UnknownName,
    NotANumber,
    /// The number is not of the value's domain ([`Stat::domain`]).
    OutOfRange(Stat),
    /// The weapon has no such value in the game data.
    NotOfWeapon,
    /// The weapon's value is set twice in the file.
    Twice,
    /// More overrides than a table holds ([`crate::MAX_ENTRIES`]).
    TooMany,
}

impl Reason {
    /// What the console and the patch log say.
    pub fn describe(self, out: &mut impl Sink) {
        let reason = match self {
            Reason::NotALine => "not a [weapon] or a name = value line",
            Reason::NoWeapon => "a value before any [weapon]",
            Reason::UnknownWeapon => "unknown weapon, armour piece or set",
            Reason::UnknownName => "unknown name",
            Reason::NotANumber => "not a number",
            Reason::OutOfRange(stat) => return write_range(out, stat),
            Reason::NotOfWeapon => "this item or set has no such value",
            Reason::Twice => "the value is set twice",
            Reason::TooMany => "more changed values than the lab holds (768)",
        };
        out.put(reason.as_bytes());
    }
}

/// Show the same bounds enforced by Entry, including exclusive endpoints.
pub fn write_range(out: &mut impl Sink, stat: Stat) {
    match stat.domain() {
        Domain::Whole { min, max } => {
            out.put(stat.name().as_bytes());
            out.put(b" must be a whole number from ");
            out.put(number(f32::from(min)).as_bytes());
            out.put(b" to ");
            out.put(number(f32::from(max)).as_bytes());
        }
        Domain::Real { low, max } => {
            let (min, sign) = match low {
                Low::Above(min) => (min, " < "),
                Low::From(min) => (min, " <= "),
            };
            out.put(number(min).as_bytes());
            out.put(sign.as_bytes());
            out.put(stat.name().as_bytes());
            out.put(b" <= ");
            out.put(number(max).as_bytes());
            if stat.modifier().and_then(crate::gear::Modifier::packed).is_some() {
                out.put(b" in steps of 0.005");
            }
        }
    }
}

/// Guns use their config stem. Armour keeps its slot directory too because
/// several pieces of a suit can have identical file names.
pub fn section(path: &[u8]) -> Option<&[u8]> {
    let path = path.strip_suffix(b".options").unwrap_or(path);
    let stem = path.rsplit(|c| matches!(c, b'/' | b'\\')).next()?;
    if stem.starts_with(b"wpn_") {
        return Some(stem);
    }
    let rest = path.strip_prefix(b"gameplay/items/armour/")
        .or_else(|| path.strip_prefix(br"gameplay\items\armour\"))?;
    (!rest.is_empty()).then_some(rest)
}

/// The table a file makes: each value that differs from the game data's
/// bits. The whole file, or an error and nothing.
pub fn parse(text: &[u8], data: &impl GameData) -> Result<Table, ParseError> {
    let mut table = Table::EMPTY;
    // A set with no editable bonuses still has a heading in the file.
    // Only sets carrying numeric lines need a matching server option.
    enum Section {
        Before,
        EmptySet,
        Item(WeaponId, Option<crate::pattern::Profile>),
    }
    let mut section = Section::Before;
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
    for (index, line) in text.split(|&c| c == b'\n').enumerate() {
        let at = |reason| ParseError { line: u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1), reason };
        let line = line.split(|&c| c == b'#').next().unwrap_or_default().trim_ascii();
        if line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix(b"[") {
            let name = name.strip_suffix(b"]").ok_or(at(Reason::NotALine))?.trim_ascii();
            section = match data.weapon(name) {
                Some(id) => Section::Item(id, data.profile(id)),
                None if name.starts_with(b"set.") && name.len() > 4 => Section::EmptySet,
                None => return Err(at(Reason::UnknownWeapon)),
            };
            continue;
        }
        let at_sign = line.iter().position(|&c| c == b'=').ok_or(at(Reason::NotALine))?;
        let (name, value) = line.split_at_checked(at_sign).ok_or(at(Reason::NotALine))?;
        let value = value.get(1..).unwrap_or_default().trim_ascii();
        let (weapon, profile) = match section {
            Section::Before => return Err(at(Reason::NoWeapon)),
            Section::EmptySet => return Err(at(Reason::NotOfWeapon)),
            Section::Item(id, profile) => (id,profile),
        };
        let name = name.trim_ascii();
        let (name,index)=if let Some(key)=name.strip_suffix(b"]") {
            let at_index=key.iter().position(|&b|b==b'[').ok_or(at(Reason::UnknownName))?;
            let (field,tail)=key.split_at_checked(at_index).ok_or(at(Reason::UnknownName))?;
            let index=tail.get(1..).and_then(|b|b.iter().try_fold(0u8, |n,b| {
                n.checked_mul(10)?.checked_add(b.checked_sub(b'0').filter(|v|*v<=9)?)
            })).filter(|n|*n!=0).ok_or(at(Reason::NotOfWeapon))?;
            (field,index)
        } else {(name,0)};
        let one;
        let stats:&[Stat]=match name {
            b"v2_hip" => &crate::tuning::SHOTS[0],
            b"v2_aim" => &crate::tuning::SHOTS[1],
            b"v2_hip_zoom" => &crate::tuning::ZOOM[0],
            b"v2_aim_zoom" => &crate::tuning::ZOOM[1],
            _=>{one=Stat::named(name).ok_or(at(Reason::UnknownName))?;core::slice::from_ref(&one)}
        };
        let mut fields=value.split(|&b|b==b',');
        for &stat in stats {
            if (index==0)!=(stat.index_limit()==0) || index>stat.index_limit() {return Err(at(Reason::NotOfWeapon))}
            let field = fields.next().ok_or(at(Reason::NotANumber))?.trim_ascii();
            let base = if stat.profile_value() {
                profile.and_then(|p| stat.profile_base(p, index))
            } else {
                data.base(weapon, stat)
            };
            // Only guns have growth. A missing limit on one means no stop,
            // while a missing stat on armour or a set is still an error.
            if base.is_none() && stat.growth_for_limit().and_then(|s| data.base(weapon, s)).is_none() {
                return Err(at(Reason::NotOfWeapon));
            }
            let entry = if field.is_empty() && stat.growth_for_limit().is_some() {
                if base.is_none() { continue }
                Entry::unbounded(weapon, stat).ok_or(at(Reason::NotOfWeapon))?
            } else {
                let value = read_number(field).ok_or(at(Reason::NotANumber))?;
                if Some(value.to_bits()) == base.map(f32::to_bits) { continue }
                Entry::indexed(weapon, stat, index, value).ok_or(at(Reason::OutOfRange(stat)))?
            };
            table.insert(entry).map_err(|error|at(match error {
                InsertError::Full=>Reason::TooMany,
                InsertError::Twice=>Reason::Twice,
            }))?;
        }
        if fields.next().is_some(){return Err(at(Reason::NotANumber))}
    }
    Ok(table)
}

/// Where the file's bytes go.
pub trait Sink {
    fn put(&mut self, bytes: &[u8]);
}

/// `[name]` and its line end.
pub fn write_weapon(sink: &mut impl Sink, name: &[u8]) {
    sink.put(b"[");
    sink.put(name);
    sink.put(b"]\r\n");
}

/// `name = value` and its line end.
pub fn write_value(sink: &mut impl Sink, stat: Stat, value: f32) {
    sink.put(stat.name().as_bytes());
    sink.put(b" = ");
    sink.put(number(value).as_bytes());
    sink.put(b"\r\n");
}

/// The simulator leaves an unbounded growth limit empty.
pub fn write_blank_limit(sink: &mut impl Sink, stat: Stat) {
    sink.put(stat.name().as_bytes());
    sink.put(b" =\r\n");
}

/// Write a sparse row without filling in any of its neighbouring values.
pub fn write_entry(sink: &mut impl Sink, entry:Entry) {
    let Some(value) = entry.value() else {
        return write_blank_limit(sink, entry.stat());
    };
    if entry.index() == 0 { return write_value(sink, entry.stat(), value) }
    sink.put(entry.stat().name().as_bytes());
    sink.put(b"[");
    sink.put(number(f32::from(entry.index())).as_bytes());
    sink.put(b"] = ");
    sink.put(number(value).as_bytes());
    sink.put(b"\r\n");
}

/// A decimal as text: at most a sign, `0.`, 45 zeros of a denormal and 9
/// digits, or 39 digits of the largest f32.
#[derive(Clone, Copy)]
pub struct Number {
    bytes: [u8; Number::MOST],
    len: usize,
}

impl Number {
    const MOST: usize = 64;

    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }

    fn push(&mut self, byte: u8) {
        if let Some(slot) = self.bytes.get_mut(self.len) {
            *slot = byte;
            self.len = self.len.saturating_add(1);
        }
    }
}

/// The shortest decimal of `value` that reads back to its bits; a NaN or an
/// infinity, which no domain holds, is written as `0`.
pub fn number(value: f32) -> Number {
    if !value.is_finite() {
        return decimal(false, 0, 0);
    }
    let negative = value.is_sign_negative();
    let magnitude = f64::from(value.abs());
    if magnitude == 0.0 {
        return decimal(negative, 0, 0);
    }
    // Nine significant digits are within 0.09 of an f32's unit in the last
    // place of it: always read back. Fewer are tried first.
    let mut last = decimal(negative, 0, 0);
    for digits in 1..=9 {
        let (mantissa, exponent) = round_to(magnitude, digits);
        last = decimal(negative, mantissa, exponent);
        if read_number(last.as_bytes()).map(f32::to_bits) == Some(value.to_bits()) {
            break;
        }
    }
    last
}

/// `magnitude` (above 0) to `digits` significant digits: `mantissa * 10^exponent`.
fn round_to(magnitude: f64, digits: u32) -> (u64, i32) {
    let mut point = 0i32;
    while magnitude >= power(point.saturating_add(1)) && point < 40 {
        point = point.saturating_add(1);
    }
    while magnitude < power(point) && point > -50 {
        point = point.saturating_sub(1);
    }
    // 10^point <= magnitude < 10^(point + 1)
    let exponent = point.saturating_sub(i32::try_from(digits).unwrap_or(9)).saturating_add(1);
    let scaled = if exponent >= 0 { magnitude / power(exponent) } else { magnitude * power(exponent.saturating_neg()) };
    let mut mantissa = round(scaled);
    let mut exponent = exponent;
    if mantissa >= 10u64.saturating_pow(digits) {
        mantissa /= 10;
        exponent = exponent.saturating_add(1);
    }
    (mantissa, exponent)
}

/// To the nearest whole number, halves up (`f64::round` is not in core).
fn round(value: f64) -> u64 {
    let floor = value as u64;
    if value - floor as f64 >= 0.5 { floor.saturating_add(1) } else { floor }
}

/// 10^n: exact to 10^22, then within a few units of f64's last place.
fn power(n: i32) -> f64 {
    let mut result = 1.0f64;
    let mut step = 0;
    while step < n.unsigned_abs() {
        result *= 10.0;
        step = step.saturating_add(1);
    }
    if n < 0 { 1.0 / result } else { result }
}

/// `mantissa * 10^exponent` written positionally, its trailing zeros dropped.
fn decimal(negative: bool, mut mantissa: u64, mut exponent: i32) -> Number {
    let mut out = Number { bytes: [0; Number::MOST], len: 0 };
    if negative {
        out.push(b'-');
    }
    while mantissa != 0 && mantissa.is_multiple_of(10) {
        mantissa /= 10;
        exponent = exponent.saturating_add(1);
    }
    let mut digits = [0u8; 20];
    let mut count = 0usize;
    loop {
        if let Some(slot) = digits.get_mut(count) {
            *slot = b'0'.saturating_add((mantissa % 10) as u8);
        }
        count = count.saturating_add(1);
        mantissa /= 10;
        if mantissa == 0 {
            break;
        }
    }
    let written = digits.get(..count).unwrap_or_default();
    let count = i32::try_from(count).unwrap_or(20);
    // How many of the digits stand before the point.
    let before = count.saturating_add(exponent);
    if before <= 0 {
        out.push(b'0');
        out.push(b'.');
        for _ in 0..before.unsigned_abs() {
            out.push(b'0');
        }
        for &digit in written.iter().rev() {
            out.push(digit);
        }
    } else {
        for (n, &digit) in written.iter().rev().enumerate() {
            if i32::try_from(n).unwrap_or(i32::MAX) == before {
                out.push(b'.');
            }
            out.push(digit);
        }
        for _ in 0..exponent.max(0) {
            out.push(b'0');
        }
    }
    out
}

/// A decimal: an optional sign, digits, an optional point and digits, one
/// digit at least; no exponent.
pub fn read_number(word: &[u8]) -> Option<f32> {
    let (negative, digits) = match word.first()? {
        b'-' => (true, word.get(1..)?),
        b'+' => (false, word.get(1..)?),
        _ => (false, word),
    };
    let mut mantissa = 0u64;
    let mut significant = 0u32;
    let mut exponent = 0i32;
    let mut point = false;
    let mut any = false;
    for &c in digits {
        if c == b'.' && !point {
            point = true;
            continue;
        }
        let digit = c.is_ascii_digit().then(|| c.wrapping_sub(b'0'))?;
        any = true;
        if significant < 19 {
            if mantissa != 0 || digit != 0 {
                mantissa = mantissa.checked_mul(10)?.checked_add(u64::from(digit))?;
                significant = significant.saturating_add(1);
            }
            if point {
                exponent = exponent.saturating_sub(1);
            }
        } else if !point {
            exponent = exponent.saturating_add(1);
        }
    }
    if !any {
        return None;
    }
    let magnitude = mantissa as f64;
    let value = if mantissa == 0 {
        0.0
    } else if exponent > 60 {
        f64::INFINITY
    } else if exponent < -400 {
        0.0
    } else if exponent >= 0 {
        magnitude * power(exponent)
    } else if exponent >= -22 {
        magnitude / power(exponent.saturating_neg())
    } else {
        magnitude / power(22) / power(exponent.saturating_neg().saturating_sub(22))
    };
    let value = value as f32;
    Some(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(value: f32) -> String {
        String::from_utf8(number(value).as_bytes().to_vec()).unwrap()
    }

    fn round_trips(value: f32) {
        let written = number(value);
        assert_eq!(
            read_number(written.as_bytes()).map(f32::to_bits),
            Some(value.to_bits()),
            "{value:e} written {}",
            text(value)
        );
    }

    #[test]
    fn short_numbers_are_written_short() {
        for (value, written) in [
            (0.42f32, "0.42"),
            (650.0, "650"),
            (30.0, "30"),
            (0.0, "0"),
            (-0.0, "-0"),
            (-0.05, "-0.05"),
            (1.5, "1.5"),
            (0.025, "0.025"),
            (1e-7, "0.0000001"),
            (123456.0, "123456"),
            (1e10, "10000000000"),
            (0.1, "0.1"),
            (1.0 / 3.0, "0.33333334"),
        ] {
            assert_eq!(text(value), written);
            round_trips(value);
        }
    }

    #[test]
    fn every_value_of_the_game_data_reads_back_to_its_bits() {
        let tsv = include_str!("../../../scripts/content-edit/weapon-stats.tsv");
        let mut lines = tsv.lines();
        let columns = lines.next().unwrap();
        // Non-stat columns include a 40-digit bit mask, not a decimal value.
        for (name, cell) in lines.flat_map(|line| columns.split('\t').zip(line.split('\t'))) {
            if Stat::named(name.as_bytes()).is_some() && !cell.is_empty() {
                let value = cell.parse::<f32>().unwrap();
                round_trips(value);
                assert_eq!(read_number(cell.as_bytes()), Some(value), "{cell}");
            }
        }
    }

    #[test]
    fn f32s_across_their_range_read_back() {
        // Every 251st bit pattern: some 17 million numbers of every binade,
        // the denormals with them.
        let mut bits = 0u32;
        while let Some(next) = bits.checked_add(251) {
            let value = f32::from_bits(bits);
            if value.is_finite() {
                round_trips(value);
            }
            bits = next;
        }
        for value in [f32::MAX, f32::MIN, f32::MIN_POSITIVE, f32::from_bits(1), 16777217.0, 0.3, 2.6, 0.15] {
            round_trips(value);
        }
        // thousandths and their neighbours, where the guns' values are
        for n in 0..2_000_000u32 {
            let value = n as f32 / 1000.0;
            round_trips(value);
            round_trips(f32::from_bits(value.to_bits().wrapping_add(1)));
        }
    }

    #[test]
    fn what_is_read_is_the_nearest_f32() {
        for word in ["0.42", "650", "+1.5", "-0.05", ".5", "5.", "0.1000000000000000000000001", "12345678901234567890123"] {
            assert_eq!(read_number(word.as_bytes()), Some(word.parse::<f32>().unwrap()), "{word}");
        }
        for word in ["", "-", ".", "1e3", "1.2.3", "0x10", "1,5", " 1", "nan", "inf"] {
            assert_eq!(read_number(word.as_bytes()), None, "{word}");
        }
    }

    struct Data;
    impl GameData for Data {
        fn weapon(&self, name: &[u8]) -> Option<WeaponId> {
            match name {
                b"wpn_ak74m" => WeaponId::new(10),
                b"wpn_toz" => WeaponId::new(20),
                _ => None,
            }
        }
        fn base(&self, weapon: WeaponId, stat: Stat) -> Option<f32> {
            match (weapon.get(), stat) {
                (_, s) if s.profile_value() => None, // This fixture has no donor profiles.
                (20, Stat::ReloadStart) | (10, Stat::TopGrowthLimit) => None,
                (_, Stat::Damage) => Some(0.5),
                (_, Stat::Magazine) => Some(30.0),
                _ => Some(2.6),
            }
        }
    }

    #[test]
    fn v1_blank_growth_limit_is_distinct_from_zero_and_from_no_edit() {
        let id = Data.weapon(b"wpn_ak74m").unwrap();
        let file = b"[wpn_ak74m]\ntop_growth_limit =\nleft_growth_limit =\nright_growth_limit = 0\nside_limit = 0\nshake_limit = 2\nrecoil_limit = 127.47\ntop_growth = -0.5\n";
        let table = parse(file, &Data).unwrap();
        assert_eq!(table.entry_at(id, Stat::TopGrowthLimit, 0), None);
        assert_eq!(table.entry_at(id, Stat::LeftGrowthLimit, 0), Entry::unbounded(id, Stat::LeftGrowthLimit));
        assert_eq!(table.get(id, Stat::RightGrowthLimit), Some(0.0));
        assert_eq!(table.get(id, Stat::TopGrowth), Some(-0.5));
        assert_eq!(table.get(id, Stat::SideLimit), Some(0.0));
        let mut current = Text(Vec::new());
        write_weapon(&mut current, b"wpn_ak74m");
        for &entry in table.of(id) {
            assert_eq!(crate::tuning::RecoilMode::V2.inactive(entry.stat()), Some(crate::tuning::RecoilMode::V1));
            write_entry(&mut current, entry);
        }
        assert_eq!(parse(&current.0, &Data), Ok(table));
        assert!(parse(b"[wpn_ak74m]\nside_limit =", &Data).is_err());
    }

    #[test]
    fn a_file_reads_into_its_overrides() {
        let file = b"# tuned\r\n[wpn_ak74m]\r\ndamage = 0.42 # less\r\nmagazine=30\r\n\r\n[ wpn_toz ]\nrpm = 120\n";
        let table = parse(file, &Data).unwrap();
        let ak = WeaponId::new(10).unwrap();
        let toz = WeaponId::new(20).unwrap();
        assert_eq!(table.len(), 2, "the magazine is the game data's");
        assert_eq!(table.get(ak, Stat::Damage), Some(0.42));
        assert_eq!(table.get(toz, Stat::Rpm), Some(120.0));
        assert_eq!(parse(b"", &Data).unwrap(), Table::EMPTY);
    }

    #[test]
    fn a_wrong_line_refuses_the_file_and_says_where() {
        for (file, line, reason) in [
            (&b"damage = 1"[..], 1, Reason::NoWeapon),
            (b"[wpn_ak74m]\n[wpn_x]", 2, Reason::UnknownWeapon),
            (b"[wpn_ak74m]\ndamage 1", 2, Reason::NotALine),
            (b"[wpn_ak74m\n", 1, Reason::NotALine),
            (b"[wpn_ak74m]\nreload_empty = 3", 2, Reason::UnknownName),
            (b"[wpn_ak74m]\ndamage = lots", 2, Reason::NotANumber),
            (b"[wpn_ak74m]\nmagazine = 256", 2, Reason::OutOfRange(Stat::Magazine)),
            (b"[wpn_ak74m]\nmagazine = 29.5", 2, Reason::OutOfRange(Stat::Magazine)),
            (b"[wpn_ak74m]\nreload = 0", 2, Reason::OutOfRange(Stat::Reload)),
            (b"[wpn_toz]\nreload_start = 1", 2, Reason::NotOfWeapon),
            (b"[wpn_ak74m]\nrpm = 1\n[wpn_ak74m]\nrpm = 2", 4, Reason::Twice),
        ] {
            assert_eq!(parse(file, &Data), Err(ParseError { line, reason }), "{}", String::from_utf8_lossy(file));
        }
    }

    #[test]
    fn errors_show_the_numeric_bounds_and_discrete_steps() {
        for (line, message) in [
            ("rpm = 6500", "0 < rpm <= 6000"),
            ("magazine = 300", "magazine must be a whole number from 1 to 255"),
            ("armor = -1", "0 <= armor <= 1"),
            ("quiet_steps = 0.003", "-0.64 <= quiet_steps <= 0.635 in steps of 0.005"),
        ] {
            let error = parse(format!("[wpn_ak74m]\n{line}").as_bytes(), &Data).unwrap_err();
            let mut out = Text(Vec::new());
            error.reason.describe(&mut out);
            assert_eq!(String::from_utf8(out.0).unwrap(), message);
        }
    }

    #[test]
    fn empty_sets_are_headings_only() {
        assert_eq!(parse(b"[set.thug]\n\n[wpn_toz]\n", &Data), Ok(Table::EMPTY));
        assert_eq!(parse(b"[set.thug]\nmovement_speed = 0.1", &Data).unwrap_err().reason, Reason::NotOfWeapon);
    }

    struct Text(Vec<u8>);
    impl Sink for Text {
        fn put(&mut self, bytes: &[u8]) {
            self.0.extend_from_slice(bytes);
        }
    }

    #[test]
    fn a_template_of_the_game_data_is_no_override_and_a_table_writes_back_to_itself() {
        let mut template = Text(Vec::new());
        for name in [&b"wpn_ak74m"[..], b"wpn_toz"] {
            write_weapon(&mut template, name);
            let weapon = Data.weapon(name).unwrap();
            for &stat in Stat::ALL {
                if let Some(base) = Data.base(weapon, stat) {
                    write_value(&mut template, stat, base);
                }
            }
        }
        assert_eq!(parse(&template.0, &Data), Ok(Table::EMPTY));

        let table = parse(b"[wpn_ak74m]\ndamage = 0.123456789\nzoom = 1.1\n[wpn_toz]\nmovement = -0.03", &Data).unwrap();
        let mut current = Text(Vec::new());
        for (weapon, name) in [(10, &b"wpn_ak74m"[..]), (20, b"wpn_toz")] {
            write_weapon(&mut current, name);
            for entry in table.of(WeaponId::new(weapon).unwrap()) {
                write_entry(&mut current, *entry);
            }
        }
        assert_eq!(parse(&current.0, &Data), Ok(table));
    }
}
