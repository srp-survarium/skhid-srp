//! What a short scene has its player actors do with their own bodies: walk to a point, turn and look, crouch.
//! The rule only says it; each player's own game turns it into the input that it sends, so his body is moved
//! by the game's own simulation in every game alike (the patches' `mission_actors`). One who is told anything is
//! calm: he walks, stands and holds his gun as a calm man of the mission does.

use match_place::Place;

use crate::command::PointRow;

/// So many players can be actors of one scene.
pub const ACTORS: usize = 3;

/// A heading is told in so many parts of the circle.
const YAW_BITS: u32 = 9;
const YAW_STEPS: u16 = 1 << YAW_BITS;
/// The look's height in steps of two degrees, 0 in the middle.
const PITCH_BITS: u32 = 6;
const PITCH_STEP_DEG: i8 = 2;
const PITCH_MOST: i8 = (1 << (PITCH_BITS - 1)) - 1;

/// Which way an actor looks: a heading of the level and a height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gaze {
    yaw: u16,
    pitch: i8,
}

impl Gaze {
    /// Looking along the heading `yaw_turns` (parts of the circle, 1.0 the whole, as the game turns: 0 along +z,
    /// a quarter turn on toward -x), `pitch_deg`
    /// degrees up.
    pub fn toward(yaw_turns: f32, pitch_deg: f32) -> Gaze {
        let steps = f32::from(YAW_STEPS);
        // no `fmodf`: the patch has none to link with
        let yaw = round(yaw_turns * steps).rem_euclid(i32::from(YAW_STEPS)) as u16;
        let pitch = (pitch_deg / f32::from(PITCH_STEP_DEG)).clamp(-f32::from(PITCH_MOST), f32::from(PITCH_MOST));
        Gaze { yaw, pitch: round(pitch) as i8 }
    }

    /// Whether a man who heads along `yaw_turns` looks this way on the level, to within `slack_turns`.
    pub fn is_headed(self, yaw_turns: f32, slack_turns: f32) -> bool {
        // in the gaze's own steps: no `fmodf` here either
        let off = (Gaze::toward(yaw_turns, 0.0).yaw + YAW_STEPS - self.yaw) % YAW_STEPS;
        f32::from(off.min(YAW_STEPS - off)) <= slack_turns * f32::from(YAW_STEPS)
    }

    /// Parts of the circle.
    pub fn yaw_turns(self) -> f32 {
        f32::from(self.yaw) / f32::from(YAW_STEPS)
    }

    pub fn pitch_deg(self) -> f32 {
        f32::from(self.pitch * PITCH_STEP_DEG)
    }
}

fn round(value: f32) -> i32 {
    (if value < 0.0 { value - 0.5 } else { value + 0.5 }) as i32
}

/// What an actor is to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aim {
    /// Stand.
    #[default]
    Stay,
    /// Walk to the point and then look its way.
    Walk(PointRow),
    /// Turn where he stands.
    Look(Gaze),
}

/// The whole of what one actor is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Direction {
    pub aim: Aim,
    pub crouched: bool,
}

const AIM_BITS: u32 = 2;
const VALUE_BITS: u32 = 15;
const _: () = assert!(PointRow::BITS <= VALUE_BITS && YAW_BITS + PITCH_BITS <= VALUE_BITS);
/// The bits of a direction.
const BITS: u32 = 1 + AIM_BITS + VALUE_BITS;
/// The bits of what a command says of one: whether there is a direction, and it.
pub(crate) const DIRECTION_BITS: u32 = 1 + BITS;

/// The bits of what an actor is told; none: he is an actor no more.
pub(crate) fn told_bits(told: Option<Direction>) -> u32 {
    told.map_or(0, |direction| 1 | direction.bits() << 1)
}

/// What an actor is told that has these [`told_bits`]; none if nothing has them.
pub(crate) fn told_of_bits(bits: u32) -> Option<Option<Direction>> {
    match bits & 1 {
        0 => (bits == 0).then_some(None),
        _ => Direction::of_bits(bits >> 1).map(Some),
    }
}

const STAY: u32 = 0;
const WALK: u32 = 1;
const LOOK: u32 = 2;

impl Direction {
    pub(crate) fn bits(self) -> u32 {
        let (kind, value) = match self.aim {
            Aim::Stay => (STAY, 0),
            Aim::Walk(point) => (WALK, u32::from(point.get())),
            Aim::Look(Gaze { yaw, pitch }) => {
                (LOOK, u32::from(yaw) | u32::from((pitch + PITCH_MOST + 1) as u8) << YAW_BITS)
            }
        };
        u32::from(self.crouched) | kind << 1 | value << (1 + AIM_BITS)
    }

    pub(crate) fn of_bits(bits: u32) -> Option<Direction> {
        let value = bits >> (1 + AIM_BITS);
        let aim = match bits >> 1 & ((1 << AIM_BITS) - 1) {
            STAY => Aim::Stay,
            WALK => Aim::Walk(PointRow::new(u16::try_from(value).ok()?)?),
            LOOK => {
                let pitch = (value >> YAW_BITS) as i8 - PITCH_MOST - 1;
                Aim::Look(Gaze { yaw: (value & u32::from(YAW_STEPS - 1)) as u16, pitch })
            }
            _ => return None,
        };
        let direction = Direction { aim, crouched: bits & 1 == 1 };
        (direction.bits() == bits).then_some(direction)
    }
}

/// The actors who are told something now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Directed(pub(crate) [Option<(Place, Direction)>; ACTORS]);

const SLOT: usize = 1 + BITS.div_ceil(8) as usize;

impl Directed {
    pub(crate) const NOBODY: Directed = Directed([None; ACTORS]);
    pub(crate) const BYTES: usize = ACTORS * SLOT;

    pub(crate) fn is_full(&self) -> bool {
        self.0.iter().all(Option::is_some)
    }

    pub(crate) fn of(&self, place: Place) -> Option<Direction> {
        self.0.iter().flatten().find(|(of, _)| *of == place).map(|(_, direction)| *direction)
    }

    /// `place` is told this from now on. A place beyond the [`ACTORS`] is not told: a scene has no more.
    pub(crate) fn tell(&mut self, place: Place, told: Option<Direction>) {
        let slot = self.0.iter().position(|slot| slot.is_some_and(|(of, _)| of == place));
        let slot = slot.or_else(|| self.0.iter().position(Option::is_none));
        if let Some(slot) = slot.and_then(|at| self.0.get_mut(at)) {
            *slot = told.map(|direction| (place, direction));
        }
    }

    pub(crate) fn encode(&self, out: &mut [u8]) {
        for (out, slot) in out.chunks_exact_mut(SLOT).zip(self.0) {
            if let Some((place, direction)) = slot {
                let [a, b, c, _] = direction.bits().to_le_bytes();
                out.copy_from_slice(&[place.get() + 1, a, b, c]);
            }
        }
    }

    /// None for bytes that nobody writes.
    pub(crate) fn decode(bytes: &[u8]) -> Option<Directed> {
        let mut directed = Directed::NOBODY;
        for (slot, bytes) in directed.0.iter_mut().zip(bytes.chunks_exact(SLOT)) {
            let &[place, a, b, c] = bytes else { return None };
            *slot = match place.checked_sub(1) {
                None if a == 0 && b == 0 && c == 0 => None,
                None => return None,
                Some(place) => {
                    Some((Place::new(place)?, Direction::of_bits(u32::from_le_bytes([a, b, c, 0]))?))
                }
            };
        }
        Some(directed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: u8) -> Place {
        Place::new(n).unwrap()
    }

    fn walk(row: u16) -> Direction {
        Direction { aim: Aim::Walk(PointRow::new(row).unwrap()), crouched: false }
    }

    #[test]
    fn a_direction_has_one_writing() {
        for told in [
            None,
            Some(Direction::default()),
            Some(walk(1023)),
            Some(Direction { aim: Aim::Look(Gaze::toward(0.75, -24.0)), crouched: true }),
            Some(Direction { aim: Aim::Stay, crouched: true }),
        ] {
            assert_eq!(told_of_bits(told_bits(told)), Some(told));
        }
        assert_eq!(Direction::of_bits(3 << 1), None, "no such aim");
        assert_eq!(Direction::of_bits(1 << 3), None, "a stay with a value");
        assert_eq!(told_of_bits(2), None, "nothing with a value");
    }

    #[test]
    fn a_gaze_is_told_to_within_its_steps() {
        for (turns, pitch) in [(0.0, 0.0), (0.999, 61.0), (-0.25, -90.0), (3.5, 4.0)] {
            let gaze = Gaze::toward(turns, pitch);
            let off = (gaze.yaw_turns() - turns).rem_euclid(1.0);
            assert!(off.min(1.0 - off) <= 0.5 / 512.0 + 1e-6, "{turns} {off}");
            assert!((gaze.pitch_deg() - pitch.clamp(-62.0, 62.0)).abs() <= 1.0);
        }
    }

    #[test]
    fn a_heading_meets_a_gaze_the_short_way_round() {
        let gaze = Gaze::toward(0.99, 30.0);
        assert!(gaze.is_headed(0.01, 0.03) && gaze.is_headed(-0.01, 0.03) && gaze.is_headed(1.98, 0.03));
        assert!(!gaze.is_headed(0.06, 0.03) && !gaze.is_headed(0.5, 0.03));
    }

    #[test]
    fn three_are_actors_and_one_who_is_released_leaves_his_place() {
        let mut directed = Directed::NOBODY;
        for at in 0..4 {
            directed.tell(place(at), Some(walk(u16::from(at))));
        }
        assert_eq!((directed.of(place(2)), directed.of(place(3))), (Some(walk(2)), None));
        directed.tell(place(1), None);
        directed.tell(place(3), Some(Direction::default()));
        assert_eq!((directed.of(place(1)), directed.of(place(3))), (None, Some(Direction::default())));
        let mut bytes = [0; Directed::BYTES];
        directed.encode(&mut bytes);
        assert_eq!(Directed::decode(&bytes), Some(directed));
        assert_eq!(Directed::decode(&[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    }
}
