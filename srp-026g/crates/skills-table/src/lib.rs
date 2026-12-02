//! The skills table, `skills.tsv` beside this crate (docs/notes/skills-table.md): the skills whose
//! ranks travel packed in a kit modifier, how many ranks each has, where they sit and what each
//! rank gives. Read here as the crate compiles, so the exe's patches and srp take their numbers
//! from the file content_edit.py builds the tree from and the lobby reads: a row any of them
//! cannot read stops the build, and nothing keeps a copy.
#![cfg_attr(not(test), no_std)]

/// The table (its header says its columns).
pub const TABLE: &str = include_str!("../skills.tsv");

/// The most ranks a skill takes.
pub const MOST_RANKS: u8 = 5;

/// A row of the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    /// The tree's id.
    pub id: u16,
    /// Its `levels_amount`: its ranks are 0..=ranks.
    pub ranks: u8,
    /// Where its ranks travel: one place, or two (Cascade's Medic bit in 43).
    packed: [Option<Packing>; 2],
    /// What it gives at each rank, 0..=ranks; none, its code says.
    values: Option<[f32; MOST_RANKS as usize + 1]>,
}

/// A place a skill's ranks travel in: a kit modifier (an index of the 68) and its field there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packing {
    pub modifier: usize,
    pub field: Field,
}

/// A skill's field in its modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// A digit of a mixed-radix modifier (47): the skills in id order, each of radix ranks + 1.
    Digit,
    /// Bits `first`.. of a bit-field modifier, `width` of them.
    Bits { first: u8, width: u8 },
}

impl Skill {
    /// Its field in `modifier`, if its ranks travel there.
    pub const fn field(&self, modifier: usize) -> Option<Field> {
        let mut i = 0;
        while i < self.packed.len() {
            if let Some(packing) = self.packed[i]
                && packing.modifier == modifier
            {
                return Some(packing.field);
            }
            i += 1;
        }
        None
    }

    /// Its bits in a bit-field `modifier`: (first, width) (none: a build error where it is asked).
    pub const fn bits(&self, modifier: usize) -> (u32, u32) {
        match self.field(modifier) {
            Some(Field::Bits { first, width }) => (first as u32, width as u32),
            _ => panic!("skills.tsv: the skill has no bits in that modifier"),
        }
    }

    /// What it gives at each rank (a skill without values: a build error where it is asked).
    pub const fn values(&self) -> [f32; MOST_RANKS as usize + 1] {
        match self.values {
            Some(values) => values,
            None => panic!("skills.tsv: a skill without values is asked for them"),
        }
    }
}

/// Every row, in id order.
pub const SKILLS: [Skill; rows()] = parse();

/// The row of skill `id` (none: a build error where it is asked).
pub const fn skill(id: u16) -> Skill {
    let mut i = 0;
    while i < SKILLS.len() {
        if SKILLS[i].id == id {
            return SKILLS[i];
        }
        i += 1;
    }
    panic!("skills.tsv has no such skill")
}

/// How many skills travel in `modifier`.
pub const fn packed_in(modifier: usize) -> usize {
    let (mut i, mut n) = (0, 0);
    while i < SKILLS.len() {
        if SKILLS[i].field(modifier).is_some() {
            n += 1;
        }
        i += 1;
    }
    n
}

/// A rank of skill `SKILL`: 0..=its ranks, and what it gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank<const SKILL: u16>(u8);

impl<const SKILL: u16> Rank<SKILL> {
    /// The skill's ranks.
    pub const MOST: u8 = skill(SKILL).ranks;
    const VALUES: [f32; MOST_RANKS as usize + 1] = skill(SKILL).values();

    /// A rank the skill has; none past its ranks.
    pub fn parse(rank: u32) -> Option<Self> {
        let rank = u8::try_from(rank).ok()?;
        (rank <= Self::MOST).then_some(Self(rank))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    /// What the skill gives at this rank.
    pub fn value(self) -> f32 {
        Self::VALUES[usize::from(self.0)]
    }

    /// [`Self::value`] in hundredths, rounded: whole numbers for integer arithmetic.
    pub fn percent(self) -> u32 {
        (self.value() * 100.0 + 0.5) as u32
    }
}

/// The table's text as bytes: lines, `#` lines comments, tab-separated cells.
const BYTES: &[u8] = TABLE.as_bytes();
const HEADER: &str = "skill\tranks\tpacked\tvalues";

/// The start of the next line at or after `at` that is neither empty nor a comment, and its end.
const fn next_line(mut at: usize) -> Option<(usize, usize)> {
    while at < BYTES.len() {
        let mut end = at;
        while end < BYTES.len() && BYTES[end] != b'\n' {
            end += 1;
        }
        if end > at && BYTES[at] != b'#' {
            return Some((at, end));
        }
        at = end + 1;
    }
    None
}

/// The data rows (the header's line past): how many.
const fn rows() -> usize {
    let Some((_, mut end)) = next_line(0) else { panic!("skills.tsv: no header") };
    let mut n = 0;
    while let Some((_, line_end)) = next_line(end + 1) {
        n += 1;
        end = line_end;
    }
    n
}

/// Whether `BYTES[start..end]` reads `text`.
const fn reads(start: usize, end: usize, text: &str) -> bool {
    let text = text.as_bytes();
    if end - start != text.len() {
        return false;
    }
    let mut i = 0;
    while i < text.len() {
        if BYTES[start + i] != text[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The places of a `packed` cell: `<modifier>` (a digit of 47) or `<modifier>:<first bit>[..<last bit>]`,
/// a space between two.
const fn packings(start: usize, end: usize, ranks: u8) -> [Option<Packing>; 2] {
    let mut out = [None; 2];
    let (mut n, mut from, mut at) = (0, start, start);
    while at <= end {
        if at == end || BYTES[at] == b' ' {
            if n == 2 {
                panic!("skills.tsv: a skill packed in more than two places");
            }
            out[n] = Some(packing(from, at, ranks));
            n += 1;
            from = at + 1;
        }
        at += 1;
    }
    out
}

const fn packing(start: usize, end: usize, ranks: u8) -> Packing {
    let mut colon = start;
    while colon < end && BYTES[colon] != b':' {
        colon += 1;
    }
    let modifier = whole(start, colon) as usize;
    if modifier >= 68 {
        panic!("skills.tsv: a modifier past the 68");
    }
    if colon == end {
        if modifier != 47 {
            panic!("skills.tsv: a digit is of modifier 47 only; another's field is its bits");
        }
        return Packing { modifier, field: Field::Digit };
    }
    let mut dots = colon + 1;
    while dots < end && BYTES[dots] != b'.' {
        dots += 1;
    }
    let first = whole(colon + 1, dots);
    let last = if dots == end {
        first
    } else if dots + 1 < end && BYTES[dots + 1] == b'.' {
        whole(dots + 2, end)
    } else {
        panic!("skills.tsv: bits are <first>..<last>")
    };
    if modifier == 47 || last < first || last >= 24 || (ranks as u32) >= 1 << (last - first + 1) {
        panic!("skills.tsv: bits past 23, backwards, too few for the ranks, or of the mixed-radix 47");
    }
    Packing { modifier, field: Field::Bits { first: first as u8, width: (last - first + 1) as u8 } }
}

/// Whether two skills' bits overlap.
const fn overlap(a: Option<Packing>, b: Option<Packing>) -> bool {
    match (a, b) {
        (
            Some(Packing { modifier: m, field: Field::Bits { first: f, width: w } }),
            Some(Packing { modifier: n, field: Field::Bits { first: g, width: v } }),
        ) => m == n && f < g + v && g < f + w,
        _ => false,
    }
}

/// The four cells of a line, each (start, end).
const fn cells(start: usize, end: usize) -> [(usize, usize); 4] {
    let mut out = [(0, 0); 4];
    let (mut n, mut from, mut at) = (0, start, start);
    while at <= end {
        if at == end || BYTES[at] == b'\t' {
            if n == 4 {
                panic!("skills.tsv: a row of more than four cells");
            }
            out[n] = (from, at);
            n += 1;
            from = at + 1;
        }
        at += 1;
    }
    if n != 4 {
        panic!("skills.tsv: a row of fewer than four cells");
    }
    out
}

/// A whole number of `BYTES[start..end]`.
const fn whole(start: usize, end: usize) -> u32 {
    if start == end {
        panic!("skills.tsv: an empty number");
    }
    let (mut n, mut at) = (0u32, start);
    while at < end {
        let digit = BYTES[at];
        if !digit.is_ascii_digit() || n > 100_000 {
            panic!("skills.tsv: not a whole number");
        }
        n = n * 10 + (digit - b'0') as u32;
        at += 1;
    }
    n
}

/// The number of `BYTES[start..end]` (`-1.25`), as the f32 the same text in Rust is.
const fn number(start: usize, end: usize) -> f32 {
    let negative = start < end && BYTES[start] == b'-';
    let start = if negative { start + 1 } else { start };
    let mut point = start;
    while point < end && BYTES[point] != b'.' {
        point += 1;
    }
    let (mut digits, mut scale, mut at) = (whole(start, point) as u64, 1u64, point + 1);
    if point < end && at == end {
        panic!("skills.tsv: a number ends with its point");
    }
    while at < end {
        let digit = BYTES[at];
        if !digit.is_ascii_digit() || scale >= 1_000_000_000 {
            panic!("skills.tsv: not a number");
        }
        digits = digits * 10 + (digit - b'0') as u64;
        scale *= 10;
        at += 1;
    }
    let value = (digits as f64 / scale as f64) as f32;
    if negative { -value } else { value }
}

/// A row's values: `-` none, else ranks + 1 numbers, a comma between.
const fn values(start: usize, end: usize, ranks: u8) -> Option<[f32; MOST_RANKS as usize + 1]> {
    if reads(start, end, "-") {
        return None;
    }
    let mut out = [0.0; MOST_RANKS as usize + 1];
    let (mut n, mut from, mut at) = (0, start, start);
    while at <= end {
        if at == end || BYTES[at] == b',' {
            if n > ranks as usize {
                panic!("skills.tsv: more values than ranks + 1");
            }
            out[n] = number(from, at);
            n += 1;
            from = at + 1;
        }
        at += 1;
    }
    if n != ranks as usize + 1 {
        panic!("skills.tsv: fewer values than ranks + 1");
    }
    Some(out)
}

const fn parse() -> [Skill; rows()] {
    let Some((start, mut end)) = next_line(0) else { panic!("skills.tsv: no header") };
    if !reads(start, end, HEADER) {
        panic!("skills.tsv: the header is not skill, ranks, packed, values");
    }
    let mut out = [Skill { id: 0, ranks: 0, packed: [None; 2], values: None }; rows()];
    let mut n = 0;
    while let Some((start, line_end)) = next_line(end + 1) {
        end = line_end;
        let [id, ranks, packed, values_cell] = cells(start, end);
        let id = whole(id.0, id.1);
        let ranks = whole(ranks.0, ranks.1);
        if id > u16::MAX as u32 || (n > 0 && id <= out[n - 1].id as u32) {
            panic!("skills.tsv: the ids are not in order, or one is twice");
        }
        if ranks == 0 || ranks > MOST_RANKS as u32 {
            panic!("skills.tsv: a skill of no ranks or more than MOST_RANKS");
        }
        out[n] = Skill {
            id: id as u16,
            ranks: ranks as u8,
            packed: packings(packed.0, packed.1, ranks as u8),
            values: values(values_cell.0, values_cell.1, ranks as u8),
        };
        n += 1;
    }
    // No two skills' bits share a bit.
    let mut i = 0;
    while i < out.len() * 2 {
        let mut j = i + 2 - i % 2;
        while j < out.len() * 2 {
            if overlap(out[i / 2].packed[i % 2], out[j / 2].packed[j % 2]) {
                panic!("skills.tsv: two skills' bits overlap");
            }
            j += 1;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_the_f32_of_its_text() {
        let tenth = skill(402).values();
        assert_eq!(tenth[..4], [1.0, 1.1, 1.2, 1.3]);
        assert_eq!(skill(411).values()[..4], [1.0, 1.15, 1.3, 1.45]);
        assert_eq!(skill(441).values()[..4], [0.0, 0.05, 0.06, 0.07]);
        assert_eq!(Rank::<411>::parse(3).map(Rank::percent), Some(145));
        assert_eq!(Rank::<411>::parse(4), None);
    }
}
