//! A door of the map: a leaf that stands shut or open. The server says which it is to be. A door that is to shut
//! waits until nothing stands in its doorway, which every game finds out in its own world alike, so no body is
//! ever inside a shut leaf, whatever the server has heard of where the men stand.

use crate::command::{DOORS, DoorRow};
use crate::state::State;
use crate::tables::{Point, Tables};

/// One of the mission's doors, as the map has it. The map holds its leaf's body twice, in the shut pose and in the
/// open one, and a game lets the body of the pose that the door stands in answer to what meets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Door {
    /// The foot of the hinge the leaf turns about.
    pub hinge: Point,
    /// The middle of the shut leaf's foot, and the leaf's heading there.
    pub shut: Point,
    /// The same of the open leaf.
    pub open: Point,
    /// The leaf's height, in steps of [`Door::HEIGHT_STEP_M`].
    pub high: u8,
    /// How the door stands before the server has said anything of it.
    pub starts_open: bool,
}

impl Door {
    pub const HEIGHT_STEP_M: f32 = 0.02;
    /// A leaf's thickness.
    pub const LEAF_THICK_M: f32 = 0.07;
    /// So long a shutting waits for its doorway.
    pub const WAITS_MS: u32 = 10_000;
    /// How near to the middle line of the shut leaf the feet of a man may be: his capsule's radius, the leaf's half
    /// thickness and a margin.
    const MAN_REACH_M: f32 = 0.46;
    /// The same for a carried thing that lies there, whose body the leaf would push through the floor: the half
    /// diagonal of the battery and the leaf's half thickness.
    const THING_REACH_M: f32 = 0.37;
    /// A man's height: from so far under the doorway he still reaches into it.
    const MAN_HEIGHT_M: f32 = 1.8;
    /// What is this little under the hinge's foot, on a floor that is not level, is still in the doorway.
    const UNDER_FOOT_M: f32 = 0.3;

    /// The box round the leaf in a pose, its middle and its size along each axis: by it a game finds the leaf's
    /// bodies in the map. The leaf goes from the hinge through the middle of its foot to as far again.
    pub fn leaf_box(&self, open: bool) -> ([f32; 3], [f32; 3]) {
        let [x, foot, z] = self.leaf(open).position();
        let [hinge_x, _, hinge_z] = self.hinge.position();
        let (half_x, half_z) = (x - hinge_x, z - hinge_z);
        let half = root(half_x * half_x + half_z * half_z);
        let (along_x, along_z) = if half > 0.0 { (half_x.abs() / half, half_z.abs() / half) } else { (1.0, 0.0) };
        let high = f32::from(self.high) * Self::HEIGHT_STEP_M;
        let size = [
            2.0 * half_x.abs() + along_z * Self::LEAF_THICK_M,
            high,
            2.0 * half_z.abs() + along_x * Self::LEAF_THICK_M,
        ];
        ([x, foot + 0.5 * high, z], size)
    }

    /// The pose's leaf: [`shut`](Self::shut) or [`open`](Self::open).
    pub fn leaf(&self, open: bool) -> Point {
        if open { self.open } else { self.shut }
    }

    fn man_in_the_way(&self, feet: [f32; 3]) -> bool {
        self.stands_in(feet, Self::MAN_REACH_M, Self::MAN_HEIGHT_M)
    }

    fn thing_in_the_way(&self, place: [f32; 3]) -> bool {
        self.stands_in(place, Self::THING_REACH_M, 0.0)
    }

    /// Whether what stands at `at`, `tall` high, comes within `reach` of the shut leaf, seen from above.
    fn stands_in(&self, at: [f32; 3], reach: f32, tall: f32) -> bool {
        let [x, y, z] = at;
        let [hinge_x, floor, hinge_z] = self.hinge.position();
        let [middle_x, _, middle_z] = self.shut.position();
        let top = floor + f32::from(self.high) * Self::HEIGHT_STEP_M;
        if y > top || y + tall < floor - Self::UNDER_FOOT_M {
            return false;
        }
        // from the hinge to the free edge, and how far along it the nearest of the leaf is
        let (along_x, along_z) = (2.0 * (middle_x - hinge_x), 2.0 * (middle_z - hinge_z));
        let length = along_x * along_x + along_z * along_z;
        let part = if length > 0.0 {
            (((x - hinge_x) * along_x + (z - hinge_z) * along_z) / length).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (from_x, from_z) = (x - hinge_x - part * along_x, z - hinge_z - part * along_z);
        from_x * from_x + from_z * from_z < reach * reach
    }
}

/// Where a door's leaf stands: the foot of its hinge, the foot of its free edge, and its height, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    pub hinge: [f32; 3],
    pub edge: [f32; 3],
    pub high: f32,
}

impl Door {
    /// The leaf in a pose.
    pub fn leaf_line(&self, open: bool) -> Leaf {
        let [hinge_x, floor, hinge_z] = self.hinge.position();
        let [middle_x, _, middle_z] = self.leaf(open).position();
        Leaf {
            hinge: [hinge_x, floor, hinge_z],
            edge: [2.0 * middle_x - hinge_x, floor, 2.0 * middle_z - hinge_z],
            high: f32::from(self.high) * Self::HEIGHT_STEP_M,
        }
    }
}

/// What the server says of a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorWord {
    /// It is to be open from now on, and is no longer locked.
    Open,
    /// It is to shut as soon as its doorway is free, and gives that up after [`Door::WAITS_MS`].
    Shut,
    /// It is to shut now, or not at all: inside a short scene nothing waits.
    ShutAtOnce,
    /// It is locked once it is shut. After a shutting that was given up this does nothing.
    Lock,
    Unlock,
}

impl DoorWord {
    pub(crate) fn of(number: u32) -> Option<DoorWord> {
        use DoorWord::{Lock, Open, Shut, ShutAtOnce, Unlock};
        [Open, Shut, ShutAtOnce, Lock, Unlock].into_iter().find(|&word| word as u32 == number)
    }

    /// Whether, said of a door after the `earlier` word, nothing of that one is left.
    pub(crate) fn replaces(self, earlier: DoorWord) -> bool {
        let moves = |word| matches!(word, DoorWord::Shut | DoorWord::ShutAtOnce);
        let locks = |word| matches!(word, DoorWord::Lock | DoorWord::Unlock);
        match self {
            DoorWord::Open => true,
            DoorWord::Shut | DoorWord::ShutAtOnce => moves(earlier) || earlier == DoorWord::Open,
            DoorWord::Lock | DoorWord::Unlock => locks(earlier),
        }
    }
}

/// How a door stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Turned {
    /// It stands as it started, and the server has said nothing that moves it or keeps it.
    #[default]
    AsStarted,
    /// It moved last at `at`, the world's milliseconds, and stands so. At 0: it stands as it started, and the server has
    /// said so.
    Moved { open: bool, at: u32 },
    /// It stands open and is to shut as soon as its doorway is free, unless that is not by `until`. `opened`: when it
    /// last opened; none if it started open.
    Shutting { opened: Option<u32>, until: u32 },
    /// It stands open, a shutting given up. `opened` as of [`Turned::Shutting`].
    Refused { opened: Option<u32> },
}

impl Turned {
    fn open(self, door: &Door) -> bool {
        match self {
            Turned::AsStarted => door.starts_open,
            Turned::Moved { open, .. } => open,
            Turned::Shutting { .. } | Turned::Refused { .. } => true,
        }
    }

    /// When it last moved to where it stands, or, of one that stands open and was to shut, when it opened; none if it
    /// started so.
    fn moved(self) -> Option<u32> {
        match self {
            Turned::Moved { at, .. } => (at > 0).then_some(at),
            Turned::AsStarted => None,
            Turned::Shutting { opened, .. } | Turned::Refused { opened } => opened,
        }
    }

    /// Told to shut, to give that up at `until`.
    fn told_shut(self, door: &Door, until: u32) -> Turned {
        if self.open(door) {
            Turned::Shutting { opened: self.moved(), until }
        } else if self == Turned::AsStarted {
            Turned::Moved { open: false, at: 0 }
        } else {
            self
        }
    }

    /// Told to open at `now`: what was to shut and is told to open stays as it was.
    fn told_open(self, door: &Door, now: u32) -> Turned {
        match self {
            Turned::Shutting { opened, .. } => Turned::Moved { open: true, at: opened.unwrap_or(0) },
            Turned::AsStarted if door.starts_open => Turned::Moved { open: true, at: 0 },
            as_it_is if as_it_is.open(door) => as_it_is,
            _ => Turned::Moved { open: true, at: now },
        }
    }
}

/// What the server has made of a door.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DoorState {
    pub(crate) turned: Turned,
    /// Whether it is locked, which counts while it is shut.
    pub(crate) locked: bool,
}

impl DoorState {
    fn told(self, door: &Door, word: DoorWord, now: u32) -> DoorState {
        let DoorState { turned, locked } = self;
        match word {
            DoorWord::Open => DoorState { turned: turned.told_open(door, now), locked: false },
            DoorWord::Shut => DoorState { turned: turned.told_shut(door, now.saturating_add(Door::WAITS_MS)), locked },
            DoorWord::ShutAtOnce => DoorState { turned: turned.told_shut(door, now), locked },
            DoorWord::Lock if matches!(turned, Turned::Refused { .. }) => self,
            DoorWord::Lock => DoorState { turned, locked: true },
            DoorWord::Unlock => DoorState { turned, locked: false },
        }
    }

    /// Whether a door so has had `word`, or what stands against it for good.
    pub(crate) fn has(self, word: DoorWord) -> bool {
        let refused = matches!(self.turned, Turned::Refused { .. });
        match word {
            DoorWord::Open => refused || matches!(self.turned, Turned::Moved { open: true, .. }),
            DoorWord::Shut | DoorWord::ShutAtOnce => {
                refused || matches!(self.turned, Turned::Shutting { .. } | Turned::Moved { open: false, .. })
            }
            DoorWord::Lock => self.locked || refused,
            DoorWord::Unlock => !self.locked,
        }
    }
}

impl State {
    /// Whether `door` stands open; none for a door the match has not.
    pub fn door_open(&self, tables: &Tables, door: DoorRow) -> Option<bool> {
        Some(self.door_state(door).turned.open(&tables.door(door)?))
    }

    /// Where the leaf of `door` stands now; none for a door the match has not.
    pub fn door_leaf(&self, tables: &Tables, door: DoorRow) -> Option<Leaf> {
        Some(tables.door(door)?.leaf_line(self.door_open(tables, door)?))
    }

    /// Whether `door` is shut and locked; none for a door the match has not.
    pub fn door_locked(&self, tables: &Tables, door: DoorRow) -> Option<bool> {
        Some(self.door_state(door).locked && !self.door_open(tables, door)?)
    }

    /// When `door` last moved, if it has: by it a game draws the leaf's swing.
    pub fn door_moved(&self, door: DoorRow) -> Option<u32> {
        self.door_state(door).turned.moved()
    }

    pub(crate) fn door_state(&self, door: DoorRow) -> DoorState {
        self.doors[usize::from(door.get())]
    }

    /// The server's `word` about `door`. A door that is to shut moves in [`shut_doors`](Self::shut_doors).
    pub(crate) fn tell_door(&mut self, tables: &Tables, now: u32, door: DoorRow, word: DoorWord) {
        if let Some(row) = tables.door(door) {
            self.doors[usize::from(door.get())] = self.door_state(door).told(&row, word, now);
        }
    }

    /// Shuts each door that is to shut and in whose doorway no man stands and no carried thing lies, and gives up the
    /// shutting of one that has waited long enough. The games call it each tick with the feet of whoever is in their
    /// world and with where such a thing is.
    pub fn shut_doors(&mut self, tables: &Tables, now: u32, men: &[[f32; 3]], things: &[[f32; 3]]) {
        for (door, state) in doors().zip(&mut self.doors) {
            let Turned::Shutting { opened, until } = state.turned else { continue };
            let Some(row) = tables.door(door) else { continue };
            let taken = men.iter().any(|&feet| row.man_in_the_way(feet))
                || things.iter().any(|&place| row.thing_in_the_way(place));
            if !taken {
                state.turned = Turned::Moved { open: false, at: now };
            } else if now >= until {
                *state = DoorState { turned: Turned::Refused { opened }, locked: false };
            }
        }
    }
}

/// The square root of a leaf's half width squared, which is under a few metres: Newton's steps, as `core` has none.
fn root(square: f32) -> f32 {
    if square <= 0.0 {
        return 0.0;
    }
    (0..8).fold(square.max(1.0), |root, _| 0.5 * (root + square / root))
}

/// Each door a mission can have.
pub fn doors() -> impl Iterator<Item = DoorRow> {
    (0..DOORS).filter_map(DoorRow::new)
}

#[cfg(test)]
mod tests;
