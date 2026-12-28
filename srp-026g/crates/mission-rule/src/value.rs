//! The bytes a command travels in: the mission's values of a profile input.

use crate::kept::{ALONG_BITS, TOLD_BITS};
use crate::ease::Spot;
use crate::teleport::Aside;
use crate::directed::DIRECTION_BITS;
use crate::command::{Comes, DOOR_BITS, MUSIC_BITS, PAIR_BITS, PointRow, RESTART_BITS, SceneryRow};
use crate::held::View;
use match_place::PLACES;

/// A number of `N` bits, eight at most.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bits<const N: u32>(u8);

impl<const N: u32> Bits<N> {
    /// The lowest `N` bits of `number`.
    pub(crate) const fn low(number: u32) -> Bits<N> {
        Bits((number & ((1 << N) - 1)) as u8)
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A profile input's value (0xDE, relayed as 0xF3) that is the mission's, which only the match
/// server sends. The place's tick keeps the next kit for any value of 3 or more (0x321790), so one
/// changes no kit in any game; from 0x80 on the values are Dead Man's Switch's and the shooting
/// range's weapon desk's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    /// A command begins: [`Code::data`] values of [`Value::Data`] follow.
    Code(Code),
    /// Six bits of the command that has begun, the lowest first.
    Data(Bits<DATA_BITS>),
}

/// Which command begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// [`Command::Spawn`](crate::Command::Spawn), with the highest three of its 21 bits: its data
    /// then take three values and not four, so a wave of bodies comes a fifth sooner. Who comes has codes of its own.
    Spawn(Comes, Bits<SPAWN_CODE_BITS>),
    /// [`Command::End`](crate::Command::End).
    End,
    /// [`Command::LayTrap`](crate::Command::LayTrap).
    LayTrap,
    /// [`Command::TakeTrap`](crate::Command::TakeTrap).
    TakeTrap,
    /// [`Command::Calm`](crate::Command::Calm) of a body that walks, or that is calm no more.
    Calm,
    /// [`Command::Calm`](crate::Command::Calm) of a body that jogs: a code of its own, so that every calm command
    /// stays two values.
    Jogs,
    /// [`Command::Calm`](crate::Command::Calm) of a body that steps to an exact place.
    Steps,
    /// [`Command::FightEnded`](crate::Command::FightEnded).
    FightEnded,
    /// [`Command::Motion`](crate::Command::Motion).
    Motion,
    /// [`Command::BeginSound`](crate::Command::BeginSound).
    BeginSound,
    /// [`Command::EndSound`](crate::Command::EndSound).
    EndSound,
    /// [`Command::Turn`](crate::Command::Turn).
    Turn,
    /// [`Command::Blast`](crate::Command::Blast).
    Blast,
    /// [`Command::Say`](crate::Command::Say).
    Say,
    /// [`Command::Door`](crate::Command::Door).
    Door,
    /// [`Command::GoOn`](crate::Command::GoOn).
    GoOn,
    /// [`Command::Hold`](crate::Command::Hold).
    Hold,
    /// [`Command::Guard`](crate::Command::Guard).
    Guard,
    /// [`Command::Keep`](crate::Command::Keep).
    Keep,
    /// [`Command::PutBack`](crate::Command::PutBack).
    PutBack,
    /// [`Command::Music`](crate::Command::Music).
    Music,
    /// [`Command::Light`](crate::Command::Light).
    Light,
    /// [`Command::Thing`](crate::Command::Thing), by where it is to be.
    HideThing,
    LayThing,
    GiveThing,
    /// [`Command::PlayersFrom`](crate::Command::PlayersFrom).
    PlayersFrom,
    /// [`Command::Restart`](crate::Command::Restart).
    Restart,
    /// [`Command::Job`](crate::Command::Job).
    Job,
    /// [`Command::Stow`](crate::Command::Stow).
    Stow,
    /// [`Command::Teleport`](crate::Command::Teleport).
    Teleport,
    /// [`Command::Pair`](crate::Command::Pair).
    Pair,
    /// [`Command::Direct`](crate::Command::Direct).
    Direct,
    /// [`Command::Ease`](crate::Command::Ease).
    Ease,
    /// [`Command::NightVision`](crate::Command::NightVision).
    NightVision,
    /// [`Command::GogglesDown`](crate::Command::GogglesDown).
    GogglesDown,
    /// [`Command::BagsOn`](crate::Command::BagsOn).
    BagsOn,
    /// [`Command::GogglesUp`](crate::Command::GogglesUp).
    GogglesUp,
}

const BLAST: u8 = 0x07;
const SAY: u8 = 0x27;
/// Under 3 a value would change a player's next kit.
const DOOR: u8 = 0x06;
const SPAWN: u8 = 0x08;
const SPAWN_LAST: u8 = SPAWN + (1 << SPAWN_CODE_BITS) - 1;
const END: u8 = 0x10;
const LAY_TRAP: u8 = 0x11;
const TAKE_TRAP: u8 = 0x12;
const CALM: u8 = 0x13;
const FIGHT_ENDED: u8 = 0x14;
const MOTION: u8 = 0x15;
const BEGIN_SOUND: u8 = 0x16;
const END_SOUND: u8 = 0x17;
const SPAWN_AGAIN: u8 = 0x18;
const SPAWN_AGAIN_LAST: u8 = SPAWN_AGAIN + (1 << SPAWN_CODE_BITS) - 1;
const PLAYERS_FROM: u8 = 0x20;
const RESTART: u8 = 0x21;
const GO_ON: u8 = 0x22;
const TURN: u8 = 0x26;
const JOB: u8 = 0x2A;
const STOW: u8 = 0x2B;
const PAIR: u8 = 0x2C;
const EASE: u8 = 0x2D;
const NIGHT_VISION: u8 = 0x2E;
const TELEPORT: u8 = 0x2F;
const DIRECT: u8 = 0x31;
const LIGHT: u8 = 0x30;
const GOGGLES_DOWN: u8 = 0x35;
const BAGS_ON: u8 = 0x37;
const GOGGLES_UP: u8 = 0x38;
const HIDE_THING: u8 = 0x23;
const LAY_THING: u8 = 0x24;
const GIVE_THING: u8 = 0x25;
const JOGS: u8 = 0x3E;
const STEPS: u8 = 0x36;
const HOLD: u8 = 0x3F;
const GUARD: u8 = 0x28;
const KEEP: u8 = 0x33;
const PUT_BACK: u8 = 0x34;
const MUSIC: u8 = 0x29;
const DATA: u8 = 0x40;
const AFTER_DATA: u8 = 0x80;

/// The bits a data value carries.
pub(crate) const DATA_BITS: u32 = 6;
const SPAWN_CODE_BITS: u32 = 3;
pub(crate) const SPAWN_DATA: u8 = 3;
const END_DATA: u8 = 1;
const TRAP_DATA: u8 = 1;
const CALM_DATA: u8 = 1;
const FIGHT_ENDED_DATA: u8 = 1;
const MOTION_DATA: u8 = 2;
const JOB_DATA: u8 = 2;
const STOW_DATA: u8 = 1;
/// A place, whether it names a point, the point and the place beside it.
const TELEPORT_DATA: u8 = (crate::command::PLACE_BITS + 1 + PointRow::BITS + Aside::BITS).div_ceil(DATA_BITS) as u8;
/// A place and a spot.
const EASE_DATA: u8 = (crate::command::PLACE_BITS + Spot::BITS).div_ceil(DATA_BITS) as u8;
const PAIR_DATA: u8 = PAIR_BITS.div_ceil(DATA_BITS) as u8;
const _: () = assert!(PAIR_DATA <= HOLD_DATA);
const SOUND_DATA: u8 = 1;
const BLAST_DATA: u8 = 1;
const SAY_DATA: u8 = 2;
const DOOR_DATA: u8 = DOOR_BITS.div_ceil(DATA_BITS) as u8;
const GO_ON_DATA: u8 = 1;
const TURN_DATA: u8 = (SceneryRow::BITS + 1).div_ceil(DATA_BITS) as u8;
const GUARD_DATA: u8 = PLACES.div_ceil(DATA_BITS as u8);
/// A place, which of its numbers, and the number.
const KEEP_DATA: u8 = (crate::command::PLACE_BITS + ALONG_BITS + TOLD_BITS).div_ceil(DATA_BITS) as u8;
const _: () = assert!(KEEP_DATA <= EASE_DATA);
const MUSIC_DATA: u8 = MUSIC_BITS.div_ceil(DATA_BITS) as u8;
const LIGHT_DATA: u8 = crate::command::LIGHT_BITS.div_ceil(DATA_BITS) as u8;
const NIGHT_VISION_DATA: u8 = 1;
const GOGGLES_DOWN_DATA: u8 = PLACES.div_ceil(DATA_BITS as u8);
const BAGS_ON_DATA: u8 = PLACES.div_ceil(DATA_BITS as u8);
const GOGGLES_UP_DATA: u8 = PLACES.div_ceil(DATA_BITS as u8);
const HOLD_DATA: u8 = View::BITS.div_ceil(DATA_BITS) as u8;
const DIRECT_DATA: u8 = (crate::command::PLACE_BITS + DIRECTION_BITS).div_ceil(DATA_BITS) as u8;
const _: () = assert!(DIRECT_DATA <= EASE_DATA);
const HIDE_THING_DATA: u8 = 1;
const LAY_THING_DATA: u8 = 2;
const GIVE_THING_DATA: u8 = 2;
const PLAYERS_FROM_DATA: u8 = PointRow::BITS.div_ceil(DATA_BITS) as u8;
const RESTART_DATA: u8 = RESTART_BITS.div_ceil(DATA_BITS) as u8;
/// The most data values a command has.
pub(crate) const MOST_DATA: usize = EASE_DATA as usize;
const _: () = assert!(HOLD_DATA <= EASE_DATA);
/// The bits of a spawn that its data carry; its code carries the three above them.
pub(crate) const SPAWN_DATA_BITS: u32 = SPAWN_DATA as u32 * DATA_BITS;

impl Code {
    /// How many data values its command has.
    pub const fn data(self) -> u8 {
        match self {
            Code::Spawn(..) => SPAWN_DATA,
            Code::End => END_DATA,
            Code::LayTrap | Code::TakeTrap => TRAP_DATA,
            Code::Calm | Code::Jogs | Code::Steps => CALM_DATA,
            Code::FightEnded => FIGHT_ENDED_DATA,
            Code::Motion => MOTION_DATA,
            Code::BeginSound | Code::EndSound => SOUND_DATA,
            Code::Blast => BLAST_DATA,
            Code::Say => SAY_DATA,
            Code::Door => DOOR_DATA,
            Code::GoOn => GO_ON_DATA,
            Code::Turn => TURN_DATA,
            Code::Hold => HOLD_DATA,
            Code::Guard | Code::PutBack => GUARD_DATA,
            Code::Keep => KEEP_DATA,
            Code::Music => MUSIC_DATA,
            Code::Light => LIGHT_DATA,
            Code::HideThing => HIDE_THING_DATA,
            Code::LayThing => LAY_THING_DATA,
            Code::GiveThing => GIVE_THING_DATA,
            Code::PlayersFrom => PLAYERS_FROM_DATA,
            Code::Restart => RESTART_DATA,
            Code::Job => JOB_DATA,
            Code::Stow => STOW_DATA,
            Code::Teleport => TELEPORT_DATA,
            Code::Pair => PAIR_DATA,
            Code::Direct => DIRECT_DATA,
            Code::Ease => EASE_DATA,
            Code::NightVision => NIGHT_VISION_DATA,
            Code::GogglesDown => GOGGLES_DOWN_DATA,
            Code::BagsOn => BAGS_ON_DATA,
            Code::GogglesUp => GOGGLES_UP_DATA,
        }
    }
}

impl Value {
    /// The mission's value of a profile input's byte, if it is one.
    // Every command's number has its arm here, so two commands given one number do not build.
    #[deny(unreachable_patterns)]
    pub fn parse(byte: u8) -> Option<Value> {
        match byte {
            SPAWN..=SPAWN_LAST => Some(Value::Code(Code::Spawn(Comes::New, Bits::low(u32::from(byte - SPAWN))))),
            SPAWN_AGAIN..=SPAWN_AGAIN_LAST => {
                Some(Value::Code(Code::Spawn(Comes::Again, Bits::low(u32::from(byte - SPAWN_AGAIN)))))
            }
            END => Some(Value::Code(Code::End)),
            LAY_TRAP => Some(Value::Code(Code::LayTrap)),
            TAKE_TRAP => Some(Value::Code(Code::TakeTrap)),
            CALM => Some(Value::Code(Code::Calm)),
            JOGS => Some(Value::Code(Code::Jogs)),
            STEPS => Some(Value::Code(Code::Steps)),
            FIGHT_ENDED => Some(Value::Code(Code::FightEnded)),
            MOTION => Some(Value::Code(Code::Motion)),
            BEGIN_SOUND => Some(Value::Code(Code::BeginSound)),
            END_SOUND => Some(Value::Code(Code::EndSound)),
            BLAST => Some(Value::Code(Code::Blast)),
            SAY => Some(Value::Code(Code::Say)),
            DOOR => Some(Value::Code(Code::Door)),
            GO_ON => Some(Value::Code(Code::GoOn)),
            TURN => Some(Value::Code(Code::Turn)),
            HOLD => Some(Value::Code(Code::Hold)),
            GUARD => Some(Value::Code(Code::Guard)),
            KEEP => Some(Value::Code(Code::Keep)),
            PUT_BACK => Some(Value::Code(Code::PutBack)),
            MUSIC => Some(Value::Code(Code::Music)),
            LIGHT => Some(Value::Code(Code::Light)),
            HIDE_THING => Some(Value::Code(Code::HideThing)),
            LAY_THING => Some(Value::Code(Code::LayThing)),
            GIVE_THING => Some(Value::Code(Code::GiveThing)),
            PLAYERS_FROM => Some(Value::Code(Code::PlayersFrom)),
            RESTART => Some(Value::Code(Code::Restart)),
            JOB => Some(Value::Code(Code::Job)),
            STOW => Some(Value::Code(Code::Stow)),
            TELEPORT => Some(Value::Code(Code::Teleport)),
            EASE => Some(Value::Code(Code::Ease)),
            PAIR => Some(Value::Code(Code::Pair)),
            DIRECT => Some(Value::Code(Code::Direct)),
            NIGHT_VISION => Some(Value::Code(Code::NightVision)),
            GOGGLES_DOWN => Some(Value::Code(Code::GogglesDown)),
            BAGS_ON => Some(Value::Code(Code::BagsOn)),
            GOGGLES_UP => Some(Value::Code(Code::GogglesUp)),
            DATA..AFTER_DATA => Some(Value::Data(Bits::low(u32::from(byte - DATA)))),
            _ => None,
        }
    }

    pub fn byte(self) -> u8 {
        match self {
            Value::Code(Code::Spawn(Comes::New, high)) => SPAWN + high.get(),
            Value::Code(Code::Spawn(Comes::Again, high)) => SPAWN_AGAIN + high.get(),
            Value::Code(Code::End) => END,
            Value::Code(Code::LayTrap) => LAY_TRAP,
            Value::Code(Code::TakeTrap) => TAKE_TRAP,
            Value::Code(Code::Calm) => CALM,
            Value::Code(Code::Jogs) => JOGS,
            Value::Code(Code::Steps) => STEPS,
            Value::Code(Code::FightEnded) => FIGHT_ENDED,
            Value::Code(Code::Motion) => MOTION,
            Value::Code(Code::BeginSound) => BEGIN_SOUND,
            Value::Code(Code::EndSound) => END_SOUND,
            Value::Code(Code::Blast) => BLAST,
            Value::Code(Code::Say) => SAY,
            Value::Code(Code::Door) => DOOR,
            Value::Code(Code::GoOn) => GO_ON,
            Value::Code(Code::Turn) => TURN,
            Value::Code(Code::Hold) => HOLD,
            Value::Code(Code::Guard) => GUARD,
            Value::Code(Code::Keep) => KEEP,
            Value::Code(Code::PutBack) => PUT_BACK,
            Value::Code(Code::Music) => MUSIC,
            Value::Code(Code::Light) => LIGHT,
            Value::Code(Code::HideThing) => HIDE_THING,
            Value::Code(Code::LayThing) => LAY_THING,
            Value::Code(Code::GiveThing) => GIVE_THING,
            Value::Code(Code::PlayersFrom) => PLAYERS_FROM,
            Value::Code(Code::Restart) => RESTART,
            Value::Code(Code::Job) => JOB,
            Value::Code(Code::Stow) => STOW,
            Value::Code(Code::Teleport) => TELEPORT,
            Value::Code(Code::Ease) => EASE,
            Value::Code(Code::Pair) => PAIR,
            Value::Code(Code::Direct) => DIRECT,
            Value::Code(Code::NightVision) => NIGHT_VISION,
            Value::Code(Code::GogglesDown) => GOGGLES_DOWN,
            Value::Code(Code::BagsOn) => BAGS_ON,
            Value::Code(Code::GogglesUp) => GOGGLES_UP,
            Value::Data(bits) => DATA + bits.get(),
        }
    }
}

/// The bits a command's data values carry, or those of them that have come so far; zero past them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Payload(pub(crate) u32);

impl Payload {
    /// These bits with the data value after `before` others.
    pub(crate) fn with(self, before: u8, bits: Bits<DATA_BITS>) -> Payload {
        Payload(self.0 | u32::from(bits.0) << (u32::from(before) * DATA_BITS))
    }

    /// The first `count` data values of these bits.
    pub(crate) fn values(self, count: u8) -> impl Iterator<Item = Value> {
        (0..count).map(move |n| Value::Data(Bits::low(self.0 >> (u32::from(n) * DATA_BITS))))
    }
}
