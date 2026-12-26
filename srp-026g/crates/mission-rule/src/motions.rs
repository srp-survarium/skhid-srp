//! The motions that a calm body can be told to play: the rows of the match's table of them.
//!
//! A motion is a clip or three of the match's own list of clips. One that is played once is over by
//! itself. One that is held goes on until the server ends it; it may have a way in and a way out.
//! A free left hand is on the weapon before it leaves and again after it is back ([`HandTimes`]).

use core::num::NonZeroU16;

/// The motions that a match can have: all that a command can name beside none.
pub const MOTIONS: u8 = 127;
/// A table of a list of the game's clips.
pub const TABLE: u8 = 54;
/// The clips that a match's list of motions has room for: a man who stands has two tables, with his sights down and up,
/// and one who crouches has two.
pub const CLIPS: u8 = 4 * TABLE;
/// The game eases a hand from one place to another in this time: its long blend, the value at 0xA6FB78.
pub const HAND_EASE_MS: u32 = 300;

/// A row of the match's table of motions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MotionRow(u8);

impl MotionRow {
    pub const fn new(row: u8) -> Option<MotionRow> {
        if row < MOTIONS { Some(MotionRow(row)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }

    /// The number of a row or of none, 0, in the bits of a command and in the world.
    pub(crate) const fn number(row: Option<MotionRow>) -> u8 {
        match row {
            Some(MotionRow(row)) => row + 1,
            None => 0,
        }
    }

    /// The row of a [`number`](Self::number) below 128.
    pub(crate) const fn of_number(number: u8) -> Option<MotionRow> {
        match number.checked_sub(1) {
            Some(row) => MotionRow::new(row),
            None => None,
        }
    }
}

/// A clip of the match's list of motions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClipSlot(u8);

impl ClipSlot {
    pub const fn new(slot: u8) -> Option<ClipSlot> {
        if slot < CLIPS { Some(ClipSlot(slot)) } else { None }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The slots of the list that a match's motions have. The others of a list are the clips that every list has there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClipSlots([u64; (CLIPS as usize).div_ceil(64)]);

impl ClipSlots {
    pub fn iter(self) -> impl Iterator<Item = ClipSlot> {
        let has = move |slot: &u8| self.0[usize::from(slot / 64)] >> (slot % 64) & 1 != 0;
        (0..CLIPS).filter(has).map(ClipSlot)
    }
}

impl FromIterator<ClipSlot> for ClipSlots {
    fn from_iter<I: IntoIterator<Item = ClipSlot>>(slots: I) -> Self {
        let mut all = ClipSlots::default();
        for ClipSlot(slot) in slots {
            all.0[usize::from(slot / 64)] |= 1 << (slot % 64);
        }
        all
    }
}

/// A clip that is played once, and how long that takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub clip: ClipSlot,
    pub ms: u16,
}

/// What a man does under his motion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum During {
    #[default]
    Stands,
    Walks,
    Crouches,
}

/// Where a man's left hand is under his motion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeftHand {
    #[default]
    OnTheWeapon,
    /// Where the clip has it.
    Free,
}

/// When a free left hand is off the weapon. Each of the two ways takes [`HAND_EASE_MS`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandTimes {
    /// It sets off this many ms after the motion began.
    pub leaves: u16,
    /// It is on the weapon again this many ms into the motion's last clip. None: a standing man's is there when that
    /// clip gives way; a crouched man's is left to the game's own pick, which takes him then.
    pub back: Option<NonZeroU16>,
}

/// Where a man's gun is under his motion.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowGun {
    /// In his right hand, as ever.
    #[default]
    Held,
    /// Not to be seen: both his hands are where the clip has them.
    Away,
    /// Drawn where the clip has it, on his back or on the ground, and both his hands are where the clip has them.
    OffHands,
}

/// A thing in his hand under a motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InHand {
    pub thing: HandThing,
    pub grip: Grip,
    /// Of a clip that is played once, the part in which it is in his hand, from and until that many tenths of a second
    /// after the clip began: a thing that passes from hand to hand is one man's until a moment and the other's from
    /// it. None: all the time of the motion.
    pub between: Option<(u8, u8)>,
}

impl InHand {
    /// The thing that is in his hand `ms` after the clip began.
    fn at(self, ms: u32) -> Option<(HandThing, Grip)> {
        let there = self.between.is_none_or(|(from, until)| (u32::from(from) * 100..u32::from(until) * 100).contains(&ms));
        there.then_some((self.thing, self.grip))
    }
}

/// How a thing lies to a hand. It is the same way up in the world either way: a hand that takes a map from above has
/// it under its palm, and the map still shows its face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    OnPalm,
    /// Only of a clip that is played once.
    UnderPalm,
}

/// A small thing that a motion's clip has on a man: in his right hand, or round his left forearm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandThing {
    Cigarette,
    Bottle,
    Sheet,
    Map,
    Rope,
    /// A pair of night-vision goggles, folded. A hand has one in one of three ways, each with its own lie in it: held
    /// out to another, taken from another, drawn out of a bag.
    Goggles,
    GogglesTaken,
    GogglesDrawn,
    /// A roll of gauze with its loose end, as the hand that winds it has it.
    Gauze,
    /// The turns of gauze round the left forearm of a man who is being bandaged.
    ArmTurns,
}

impl HandThing {
    pub const ALL: [HandThing; 10] = [
        HandThing::Cigarette,
        HandThing::Bottle,
        HandThing::Sheet,
        HandThing::Map,
        HandThing::Rope,
        HandThing::Goggles,
        HandThing::GogglesTaken,
        HandThing::GogglesDrawn,
        HandThing::Gauze,
        HandThing::ArmTurns,
    ];

    /// Its word in the list of the motions' clips.
    pub const fn word(self) -> &'static str {
        match self {
            HandThing::Cigarette => "cigarette",
            HandThing::Bottle => "bottle",
            HandThing::Sheet => "sheet",
            HandThing::Map => "map",
            HandThing::Rope => "rope",
            HandThing::Goggles => "goggles",
            HandThing::GogglesTaken => "goggles-taken",
            HandThing::GogglesDrawn => "goggles-drawn",
            HandThing::Gauze => "gauze",
            HandThing::ArmTurns => "arm-turns",
        }
    }

    /// Whether it is a pair of goggles, which whoever holds it does not have on his head.
    pub const fn is_goggles(self) -> bool {
        matches!(self, HandThing::Goggles | HandThing::GogglesTaken | HandThing::GogglesDrawn)
    }

    /// The number of a thing or of none, 0, in its byte of a row.
    fn number(thing: Option<HandThing>) -> u8 {
        thing.map_or(0, |thing| thing as u8 + 1)
    }

    /// None for a number that no thing has.
    fn of_number(number: u8) -> Option<Option<HandThing>> {
        match number.checked_sub(1) {
            None => Some(None),
            Some(at) => HandThing::ALL.get(usize::from(at)).copied().map(Some),
        }
    }
}

// A row writes a thing as one more than its place in the list, in a byte: every number must fit it and read back.
const _: () = {
    assert!(HandThing::ALL.len() < u8::MAX as usize, "a thing's number no longer fits its byte of a row");
    let mut at = 0;
    while at < HandThing::ALL.len() {
        assert!(HandThing::ALL[at] as usize == at, "the list of the things is not in the order of their numbers");
        at += 1;
    }
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Played {
    Once(Part),
    Held { into: Option<Part>, held: ClipSlot, out: Option<Part> },
}

impl Default for Played {
    fn default() -> Self {
        Played::Once(Part::default())
    }
}

/// A row of the table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    pub during: During,
    pub left: LeftHand,
    /// Of a free hand only.
    pub times: HandTimes,
    pub gun: RowGun,
    /// Only one that is played once has a thing for a part of its time.
    pub thing: Option<InHand>,
    pub played: Played,
}

/// The clip that a man plays of his motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playing {
    pub during: During,
    /// Where his left hand is to be now ([`HandTimes`]).
    pub left: LeftHand,
    pub gun: RowGun,
    pub thing: Option<(HandThing, Grip)>,
    pub clip: ClipSlot,
    /// The world's ms at which this clip began.
    pub since: u32,
}

/// What a body was told last, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Told {
    Plays { motion: MotionRow, since: u32 },
    /// To end this one, which is held.
    Ends { motion: MotionRow, since: u32 },
}

impl Told {
    pub(crate) fn motion(self) -> MotionRow {
        match self {
            Told::Plays { motion, .. } | Told::Ends { motion, .. } => motion,
        }
    }
}

impl During {
    const fn number(self) -> u8 {
        match self {
            During::Stands => 0,
            During::Walks => 1,
            During::Crouches => 2,
        }
    }

    const fn of(number: u8) -> Option<During> {
        match number {
            0 => Some(During::Stands),
            1 => Some(During::Walks),
            2 => Some(During::Crouches),
            _ => None,
        }
    }
}

/// In the first byte of a row, above what he does under it. Two bits say where his hands and gun are: the gun in the
/// right one and the left one on it or free; or both free, the gun not to be seen or drawn where the clip has it.
const HELD: u8 = 4;
/// Where his hands and his gun are, a number in the two bits of these.
const HANDS: u8 = 8 | 16;
const LEFT_FREE: u8 = 8;
const GUN_AWAY: u8 = 16;
const GUN_OFF_HANDS: u8 = 24;
/// In the place of a clip: he has no such part.
const NO_CLIP: u8 = 0xFF;
// A clip that is played once has no way in: in this byte's place it says that the thing is under the palm.
const UNDER_PALM: u8 = 0xFE;

impl Motion {
    pub(crate) const BYTES: usize = 13;

    pub(crate) fn encode(self) -> [u8; Self::BYTES] {
        let window = self.thing.and_then(|thing| thing.between).map_or([0, 0], |(from, until)| [from, until]);
        let (held, main, first, last) = match self.played {
            Played::Once(Part { clip, ms }) => {
                let [low, high] = ms.to_le_bytes();
                let under = self.thing.is_some_and(|thing| thing.grip == Grip::UnderPalm);
                (0, clip, [if under { UNDER_PALM } else { NO_CLIP }, low, high], [NO_CLIP, window[0], window[1]])
            }
            Played::Held { into, held, out } => (HELD, held, encode_part(into), encode_part(out)),
        };
        let ([into, a, b], [out, c, d]) = (first, last);

        // A gun that is away has no hand on it.
        let hands = match (self.gun, self.left) {
            (RowGun::Held, LeftHand::OnTheWeapon) => 0,
            (RowGun::Held, LeftHand::Free) => LEFT_FREE,
            (RowGun::Away, _) => GUN_AWAY,
            (RowGun::OffHands, _) => GUN_OFF_HANDS,
        };
        let ([e, f], [g, h]) = (self.times.leaves.to_le_bytes(), self.times.back.map_or(0, NonZeroU16::get).to_le_bytes());
        let thing = HandThing::number(self.thing.map(|thing| thing.thing));
        [self.during.number() | held | hands, main.0, into, a, b, out, c, d, e, f, g, h, thing]
    }

    /// None for bytes that no row writes.
    pub(crate) fn decode([what, main, into, a, b, out, c, d, e, f, g, h, thing]: [u8; Self::BYTES]) -> Option<Motion> {
        let clip = ClipSlot::new(main)?;
        let (played, grip, between) = if what & HELD != 0 {
            let played = Played::Held { into: decode_part([into, a, b])?, held: clip, out: decode_part([out, c, d])? };
            (played, Grip::OnPalm, None)
        } else {
            (out == NO_CLIP).then_some(())?;
            let grip = match into {
                NO_CLIP => Grip::OnPalm,
                UNDER_PALM => Grip::UnderPalm,
                _ => return None,
            };
            let between = match (c, d) {
                (0, 0) => None,
                (from, until) => Some((from < until).then_some((from, until))?),
            };
            (Played::Once(Part { clip, ms: u16::from_le_bytes([a, b]) }), grip, between)
        };
        let (gun, left) = match what & HANDS {
            0 => (RowGun::Held, LeftHand::OnTheWeapon),
            LEFT_FREE => (RowGun::Held, LeftHand::Free),
            GUN_AWAY => (RowGun::Away, LeftHand::Free),
            _ => (RowGun::OffHands, LeftHand::Free),
        };
        let thing = match HandThing::of_number(thing)? {
            Some(thing) => Some(InHand { thing, grip, between }),
            None => (between.is_none() && grip == Grip::OnPalm).then_some(None)?,
        };
        let times = HandTimes { leaves: u16::from_le_bytes([e, f]), back: NonZeroU16::new(u16::from_le_bytes([g, h])) };
        // only a hand that goes back to a weapon that it can see has times
        ((left == LeftHand::Free && gun == RowGun::Held) || times == HandTimes::default()).then_some(())?;
        let during = During::of(what & !(HELD | HANDS))?;
        Some(Motion { during, left, gun, thing, times, played })
    }

    /// All that he can play of it.
    pub(crate) fn clips(self) -> impl Iterator<Item = ClipSlot> {
        let (one, into, out) = match self.played {
            Played::Once(Part { clip, .. }) => (clip, None, None),
            Played::Held { into, held, out } => (held, into, out),
        };
        [into, out].into_iter().flatten().map(|part| part.clip).chain([one])
    }

    /// The clip of `told`, which is of this row, at the time `now`. None: it is over.
    ///
    /// The clip is the one for `ahead` ms later, for whoever has to pick it that long before it is seen; the left hand
    /// is where it is to be at `now`.
    pub(crate) fn playing(self, told: Told, now: u32, ahead: u32) -> Option<Playing> {
        let Motion { during, gun, thing, .. } = self;
        let then = now.saturating_add(ahead);
        let left = self.hand(told, now, ahead);
        let playing = |clip, since: u32| {
            let thing = thing.and_then(|thing| thing.at(now.saturating_sub(since)));
            Playing { during, left, gun, thing, clip, since }
        };
        let part = |Part { clip, ms }: Part, since: u32| {
            (then.checked_sub(since)? < u32::from(ms)).then_some(playing(clip, since))
        };
        match (told, self.played) {
            (Told::Plays { since, .. }, Played::Once(once)) => part(once, since),
            (Told::Plays { since, .. }, Played::Held { into, held, .. }) => {
                let held_from = since.saturating_add(into.map_or(0, |into| u32::from(into.ms)));
                into.and_then(|into| part(into, since)).or(Some(playing(held, held_from)))
            }
            (Told::Ends { since, .. }, Played::Held { out, .. }) => part(out?, since),
            (Told::Ends { .. }, Played::Once(_)) => None,
        }
    }

    /// Where the left hand is to be at `now`: it leaves the weapon on the motion's way off it and returns on its way
    /// back, each at the row's own time.
    fn hand(self, told: Told, now: u32, ahead: u32) -> LeftHand {
        if self.left == LeftHand::OnTheWeapon {
            return LeftHand::OnTheWeapon;
        }
        // A gun that is away is nothing to reach for.
        if self.gun == RowGun::Away {
            return LeftHand::Free;
        }
        // whether this is the way off the weapon, and the clip that the motion is over with, if this is it
        let (since, leaving, last) = match (told, self.played) {
            (Told::Plays { since, .. }, Played::Once(once)) => (since, true, Some(once)),
            (Told::Plays { since, .. }, Played::Held { .. }) => (since, true, None),
            (Told::Ends { since, .. }, Played::Held { out, .. }) => (since, false, out),
            (Told::Ends { .. }, Played::Once(_)) => return LeftHand::OnTheWeapon,
        };
        let at = now.saturating_sub(since);
        let not_yet = leaving && at < u32::from(self.times.leaves);
        let called_back = last.is_some_and(|end| {
            // A standing man's next clip takes over `ahead` before this one ends, with the hand at the weapon where its
            // own clip had it, which is not the place of every weapon: there by then, unless the row says when.
            let at_its_end = (self.gun == RowGun::Held && self.during != During::Crouches).then(|| u32::from(end.ms).saturating_sub(ahead));
            let back = self.times.back.map(|back| u32::from(back.get())).or(at_its_end);
            back.is_some_and(|back| at.saturating_add(HAND_EASE_MS) >= back)
        });
        if not_yet || called_back { LeftHand::OnTheWeapon } else { LeftHand::Free }
    }
}

fn encode_part(part: Option<Part>) -> [u8; 3] {
    let Some(Part { clip, ms }) = part else { return [NO_CLIP, 0, 0] };
    let [low, high] = ms.to_le_bytes();
    [clip.0, low, high]
}

fn decode_part([clip, low, high]: [u8; 3]) -> Option<Option<Part>> {
    let ms = u16::from_le_bytes([low, high]);
    if clip == NO_CLIP {
        return (ms == 0).then_some(None);
    }
    Some(Some(Part { clip: ClipSlot::new(clip)?, ms }))
}
