//! The match's tables: which places are bodies, and where lives begin and as whom, which a [`Life`]
//! names rows of. A mission match's options carry them, so every game has the same ones for the whole
//! of the match.
//!
//! They travel in srp's block of the options as a run of its entries, each a tag, a length byte and
//! that many bytes:
//!
//! | tag | bytes | how often |
//! |---|---|---|
//! | [`TAG`] | the places that are bodies (3 bytes, little-endian), a bit each, the first place's the lowest | once, in every mission |
//! | 15 | 1 to 36 points of 7 bytes: x, y and z (2 each, signed, little-endian, in steps of 2 cm), the heading (1, in 256 steps a turn) | as often as the table is long, each full but the last |
//! | 16 | 1 to 64 characters of 1 byte: the number of the kit | once |
//!
//! Whoever walks the block hands over at the first tag and goes on after the run; the other two are
//! no one else's to know. The same tables have one run.

use core::f32::consts::TAU;

use crate::command::{CharacterRow, Life, PointRow};
use crate::places::Places;

/// The tag of a mission's first entry in srp's block of the match options.
pub const TAG: u8 = 14;
const POINTS: u8 = 15;
/// The bytes of one character have no number of their own form: a character of other bytes gets another
/// tag, or a recording of a match with these would be read wrongly.
const CHARACTERS: u8 = 16;

const POINT_BYTES: usize = 7;
/// The points of a full entry: the most whose bytes its length byte can tell.
const POINTS_AN_ENTRY: usize = u8::MAX as usize / POINT_BYTES;

/// In metres.
const POSITION_STEP: f32 = 0.02;
const HEADINGS: f32 = 256.0;

/// Where a life begins, and which way it looks, as precisely as every game is told it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    steps: [i16; 3],
    heading: u8,
}

impl Point {
    /// The point nearest to `position`, in metres of the map, that looks along `yaw`, in radians as
    /// the game has it: 0 looks along z, a quarter turn on against x. None beyond 655 m.
    pub fn at(position: [f32; 3], yaw: f32) -> Option<Point> {
        let steps = position.map(|metres| i16::try_from(nearest(metres / POSITION_STEP)?).ok());
        let [Some(x), Some(y), Some(z)] = steps else {
            return None;
        };
        let heading = nearest(yaw / TAU * HEADINGS)?.rem_euclid(HEADINGS as i32);
        Some(Point {
            steps: [x, y, z],
            heading: heading as u8,
        })
    }

    pub fn position(self) -> [f32; 3] {
        self.steps.map(|steps| f32::from(steps) * POSITION_STEP)
    }

    /// Half a turn to either side at most.
    pub fn yaw(self) -> f32 {
        f32::from(self.heading.cast_signed()) * (TAU / HEADINGS)
    }

    fn encode(self) -> [u8; POINT_BYTES] {
        let [x, y, z] = self.steps.map(i16::to_le_bytes);
        [x[0], x[1], y[0], y[1], z[0], z[1], self.heading]
    }

    fn decode([x0, x1, y0, y1, z0, z1, heading]: [u8; POINT_BYTES]) -> Point {
        Point {
            steps: [[x0, x1], [y0, y1], [z0, z1]].map(i16::from_le_bytes),
            heading,
        }
    }
}

/// The whole number nearest to `number`, the last there is for one beyond it.
fn nearest(number: f32) -> Option<i32> {
    number
        .is_finite()
        .then(|| (number + 0.5_f32.copysign(number)) as i32)
}

/// As whom a life is lived.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Character {
    /// Which of the kits that his place brought into the match he wears.
    pub kit: Kit,
}

/// The number of a place's kit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kit(u8);

impl Kit {
    /// The kits a place brings.
    pub const ALL: [Kit; 3] = [Kit(0), Kit(1), Kit(2)];

    pub const fn new(number: u8) -> Option<Kit> {
        if (number as usize) < Self::ALL.len() {
            Some(Kit(number))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The rows of one table, in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rows<T, const MOST: usize> {
    /// Those past `count` are the default.
    rows: [T; MOST],
    count: usize,
}

impl<T: Copy + Default, const MOST: usize> Rows<T, MOST> {
    fn none() -> Self {
        Rows {
            rows: [T::default(); MOST],
            count: 0,
        }
    }

    /// None, and nothing is added, if the table is full.
    fn add(&mut self, row: T) -> Option<()> {
        *self.rows.get_mut(self.count)? = row;
        self.count += 1;
        Some(())
    }

    fn all(&self) -> &[T] {
        &self.rows[..self.count]
    }
}

/// The bodies of a match, and its points and characters, one of each at least.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tables {
    bodies: Places,
    points: Rows<Point, { PointRow::COUNT }>,
    characters: Rows<Character, { CharacterRow::COUNT }>,
}

impl Tables {
    fn none() -> Tables {
        Tables {
            bodies: Places::default(),
            points: Rows::none(),
            characters: Rows::none(),
        }
    }

    /// Tables of these bodies and rows, the rows numbered from 0 as they stand. None if there are no
    /// points or no characters, or more than a [`Life`] can name.
    pub fn of(bodies: Places, points: &[Point], characters: &[Character]) -> Option<Tables> {
        let mut tables = Tables::none().of_bodies(bodies);
        for &point in points {
            tables.points.add(point)?;
        }
        for &character in characters {
            tables.characters.add(character)?;
        }
        (!points.is_empty() && !characters.is_empty()).then_some(tables)
    }

    /// The same rows in a match with these bodies.
    pub fn of_bodies(self, bodies: Places) -> Tables {
        Tables { bodies, ..self }
    }

    /// The places whose lives the match server gives out. Whoever is at any other is a player.
    pub fn bodies(&self) -> Places {
        self.bodies
    }

    /// What `life` names; none if a row of it is not there.
    pub fn rows(&self, life: Life) -> Option<(Point, Character)> {
        let point = self.points.all().get(usize::from(life.point.get()))?;
        let characters = self.characters.all();
        let character = characters.get(usize::from(life.character.get()))?;
        Some((*point, *character))
    }

    /// Hands the bytes of the tables' run to `out`, piece by piece.
    pub fn write(&self, mut out: impl FnMut(&[u8])) {
        out(&[TAG, Places::BYTES as u8]);
        out(&self.bodies.encode());
        for points in self.points.all().chunks(POINTS_AN_ENTRY) {
            out(&[POINTS, (points.len() * POINT_BYTES) as u8]);
            points.iter().for_each(|point| out(&point.encode()));
        }
        let characters = self.characters.all();
        out(&[CHARACTERS, characters.len() as u8]);
        for character in characters {
            out(&[character.kit.get()]);
        }
    }

    /// The tables whose run `block` begins with, and what follows it; none if it begins with none.
    pub fn read(block: &[u8]) -> Option<(Tables, &[u8])> {
        let mut tables = Tables::none();
        let (bodies, rest) = walk(
            block,
            |point| tables.points.add(point),
            |character| tables.characters.add(character),
        )?;
        Some((tables.of_bodies(bodies), rest))
    }

    /// What follows the run that `block` begins with, for whoever has no room for the tables; none
    /// where [`read`](Self::read) finds none.
    pub fn skip(block: &[u8]) -> Option<&[u8]> {
        walk(block, |_| Some(()), |_| Some(())).map(|(_, rest)| rest)
    }
}

/// Hands on the rows of the run that `block` begins with, and gives its bodies and what follows it.
/// None if it begins with no run, or as soon as a row is not taken.
fn walk(
    block: &[u8],
    mut point: impl FnMut(Point) -> Option<()>,
    mut character: impl FnMut(Character) -> Option<()>,
) -> Option<(Places, &[u8])> {
    let (bodies, mut rest) = entry(block, TAG)?;
    let bodies = Places::decode(bodies.try_into().ok()?)?;
    let mut count = 0;
    while let Some((bytes, after)) = entry(rest, POINTS) {
        let (points, half) = bytes.as_chunks::<POINT_BYTES>();
        let the_last_was_full = count % POINTS_AN_ENTRY == 0;
        if !the_last_was_full || points.is_empty() || !half.is_empty() {
            return None;
        }
        for &bytes in points {
            point(Point::decode(bytes))?;
        }
        count += points.len();
        rest = after;
    }
    let (kits, rest) = entry(rest, CHARACTERS)?;
    for &kit in kits {
        let kit = Kit::new(kit)?;
        character(Character { kit })?;
    }
    let fit =
        (1..=PointRow::COUNT).contains(&count) && (1..=CharacterRow::COUNT).contains(&kits.len());
    fit.then_some((bodies, rest))
}

/// The bytes of the entry of this tag that `block` begins with, and what follows it.
fn entry(block: &[u8], tag: u8) -> Option<(&[u8], &[u8])> {
    let (&[first, length], rest) = block.split_first_chunk()?;
    if first != tag {
        return None;
    }
    rest.split_at_checked(usize::from(length))
}

#[cfg(test)]
mod tests {
    use weapon_pickup::Place;

    use super::*;

    fn point(x: f32, yaw: f32) -> Point {
        Point::at([x, 12.5, -80.0], yaw).unwrap()
    }

    fn character(kit: u8) -> Character {
        Character {
            kit: Kit::new(kit).unwrap(),
        }
    }

    fn bodies() -> Places {
        [1, 9, 19].into_iter().filter_map(Place::new).collect()
    }

    fn tables(points: usize, characters: usize) -> Option<Tables> {
        let points: Vec<Point> = (0..points).map(|n| point(n as f32 / 2.0, 0.0)).collect();
        let characters: Vec<Character> = (0..characters).map(|n| character(n as u8 % 3)).collect();
        Tables::of(bodies(), &points, &characters)
    }

    fn run(tables: &Tables) -> Vec<u8> {
        let mut bytes = Vec::new();
        tables.write(|piece| bytes.extend_from_slice(piece));
        bytes
    }

    #[test]
    fn a_life_has_the_rows_it_names_or_none() {
        let points = [point(1.0, 0.0), point(31.5, 1.0)];
        let characters = [character(0), character(1), character(2)];
        let tables = Tables::of(bodies(), &points, &characters).unwrap();
        let rows = |point: u16, character: u8| {
            let point = PointRow::new(point).unwrap();
            let character = CharacterRow::new(character).unwrap();
            tables.rows(Life { point, character })
        };
        assert_eq!(rows(1, 2), Some((points[1], characters[2])));
        assert_eq!(rows(2, 2), None);
        assert_eq!(rows(1, 3), None);
    }

    #[test]
    fn a_point_is_a_centimetre_and_a_degree_off_at_most() {
        for n in -500..=500 {
            let (metres, yaw) = (n as f32 * 1.3007, n as f32 * 0.006_28);
            let point = Point::at([metres, -metres, metres / 7.0], yaw).unwrap();
            for (is, asked) in point
                .position()
                .into_iter()
                .zip([metres, -metres, metres / 7.0])
            {
                assert!((is - asked).abs() < 0.0102, "{asked} m became {is}");
            }
            let off = (point.yaw() - yaw).abs();
            assert!(
                off.min(TAU - off) < 1.0_f32.to_radians(),
                "{yaw} became {}",
                point.yaw()
            );
        }
    }

    #[test]
    fn a_yaw_goes_round() {
        for turns in [-2.0, -1.0, 1.0, 5.0] {
            assert_eq!(point(1.0, 0.5 + turns * TAU), point(1.0, 0.5));
        }
    }

    #[test]
    fn no_point_is_beyond_what_its_bytes_can_say() {
        assert!(Point::at([655.0, -655.0, 0.0], 0.0).is_some());
        for wrong in [656.0, -656.0, f32::INFINITY, f32::NAN] {
            assert_eq!(Point::at([0.0, wrong, 0.0], 0.0), None);
        }
        assert_eq!(Point::at([0.0; 3], f32::NAN), None);
    }

    #[test]
    fn a_table_has_a_row_and_no_more_than_a_life_can_name() {
        for (points, characters) in [(1, 1), (1024, 64)] {
            assert!(tables(points, characters).is_some());
        }
        for (points, characters) in [(0, 1), (1, 0), (1025, 1), (1, 65)] {
            assert_eq!(tables(points, characters), None);
        }
    }

    /// The bytes the exe patch, srp-validate and the server agree on.
    #[test]
    fn the_options_bytes_are_these() {
        let mut points = vec![point(0.0, 0.0); 36];
        points.push(Point::at([1.0, -0.02, 300.0], -TAU / 4.0).unwrap());
        let tables = Tables::of(bodies(), &points, &[character(0), character(2)]).unwrap();
        let run = run(&tables);
        assert_eq!(run[..7], [14, 3, 0b10, 0b10, 0b1000, 15, 252]);
        let after_the_full_entry = [
            [15, 7].as_slice(),
            &[50, 0, 0xFF, 0xFF, 0x98, 0x3A, 0xC0],
            &[16, 2, 0, 2],
        ];
        assert_eq!(run[7 + 252..], after_the_full_entry.concat());
    }

    #[test]
    fn tables_come_back_from_their_run_with_what_follows_it() {
        for (points, characters) in [(1, 1), (35, 2), (36, 3), (37, 64), (1024, 64)] {
            let tables = tables(points, characters).unwrap();
            let block = [run(&tables), vec![5, 1, 9]].concat();
            assert_eq!(Tables::skip(&block), Some(&[5, 1, 9][..]));
            assert_eq!(Tables::read(&block), Some((tables, &[5, 1, 9][..])));
        }
    }

    #[test]
    fn what_no_tables_write_is_no_run() {
        let bodies = || vec![14, 3, 2, 0, 0];
        let points = |count: usize| [vec![15, (count * 7) as u8], vec![0; count * 7]].concat();
        let characters = |kits: &[u8]| [&[16, kits.len() as u8], kits].concat();
        for (why, entries) in [
            ("no bodies", vec![points(1), characters(&[0])]),
            (
                "a body at place 20",
                vec![vec![14, 3, 0, 0, 0x10], points(1), characters(&[0])],
            ),
            (
                "bodies that are cut",
                vec![vec![14, 2, 2, 0], points(1), characters(&[0])],
            ),
            ("the bodies alone", vec![bodies()]),
            ("no points", vec![bodies(), characters(&[0])]),
            ("no characters", vec![bodies(), points(1)]),
            (
                "an entry of no point",
                vec![bodies(), points(36), points(0), characters(&[0])],
            ),
            (
                "an entry after one that is not full",
                vec![bodies(), points(35), points(1), characters(&[0])],
            ),
            (
                "half a point",
                vec![bodies(), vec![15, 10], vec![0; 10], characters(&[0])],
            ),
            (
                "a point too many",
                [
                    vec![bodies()],
                    vec![points(36); 28],
                    vec![points(17), characters(&[0])],
                ]
                .concat(),
            ),
            (
                "an entry of no character",
                vec![bodies(), points(1), characters(&[])],
            ),
            (
                "a character too many",
                vec![bodies(), points(1), characters(&[0; 65])],
            ),
            (
                "a kit that no place has",
                vec![bodies(), points(1), characters(&[0, 3])],
            ),
            (
                "an entry that is cut",
                vec![bodies(), points(1), vec![16, 2, 0]],
            ),
        ] {
            let block = entries.concat();
            assert_eq!(Tables::read(&block), None, "{why}");
            assert_eq!(Tables::skip(&block), None, "{why}");
        }
    }
}
