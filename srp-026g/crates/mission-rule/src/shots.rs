//! The shots of a mission's short scenes: the rows of the match's table of them. A row says where the camera
//! stands or goes, what it looks at and through which lens; a command says for how long, and about whom.

use crate::command::PointRow;
use crate::film::Film;
use crate::tables::nearest;

/// The shots that a match can have, of all its short scenes together and every answer of a talk that is held in one.
/// A view says one in seven bits.
pub const SHOTS: u8 = 127;

/// A row of the match's table of shots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShotRow(u8);

impl ShotRow {
    pub const fn new(row: u8) -> Option<ShotRow> {
        if row < SHOTS { Some(ShotRow(row)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The points that a camera's way goes through: one that it stands at, or up to eight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Way {
    /// Those past the last are the first row.
    points: [PointRow; Way::MOST],
    /// Beside the first.
    more: u8,
}

impl Way {
    pub const MOST: usize = 8;

    /// None for no point or more than [`Way::MOST`].
    pub fn through(points: &[PointRow]) -> Option<Way> {
        let mut way = Way { more: u8::try_from(points.len().checked_sub(1)?).ok()?, ..Way::default() };
        way.points.get_mut(..points.len())?.copy_from_slice(points);
        Some(way)
    }

    pub fn points(&self) -> &[PointRow] {
        &self.points[..=usize::from(self.more)]
    }
}

/// The step of a camera's distances from a man, in metres.
const STEP_M: f32 = 0.05;

/// So high above a man's feet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Height(u8);

impl Height {
    /// The nearest to `metres`; none for one below his feet or beyond what a byte can say.
    pub fn of(metres: f32) -> Option<Height> {
        nearest(metres / STEP_M).and_then(|steps| u8::try_from(steps).ok()).map(Height)
    }

    pub fn metres(self) -> f32 {
        f32::from(self.0) * STEP_M
    }
}

/// A place by a man, which turns with him.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beside {
    /// Before him, and to his right; behind him and to his left if below 0.
    ahead: i8,
    right: i8,
    pub up: Height,
}

impl Beside {
    /// The nearest place to these metres before him and to his right; none beyond what a byte can say.
    pub fn of(ahead: f32, right: f32, up: Height) -> Option<Beside> {
        let steps = |metres: f32| nearest(metres / STEP_M).and_then(|steps| i8::try_from(steps).ok());
        Some(Beside { ahead: steps(ahead)?, right: steps(right)?, up })
    }

    pub fn ahead(self) -> f32 {
        f32::from(self.ahead) * STEP_M
    }

    pub fn right(self) -> f32 {
        f32::from(self.right) * STEP_M
    }

    pub(crate) fn bytes(self) -> [u8; 3] {
        [self.ahead.cast_unsigned(), self.right.cast_unsigned(), self.up.0]
    }

    pub(crate) fn of_bytes([ahead, right, up]: [u8; 3]) -> Beside {
        Beside { ahead: ahead.cast_signed(), right: right.cast_signed(), up: Height(up) }
    }
}

/// Where the camera is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    /// On its way through points of the match, over the whole shot.
    On(Way),
    /// By a man, wherever he goes.
    By(Beside),
}

/// What the camera looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    At(PointRow),
    AtMan(Height),
}

/// A lens: the angle of the picture's height, in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lens(u8);

impl Lens {
    /// A narrower one would show a far place's coarse textures from near.
    pub const NARROWEST: u8 = 25;
    pub const WIDEST: u8 = 90;

    pub const fn new(degrees: u8) -> Option<Lens> {
        if Self::NARROWEST <= degrees && degrees <= Self::WIDEST { Some(Lens(degrees)) } else { None }
    }

    pub const fn degrees(self) -> u8 {
        self.0
    }
}

/// A row of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub eye: Eye,
    pub look: Look,
    /// At the shot's beginning and at its end.
    pub lens: [Lens; 2],
    pub film: Film,
}

/// In the first byte of a shot: the bytes of its film's part stand after the two lenses.
const FILMED: u8 = 0x80;

/// The first byte of what a shot looks at, and of where its camera is.
const POINTS: u8 = 0;
const MAN: u8 = 1;

impl Shot {
    /// Whether a command that shows it says whom the camera is with.
    pub fn follows_a_man(&self) -> bool {
        matches!(self.eye, Eye::By(_)) || self.film.asks_the_followed()
    }

    /// Whether a command that shows it says whom the shot looks at, or else is about beside that.
    pub fn looks_at_a_man(&self) -> bool {
        matches!(self.look, Look::AtMan(_)) || self.film.asks_the_looked_at()
    }

    /// The points that it names.
    pub(crate) fn points(&self) -> impl Iterator<Item = PointRow> {
        let way = match &self.eye {
            Eye::On(way) => way.points(),
            Eye::By(_) => &[],
        };
        let looked_at = match self.look {
            Look::At(point) => Some(point),
            Look::AtMan(_) => None,
        };
        way.iter().copied().chain(looked_at).chain(self.film.points())
    }

    /// Its bytes: the two lenses in degrees (the first with [`FILMED`] where the bytes of its film's part
    /// ([`Film::encode`]) come next); what it looks at, 0 and the row of a point (2, little-endian) or 1, the height
    /// in steps of 5 cm and 0; where the camera is, 0 and the rows of its way or 1 and the steps ahead, right and up.
    pub(crate) fn encode(&self) -> Bytes {
        let mut bytes = Bytes::NONE;
        let [from, to] = self.lens.map(Lens::degrees);
        if self.film == Film::default() {
            bytes.add(&[from, to]);
        } else {
            bytes.add(&[from | FILMED, to]);
            bytes.add(&self.film.encode());
        }
        match self.look {
            Look::At(point) => {
                bytes.add(&[POINTS]);
                bytes.add(&point.get().to_le_bytes());
            }
            Look::AtMan(up) => bytes.add(&[MAN, up.0, 0]),
        }
        match self.eye {
            Eye::On(way) => {
                bytes.add(&[POINTS]);
                way.points().iter().for_each(|point| bytes.add(&point.get().to_le_bytes()));
            }
            Eye::By(beside) => {
                bytes.add(&[MAN]);
                bytes.add(&beside.bytes());
            }
        }
        bytes
    }

    pub(crate) fn decode(bytes: &[u8]) -> Option<Shot> {
        let (&[from, to], rest) = bytes.split_first_chunk()?;
        let (film, rest) = if from & FILMED == 0 {
            (Film::default(), rest)
        } else {
            let (film, rest) = rest.split_first_chunk()?;
            // a film's part that says nothing is left out
            (Film::decode(film).filter(|&film| film != Film::default())?, rest)
        };
        let from = from & !FILMED;
        let (&[look, a, b, eye], rest) = rest.split_first_chunk()?;
        let point = |bytes| PointRow::new(u16::from_le_bytes(bytes));
        let look = match (look, b) {
            (POINTS, _) => Look::At(point([a, b])?),
            (MAN, 0) => Look::AtMan(Height(a)),
            _ => return None,
        };
        let eye = match (eye, rest) {
            (POINTS, rest) => {
                let (rows, cut) = rest.as_chunks::<2>();
                let mut points = [PointRow::default(); Way::MOST];
                let points = points.get_mut(..rows.len()).filter(|_| cut.is_empty())?;
                for (into, &row) in points.iter_mut().zip(rows) {
                    *into = point(row)?;
                }
                Eye::On(Way::through(points)?)
            }
            (MAN, &[ahead, right, up]) => Eye::By(Beside::of_bytes([ahead, right, up])),
            _ => return None,
        };
        Some(Shot { eye, look, lens: [Lens::new(from)?, Lens::new(to)?], film })
    }
}

impl Default for Shot {
    fn default() -> Self {
        let lens = Lens(Self::EVERYDAY);
        let (eye, look) = (Eye::On(Way::default()), Look::At(PointRow::default()));
        Shot { eye, look, lens: [lens, lens], film: Film::default() }
    }
}

impl Shot {
    /// The lens of a shot that says none, in degrees.
    const EVERYDAY: u8 = 45;
}

/// The bytes of a shot.
pub(crate) struct Bytes {
    bytes: [u8; Bytes::MOST],
    count: usize,
}

impl Bytes {
    /// Of a film's shot whose way is through the most points.
    const MOST: usize = 6 + Film::BYTES + 2 * Way::MOST;
    const NONE: Bytes = Bytes { bytes: [0; Bytes::MOST], count: 0 };

    fn add(&mut self, more: &[u8]) {
        self.bytes[self.count..][..more.len()].copy_from_slice(more);
        self.count += more.len();
    }

    pub(crate) fn all(&self) -> &[u8] {
        &self.bytes[..self.count]
    }
}
