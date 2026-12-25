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
}

/// A small thing in a man's right hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandThing {
    Cigarette,
    Bottle,
    Sheet,
    Map,
    Rope,
}

impl HandThing {
    pub const ALL: [HandThing; 5] = [HandThing::Cigarette, HandThing::Bottle, HandThing::Sheet, HandThing::Map, HandThing::Rope];

    /// Its word in the list of the motions' clips.
    pub const fn word(self) -> &'static str {
        match self {
            HandThing::Cigarette => "cigarette",
            HandThing::Bottle => "bottle",
            HandThing::Sheet => "sheet",
            HandThing::Map => "map",
            HandThing::Rope => "rope",
        }
    }

    /// The number of a thing or of none, 0, in a row's byte.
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
    pub thing: Option<HandThing>,
    pub played: Played,
}

/// The clip that a man plays of his motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playing {
    pub during: During,
    /// Where his left hand is to be now ([`HandTimes`]).
    pub left: LeftHand,
    pub gun: RowGun,
    pub thing: Option<HandThing>,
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

/// In the first byte of a row, above what he does under it.
const HELD: u8 = 4;
/// Where his hands and his gun are, a number in the two bits of these; the fourth number is free for another state.
const HANDS: u8 = 8 | 16;
const LEFT_FREE: u8 = 8;
const GUN_AWAY: u8 = 16;
/// The thing's number is in the bits above these.
const THING: u32 = 5;
/// In the place of a clip: he has no such part.
const NO_CLIP: u8 = 0xFF;

impl Motion {
    pub(crate) const BYTES: usize = 12;

    pub(crate) fn encode(self) -> [u8; Self::BYTES] {
        let (held, main, first, last) = match self.played {
            Played::Once(Part { clip, ms }) => {
                let [low, high] = ms.to_le_bytes();
                (0, clip, [NO_CLIP, low, high], encode_part(None))
            }
            Played::Held { into, held, out } => (HELD, held, encode_part(into), encode_part(out)),
        };
        let ([into, a, b], [out, c, d]) = (first, last);

        // A gun that is away has no hand on it.
        let hands = match (self.gun, self.left) {
            (RowGun::Held, LeftHand::OnTheWeapon) => 0,
            (RowGun::Held, LeftHand::Free) => LEFT_FREE,
            (RowGun::Away, _) => GUN_AWAY,
        };
        let ([e, f], [g, h]) = (self.times.leaves.to_le_bytes(), self.times.back.map_or(0, NonZeroU16::get).to_le_bytes());
        let thing = HandThing::number(self.thing) << THING;
        [self.during.number() | held | hands | thing, main.0, into, a, b, out, c, d, e, f, g, h]
    }

    /// None for bytes that no row writes.
    pub(crate) fn decode([what, main, into, a, b, out, c, d, e, f, g, h]: [u8; Self::BYTES]) -> Option<Motion> {
        let clip = ClipSlot::new(main)?;
        let played = if what & HELD != 0 {
            Played::Held { into: decode_part([into, a, b])?, held: clip, out: decode_part([out, c, d])? }
        } else {
            (into == NO_CLIP && decode_part([out, c, d])?.is_none()).then_some(())?;
            Played::Once(Part { clip, ms: u16::from_le_bytes([a, b]) })
        };
        let (gun, left) = match what & HANDS {
            0 => (RowGun::Held, LeftHand::OnTheWeapon),
            LEFT_FREE => (RowGun::Held, LeftHand::Free),
            GUN_AWAY => (RowGun::Away, LeftHand::Free),
            _ => return None,
        };
        let times = HandTimes { leaves: u16::from_le_bytes([e, f]), back: NonZeroU16::new(u16::from_le_bytes([g, h])) };
        // only a hand that goes back to a weapon that it can see has times
        ((left == LeftHand::Free && gun == RowGun::Held) || times == HandTimes::default()).then_some(())?;
        let thing = HandThing::of_number(what >> THING)?;
        let during = During::of(what & ((1 << THING) - 1) & !(HELD | HANDS))?;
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
        let playing = |clip, since| Playing { during, left, gun, thing, clip, since };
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
            let at_its_end = (self.during != During::Crouches).then(|| u32::from(end.ms).saturating_sub(ahead));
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
