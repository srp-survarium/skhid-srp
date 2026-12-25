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
    /// How near to the middle line of the shut leaf the feet of a man may be: his capsule's radius, the leaf's half
    /// thickness and a margin.
    const MAN_REACH_M: f32 = 0.46;
    /// The same for a carried thing that lies there, whose body the leaf would push through the floor: the half
    /// diagonal of the battery and the leaf's half thickness.
    const THING_REACH_M: f32 = 0.37;
    /// A man's height: whose feet are so far under the hinge's foot reaches into the doorway.
    const MAN_HEIGHT_M: f32 = 1.8;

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
        if y > top || y + tall < floor - Self::THING_REACH_M {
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

/// What the server has made of a door.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Turned {
    /// It stands as it started.
    #[default]
    AsStarted,
    /// It moved last at `at`, the world's milliseconds, and stands so.
    Moved { open: bool, at: u32 },
    /// It stands open and is to shut as soon as its doorway is free. `opened`: when it last opened; none if it
    /// started open.
    Shutting { opened: Option<u32> },
}

impl Turned {
    fn open(self, door: &Door) -> bool {
        match self {
            Turned::AsStarted => door.starts_open,
            Turned::Moved { open, .. } => open,
            Turned::Shutting { .. } => true,
        }
    }

    /// The server's word, at `now`: what was to shut and is told to open stays open.
    fn told(self, door: &Door, open: bool, now: u32) -> Turned {
        let opened = match self {
            Turned::Moved { at, .. } => Some(at),
            Turned::AsStarted => None,
            Turned::Shutting { opened } => opened,
        };
        match (self.open(door), open) {
            (true, false) => Turned::Shutting { opened },
            (true, true) => match self {
                Turned::Shutting { opened: Some(at) } => Turned::Moved { open: true, at },
                Turned::Shutting { opened: None } => Turned::AsStarted,
                as_it_is => as_it_is,
            },
            (false, true) => Turned::Moved { open: true, at: now },
            (false, false) => self,
        }
    }
}

impl State {
    /// Whether `door` stands open; none for a door the match has not.
    pub fn door_open(&self, tables: &Tables, door: DoorRow) -> Option<bool> {
        Some(self.turned(door).open(&tables.door(door)?))
    }

    /// When `door` last moved, if it has: by it a game draws the leaf's swing.
    pub fn door_moved(&self, door: DoorRow) -> Option<u32> {
        match self.turned(door) {
            Turned::AsStarted => None,
            Turned::Moved { at, .. } => Some(at),
            Turned::Shutting { opened } => opened,
        }
    }

    pub(crate) fn turned(&self, door: DoorRow) -> Turned {
        self.doors[usize::from(door.get())]
    }

    /// The server's word: `door` is to be open, or shut. A door that is to shut moves in
    /// [`shut_doors`](Self::shut_doors).
    pub(crate) fn turn_door(&mut self, tables: &Tables, now: u32, door: DoorRow, open: bool) {
        if let Some(row) = tables.door(door) {
            self.doors[usize::from(door.get())] = self.turned(door).told(&row, open, now);
        }
    }

    /// Shuts each door that is to shut and in whose doorway no man stands and no carried thing lies. The games call it
    /// each tick with the feet of whoever is in their world and with where such a thing is.
    pub fn shut_doors(&mut self, tables: &Tables, now: u32, men: &[[f32; 3]], things: &[[f32; 3]]) {
        for (door, turned) in doors().zip(&mut self.doors) {
            let Some(row) = tables.door(door).filter(|_| matches!(turned, Turned::Shutting { .. })) else {
                continue;
            };
            let taken = men.iter().any(|&feet| row.man_in_the_way(feet))
                || things.iter().any(|&place| row.thing_in_the_way(place));
            if !taken {
                *turned = Turned::Moved { open: false, at: now };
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
