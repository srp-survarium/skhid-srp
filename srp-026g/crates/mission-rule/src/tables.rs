//! The match's tables: which places are bodies, where lives begin and as whom, which a [`Life`] names
//! rows of, the mission's own traps, which a [`TrapRow`] does, the motions of its men, which a [`MotionRow`] does, and the shots of its short scenes, which a [`ShotRow`] does. A mission match's options carry
//! them, so every game has the same ones for the whole of the match.
//!
//! They travel in srp's block of the options as a run of its entries, each a tag, a length byte and
//! that many bytes:
//!
//! | tag | bytes | how often |
//! |---|---|---|
//! | [`TAG`] | the number of the layout of the rule's state in the match's worlds (1, [`Layout`]), the places that are bodies (3, little-endian), a bit each, the first place's the lowest | once, in every mission |
//! | 15 | 1 to 36 points of 7 bytes: x, y and z (2 each, signed, little-endian, in steps of 2 cm), the heading (1, in 256 steps a turn) | as often as the table is long, each full but the last |
//! | 22 | 1 to 64 characters of 2 bytes: the number of the kit in the lowest 2 bits and that of the side above it, then the row of the name | once |
//! | 23 | a name of 1 to 63 bytes of UTF-8 | once a name, up to 64, if the mission's men go by names of their own |
//! | 17 | 1 to 24 traps of 3 bytes: the row of the point (2, little-endian), the sides it lets pass (1, a bit each, side 0's the lowest) | once, if there are any |
//! | 18 | 1 to 24 sounds of 3 bytes: the row of the point (2, little-endian), what sounds (1) | once, if there are any |
//! | 25 | 1 to 8 blasts of 6 bytes: the row of the point, the range in decimetres and the damage in points (each 2 bytes, little-endian; the last two both 0 for a harmless one) | once, if there are any |
//! | 26 | 1 to 16 doors of 47 bytes: whether it starts open (1) and has two leaves (2), then each of two leaves (23): three points, the hinge's foot and the middle of the leaf's foot shut and open (7 each), the height in 2 cm (1), its model (1); zero for a second leaf that the door has not | as often as the doors need, if there are any; after the sounds |
//! | 19 | 1 to 31 motions of 8 bytes: what the man does under it (0 stands, 1 walks, 2 crouches) and 4 if it is held and 8 if his left hand is free of his weapon; the slot of its clip, the one that is held; the slot of the way in (255: none) and its ms (2, little-endian), for one that is played once 255 and the clip's own ms; the same of the way out | as often as the table is long, each full but the last |
//! | 20 | one shot of 6 bytes and more: the lens at its beginning and at its end (1 each, degrees); what it looks at (3: 0 and the row of the point, little-endian, or 1, how high above a man's feet and 0); where the camera is, 0 and the rows of 1 to 8 points of its way (2 each, little-endian) or 1 and its place by a man: ahead, to his right (1 each, signed) and up (1), in steps of 5 cm like the height | once a shot, up to 31 |
//! | 21 | how many rows of the points the players share from the row that the rule names, one a player (1 to 20) | once, if the match says where its players begin |
//! | 24 | 1 to 32 rows of scenery of 3 bytes: the row of the point (2, little-endian), what it looks like (1), with 0x80 if it starts in its second state | once, after all the others, if there are any |
//! | 27 | one light of [`LightRow::BYTES`] bytes: each knob's value (2, little-endian), in the knobs' order | once a light, up to 16, the one the mission begins with first; after the scenery |
//!
//! Whoever walks the block hands over at the first tag and goes on after the run; the others are
//! no one else's to know. The same tables have one run.

use core::f32::consts::TAU;
use core::num::{NonZeroU16, NonZeroU8};

use match_place::{PLACES, Place};

use crate::blasts::{Blast, Harm};
use crate::command::{BLASTS, BlastRow, CharacterRow, DOORS, DoorRow, Life, PointRow, SCENERY, SOUNDS, SceneryRow, SoundRow, TRAPS, TrapRow};
use crate::doors::{Door, LeafModel, Swing};
use crate::hits::HIT_THINGS;
use crate::light::{LIGHTS, LightIndex, LightRow};
use crate::motions::{ClipSlots, MOTIONS, Motion, MotionRow};
use crate::twins::with_twins;
use crate::names::{NAMES, NameRow, ShownName};
use crate::places::Places;
use crate::scenery::{Scenery, SceneryKind};
use crate::shots::{SHOTS, Shot, ShotRow};
use crate::sides::{Side, Sides};
use crate::sounds::{Sound, SoundKind};
use crate::wire::Layout;

/// The tag of a mission's first entry in srp's block of the match options.
pub const TAG: u8 = 14;
const POINTS: u8 = 15;
/// The bytes of one character have no number of their own form: a character whose bytes mean something
/// else gets another tag, or a recording of a match with these would be read wrongly.
const CHARACTERS: u8 = 22;
const A_NAME: u8 = 23;
const MISSIONS_TRAPS: u8 = 17;
const SOUNDS_THERE: u8 = 18;
const MENS_MOTIONS: u8 = 19;
const A_SHOT: u8 = 20;
const PLAYERS_ROWS: u8 = 21;
const THE_SCENERY: u8 = 24;
const BLASTS_THERE: u8 = 25;
const THE_DOORS: u8 = 26;
const A_LIGHT: u8 = 27;

/// The first entry: the layout and the bodies.
const HEAD: usize = 1 + Places::BYTES;
const POINT_BYTES: usize = 7;
const TRAP_BYTES: usize = 3;
const SOUND_BYTES: usize = 3;
const SCENERY_BYTES: usize = 3;
/// Beside the number of what a row looks like.
const STARTS_SECOND: u8 = 0x80;
const CHARACTER_BYTES: usize = 2;
const BLAST_BYTES: usize = 6;
/// A leaf of a door: its three points, its height and its model.
const SWING_BYTES: usize = 3 * POINT_BYTES + 2;
/// A door: what it is ([`STARTS_OPEN`], [`DOUBLE`]) and both its leaves, the second all zero in a door that has one.
const DOOR_BYTES: usize = 1 + Door::LEAVES * SWING_BYTES;
const STARTS_OPEN: u8 = 1;
const DOUBLE: u8 = 2;

/// The rows of a full entry of a long table: the most whose bytes its length byte can tell.
const fn an_entry(row_bytes: usize) -> usize {
    u8::MAX as usize / row_bytes
}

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
    /// As far from the middle of the map as a point can lie, along each axis, in metres.
    pub const FARTHEST_M: f32 = i16::MAX as f32 * POSITION_STEP;

    /// The point nearest to `position`, in metres of the map, that looks along `yaw`, in radians as
    /// the game has it: 0 looks along z, a quarter turn on against x. None beyond [`Point::FARTHEST_M`].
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
pub(crate) fn nearest(number: f32) -> Option<i32> {
    number
        .is_finite()
        .then(|| (number + 0.5_f32.copysign(number)) as i32)
}

/// As whom a life is lived.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Character {
    /// Which of the kits that his place brought into the match he wears.
    pub kit: Kit,
    /// Whose man he is. His place is in this side's team ([`Side::team`]).
    pub side: Side,
    /// What he goes by, in the table of names. Where the tables have none his place keeps the name it came with.
    pub name: NameRow,
}

impl Character {
    fn encode(self) -> [u8; CHARACTER_BYTES] {
        [self.kit.0 | self.side.get() << Kit::BITS, self.name.get()]
    }

    fn decode([worn, name]: [u8; CHARACTER_BYTES]) -> Option<Character> {
        Some(Character {
            kit: Kit::new(worn & ((1 << Kit::BITS) - 1))?,
            side: Side::new(worn >> Kit::BITS)?,
            name: NameRow::new(name)?,
        })
    }
}

/// One of the mission's own traps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trap {
    /// Where it lies on the ground once it is laid.
    pub point: PointRow,
    /// Whom it does not catch.
    pub spares: Sides,
}

impl Trap {
    fn encode(self) -> [u8; TRAP_BYTES] {
        let [low, high] = self.point.get().to_le_bytes();
        [low, high, self.spares.bits()]
    }

    fn decode([low, high, spares]: [u8; TRAP_BYTES]) -> Option<Trap> {
        Some(Trap {
            point: PointRow::new(u16::from_le_bytes([low, high]))?,
            spares: Sides::of(spares),
        })
    }
}

/// The number of a place's kit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kit(u8);

impl Kit {
    /// The kits a place brings.
    pub const ALL: [Kit; 3] = [Kit(0), Kit(1), Kit(2)];
    const BITS: u32 = 2;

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

impl Swing {
    fn encode(self) -> [u8; SWING_BYTES] {
        let mut out = [0; SWING_BYTES];
        let (points, rest) = out.split_at_mut(3 * POINT_BYTES);
        for (out, point) in points.chunks_exact_mut(POINT_BYTES).zip([self.hinge, self.shut, self.open]) {
            out.copy_from_slice(&point.encode());
        }
        rest.copy_from_slice(&[self.high, self.model as u8]);
        out
    }

    fn decode(bytes: &[u8]) -> Option<Swing> {
        let (points, rest) = bytes.split_at_checked(3 * POINT_BYTES)?;
        let mut points = points.chunks_exact(POINT_BYTES).map(|bytes| bytes.try_into().ok().map(Point::decode));
        let &[high, model] = rest else {
            return None;
        };
        Some(Swing {
            hinge: points.next()??,
            shut: points.next()??,
            open: points.next()??,
            high,
            model: *LeafModel::ALL.get(usize::from(model))?,
        })
    }
}

impl Door {
    fn encode(self) -> [u8; DOOR_BYTES] {
        let mut out = [0; DOOR_BYTES];
        let (is, leaves) = out.split_at_mut(1);
        is[0] = u8::from(self.starts_open) * STARTS_OPEN + u8::from(self.second.is_some()) * DOUBLE;
        for (out, leaf) in leaves.chunks_exact_mut(SWING_BYTES).zip(self.leaves()) {
            out.copy_from_slice(&leaf.encode());
        }
        out
    }

    fn decode(bytes: [u8; DOOR_BYTES]) -> Option<Door> {
        let (&is, leaves) = bytes.split_first()?;
        if is & !(STARTS_OPEN | DOUBLE) != 0 {
            return None;
        }
        let (first, second) = leaves.split_at_checked(SWING_BYTES)?;
        let second = if is & DOUBLE != 0 {
            Some(Swing::decode(second)?)
        } else if second.iter().all(|&byte| byte == 0) {
            None
        } else {
            return None;
        };
        Some(Door { leaf: Swing::decode(first)?, second, starts_open: is & STARTS_OPEN != 0 })
    }
}

impl Sound {
    fn encode(self) -> [u8; SOUND_BYTES] {
        let [low, high] = self.point.get().to_le_bytes();
        [low, high, self.kind.number()]
    }

    fn decode([low, high, kind]: [u8; SOUND_BYTES]) -> Option<Sound> {
        Some(Sound {
            point: PointRow::new(u16::from_le_bytes([low, high]))?,
            kind: SoundKind::of(kind)?,
        })
    }
}

impl Scenery {
    fn encode(self) -> [u8; SCENERY_BYTES] {
        let [low, high] = self.point.get().to_le_bytes();
        let starts = if self.starts_second { STARTS_SECOND } else { 0 };
        [low, high, self.kind.number() | starts]
    }

    fn decode([low, high, what]: [u8; SCENERY_BYTES]) -> Option<Scenery> {
        Some(Scenery {
            point: PointRow::new(u16::from_le_bytes([low, high]))?,
            kind: SceneryKind::of(what & !STARTS_SECOND)?,
            starts_second: what & STARTS_SECOND != 0,
        })
    }
}

impl Blast {
    fn encode(self) -> [u8; BLAST_BYTES] {
        let (range_dm, damage) = match self.harm {
            Harm::Harmless => (0, 0),
            Harm::Hurts { range_dm, damage } => (range_dm.get(), damage.get()),
        };
        let [[a, b], [c, d], [e, f]] = [self.point.get(), range_dm, damage].map(u16::to_le_bytes);
        [a, b, c, d, e, f]
    }

    fn decode([a, b, c, d, e, f]: [u8; BLAST_BYTES]) -> Option<Blast> {
        let [point, range_dm, damage] = [[a, b], [c, d], [e, f]].map(u16::from_le_bytes);
        let harm = match (NonZeroU16::new(range_dm), NonZeroU16::new(damage)) {
            (None, None) => Harm::Harmless,
            (Some(range_dm), Some(damage)) => Harm::Hurts { range_dm, damage },
            _ => return None,
        };
        Some(Blast { point: PointRow::new(point)?, harm })
    }
}

/// The bodies of a match, its points and characters, one of each at least, its mission's traps and
/// sounds, each at one of the points, the motions of its men and the shots of its scenes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tables {
    layout: Layout,
    bodies: Places,
    points: Rows<Point, { PointRow::COUNT }>,
    characters: Rows<Character, { CharacterRow::COUNT }>,
    names: Rows<ShownName, NAMES>,
    traps: Rows<Trap, { TRAPS as usize }>,
    sounds: Rows<Sound, { SOUNDS as usize }>,
    blasts: Rows<Blast, { BLASTS as usize }>,
    doors: Rows<Door, { DOORS as usize }>,
    motions: Rows<Motion, { MOTIONS as usize }>,
    shots: Rows<Shot, { SHOTS as usize }>,
    scenery: Rows<Scenery, { SCENERY as usize }>,
    lights: Rows<LightRow, { LIGHTS as usize }>,
    player_rows: Option<NonZeroU8>,
}

/// How many players the rule keeps sums for, each by his rank among the players' places.
pub const RANKED_PLAYERS: usize = 4;

impl Tables {
    fn none() -> Tables {
        Tables {
            layout: Layout::NOW,
            bodies: Places::default(),
            points: Rows::none(),
            characters: Rows::none(),
            names: Rows::none(),
            traps: Rows::none(),
            sounds: Rows::none(),
            blasts: Rows::none(),
            doors: Rows::none(),
            motions: Rows::none(),
            shots: Rows::none(),
            scenery: Rows::none(),
            lights: Rows::none(),
            player_rows: None,
        }
    }

    /// Tables of these bodies and rows, the rows numbered from 0 as they stand. None if there are no
    /// points or no characters, more of either than a [`Life`] can name, more traps than [`TRAPS`], or
    /// one at a point that is not there.
    pub fn of(
        bodies: Places,
        points: &[Point],
        characters: &[Character],
        traps: &[Trap],
    ) -> Option<Tables> {
        let mut tables = Tables::none().of_bodies(bodies);
        for &point in points {
            tables.points.add(point)?;
        }
        for &character in characters {
            tables.characters.add(character)?;
        }
        for &trap in traps {
            tables.point(trap.point)?;
            tables.traps.add(trap)?;
        }
        (!points.is_empty() && !characters.is_empty()).then_some(tables)
    }

    /// These tables with the names that the characters go by. None if there are more than [`NAMES`], or a character
    /// goes by a row that they do not have.
    pub fn with_names(mut self, names: &[ShownName]) -> Option<Tables> {
        self.names = Rows::none();
        for &name in names {
            self.names.add(name)?;
        }
        names_cover(names_needed(self.characters.all().iter().copied()), names.len()).then_some(self)
    }

    /// These tables with the mission's sounds. None if there are more than [`SOUNDS`], or one at a point that is
    /// not there.
    pub fn with_sounds(mut self, sounds: &[Sound]) -> Option<Tables> {
        self.sounds = Rows::none();
        for &sound in sounds {
            self.point(sound.point)?;
            self.sounds.add(sound)?;
        }
        Some(self)
    }

    /// These tables with the mission's blasts. None if there are more than [`BLASTS`], or one at a point that is
    /// not there.
    pub fn with_blasts(mut self, blasts: &[Blast]) -> Option<Tables> {
        self.blasts = Rows::none();
        for &blast in blasts {
            self.point(blast.point)?;
            self.blasts.add(blast)?;
        }
        Some(self)
    }

    /// These tables with the mission's doors. None if there are more than [`DOORS`].
    pub fn with_doors(mut self, doors: &[Door]) -> Option<Tables> {
        self.doors = Rows::none();
        for &door in doors {
            self.doors.add(door)?;
        }
        Some(self)
    }

    /// These tables with the motions of the mission's men. None if there are more than [`MOTIONS`].
    pub fn with_motions(mut self, motions: &[Motion]) -> Option<Tables> {
        self.motions = Rows::none();
        for &motion in motions {
            self.motions.add(motion)?;
        }
        Some(self)
    }

    /// These tables with the shots of the mission's short scenes. None if there are more than [`SHOTS`], or one at a
    /// point that is not there.
    pub fn with_shots(mut self, shots: &[Shot]) -> Option<Tables> {
        self.shots = Rows::none();
        for &shot in shots {
            shot.points().all(|point| self.point(point).is_some()).then(|| self.shots.add(shot))??;
        }
        Some(self)
    }

    /// These tables with the mission's scenery. None if there are more rows than [`SCENERY`], or one at a point that
    /// is not there.
    pub fn with_scenery(mut self, scenery: &[Scenery]) -> Option<Tables> {
        self.scenery = Rows::none();
        for &row in scenery {
            self.point(row.point)?;
            self.scenery.add(row)?;
        }
        let hurt = scenery.iter().filter(|row| row.kind.hit_box().is_some()).count();
        (hurt <= HIT_THINGS).then_some(())?;
        Some(self)
    }

    /// These tables with the lights of the mission's sky, the one it begins with first. None if there are more than
    /// [`LIGHTS`].
    pub fn with_lights(mut self, lights: &[LightRow]) -> Option<Tables> {
        self.lights = Rows::none();
        for &light in lights {
            self.lights.add(light)?;
        }
        Some(self)
    }

    /// The same rows in a match with these bodies.
    pub fn of_bodies(self, bodies: Places) -> Tables {
        Tables { bodies, ..self }
    }

    /// How the rule's state is laid out in the worlds of the match.
    /// The same tables, saying that the players share `rows` rows of the points, from the one that the rule names
    /// ([`State::players_from`](crate::State::players_from)). None for no rows, more than a match has places, or more
    /// than the table has points.
    pub fn with_player_rows(self, rows: u8) -> Option<Tables> {
        let player_rows = Some(players_rows(rows, self.points.all().len())?);
        Some(Tables { player_rows, ..self })
    }

    /// How many rows the players share; none where the tables lay none for them.
    pub fn player_rows(&self) -> Option<NonZeroU8> {
        self.player_rows
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Which player of the mission has this place, counted from 0 in the order of the places; none for a body's place
    /// and for one after the [`RANKED_PLAYERS`]th.
    pub fn player_rank(&self, place: Place) -> Option<usize> {
        let is_player = |place: Place| !self.bodies().contains(place);
        let before = (0..place.get()).filter_map(Place::new).filter(|&before| is_player(before)).count();
        (is_player(place) && before < RANKED_PLAYERS).then_some(before)
    }

    /// The places whose lives the match server gives out. Whoever is at any other is a player.
    pub fn bodies(&self) -> Places {
        self.bodies
    }

    /// What `life` names; none if a row of it is not there.
    pub fn rows(&self, life: Life) -> Option<(Point, Character)> {
        let character = self.character(life.character)?;
        Some((self.point(life.point)?, character))
    }

    /// None if the match has fewer.
    pub fn character(&self, row: CharacterRow) -> Option<Character> {
        self.characters.all().get(usize::from(row.get())).copied()
    }

    /// The row of the character that is just this; none if the match has no such one.
    pub fn row_of(&self, character: Character) -> Option<CharacterRow> {
        let row = self.characters.all().iter().position(|&one| one == character)?;
        CharacterRow::new(u8::try_from(row).ok()?)
    }

    /// What `character` goes by; none where the tables have no names.
    pub fn name(&self, row: NameRow) -> Option<ShownName> {
        self.names.all().get(usize::from(row.get())).copied()
    }

    /// The row of the table of names that holds `name`.
    pub fn name_row(&self, name: ShownName) -> Option<NameRow> {
        let row = self.names.all().iter().position(|&one| one == name)?;
        NameRow::new(u8::try_from(row).ok()?)
    }

    /// The names in the order of their rows.
    pub fn names(&self) -> impl Iterator<Item = ShownName> + '_ {
        self.names.all().iter().copied()
    }

    /// Where `trap` lies once it is laid, and whom it lets pass; none if the mission has fewer.
    pub fn trap(&self, trap: TrapRow) -> Option<(Point, Sides)> {
        let Trap { point, spares } = *self.traps.all().get(usize::from(trap.get()))?;
        Some((self.point(point)?, spares))
    }

    /// Where `sound` is heard from, and what it is; none if the mission has fewer.
    pub fn sound(&self, sound: SoundRow) -> Option<(Point, SoundKind)> {
        let Sound { point, kind } = *self.sounds.all().get(usize::from(sound.get()))?;
        Some((self.point(point)?, kind))
    }

    /// Where `row` of the scenery is, and what it is; none if the mission has fewer.
    pub fn scenery(&self, row: SceneryRow) -> Option<(Point, Scenery)> {
        let scenery = *self.scenery.all().get(usize::from(row.get()))?;
        Some((self.point(scenery.point)?, scenery))
    }

    /// Where `blast` goes off and what it does there; none if the mission has fewer.
    pub fn blast(&self, blast: BlastRow) -> Option<(Point, Harm)> {
        let Blast { point, harm } = *self.blasts.all().get(usize::from(blast.get()))?;
        Some((self.point(point)?, harm))
    }

    /// None if the mission has fewer.
    pub fn motion(&self, motion: MotionRow) -> Option<Motion> {
        self.motions.all().get(usize::from(motion.get())).copied()
    }

    /// The clips that its men can be seen to play under their motions, the twins of the named ones too
    /// ([`twins`](crate::twins)). It reads the list of clips for each, so whoever asks often keeps the answer.
    pub fn motion_clips(&self) -> ClipSlots {
        with_twins(self.motions.all().iter().flat_map(|motion| motion.clips()))
    }

    /// None if the mission has fewer.
    pub fn door(&self, door: DoorRow) -> Option<Door> {
        self.doors.all().get(usize::from(door.get())).copied()
    }

    /// None if the mission has fewer.
    pub fn shot(&self, shot: ShotRow) -> Option<Shot> {
        self.shots.all().get(usize::from(shot.get())).copied()
    }

    /// None if the match has fewer.
    pub fn light(&self, light: LightIndex) -> Option<LightRow> {
        self.lights.all().get(usize::from(light.get())).copied()
    }

    pub fn point(&self, row: PointRow) -> Option<Point> {
        self.points.all().get(usize::from(row.get())).copied()
    }

    /// Hands the bytes of the tables' run to `out`, piece by piece.
    pub fn write(&self, mut out: impl FnMut(&[u8])) {
        out(&[TAG, HEAD as u8, self.layout.number()]);
        out(&self.bodies.encode());
        for points in self.points.all().chunks(an_entry(POINT_BYTES)) {
            out(&[POINTS, (points.len() * POINT_BYTES) as u8]);
            points.iter().for_each(|point| out(&point.encode()));
        }
        let characters = self.characters.all();
        out(&[CHARACTERS, (characters.len() * CHARACTER_BYTES) as u8]);
        for character in characters {
            out(&character.encode());
        }
        for name in self.names.all() {
            out(&[A_NAME, name.as_bytes().len() as u8]);
            out(name.as_bytes());
        }
        let traps = self.traps.all();
        if !traps.is_empty() {
            out(&[MISSIONS_TRAPS, (traps.len() * TRAP_BYTES) as u8]);
            traps.iter().for_each(|trap| out(&trap.encode()));
        }
        let sounds = self.sounds.all();
        if !sounds.is_empty() {
            out(&[SOUNDS_THERE, (sounds.len() * SOUND_BYTES) as u8]);
            sounds.iter().for_each(|sound| out(&sound.encode()));
        }
        let blasts = self.blasts.all();
        if !blasts.is_empty() {
            out(&[BLASTS_THERE, (blasts.len() * BLAST_BYTES) as u8]);
            blasts.iter().for_each(|blast| out(&blast.encode()));
        }
        for doors in self.doors.all().chunks(an_entry(DOOR_BYTES)) {
            out(&[THE_DOORS, (doors.len() * DOOR_BYTES) as u8]);
            doors.iter().for_each(|door| out(&door.encode()));
        }
        for motions in self.motions.all().chunks(an_entry(Motion::BYTES)) {
            out(&[MENS_MOTIONS, (motions.len() * Motion::BYTES) as u8]);
            motions.iter().for_each(|motion| out(&motion.encode()));
        }
        for shot in self.shots.all() {
            let bytes = shot.encode();
            out(&[A_SHOT, bytes.all().len() as u8]);
            out(bytes.all());
        }
        if let Some(rows) = self.player_rows {
            out(&[PLAYERS_ROWS, 1, rows.get()]);
        }
        let scenery = self.scenery.all();
        if !scenery.is_empty() {
            out(&[THE_SCENERY, (scenery.len() * SCENERY_BYTES) as u8]);
            scenery.iter().for_each(|row| out(&row.encode()));
        }
        for light in self.lights.all() {
            out(&[A_LIGHT, LightRow::BYTES as u8]);
            out(&light.encode());
        }
    }

    /// The tables whose run `block` begins with, and what follows it; none if it begins with none.
    pub fn read(block: &[u8]) -> Option<(Tables, &[u8])> {
        let mut tables = Tables::none();
        let (layout, bodies, player_rows, rest) = walk(block, |row| match row {
            Row::Point(point) => tables.points.add(point),
            Row::Character(character) => tables.characters.add(character),
            Row::Name(name) => tables.names.add(name),
            Row::Trap(trap) => tables.traps.add(trap),
            Row::Sound(sound) => tables.sounds.add(sound),
            Row::Blast(blast) => tables.blasts.add(blast),
            Row::Door(door) => tables.doors.add(door),
            Row::Motion(motion) => tables.motions.add(motion),
            Row::Shot(shot) => tables.shots.add(shot),
            Row::Scenery(row) => tables.scenery.add(row),
            Row::Light(light) => tables.lights.add(light),
        })?;
        Some((Tables { layout, bodies, player_rows, ..tables }, rest))
    }

    /// The layout of the run that `block` begins with, when this build cannot read it: the number that its writer's
    /// build had. None where `block` begins with no run, or with one of [`Layout::NOW`].
    pub fn unread_layout(block: &[u8]) -> Option<u8> {
        let (head, _) = entry(block, TAG)?;
        head.first().copied().filter(|&number| Layout::of(number).is_none())
    }

    /// What follows the run that `block` begins with, for whoever has no room for the tables; none
    /// where [`read`](Self::read) finds none.
    pub fn skip(block: &[u8]) -> Option<&[u8]> {
        walk(block, |_| Some(())).map(|(.., rest)| rest)
    }
}

/// A row of one of the tables' run.
enum Row {
    Point(Point),
    Character(Character),
    Name(ShownName),
    Trap(Trap),
    Sound(Sound),
    Blast(Blast),
    Door(Door),
    Motion(Motion),
    Shot(Shot),
    Scenery(Scenery),
    Light(LightRow),
}

/// Hands on the rows of the run that `block` begins with, and gives its layout, its bodies, how many rows its players
/// share and what follows it.
/// None if it begins with no run, or as soon as a row is not taken.
fn walk(
    block: &[u8],
    mut take: impl FnMut(Row) -> Option<()>,
) -> Option<(Layout, Places, Option<NonZeroU8>, &[u8])> {
    let (head, rest) = entry(block, TAG)?;
    let (&layout, bodies) = head.split_first()?;
    let layout = Layout::of(layout)?;
    let bodies = Places::decode(bodies.try_into().ok()?)?;
    let (count, rest) = long(rest, POINTS, |bytes| take(Row::Point(Point::decode(bytes))))?;
    let (characters, mut rest) = entry(rest, CHARACTERS)?;
    let characters = rows::<CHARACTER_BYTES>(characters, CharacterRow::COUNT as u8)?;
    if !(1..=PointRow::COUNT).contains(&count) {
        return None;
    }
    // The names that the characters go by, at least.
    let mut needed = 0;
    for &bytes in characters {
        let one = Character::decode(bytes)?;
        needed = needed.max(names_needed([one]));
        take(Row::Character(one))?;
    }
    let mut names = 0;
    while rest.first() == Some(&A_NAME) {
        let (bytes, after) = entry(rest, A_NAME)?;
        names += 1;
        take(Row::Name(ShownName::of_bytes(bytes)?))?;
        rest = after;
    }
    if !names_cover(needed, names) {
        return None;
    }
    if let Some((bytes, after)) = entry(rest, MISSIONS_TRAPS) {
        for &bytes in rows::<TRAP_BYTES>(bytes, TRAPS)? {
            let one = Trap::decode(bytes)?;
            (usize::from(one.point.get()) < count).then_some(())?;
            take(Row::Trap(one))?;
        }
        rest = after;
    } else if rest.first() == Some(&MISSIONS_TRAPS) {
        return None;
    }
    if let Some((bytes, after)) = entry(rest, SOUNDS_THERE) {
        for &bytes in rows::<SOUND_BYTES>(bytes, SOUNDS)? {
            let one = Sound::decode(bytes)?;
            (usize::from(one.point.get()) < count).then_some(())?;
            take(Row::Sound(one))?;
        }
        rest = after;
    } else if rest.first() == Some(&SOUNDS_THERE) {
        return None;
    }
    if let Some((bytes, after)) = entry(rest, BLASTS_THERE) {
        for &bytes in rows::<BLAST_BYTES>(bytes, BLASTS)? {
            let one = Blast::decode(bytes)?;
            (usize::from(one.point.get()) < count).then_some(())?;
            take(Row::Blast(one))?;
        }
        rest = after;
    } else if rest.first() == Some(&BLASTS_THERE) {
        return None;
    }
    let (doors, rest) = long(rest, THE_DOORS, |bytes| take(Row::Door(Door::decode(bytes)?)))?;
    if doors > usize::from(DOORS) {
        return None;
    }
    let (motions, rest) = long(rest, MENS_MOTIONS, |bytes| take(Row::Motion(Motion::decode(bytes)?)))?;
    if motions > usize::from(MOTIONS) {
        return None;
    }
    let (mut shots, mut rest) = (0, rest);
    while rest.first() == Some(&A_SHOT) {
        let (bytes, after) = entry(rest, A_SHOT)?;
        let one = Shot::decode(bytes)?;
        shots += 1;
        (shots <= SHOTS && one.points().all(|point| usize::from(point.get()) < count)).then_some(())?;
        take(Row::Shot(one))?;
        rest = after;
    }
    let mut player_rows = None;
    if rest.first() == Some(&PLAYERS_ROWS) {
        let (bytes, after) = entry(rest, PLAYERS_ROWS)?;
        let &[rows] = bytes else {
            return None;
        };
        player_rows = Some(players_rows(rows, count)?);
        rest = after;
    }
    if let Some((bytes, after)) = entry(rest, THE_SCENERY) {
        for &bytes in rows::<SCENERY_BYTES>(bytes, SCENERY)? {
            let one = Scenery::decode(bytes)?;
            (usize::from(one.point.get()) < count).then_some(())?;
            take(Row::Scenery(one))?;
        }
        rest = after;
    } else if rest.first() == Some(&THE_SCENERY) {
        return None;
    }
    let mut lights = 0;
    while rest.first() == Some(&A_LIGHT) {
        let (bytes, after) = entry(rest, A_LIGHT)?;
        lights += 1;
        (lights <= LIGHTS).then_some(())?;
        take(Row::Light(LightRow::decode(bytes)?))?;
        rest = after;
    }
    Some((layout, bodies, player_rows, rest))
}

/// Whether a table of so many names has the name of each of these characters. A table without names says nothing
/// of them: every place keeps its own.
fn names_cover(needed: usize, names: usize) -> bool {
    names == 0 || needed <= names
}

/// The rows that the table of names of these characters has to have.
fn names_needed(characters: impl IntoIterator<Item = Character>) -> usize {
    characters.into_iter().map(|one| usize::from(one.name.get()) + 1).max().unwrap_or(0)
}

/// A run of players' rows: at least one, a player's each at most, and all of them points of the table.
fn players_rows(rows: u8, points: usize) -> Option<NonZeroU8> {
    let fits = rows <= PLACES && usize::from(rows) <= points;
    NonZeroU8::new(rows).filter(|_| fits)
}

/// Hands on the rows of the entries of this tag that `block` begins with, each entry full but the last, and gives their
/// number and what follows them. None if one is empty or cut in a row, or as soon as a row is not taken.
fn long<const BYTES: usize>(
    block: &[u8],
    tag: u8,
    mut row: impl FnMut([u8; BYTES]) -> Option<()>,
) -> Option<(usize, &[u8])> {
    let (mut count, mut rest) = (0, block);
    while rest.first() == Some(&tag) {
        let (bytes, after) = entry(rest, tag)?;
        let (rows, half) = bytes.as_chunks::<BYTES>();
        let the_last_was_full = count % an_entry(BYTES) == 0;
        if !the_last_was_full || rows.is_empty() || !half.is_empty() {
            return None;
        }
        for &bytes in rows {
            row(bytes)?;
        }
        count += rows.len();
        rest = after;
    }
    Some((count, rest))
}

/// The rows of an entry that has from one to `most` of them; none of one that has not, or is cut in a row.
fn rows<const BYTES: usize>(entry: &[u8], most: u8) -> Option<&[[u8; BYTES]]> {
    let (rows, cut) = entry.as_chunks::<BYTES>();
    (cut.is_empty() && (1..=usize::from(most)).contains(&rows.len())).then_some(rows)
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
    use match_place::Place;

    use super::*;

    #[test]
    fn a_blasts_harm_goes_through_the_options_and_half_a_harm_is_refused() {
        let hurts = Blast { point: PointRow::default(), harm: Harm::hurts(10.0, 130).unwrap() };
        assert_eq!(hurts.encode(), [0, 0, 100, 0, 130, 0]);
        for blast in [hurts, Blast::default()] {
            assert_eq!(Blast::decode(blast.encode()), Some(blast));
        }
        for half in [[0, 0, 100, 0, 0, 0], [0, 0, 0, 0, 1, 0]] {
            assert_eq!(Blast::decode(half), None);
        }
    }
    use core::num::NonZeroU16;

    use crate::motions::{ClipSlot, During, Grip, HandThing, HandTimes, InHand, LeftHand, Part, Played, RowGun};
    use crate::shots::{Beside, Eye, Height, Lens, Look, Way};

    fn point(x: f32, yaw: f32) -> Point {
        Point::at([x, 12.5, -80.0], yaw).unwrap()
    }

    fn character(kit: u8, side: u8) -> Character {
        Character {
            kit: Kit::new(kit).unwrap(),
            side: Side::new(side).unwrap(),
            name: NameRow::default(),
        }
    }

    fn trap(point: usize, spares: &[u8]) -> Trap {
        Trap {
            point: PointRow::new(point as u16).unwrap(),
            spares: spares.iter().filter_map(|&side| Side::new(side)).collect(),
        }
    }

    fn bodies() -> Places {
        [1, 9, 19].into_iter().filter_map(Place::new).collect()
    }

    fn tables(points: usize, characters: usize, traps: usize) -> Option<Tables> {
        let last_point = points.saturating_sub(1);
        let points: Vec<Point> = (0..points).map(|n| point(n as f32 / 2.0, 0.0)).collect();
        let characters: Vec<Character> = (0..characters as u8)
            .map(|n| character(n % 3, n % 8))
            .collect();
        let traps: Vec<Trap> = (0..traps)
            .map(|n| trap(last_point - n.min(last_point), &[n as u8 % 8, 3]))
            .collect();
        Tables::of(bodies(), &points, &characters, &traps)
    }

    fn run(tables: &Tables) -> Vec<u8> {
        let mut bytes = Vec::new();
        tables.write(|piece| bytes.extend_from_slice(piece));
        bytes
    }

    #[test]
    fn a_life_has_the_rows_it_names_or_none() {
        let points = [point(1.0, 0.0), point(31.5, 1.0)];
        let characters = [character(0, 7), character(1, 0), character(2, 3)];
        let tables = Tables::of(bodies(), &points, &characters, &[]).unwrap();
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
        for (points, characters, traps) in [(1, 1, 0), (1024, 64, 24)] {
            assert!(tables(points, characters, traps).is_some());
        }
        for (points, characters, traps) in [(0, 1, 0), (1, 0, 0), (1, 65, 0), (1, 1, 25)] {
            assert_eq!(tables(points, characters, traps), None);
        }
        let too_many = vec![point(0.0, 0.0); 1025];
        assert_eq!(Tables::of(bodies(), &too_many, &[character(0, 0)], &[]), None);
    }

    #[test]
    fn a_trap_has_its_point_and_its_sides_or_there_is_no_table() {
        let points = [point(1.0, 0.0), point(31.5, 1.0)];
        let of = |traps: &[Trap]| Tables::of(bodies(), &points, &[character(0, 0)], traps);
        let tables = of(&[trap(1, &[]), trap(0, &[0, 7])]).unwrap();
        let row = |n: u8| tables.trap(TrapRow::new(n).unwrap());
        assert_eq!(row(0), Some((points[1], Sides::default())));
        assert_eq!(row(2), None);
        let (at, spares) = row(1).unwrap();
        assert_eq!(at, points[0]);
        for side in (0..Side::COUNT).filter_map(Side::new) {
            assert_eq!(spares.contains(side), [0, 7].contains(&side.get()));
        }
        assert_eq!(of(&[trap(2, &[])]), None);
    }

    fn part(clip: u8, ms: u16) -> Part {
        Part { clip: ClipSlot::new(clip).unwrap(), ms }
    }

    /// Played once, held with a way in and out, held with neither.
    fn motions() -> [Motion; 3] {
        let held = |during, into, out| Motion {
            during,
            left: LeftHand::Free,
            times: HandTimes { leaves: 700, back: NonZeroU16::new(60_000) },
            played: Played::Held { into, held: ClipSlot::new(2).unwrap(), out },
            ..Motion::default()
        };
        [
            Motion {
                left: LeftHand::Free,
                gun: RowGun::Away,
                thing: Some(InHand { thing: HandThing::Bottle, grip: Grip::UnderPalm, between: Some((8, 14)) }),
                played: Played::Once(part(0, 1_500)),
                ..Motion::default()
            },
            held(During::Crouches, Some(part(1, 1_000)), Some(part(215, 800))),
            held(During::Walks, None, None),
        ]
    }

    #[test]
    fn the_clips_of_its_motions_are_those_of_every_part() {
        let clips = tables(1, 1, 0).unwrap().with_motions(&motions()).unwrap().motion_clips();
        assert!(clips.iter().map(ClipSlot::get).eq([0, 1, 2, 215]));
        assert_eq!(tables(1, 1, 0).unwrap().motion_clips().iter().next(), None);
    }

    #[test]
    fn a_table_of_motions_has_no_more_than_a_command_can_name() {
        let rows = vec![motions()[0]; usize::from(MOTIONS)];
        let full = tables(1, 1, 0).unwrap().with_motions(&rows).unwrap();
        assert_eq!(full.motion(MotionRow::new(MOTIONS - 1).unwrap()), Some(rows[0]));
        assert_eq!(tables(1, 1, 0).unwrap().motion(MotionRow::new(0).unwrap()), None);
        assert_eq!(full.with_motions(&[rows.as_slice(), &rows[..1]].concat()), None);
    }

    /// The bytes the exe patch, srp-validate and the server agree on.
    #[test]
    fn the_options_bytes_are_these() {
        let mut points = vec![point(0.0, 0.0); 36];
        points.push(Point::at([1.0, -0.02, 300.0], -TAU / 4.0).unwrap());
        let tables = Tables::of(
            bodies(),
            &points,
            &[character(0, 0), character(2, 5)],
            &[trap(36, &[0, 5]), trap(1, &[])],
        )
        .unwrap();
        let bell = Sound { point: PointRow::new(36).unwrap(), kind: SoundKind::Bell };
        let tables = tables.with_sounds(&[bell]).unwrap().with_motions(&motions()).unwrap();
        let run = run(&tables);
        assert_eq!(run[..8], [14, 4, 54, 0b10, 0b10, 0b1000, 15, 252]);
        let after_the_full_entry = [
            [15, 7].as_slice(),
            &[50, 0, 0xFF, 0xFF, 0x98, 0x3A, 0xC0],
            &[22, 4, 0, 0, 0x16, 0],
            &[17, 6, 36, 0, 0x21, 1, 0, 0],
            &[18, 3, 36, 0, 1],
            &[19, 39, 0x10, 0, 0xFE, 0xDC, 5, 0xFF, 8, 14, 0, 0, 0, 0, 2],
            &[14, 2, 1, 0xE8, 3, 215, 0x20, 3, 0xBC, 2, 0x60, 0xEA, 0],
            &[13, 2, 0xFF, 0, 0, 0xFF, 0, 0, 0xBC, 2, 0x60, 0xEA, 0],
        ];
        assert_eq!(run[8 + 252..], after_the_full_entry.concat());
    }

    #[test]
    fn tables_come_back_from_their_run_with_what_follows_it() {
        for (points, characters, traps) in [
            (1, 1, 0),
            (35, 2, 1),
            (36, 3, 0),
            (37, 64, 24),
            (1024, 64, 24),
        ] {
            let tables = tables(points, characters, traps).unwrap();
            let sounding = tables.clone().with_sounds(&[Sound::default(); SOUNDS as usize]).unwrap();
            let moving = [1, 31, 32, 127].map(|count| {
                let motions: Vec<Motion> = motions().into_iter().cycle().take(count).collect();
                sounding.clone().with_motions(&motions).unwrap()
            });
            for tables in [tables, sounding].into_iter().chain(moving) {
                let block = [run(&tables), vec![5, 1, 9]].concat();
                assert_eq!(Tables::skip(&block), Some(&[5, 1, 9][..]));
                assert_eq!(Tables::read(&block), Some((tables, &[5, 1, 9][..])));
            }
        }
    }

    /// Every kit of every side has a byte of its own.
    fn shots() -> [Shot; 3] {
        let row = |n| PointRow::new(n).unwrap();
        let lens = |degrees| Lens::new(degrees).unwrap();
        let up = Height::of(1.6).unwrap();
        [
            Shot { eye: Eye::On(Way::through(&[row(2), row(0), row(1)]).unwrap()), look: Look::At(row(1)), lens: [lens(45), lens(30)], film: Default::default() },
            Shot { eye: Eye::By(Beside::of(-2.5, 0.3, up).unwrap()), look: Look::AtMan(up), lens: [lens(25), lens(90)], film: Default::default() },
            Shot::default(),
        ]
    }

    #[test]
    fn the_shots_bytes_are_these_and_come_back() {
        let tables = tables(3, 1, 0).unwrap().with_shots(&shots()).unwrap();
        let bytes = run(&tables);
        let written = [
            20, 12, 45, 30, 0, 1, 0, 0, 2, 0, 0, 0, 1, 0, //
            20, 9, 25, 90, 1, 32, 0, 1, 206, 6, 32, //
            20, 8, 45, 45, 0, 0, 0, 0, 0, 0,
        ];
        assert!(bytes.ends_with(&written), "{bytes:?}");
        let block = [&bytes[..], b"after"].concat();
        assert_eq!(Tables::read(&block), Some((tables.clone(), &b"after"[..])));
        assert_eq!(Tables::skip(&block), Some(&b"after"[..]));
        assert_eq!(tables.shot(ShotRow::new(1).unwrap()), Some(shots()[1]));
        assert_eq!(tables.shot(ShotRow::new(3).unwrap()), None);
    }

    #[test]
    fn a_run_of_another_layout_is_told_by_its_number() {
        let ours = run(&tables(1, 1, 0).unwrap());
        assert_eq!(Tables::unread_layout(&ours), None);
        let mut other = ours.clone();
        other[2] = Layout::NOW.number() - 1;
        assert_eq!(Tables::read(&other), None);
        assert_eq!(Tables::unread_layout(&other), Some(Layout::NOW.number() - 1));
        assert_eq!(Tables::unread_layout(&[TAG + 1, 1, 0]), None);
        assert_eq!(Tables::unread_layout(&[TAG]), None);
    }

    #[test]
    fn a_shot_names_points_that_the_table_has() {
        assert_eq!(tables(2, 1, 0).unwrap().with_shots(&shots()), None);
        let too_many = [Shot::default(); SHOTS as usize + 1];
        assert_eq!(tables(1, 1, 0).unwrap().with_shots(&too_many), None);
        let three_points = run(&tables(3, 1, 0).unwrap().with_shots(&shots()[..1]).unwrap());
        let last = three_points.len() - 2;
        for (at, byte) in [(last, 3), (last - 8, 2), (last - 11, 24)] {
            let mut wrong = three_points.clone();
            wrong[at] = byte;
            assert_eq!(Tables::read(&wrong), None, "byte {at} as {byte}");
        }
    }

    #[test]
    fn a_character_is_its_kit_and_its_side() {
        for (kit, side, byte) in [(0, 0, 0x00), (2, 0, 0x02), (1, 3, 0x0D), (2, 7, 0x1E)] {
            let character = Character { name: NameRow::new(5).unwrap(), ..character(kit, side) };
            assert_eq!(character.encode(), [byte, 5]);
            assert_eq!(Character::decode([byte, 5]), Some(character));
        }
        let read = (0..=u8::MAX).filter_map(|byte| Character::decode([byte, 0]));
        assert_eq!(read.count(), 3 * usize::from(Side::COUNT));
    }

    #[test]
    fn the_names_come_through_the_run_and_each_character_goes_by_one_of_them() {
        let names = ["Вартовий", "Soldier"].map(|name| ShownName::new(name).unwrap());
        let soldier = Character { name: NameRow::new(1).unwrap(), ..character(0, 4) };
        let tables = Tables::of(bodies(), &[point(0.0, 0.0)], &[character(0, 1), soldier], &[]).unwrap();
        assert_eq!(tables.clone().with_names(&names[..1]), None, "the soldier's name is not there");
        let tables = tables.with_names(&names).unwrap();
        let bytes = run(&tables);
        let (read, rest) = Tables::read(&bytes).unwrap();
        assert_eq!((&read, rest), (&tables, &[][..]));
        assert_eq!(read.row_of(soldier), CharacterRow::new(1));
        assert_eq!(read.name(soldier.name), Some(names[1]));
        assert_eq!(read.name_row(names[0]), Some(NameRow::default()));
        let renamed = read.clone().with_names(&[names[1], names[0]]).unwrap();
        assert_eq!(renamed.names().collect::<Vec<_>>(), [names[1], names[0]], "for those who read another language");
        assert_eq!(renamed.row_of(soldier), CharacterRow::new(1), "the rows stay");
    }

    #[test]
    fn what_no_tables_write_is_no_run() {
        let bodies = || vec![14, 4, Layout::NOW.number(), 2, 0, 0];
        let points = |count: usize| [vec![15, (count * 7) as u8], vec![0; count * 7]].concat();
        // each row of one byte here is a character of the first name
        let characters = |rows: &[u8]| {
            let rows: Vec<u8> = rows.iter().flat_map(|&worn| [worn, 0]).collect();
            [&[22, rows.len() as u8], rows.as_slice()].concat()
        };
        let named = |rows: &[u8]| [&[22, rows.len() as u8], rows].concat();
        let a_name = |name: &[u8]| [&[23, name.len() as u8], name].concat();
        let traps = |rows: &[u8]| [&[17, rows.len() as u8], rows].concat();
        let sounds = |rows: &[u8]| [&[18, rows.len() as u8], rows].concat();
        let motions = |rows: &[u8]| [&[19, rows.len() as u8], rows].concat();
        let once = [0, 3, 0xFF, 0xDC, 5, 0xFF, 0, 0];
        for (why, entries) in [
            ("no bodies", vec![points(1), characters(&[0])]),
            (
                "a body at place 20",
                vec![vec![14, 4, Layout::NOW.number(), 0, 0, 0x10], points(1), characters(&[0])],
            ),
            (
                "bodies that are cut",
                vec![vec![14, 3, Layout::NOW.number(), 2, 0], points(1), characters(&[0])],
            ),
            (
                "a layout that is not known",
                vec![vec![14, 4, Layout::NOW.number() + 1, 2, 0, 0], points(1), characters(&[0])],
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
                "a kit that no place has, of side 7",
                vec![bodies(), points(1), characters(&[0x1F])],
            ),
            (
                "a side that no mission has",
                vec![bodies(), points(1), characters(&[0, 0x20])],
            ),
            (
                "half a character",
                vec![bodies(), points(1), named(&[0, 0, 0])],
            ),
            (
                "a name row that no table has",
                vec![bodies(), points(1), named(&[0, 64])],
            ),
            (
                "a character whose name the names do not have",
                vec![bodies(), points(1), named(&[0, 1]), a_name(b"Guard")],
            ),
            (
                "an empty name",
                vec![bodies(), points(1), characters(&[0]), a_name(b"")],
            ),
            (
                "a name that is no UTF-8",
                vec![bodies(), points(1), characters(&[0]), a_name(&[0xFF])],
            ),
            (
                "a name with a zero",
                vec![bodies(), points(1), characters(&[0]), a_name(b"a\0")],
            ),
            (
                "a name too long",
                vec![bodies(), points(1), characters(&[0]), a_name(&[b'n'; 64])],
            ),
            (
                "an entry of no trap",
                vec![bodies(), points(1), characters(&[0]), traps(&[])],
            ),
            (
                "half a trap",
                vec![bodies(), points(1), characters(&[0]), traps(&[0; 4])],
            ),
            (
                "a trap too many",
                vec![bodies(), points(1), characters(&[0]), traps(&[0; 75])],
            ),
            (
                "an entry of no motion",
                vec![bodies(), points(1), characters(&[0]), motions(&[])],
            ),
            (
                "a motion after an entry that is not full",
                vec![bodies(), points(1), characters(&[0]), motions(&once), motions(&once)],
            ),
            (
                "a motion too many",
                [vec![bodies(), points(1), characters(&[0])], vec![motions(&once.repeat(31)); 4], vec![motions(&once.repeat(4))]].concat(),
            ),
            (
                "a motion under what no man does",
                vec![bodies(), points(1), characters(&[0]), motions(&[3, 3, 0xFF, 0, 0, 0xFF, 0, 0])],
            ),
            (
                "a clip past the list's",
                vec![bodies(), points(1), characters(&[0]), motions(&[0, 216, 0xFF, 0, 0, 0xFF, 0, 0])],
            ),
            (
                "a way out of what is played once",
                vec![bodies(), points(1), characters(&[0]), motions(&[0, 3, 0xFF, 0, 0, 1, 0, 0])],
            ),
            (
                "the length of a way in that is not there",
                vec![bodies(), points(1), characters(&[0]), motions(&[4, 3, 0xFF, 1, 0, 0xFF, 0, 0])],
            ),
            (
                "an entry of no sound",
                vec![bodies(), points(1), characters(&[0]), sounds(&[])],
            ),
            (
                "half a sound",
                vec![bodies(), points(1), characters(&[0]), sounds(&[0; 4])],
            ),
            (
                "a sound too many",
                vec![bodies(), points(1), characters(&[0]), sounds(&[0, 0, 1].repeat(usize::from(SOUNDS) + 1))],
            ),
            (
                "a sound that is none",
                vec![bodies(), points(1), characters(&[0]), sounds(&[0, 0, 99])],
            ),
            (
                "a sound at a point that is not there",
                vec![bodies(), points(2), characters(&[0]), sounds(&[2, 0, 1])],
            ),
            (
                "an entry of sounds that is cut",
                vec![bodies(), points(1), characters(&[0]), vec![18, 3, 0]],
            ),
            (
                "a trap at a point that is not there",
                vec![bodies(), points(2), characters(&[0]), traps(&[2, 0, 0])],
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
