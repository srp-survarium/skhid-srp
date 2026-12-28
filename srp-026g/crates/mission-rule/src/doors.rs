//! A door of the map: one leaf, or two that meet, which stand shut or open. The server says which the door is to be,
//! and with an opening which of its leaves. Those leaves turn together. They go there by [`Door::POSES`] standing poses, one every [`Door::STEP_MS`], and take a step
//! only if no man and no carried thing is where any of them goes. Every game finds that out in its own world alike, so
//! no body is ever inside a leaf or pushed by one, whatever the server has heard of where the men stand.

use core::cmp::Ordering;

use crate::command::{DOORS, DoorRow};
use crate::state::State;
use crate::tables::{Point, Tables};

/// The model that the games draw a leaf with. The content packs hold the models; each has its own height, and a leaf of
/// another height has it stretched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeafModel {
    /// A pale panelled leaf.
    #[default]
    Pale,
    /// An old wooden leaf, hinged on the left as seen from the side that it opens away from.
    OldLeft,
    /// Its mate, hinged on the right.
    OldRight,
}

impl LeafModel {
    /// Each model, in the order of their numbers.
    pub const ALL: [LeafModel; 3] = [LeafModel::Pale, LeafModel::OldLeft, LeafModel::OldRight];

    /// The height of the model itself, metres.
    pub const fn high_m(self) -> f32 {
        match self {
            LeafModel::Pale => 2.2,
            LeafModel::OldLeft | LeafModel::OldRight => 2.56,
        }
    }
}

/// One leaf of a door, as it hangs in the map. The map holds its body once in each pose, and a game lets the body of the
/// pose that the door stands in answer to what meets it. Pose [`Door::SHUT`] is shut, [`Door::OPEN`] is open, and each
/// pose between lies half way between two others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swing {
    /// The foot of the hinge the leaf turns about.
    pub hinge: Point,
    /// The middle of the shut leaf's foot, and the leaf's heading there.
    pub shut: Point,
    /// The same of the open leaf.
    pub open: Point,
    /// The leaf's height, in steps of [`Door::HEIGHT_STEP_M`].
    pub high: u8,
    pub model: LeafModel,
}

/// One of the mission's doors: its leaf, or its two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Door {
    pub leaf: Swing,
    /// The other one of a double door.
    pub second: Option<Swing>,
    /// How the door stands before the server has said anything of it.
    pub starts_open: bool,
}

impl Door {
    pub const HEIGHT_STEP_M: f32 = 0.02;
    /// The most leaves a door has.
    pub const LEAVES: usize = 2;
    /// The poses a leaf stands in, from shut to open: a half of a half of the way apart.
    pub const POSES: u8 = 5;
    pub const SHUT: u8 = 0;
    pub const OPEN: u8 = Self::POSES - 1;
    /// How long a leaf that is pushed or shut takes from one pose to the next, before which it may not go on: a quarter
    /// turn takes a second. [`Pace`] has the times of one that is drawn.
    pub const STEP_MS: u32 = 250;
    /// A leaf's thickness.
    pub const LEAF_THICK_M: f32 = 0.07;
    /// So long a shutting waits for its doorway.
    pub const WAITS_MS: u32 = 10_000;
    /// How near to the middle line of a leaf the feet of a man may be: his capsule's radius, the leaf's half
    /// thickness and a margin.
    const MAN_REACH_M: f32 = 0.46;
    /// The same for a carried thing that lies there, whose body the leaf would push through the floor: the half
    /// diagonal of the battery and the leaf's half thickness.
    const THING_REACH_M: f32 = 0.37;
    /// A man's height: from so far under the doorway he still reaches into it.
    const MAN_HEIGHT_M: f32 = 1.8;
    /// What is this little under the hinge's foot, on a floor that is not level, is still in the doorway.
    const UNDER_FOOT_M: f32 = 0.3;

    pub fn leaves(&self) -> impl Iterator<Item = Swing> + use<> {
        [Some(self.leaf), self.second].into_iter().flatten()
    }
}

/// At what pace a leaf goes to open: pushed away, as every leaf goes unless a man draws it, or drawn by its handle,
/// which sets off and comes to rest as softly as his arm does. A shutting goes as a pushed leaf does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pace {
    #[default]
    Pushed,
    Drawn,
}

/// A drawn leaf's time from each pose to the next, from shut to open, ms: it sets off at rest, turns a quarter in a
/// second and a half and comes to rest.
const DRAWN_MS: [u32; Door::OPEN as usize] = [500, 250, 270, 600];

impl Pace {
    /// How long the step from pose `from` to pose `to` takes.
    fn step_ms(self, from: u8, to: u8) -> u32 {
        match self {
            Pace::Drawn if to > from => DRAWN_MS[usize::from(from)],
            Pace::Drawn | Pace::Pushed => Door::STEP_MS,
        }
    }

    /// How much of the step from pose `from` to pose `to` the leaf has turned when `part` of its time is over. A drawn
    /// leaf gathers speed evenly through its first step and loses it evenly through its last.
    fn turned(self, from: u8, to: u8, part: f32) -> f32 {
        match self {
            Pace::Drawn if to > from && from == Door::SHUT => part * part,
            Pace::Drawn if to > from && to == Door::OPEN => part * (2.0 - part),
            Pace::Drawn | Pace::Pushed => part,
        }
    }
}

/// Which leaves of a door an opening moves. The only leaf of a single door is its first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Leaves {
    #[default]
    All,
    First,
    Second,
}

impl Leaves {
    fn has(self, leaf: usize) -> bool {
        match self {
            Leaves::All => true,
            Leaves::First => leaf == 0,
            Leaves::Second => leaf == 1,
        }
    }
}

impl Swing {
    /// The middle of the leaf's foot in a pose.
    pub fn middle(&self, pose: u8) -> [f32; 3] {
        let [hinge_x, _, hinge_z] = self.hinge.position();
        let [half_x, half_z] = self.half(pose);
        let [_, foot, _] = self.shut.position();
        [hinge_x + half_x, foot, hinge_z + half_z]
    }

    /// The box round the leaf in a pose, its middle and its size along each axis: by it a game finds the leaf's
    /// bodies in the map.
    pub fn leaf_box(&self, pose: u8) -> ([f32; 3], [f32; 3]) {
        let [x, foot, z] = self.middle(pose);
        let [half_x, half_z] = self.half(pose);
        let [along_x, along_z] = scaled([half_x.abs(), half_z.abs()], 1.0);
        let high = self.high_m();
        let size = [
            2.0 * half_x.abs() + along_z * Door::LEAF_THICK_M,
            high,
            2.0 * half_z.abs() + along_x * Door::LEAF_THICK_M,
        ];
        ([x, foot + 0.5 * high, z], size)
    }

    /// From the hinge to the middle of the leaf in a pose, seen from above. A pose between shut and open lies half way
    /// between two others, so a square root is all it takes.
    fn half(&self, pose: u8) -> [f32; 2] {
        let [hinge_x, _, hinge_z] = self.hinge.position();
        let from_hinge = |point: Point| {
            let [x, _, z] = point.position();
            [x - hinge_x, z - hinge_z]
        };
        let (mut before, mut after) = (from_hinge(self.shut), from_hinge(self.open));
        let long = length(before);
        let (mut low, mut high) = (Door::SHUT, Door::OPEN);
        while pose > low && pose < high {
            let middle = (low + high) / 2;
            let between = scaled([before[0] + after[0], before[1] + after[1]], long);
            if pose <= middle {
                (high, after) = (middle, between);
            } else {
                (low, before) = (middle, between);
            }
        }
        if pose <= low { before } else { after }
    }

    /// Whether the leaf can go the whole way, to open or to shut, while a man stands with his feet at `feet`.
    pub fn leaves_room_for(&self, feet: [f32; 3], opens: bool) -> bool {
        (Door::SHUT..Door::OPEN).all(|pose| {
            let step = if opens { (pose, pose + 1) } else { (pose + 1, pose) };
            !self.man_in_the_way(step, feet)
        })
    }

    fn man_in_the_way(&self, step: (u8, u8), feet: [f32; 3]) -> bool {
        self.in_the_way(step, feet, Door::MAN_REACH_M, Door::MAN_HEIGHT_M)
    }

    fn thing_in_the_way(&self, step: (u8, u8), place: [f32; 3]) -> bool {
        self.in_the_way(step, place, Door::THING_REACH_M, 0.0)
    }

    /// Whether what stands at `at`, `tall` high, is in the way of the leaf that goes from the first pose of `step` to the
    /// second: within `reach` of where it comes to and nearer to that than to where it stands, or in the part of the
    /// circle round the hinge that it crosses. What it goes away from does not hold it.
    fn in_the_way(&self, step: (u8, u8), at: [f32; 3], reach: f32, tall: f32) -> bool {
        let [x, y, z] = at;
        let [hinge_x, floor, hinge_z] = self.hinge.position();
        let top = floor + self.high_m();
        if y > top || y + tall < floor - Door::UNDER_FOOT_M {
            return false;
        }
        let at = [x - hinge_x, z - hinge_z];
        // from the hinge to the free edge, as the leaf stands and as it is to stand
        let [stands, comes] = [step.0, step.1].map(|pose| self.half(pose).map(|half| 2.0 * half));
        let near = apart(at, comes);
        if near < reach * reach && near < apart(at, stands) {
            return true;
        }
        let turns = cross(stands, comes);
        let crossed = turns * cross(stands, at) > 0.0 && turns * cross(at, comes) > 0.0;
        let out = length(stands) + reach;
        crossed && at[0] * at[0] + at[1] * at[1] < out * out
    }
}

/// Where a door's leaf stands: the foot of its hinge, the foot of its free edge, and its height, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    pub hinge: [f32; 3],
    pub edge: [f32; 3],
    pub high: f32,
}

impl Swing {
    fn high_m(&self) -> f32 {
        f32::from(self.high) * Door::HEIGHT_STEP_M
    }

    /// Where the leaf stands when the door is open or shut.
    pub fn line(&self, open: bool) -> Leaf {
        let [hinge_x, floor, hinge_z] = self.hinge.position();
        let [half_x, half_z] = self.half(if open { Door::OPEN } else { Door::SHUT });
        Leaf {
            hinge: [hinge_x, floor, hinge_z],
            edge: [hinge_x + 2.0 * half_x, floor, hinge_z + 2.0 * half_z],
            high: self.high_m(),
        }
    }
}

/// What the server says of a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorWord {
    /// It is to be open from now on, by all its leaves, and is no longer locked. A door that is open already stays
    /// open by the leaves that it is open by.
    Open,
    /// It is to shut as soon as its doorway is free, and gives that up after [`Door::WAITS_MS`].
    Shut,
    /// It is to shut now, in one step, or not at all: inside a short scene nothing waits.
    ShutAtOnce,
    /// It is locked once it is shut. After a shutting that was given up this does nothing.
    Lock,
    Unlock,
    /// [`Self::Open`] by the first leaf alone; the other one of a double door stays shut.
    OpenFirst,
    /// The same by the second leaf of a double door.
    OpenSecond,
    /// [`Self::Open`] by a man who draws the leaf to him by its handle: it goes at the pace of his arm.
    Draw,
    /// [`Self::OpenFirst`] so.
    DrawFirst,
    /// [`Self::OpenSecond`] so.
    DrawSecond,
}

impl DoorWord {
    pub(crate) fn of(number: u32) -> Option<DoorWord> {
        use DoorWord::{Draw, DrawFirst, DrawSecond, Lock, Open, OpenFirst, OpenSecond, Shut, ShutAtOnce, Unlock};
        let all = [Open, Shut, ShutAtOnce, Lock, Unlock, OpenFirst, OpenSecond, Draw, DrawFirst, DrawSecond];
        all.into_iter().find(|&word| word as u32 == number)
    }

    /// Whether the word opens the door, by whichever of its leaves.
    pub fn is_opening(self) -> bool {
        self.opens().is_some()
    }

    /// The leaves that an opening moves; none for a word that does not open.
    fn opens(self) -> Option<Leaves> {
        match self {
            DoorWord::Open | DoorWord::Draw => Some(Leaves::All),
            DoorWord::OpenFirst | DoorWord::DrawFirst => Some(Leaves::First),
            DoorWord::OpenSecond | DoorWord::DrawSecond => Some(Leaves::Second),
            DoorWord::Shut | DoorWord::ShutAtOnce | DoorWord::Lock | DoorWord::Unlock => None,
        }
    }

    /// The pace of the leaf that the word opens.
    fn pace(self) -> Pace {
        match self {
            DoorWord::Draw | DoorWord::DrawFirst | DoorWord::DrawSecond => Pace::Drawn,
            _ => Pace::Pushed,
        }
    }

    /// Whether, said of a door after the `earlier` word, nothing of that one is left.
    pub(crate) fn replaces(self, earlier: DoorWord) -> bool {
        let moves = |word| matches!(word, DoorWord::Shut | DoorWord::ShutAtOnce);
        let locks = |word| matches!(word, DoorWord::Lock | DoorWord::Unlock);
        match self {
            DoorWord::Open
            | DoorWord::OpenFirst
            | DoorWord::OpenSecond
            | DoorWord::Draw
            | DoorWord::DrawFirst
            | DoorWord::DrawSecond => true,
            DoorWord::Shut | DoorWord::ShutAtOnce => moves(earlier) || earlier.opens().is_some(),
            DoorWord::Lock | DoorWord::Unlock => locks(earlier),
        }
    }
}

/// What a door is told and has come to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Turned {
    /// The server has said nothing that moves it or keeps it.
    #[default]
    AsStarted,
    /// It is told to be open by these leaves, which may still be on their way there.
    Open(Leaves),
    /// It has shut; these leaves were the last to move.
    Shut(Leaves),
    /// It is to shut as soon as the way of its open leaves is free, unless that is not by `until`.
    Shutting { until: u32, leaves: Leaves },
    /// It is to shut at this tick or not at all.
    ShuttingAtOnce(Leaves),
    /// A shutting was given up, and it goes back to open.
    Refused(Leaves),
}

impl Turned {
    /// Whether the door counts as open: it does until its leaf has shut.
    fn open(self, door: &Door) -> bool {
        match self {
            Turned::AsStarted => door.starts_open,
            Turned::Shut(_) => false,
            Turned::Open(_) | Turned::Shutting { .. } | Turned::ShuttingAtOnce(_) | Turned::Refused(_) => true,
        }
    }

    /// The leaves that move, or stand open; the others are shut.
    fn leaves(self) -> Leaves {
        match self {
            Turned::AsStarted => Leaves::All,
            Turned::Open(leaves)
            | Turned::Shut(leaves)
            | Turned::Shutting { leaves, .. }
            | Turned::ShuttingAtOnce(leaves)
            | Turned::Refused(leaves) => leaves,
        }
    }

    /// The pose that the leaves that move are to come to.
    fn goal(self, door: &Door) -> u8 {
        let open = match self {
            Turned::Shutting { .. } | Turned::ShuttingAtOnce(_) => false,
            Turned::AsStarted | Turned::Open(_) | Turned::Shut(_) | Turned::Refused(_) => self.open(door),
        };
        if open { Door::OPEN } else { Door::SHUT }
    }

    /// Told to shut: an open door goes into what `shutting` makes of its open leaves.
    fn told_shut(self, door: &Door, shutting: impl FnOnce(Leaves) -> Turned) -> Turned {
        if self.open(door) {
            shutting(self.leaves())
        } else if self == Turned::AsStarted {
            Turned::Shut(Leaves::All)
        } else {
            self
        }
    }

    /// Told to open by these leaves. An open door keeps to those that it is open by, so that none of the others is
    /// suddenly elsewhere; after a shutting that was given up there is nothing left to say.
    fn told_open(self, door: &Door, leaves: Leaves) -> Turned {
        match self {
            Turned::Refused(_) => self,
            _ if self.open(door) => Turned::Open(self.leaves()),
            _ => Turned::Open(leaves),
        }
    }
}

/// The last step of a door's leaf: from pose `from` to pose `to`, at the world's milliseconds `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    pub(crate) from: u8,
    pub(crate) to: u8,
    pub(crate) at: u32,
}

/// What the server has made of a door, and where its leaf is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DoorState {
    pub(crate) turned: Turned,
    /// Whether it is locked, which counts while it is shut.
    pub(crate) locked: bool,
    /// The pace of the last opening that opened the shut door; [`Pace::Pushed`] again once it is told to shut.
    pub(crate) pace: Pace,
    /// None: the leaf stands where it started.
    pub(crate) step: Option<Step>,
}

impl DoorState {
    /// The pose that the leaves that move stand in.
    fn pose(self, door: &Door) -> u8 {
        self.step.map_or_else(|| Turned::AsStarted.goal(door), |step| step.to)
    }

    /// The pose that the leaf stands in.
    fn pose_of(self, door: &Door, leaf: usize) -> u8 {
        if self.turned.leaves().has(leaf) { self.pose(door) } else { Door::SHUT }
    }

    fn told(self, door: &Door, word: DoorWord, now: u32) -> DoorState {
        let turned = self.turned;
        let until = now.saturating_add(Door::WAITS_MS);
        if let Some(leaves) = word.opens() {
            // an open leaf keeps the pace that it opens at
            let pace = if turned.open(door) { self.pace } else { word.pace() };
            return DoorState { turned: turned.told_open(door, leaves), locked: false, pace, ..self };
        }
        let shut = |turned: Turned| {
            let pace = if turned == self.turned { self.pace } else { Pace::Pushed };
            DoorState { turned, pace, ..self }
        };
        match word {
            DoorWord::Shut => shut(turned.told_shut(door, |leaves| Turned::Shutting { until, leaves })),
            DoorWord::ShutAtOnce => shut(turned.told_shut(door, Turned::ShuttingAtOnce)),
            DoorWord::Lock if matches!(turned, Turned::Refused(_)) => self,
            DoorWord::Lock => DoorState { locked: true, ..self },
            DoorWord::Unlock => DoorState { locked: false, ..self },
            DoorWord::Open
            | DoorWord::OpenFirst
            | DoorWord::OpenSecond
            | DoorWord::Draw
            | DoorWord::DrawFirst
            | DoorWord::DrawSecond => self,
        }
    }

    /// The door after a tick at `now`: its leaf goes a step towards where it is told, if it has stood long enough and
    /// nothing is in the way (`free`: whether nothing is between two poses); a shutting at once goes the whole way or
    /// gives up; one that has waited long enough gives up.
    fn moved(mut self, door: &Door, now: u32, free: impl Fn((u8, u8)) -> bool) -> DoorState {
        let (pose, goal) = (self.pose(door), self.turned.goal(door));
        let goes_on = |step: Step| now.saturating_sub(step.at) >= self.pace.step_ms(step.from, step.to);
        let rested = self.step.is_none_or(goes_on);
        let at_once = matches!(self.turned, Turned::ShuttingAtOnce(_));
        let next = match goal.cmp(&pose) {
            Ordering::Equal => None,
            _ if at_once => Some(goal),
            Ordering::Greater => rested.then_some(pose + 1),
            Ordering::Less => rested.then(|| pose - 1),
        };
        if let Some(to) = next.filter(|&to| free((pose, to))) {
            self.step = Some(Step { from: pose, to, at: now });
        }
        let shut = self.pose(door) == Door::SHUT;
        match self.turned {
            Turned::Shutting { leaves, .. } | Turned::ShuttingAtOnce(leaves) if shut => self.turned = Turned::Shut(leaves),
            Turned::Shutting { until, leaves } if now >= until => (self.turned, self.locked) = (Turned::Refused(leaves), false),
            Turned::ShuttingAtOnce(leaves) => (self.turned, self.locked) = (Turned::Refused(leaves), false),
            _ => {}
        }
        self
    }

    /// Whether a door so has had `word`, or what stands against it for good.
    pub(crate) fn has(self, word: DoorWord) -> bool {
        let refused = matches!(self.turned, Turned::Refused(_));
        match word {
            DoorWord::Open
            | DoorWord::OpenFirst
            | DoorWord::OpenSecond
            | DoorWord::Draw
            | DoorWord::DrawFirst
            | DoorWord::DrawSecond => refused || matches!(self.turned, Turned::Open(_)),
            DoorWord::Shut | DoorWord::ShutAtOnce => {
                use Turned::{Shut, Shutting, ShuttingAtOnce};
                refused || matches!(self.turned, Shutting { .. } | ShuttingAtOnce(_) | Shut(_))
            }
            DoorWord::Lock => self.locked || refused,
            DoorWord::Unlock => !self.locked,
        }
    }
}

impl State {
    /// Whether `door` counts as open, which it does from the word that opens it until its leaf has shut again; none for
    /// a door the match has not. Where the leaf is, [`door_pose`](Self::door_pose) says.
    pub fn door_open(&self, tables: &Tables, door: DoorRow) -> Option<bool> {
        Some(self.door_state(door).turned.open(&tables.door(door)?))
    }

    /// Where the leaves of `door` stand now, in their order; none for a door the match has not.
    /// A leaf counts as open for bot sight/navigation only once it reaches `Door::OPEN`, so nobody sees through a
    /// door that is still swinging shut/open.
    pub fn door_leaves(&self, tables: &Tables, door: DoorRow) -> Option<impl Iterator<Item = Leaf> + use<>> {
        let state = self.door_state(door);
        let row = tables.door(door)?;
        let open = state.turned.open(&row);
        let moves = state.turned.leaves();
        Some(row.leaves().enumerate().map(move |(number, leaf)| {
            leaf.line(open && moves.has(number) && state.pose_of(&row, number) == Door::OPEN)
        }))
    }

    /// Whether `door` is shut and locked; none for a door the match has not.
    pub fn door_locked(&self, tables: &Tables, door: DoorRow) -> Option<bool> {
        Some(self.door_state(door).locked && !self.door_open(tables, door)?)
    }

    /// The pose that the leaf of this number of `door` stands in; none for a door the match has not.
    pub fn door_pose(&self, tables: &Tables, door: DoorRow, leaf: usize) -> Option<u8> {
        Some(self.door_state(door).pose_of(&tables.door(door)?, leaf))
    }

    /// When `door`'s leaves last took a step, if they have.
    pub fn door_moved(&self, door: DoorRow) -> Option<u32> {
        self.door_state(door).step.map(|step| step.at)
    }

    /// When `door`'s leaf set off from shut or from open and whether it opens, while that step is the last it took: by it
    /// a game hears a swing once, as it begins.
    pub fn door_set_off(&self, door: DoorRow) -> Option<(u32, bool)> {
        let step = self.door_state(door).step?;
        matches!(step.from, Door::SHUT | Door::OPEN).then_some((step.at, step.to > step.from))
    }

    /// Where the leaf of this number of `door` is seen at `now`, from its hinge to the middle of its foot, seen from
    /// above: it turns from the pose it left to the pose it stands in while that one rests.
    pub fn door_swing(&self, tables: &Tables, now: u32, door: DoorRow, number: usize) -> Option<[f32; 2]> {
        let state = self.door_state(door);
        let row = tables.door(door)?;
        let leaf = row.leaves().nth(number)?;
        let step = state.step.filter(|_| state.turned.leaves().has(number));
        let Some(step) = step else { return Some(leaf.half(state.pose_of(&row, number))) };
        let time = state.pace.step_ms(step.from, step.to);
        let part = (now.saturating_sub(step.at) as f32 / time as f32).min(1.0);
        let part = state.pace.turned(step.from, step.to, part);
        let (from, to) = (leaf.half(step.from), leaf.half(step.to));
        let between = [from[0] + part * (to[0] - from[0]), from[1] + part * (to[1] - from[1])];
        Some(scaled(between, length(to)))
    }

    pub(crate) fn door_state(&self, door: DoorRow) -> DoorState {
        self.doors[usize::from(door.get())]
    }

    /// The server's `word` about `door`. The leaf moves in [`shut_doors`](Self::shut_doors).
    pub(crate) fn tell_door(&mut self, tables: &Tables, now: u32, door: DoorRow, word: DoorWord) {
        if let Some(row) = tables.door(door) {
            self.doors[usize::from(door.get())] = self.door_state(door).told(&row, word, now);
        }
    }

    /// Takes each door's leaves a tick further on their way, shutting or opening: a step only where no man stands and no
    /// carried thing lies, and a shutting that has waited long enough is given up. The games call it each tick with the
    /// feet of whoever is in their world and with where such a thing is.
    pub fn shut_doors(&mut self, tables: &Tables, now: u32, men: &[[f32; 3]], things: &[[f32; 3]]) {
        for (door, state) in doors().zip(&mut self.doors) {
            let Some(row) = tables.door(door) else { continue };
            let moving = state.turned.leaves();
            *state = state.moved(&row, now, |step| {
                row.leaves().enumerate().filter(|&(number, _)| moving.has(number)).all(|(_, leaf)| {
                    !men.iter().any(|&feet| leaf.man_in_the_way(step, feet))
                        && !things.iter().any(|&place| leaf.thing_in_the_way(step, place))
                })
            });
        }
    }
}

/// The square root of a length squared, which is under a few metres: Newton's steps, as `core` has none.
fn root(square: f32) -> f32 {
    if square <= 0.0 {
        return 0.0;
    }
    (0..8).fold(square.max(1.0), |root, _| 0.5 * (root + square / root))
}

fn length([x, z]: [f32; 2]) -> f32 {
    root(x * x + z * z)
}

/// The same way, `long` long; along x for no way at all.
fn scaled(way: [f32; 2], long: f32) -> [f32; 2] {
    let now = length(way);
    if now > 0.0 { way.map(|part| part * long / now) } else { [long, 0.0] }
}

fn cross(one: [f32; 2], other: [f32; 2]) -> f32 {
    one[0] * other[1] - one[1] * other[0]
}

/// How far `at` is from the line from the hinge, at the zero, to `edge`, squared.
fn apart(at: [f32; 2], edge: [f32; 2]) -> f32 {
    let square = edge[0] * edge[0] + edge[1] * edge[1];
    let part = if square > 0.0 { ((at[0] * edge[0] + at[1] * edge[1]) / square).clamp(0.0, 1.0) } else { 0.0 };
    let (x, z) = (at[0] - part * edge[0], at[1] - part * edge[1]);
    x * x + z * z
}

/// Each door a mission can have.
pub fn doors() -> impl Iterator<Item = DoorRow> {
    (0..DOORS).filter_map(DoorRow::new)
}

#[cfg(test)]
mod tests;
