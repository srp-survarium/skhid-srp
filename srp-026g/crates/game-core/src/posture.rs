//! How a player stands and moves (0.26g `weapon_user_animations_selector` and `player_logic_*_state`, 0x2FABB0 to 0x2FC2A0
//! and 0x335900 to 0x338540; a jump's parts, 0x341440 to 0x344440): one of seven postures at a time, and in a jump one of
//! its parts. The keys, the body and what is in the hands lead from one to another. How fast each is, is [`crate::pace`]'s.

use crate::gun::BOTH;
use crate::spread::{Movement, Stance};

/// A player's posture. A world has it by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Posture {
    Stands,
    Runs,
    Sprints,
    Jumps,
    Crouches,
    CrouchWalks,
    Dead,
}

/// The keys a player holds, as the game packs them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys(pub u32);

/// Where the keys send one: of opposite ones neither does. The numbers are the game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Way {
    Nowhere,
    Forward,
    ForwardRight,
    Right,
    BackRight,
    Back,
    BackLeft,
    Left,
    ForwardLeft,
}

/// How many legs a player walks on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Legs {
    Both,
    /// One is broken: they neither sprint nor jump.
    One,
    /// Both are: they crawl.
    Neither,
}

/// What a posture hangs on: the keys, the body and what is in the hands. Each is asked for as it is needed.
pub trait Body {
    fn alive(&self) -> bool;
    fn keys(&self) -> Keys;
    fn legs(&self) -> Legs;
    fn broken_arms(&self) -> u8;
    /// Nothing over their head keeps them down.
    fn has_headroom(&self) -> bool;
    fn on_ground(&self) -> bool;
    /// They ran out of stamina and have not rested since.
    fn is_tired(&self) -> bool;
    fn has_stamina_to_jump(&self) -> bool;
    fn is_overburdened(&self) -> bool;
    /// How much the last hits slow them, 0 or less.
    fn stagger(&self) -> f32;
    /// They carry the prize of a mode that has one: its carrier never sprints.
    fn carries_a_prize(&self) -> bool;
    /// Something they wear or have learnt forbids it.
    fn kit_forbids_sprint(&self) -> bool;
    /// What they hold lets them.
    fn hands_let_sprint(&self) -> bool;
    fn hands_let_jump(&self) -> bool;
    /// They strike with a gun's stock now.
    fn strikes(&self) -> bool;
}

impl Keys {
    pub const FORWARD: u32 = 1 << 0;
    pub const BACK: u32 = 1 << 1;
    pub const LEFT: u32 = 1 << 2;
    pub const RIGHT: u32 = 1 << 3;
    pub const JUMP: u32 = 1 << 4;
    pub const FIRE: u32 = 1 << 5;
    pub const AIM: u32 = 1 << 7;
    pub const CROUCH: u32 = 1 << 8;
    pub const SPRINT: u32 = 1 << 9;
    pub const FIRST_GUN: u32 = 1 << 12;
    pub const SECOND_GUN: u32 = 1 << 13;
    /// The first of the six keys of what a player carries at hand, one bit after another.
    pub const AT_HAND: u32 = 1 << 14;
    pub const USE: u32 = 1 << 21;
    pub const DROP: u32 = 1 << 22;
    pub const GRENADE: u32 = 1 << 23;
    pub const SUICIDE: u32 = 1 << 24;
    pub const NEXT_GUN: u32 = 1 << 25;
    pub const PREVIOUS_GUN: u32 = 1 << 26;
    pub const SPOT: u32 = 1 << 28;

    pub fn hold(self, key: u32) -> bool {
        self.0 & key != 0
    }

    pub fn way(self) -> Way {
        let one_of = |one, other| self.hold(one) && !self.hold(other);
        let (forward, back) = (one_of(Self::FORWARD, Self::BACK), one_of(Self::BACK, Self::FORWARD));
        let (left, right) = (one_of(Self::LEFT, Self::RIGHT), one_of(Self::RIGHT, Self::LEFT));
        match (forward, back, left, right) {
            (true, _, true, _) => Way::ForwardLeft,
            (true, _, _, true) => Way::ForwardRight,
            (true, ..) => Way::Forward,
            (_, true, true, _) => Way::BackLeft,
            (_, true, _, true) => Way::BackRight,
            (_, true, ..) => Way::Back,
            (_, _, true, _) => Way::Left,
            (_, _, _, true) => Way::Right,
            _ => Way::Nowhere,
        }
    }

    fn move_one(self) -> bool {
        self.way() != Way::Nowhere
    }

    /// One who goes back, shoots or crouches does not sprint.
    fn sprint(self) -> bool {
        self.hold(Self::SPRINT) && self.hold(Self::FORWARD) && !self.hold(Self::BACK | Self::FIRE | Self::CROUCH)
    }
}

/// Hits that slow less than this do not.
const NO_STAGGER: f32 = 1.0e-5;

/// Whether a body can sprint, whatever its keys. In the order of the game as we ship it (0x2DBF40, the prize's carrier
/// first): what is asked of a kit puts its numbers of that kind in order, so each is asked where the game asks it, and not
/// otherwise.
pub fn can_sprint(body: &impl Body) -> bool {
    !body.carries_a_prize()
        && body.legs() == Legs::Both
        && !body.is_tired()
        && !body.is_overburdened()
        && body.hands_let_sprint()
        && !body.kit_forbids_sprint()
        && body.stagger().abs() < NO_STAGGER
        && body.has_headroom()
}

/// Their keys and their body are for a sprint; it is for what they hold to let them.
pub fn tries_to_sprint(body: &impl Body) -> bool {
    body.keys().sprint() && can_sprint(body)
}

pub fn tries_to_jump(body: &impl Body) -> bool {
    body.keys().hold(Keys::JUMP)
        && body.legs() == Legs::Both
        && !body.is_tired()
        && body.has_stamina_to_jump()
        && body.on_ground()
}

fn sprints(body: &impl Body) -> bool {
    tries_to_sprint(body) && body.hands_let_sprint()
}

fn jumps(body: &impl Body) -> bool {
    body.hands_let_jump() && tries_to_jump(body)
}

fn wants_to_aim(body: &impl Body) -> bool {
    body.keys().hold(Keys::AIM) && body.broken_arms() != BOTH
}

const fn upright(moves: bool) -> Posture {
    if moves { Posture::Runs } else { Posture::Stands }
}

impl Posture {
    pub const ALL: [Posture; 7] = {
        use Posture::*;
        [Stands, Runs, Sprints, Jumps, Crouches, CrouchWalks, Dead]
    };

    pub fn at(index: u8) -> Option<Posture> {
        Self::ALL.get(usize::from(index)).copied()
    }

    pub const fn stance(self) -> Stance {
        match self {
            Posture::Stands | Posture::Runs | Posture::Sprints | Posture::Jumps => Stance::Standing,
            Posture::Crouches | Posture::CrouchWalks => Stance::Crouching,
            Posture::Dead => Stance::Dead,
        }
    }

    pub const fn movement(self) -> Movement {
        match self {
            Posture::Stands | Posture::Crouches | Posture::Dead => Movement::Idle,
            Posture::CrouchWalks => Movement::CrouchWalk,
            Posture::Runs => Movement::Walk,
            Posture::Sprints => Movement::Sprint,
            Posture::Jumps => Movement::Jump,
        }
    }

    /// Whether one in it, who does not jump, can leave it now. A jump says so itself: [`Jump::lets_go`].
    pub fn lets_go(self, body: &impl Body) -> bool {
        self != Posture::Sprints || !body.strikes()
    }

    /// What it goes on to, once it lets go; nothing if it goes on.
    pub fn next(self, body: &impl Body) -> Option<Posture> {
        if self == Posture::Dead {
            return body.alive().then_some(Posture::Stands);
        }
        if !body.alive() {
            return Some(Posture::Dead);
        }
        let moves = body.keys().move_one();
        let down = body.keys().hold(Keys::CROUCH) || !body.has_headroom();
        if self != Posture::Crouches && (body.legs() == Legs::Neither || down && !moves) {
            return Some(Posture::Crouches);
        }
        if self != Posture::CrouchWalks && down && moves {
            return Some(Posture::CrouchWalks);
        }
        if self == Posture::Sprints {
            if jumps(body) {
                return Some(Posture::Jumps);
            }
            return (!sprints(body) || wants_to_aim(body)).then(|| upright(moves));
        }
        if sprints(body) {
            return Some(Posture::Sprints);
        }
        match self {
            Posture::Stands | Posture::Runs if jumps(body) => Some(Posture::Jumps),
            Posture::Stands | Posture::Runs => Some(upright(moves)).filter(|&to| to != self),
            Posture::Crouches | Posture::CrouchWalks if body.legs() == Legs::Neither || down => None,
            _ => Some(upright(moves)),
        }
    }

    /// Whether one who wants to aims in it.
    pub fn aims(self, body: &impl Body) -> bool {
        self.stance().aims(self.movement()) && wants_to_aim(body)
    }
}

/// A way to jump. The numbers are the game's, and a world's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Leap {
    /// On the spot,
    Up = 1,
    /// out of a sprint,
    Long = 2,
    LongRight = 3,
    LongLeft = 4,
    /// and out of a walk.
    Forward = 5,
    ForwardRight = 6,
    Right = 7,
    BackRight = 8,
    Back = 9,
    BackLeft = 10,
    Left = 11,
    ForwardLeft = 12,
}

impl Leap {
    /// `sprints`: they go as fast as a sprint, and would sprint on. Asked only of who jumps forward.
    pub fn of(way: Way, sprints: impl Fn() -> bool) -> Leap {
        match way {
            Way::Nowhere => Leap::Up,
            Way::Forward if sprints() => Leap::Long,
            Way::Forward => Leap::Forward,
            Way::ForwardRight if sprints() => Leap::LongRight,
            Way::ForwardRight => Leap::ForwardRight,
            Way::ForwardLeft if sprints() => Leap::LongLeft,
            Way::ForwardLeft => Leap::ForwardLeft,
            Way::Right => Leap::Right,
            Way::BackRight => Leap::BackRight,
            Way::Back => Leap::Back,
            Way::BackLeft => Leap::BackLeft,
            Way::Left => Leap::Left,
        }
    }

    pub fn at(number: u8) -> Option<Leap> {
        use Leap::*;
        [Up, Long, LongRight, LongLeft, Forward, ForwardRight, Right, BackRight, Back, BackLeft, Left, ForwardLeft]
            .into_iter()
            .find(|&leap| leap as u8 == number)
    }

    pub const fn is_long(self) -> bool {
        matches!(self, Leap::Long | Leap::LongRight | Leap::LongLeft)
    }

    /// Whether it goes anywhere other than out of a sprint: its clip is mixed with that of one on the spot.
    pub const fn is_walked(self) -> bool {
        !matches!(self, Leap::Up) && !self.is_long()
    }

    /// Which of a set's clips of a jump's beginning it is. A long one's begins with one leg or the other.
    pub const fn clip(self, from_right_leg: bool) -> u32 {
        let leg = if from_right_leg { 0 } else { 4 };
        match self {
            Leap::Up => 0,
            Leap::Long => 0x24 + leg,
            Leap::LongRight => 0x2C + leg,
            Leap::LongLeft => 0x34 + leg,
            walked => 4 * (walked as u32 - 4),
        }
    }

    /// Which of its clips of a sprint it is made ready with.
    pub const fn sprint_clip(self) -> u32 {
        match self {
            Leap::Long => 0,
            Leap::LongRight => 2,
            Leap::LongLeft => 4,
            _ => 6,
        }
    }
}

/// A part of a jump. A world has it by its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Part {
    /// A long one waits for the leg it goes off with,
    Prepare,
    /// goes off,
    Start,
    /// and lands.
    Land,
    ShortStart,
    ShortLand,
}

impl Part {
    pub const ALL: [Part; 5] = [Part::Prepare, Part::Start, Part::Land, Part::ShortStart, Part::ShortLand];

    pub fn first(leap: Leap) -> Part {
        if leap.is_long() { Part::Prepare } else { Part::ShortStart }
    }

    /// What it goes on to when its clip is over. A landing is the last: its jump is over with it.
    pub fn next(self) -> Option<Part> {
        match self {
            Part::Prepare => Some(Part::Start),
            Part::Start => Some(Part::Land),
            Part::ShortStart => Some(Part::ShortLand),
            Part::Land | Part::ShortLand => None,
        }
    }
}

/// How fast one jumps some way, metres a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipSpeed {
    pub made_for: f32,
    /// Nobody jumps slower.
    pub least: f32,
}

/// What a jump is from its beginning to its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jump {
    pub leap: Leap,
    pub from_right_leg: bool,
    /// How much of a jump on the spot is in it.
    pub on_the_spot: f32,
}

impl Jump {
    /// `of_clip` is asked only for one from a walk.
    pub fn new(leap: Leap, from_right_leg: bool, speed: f32, of_clip: impl FnOnce() -> ClipSpeed) -> Jump {
        let on_the_spot = if leap.is_walked() {
            let of_clip = of_clip();
            let share = if of_clip.least > speed { of_clip.least } else { speed } / of_clip.made_for;
            // the game compares this way round
            1.0 - if share > MOST { MOST } else { share }
        } else {
            1.0
        };
        Jump { leap, from_right_leg, on_the_spot }
    }

    /// Whether its player can do something else: `landed`, its last part's clip is over.
    pub fn lets_go(landed: bool, body: &impl Body) -> bool {
        landed || body.legs() == Legs::Neither || !body.alive()
    }
}

/// The least of a jump on the spot is in any.
const MOST: f32 = 0.99;

/// How fast the clip of a sprint's step plays that one makes ready to jump in: what is left of the step, s, how fast it
/// plays now, and in how long the jump's clips come in, s (the game's setting `jump_prepare_interval_length`: 0.1 as the
/// exe has it, 0.040 as its startup.cfg sets it).
pub fn hurry(left: f32, speed: f32, within: f32) -> f32 {
    (left - speed * within) / within * 0.5 + speed
}

/// Which of so many ways one dies, drawn from a seed: it leaves the next.
pub fn way_to_die(seed: &mut u32, ways: u32) -> u8 {
    *seed = seed.wrapping_mul(0x0808_8405).wrapping_add(1);
    ((u64::from(*seed) * u64::from(ways)) >> 32) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    struct Facts {
        alive: bool,
        keys: u32,
        legs: Legs,
        broken_arms: u8,
        headroom: bool,
        hands: bool,
        strikes: bool,
        tired: bool,
        stagger: f32,
    }

    const WELL: Facts = Facts {
        alive: true,
        keys: 0,
        legs: Legs::Both,
        broken_arms: 0,
        headroom: true,
        hands: true,
        strikes: false,
        tired: false,
        stagger: 0.0,
    };

    fn holds(keys: u32) -> Facts {
        Facts { keys, ..WELL }
    }

    impl Body for Facts {
        fn alive(&self) -> bool {
            self.alive
        }
        fn keys(&self) -> Keys {
            Keys(self.keys)
        }
        fn legs(&self) -> Legs {
            self.legs
        }
        fn broken_arms(&self) -> u8 {
            self.broken_arms
        }
        fn has_headroom(&self) -> bool {
            self.headroom
        }
        fn on_ground(&self) -> bool {
            true
        }
        fn is_tired(&self) -> bool {
            self.tired
        }
        fn has_stamina_to_jump(&self) -> bool {
            true
        }
        fn is_overburdened(&self) -> bool {
            false
        }
        fn stagger(&self) -> f32 {
            self.stagger
        }
        fn carries_a_prize(&self) -> bool {
            false
        }
        fn kit_forbids_sprint(&self) -> bool {
            false
        }
        fn hands_let_sprint(&self) -> bool {
            self.hands
        }
        fn hands_let_jump(&self) -> bool {
            self.hands
        }
        fn strikes(&self) -> bool {
            self.strikes
        }
    }

    const SPRINT: u32 = Keys::SPRINT | Keys::FORWARD;

    #[test]
    fn opposite_keys_cancel() {
        for (keys, way) in [
            (0, Way::Nowhere),
            (Keys::FORWARD | Keys::BACK, Way::Nowhere),
            (Keys::FORWARD | Keys::BACK | Keys::LEFT, Way::Left),
            (Keys::LEFT | Keys::RIGHT | Keys::BACK, Way::Back),
            (Keys::FORWARD | Keys::RIGHT, Way::ForwardRight),
            (Keys::BACK | Keys::RIGHT, Way::BackRight),
            (Keys::BACK | Keys::LEFT, Way::BackLeft),
        ] {
            assert_eq!(Keys(keys).way(), way, "{keys:b}");
        }
    }

    #[test]
    fn the_keys_lead_from_one_posture_to_another() {
        use Posture::*;
        for (from, body, to) in [
            (Stands, WELL, None),
            (Stands, holds(Keys::LEFT), Some(Runs)),
            (Runs, holds(Keys::LEFT), None),
            (Runs, WELL, Some(Stands)),
            (Stands, holds(SPRINT), Some(Sprints)),
            (Sprints, holds(SPRINT), None),
            (Sprints, holds(SPRINT | Keys::JUMP), Some(Jumps)),
            (Runs, holds(SPRINT | Keys::JUMP), Some(Sprints)),
            (Runs, holds(Keys::FORWARD | Keys::JUMP), Some(Jumps)),
            (Sprints, holds(SPRINT | Keys::AIM), Some(Runs)),
            (Sprints, Facts { broken_arms: 2, ..holds(SPRINT | Keys::AIM) }, None),
            (Sprints, holds(SPRINT | Keys::CROUCH), Some(CrouchWalks)),
            (Jumps, WELL, Some(Stands)),
            (Jumps, holds(SPRINT), Some(Sprints)),
            (Stands, holds(Keys::CROUCH), Some(Crouches)),
            (Crouches, holds(Keys::CROUCH), None),
            (Crouches, holds(Keys::CROUCH | Keys::BACK), Some(CrouchWalks)),
            (CrouchWalks, holds(Keys::CROUCH), Some(Crouches)),
            (Crouches, Facts { headroom: false, ..WELL }, None),
            (Crouches, holds(SPRINT), Some(Sprints)),
            (CrouchWalks, holds(Keys::BACK), Some(Runs)),
            // who has no leg to stand on crawls where they lie, and does not get up
            (Runs, Facts { legs: Legs::Neither, ..holds(Keys::FORWARD) }, Some(Crouches)),
            (Crouches, Facts { legs: Legs::Neither, ..holds(Keys::FORWARD) }, None),
            (Runs, Facts { legs: Legs::One, ..holds(SPRINT | Keys::JUMP) }, None),
            (Runs, Facts { tired: true, ..holds(SPRINT) }, None),
            (Runs, Facts { stagger: -0.2, ..holds(SPRINT) }, None),
            (Runs, Facts { hands: false, ..holds(SPRINT | Keys::JUMP) }, None),
            (Jumps, Facts { alive: false, ..WELL }, Some(Dead)),
            (Dead, Facts { alive: false, ..WELL }, None),
            (Dead, holds(SPRINT), Some(Stands)),
        ] {
            assert_eq!(from.next(&body), to, "{from:?} with {:b}", body.keys);
        }
    }

    #[test]
    fn a_strike_is_not_left_for_another_posture() {
        let strikes = Facts { strikes: true, ..WELL };
        assert!(!Posture::Sprints.lets_go(&strikes));
        assert!(Posture::Runs.lets_go(&strikes));
    }

    #[test]
    fn one_aims_on_their_feet() {
        let aims = |posture: Posture| posture.aims(&holds(Keys::AIM));
        assert_eq!(Posture::ALL.map(aims), [true, true, false, false, true, true, false]);
        assert!(!Posture::Stands.aims(&Facts { broken_arms: 2, ..holds(Keys::AIM) }));
    }

    #[test]
    fn a_jump_out_of_a_sprint_is_a_long_one() {
        assert_eq!(Leap::of(Way::ForwardLeft, || true), Leap::LongLeft);
        assert_eq!(Leap::of(Way::ForwardLeft, || false), Leap::ForwardLeft);
        assert_eq!(Leap::of(Way::Left, || panic!("asked")), Leap::Left);
        assert_eq!(Part::first(Leap::LongLeft), Part::Prepare);
        assert_eq!(Part::first(Leap::Left), Part::ShortStart);
    }

    #[test]
    fn a_jumps_clip() {
        assert_eq!((5..=12).map(|n| Leap::at(n).unwrap().clip(true)).collect::<Vec<_>>(), [4, 8, 12, 16, 20, 24, 28, 32]);
        assert_eq!([Leap::Long, Leap::LongRight, Leap::LongLeft].map(|leap| leap.clip(false)), [0x28, 0x30, 0x38]);
        assert_eq!(Leap::Long.clip(true), 0x24);
        assert_eq!((Leap::at(0), Leap::at(13)), (None, None));
    }

    #[test]
    fn a_seed_says_how_one_dies() {
        let mut seed = 0;
        assert_eq!((way_to_die(&mut seed, 4), seed), (0, 1));
        assert_eq!((way_to_die(&mut seed, 4), seed), (0, 0x0808_8406));
        seed = 0x1000_0000;
        assert_eq!((way_to_die(&mut seed, 4), seed), (1, 0x5000_0001));
    }

    #[test]
    fn a_step_is_hurried_to_its_end() {
        assert_eq!(hurry(0.1, 1.0, 0.1), 1.0);
        assert!((hurry(0.3, 1.0, 0.1) - 2.0).abs() < 1.0e-6);
        // as a game has it: its startup.cfg says 0.040
        assert!((hurry(0.1, 1.0, 0.04) - 1.75).abs() < 1.0e-6);
    }

    #[test]
    fn a_slow_jump_is_more_on_the_spot() {
        let of = |leap, speed| Jump::new(leap, true, speed, || ClipSpeed { made_for: 4.0, least: 0.5 }).on_the_spot;
        assert_eq!(of(Leap::Up, 3.0), 1.0);
        assert_eq!(of(Leap::Long, 3.0), 1.0);
        assert_eq!(of(Leap::Back, 1.0), 0.75);
        assert_eq!(of(Leap::Back, 0.0), 0.875);
        assert_eq!(of(Leap::Back, 9.0), 1.0 - 0.99);
    }
}
