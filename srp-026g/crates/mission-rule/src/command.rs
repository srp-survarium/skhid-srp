//! What the server commands, and the values a command is sent as.

use crate::kept::{ALONG_BITS, Along, Stood, TOLD_BITS};
use core::iter::once;

use match_place::Place;

use crate::directed::{Direction, told_bits, told_of_bits};
use crate::held::View;
use crate::light::{LightIndex, Relight};
use crate::motions::{MOTIONS, MotionRow};
use night_vision::Issue;

use crate::night::{issue_bits, issue_of};
use crate::music::{Cue, Fading, Track};
use crate::places::Places;
use crate::thing::{Moved, ThingTo};
use crate::doors::DoorWord;
use crate::ease::Spot;
use crate::teleport::{Aside, Landing};
use crate::sounds::SoundKind;
use crate::voices::{Heard, Speaker, Take, Utterance, VoiceKind};
use crate::value::{Bits, Code, Payload, SPAWN_DATA, SPAWN_DATA_BITS, Value};

/// A row of the match's table of points: where a life begins or a trap lies, and which way it faces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PointRow(u16);

impl PointRow {
    pub(crate) const BITS: u32 = 10;
    /// The rows a table of points can have.
    pub const COUNT: usize = 1 << Self::BITS;

    /// The table's first row.
    pub(crate) const FIRST: PointRow = PointRow(0);

    pub const fn new(row: u16) -> Option<PointRow> {
        if row < 1 << Self::BITS {
            Some(PointRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A row of the match's table of characters: with which kit a body lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CharacterRow(u8);

impl CharacterRow {
    const BITS: u32 = 6;
    /// The rows a table of characters can have.
    pub const COUNT: usize = 1 << Self::BITS;

    pub const fn new(row: u8) -> Option<CharacterRow> {
        if row < 1 << Self::BITS {
            Some(CharacterRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The traps of its own that a mission can have. Each is one thing in every world of its match,
/// laid or not.
pub const TRAPS: u8 = 24;

/// A row of the match's table of traps: one of the mission's own, which nobody brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrapRow(u8);

impl TrapRow {
    pub const fn new(row: u8) -> Option<TrapRow> {
        if row < TRAPS {
            Some(TrapRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The sounds at a place that a mission can have: the bells of its map and what its steps play at its points.
pub const SOUNDS: u8 = 24;
/// The doors a mission can have.
pub const DOORS: u8 = 16;

/// The places of a mission's map where a blast can go off.
pub const BLASTS: u8 = 8;

/// A row of the match's table of blasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlastRow(u8);

impl BlastRow {
    pub const fn new(row: u8) -> Option<BlastRow> {
        if row < BLASTS {
            Some(BlastRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A row of the match's table of sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SoundRow(u8);

impl SoundRow {
    pub const fn new(row: u8) -> Option<SoundRow> {
        if row < SOUNDS {
            Some(SoundRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// The things that the world shows in one of two states, as many as a mission can have.
pub const SCENERY: u8 = 32;

/// A row of the match's table of scenery.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SceneryRow(u8);

impl SceneryRow {
    pub(crate) const BITS: u32 = 5;

    pub const fn new(row: u8) -> Option<SceneryRow> {
        if row < SCENERY {
            Some(SceneryRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A row of the match's table of doors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DoorRow(u8);

impl DoorRow {
    pub const fn new(row: u8) -> Option<DoorRow> {
        if row < DOORS {
            Some(DoorRow(row))
        } else {
            None
        }
    }

    pub const fn get(self) -> u8 {
        self.0
    }
}
const _: () = assert!(SCENERY == 1 << SceneryRow::BITS);

impl Utterance {
    /// The place in the lowest bits, above it the voice, the kind and the take: a command's and the world's. A noise
    /// has [`NOISE`] for its take and its sound's number where a line has its voice and kind.
    pub(crate) fn bits(self) -> u16 {
        let what = match self.heard {
            Heard::Line { speaker, kind, take } => {
                let soldier = u16::from(speaker == Speaker::Soldier);
                soldier | (kind as u16) << (SAY_KIND - PLACE_BITS) | u16::from(take.get()) << (SAY_TAKE - PLACE_BITS)
            }
            Heard::Noise(kind) => u16::from(kind.number()) | NOISE << (SAY_TAKE - PLACE_BITS),
        };
        u16::from(self.place.get()) | what << PLACE_BITS
    }

    /// The line or noise of [`bits`](Self::bits); none for a place, a take or a noise that there is not.
    pub(crate) fn of(bits: u16) -> Option<Utterance> {
        let place = Place::new((bits & ((1 << PLACE_BITS) - 1)) as u8)?;
        let take = bits >> SAY_TAKE;
        let heard = if take == NOISE {
            let number = (bits >> PLACE_BITS) as u8 & 0xF;
            Heard::Noise(SoundKind::of(number).filter(|kind| kind.is_of_a_man())?)
        } else {
            let speaker = if bits >> PLACE_BITS & 1 == 1 { Speaker::Soldier } else { Speaker::Bandit };
            let kind = VoiceKind::ALL[usize::from(bits >> SAY_KIND & 7)];
            Heard::Line { speaker, kind, take: Take::new(u8::try_from(take).ok()?)? }
        };
        Some(Utterance { place, heard })
    }
}

/// Where a body's life begins, and as whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Life {
    pub point: PointRow,
    pub character: CharacterRow,
}

impl Life {
    /// The point in the lowest bits, the character above it: a command's and the world's.
    pub(crate) fn bits(self) -> u16 {
        self.point.0 | u16::from(self.character.0) << PointRow::BITS
    }

    /// The life of [`bits`](Self::bits): every number is one.
    pub(crate) fn of(bits: u16) -> Life {
        Life {
            point: PointRow(bits & ((1 << PointRow::BITS) - 1)),
            character: CharacterRow((bits >> PointRow::BITS) as u8),
        }
    }
}

/// Who begins a life at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Comes {
    /// Another man than the last there: he has what the place had as the match began.
    New,
    /// The man who left the place last, alive: he has what he left.
    /// One who died before he left has to come as [`New`](Comes::New): this way he would have the dead man's magazines.
    Again,
}

/// How the mission ended for its players.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verdict {
    Won,
    Lost,
}

impl Verdict {
    /// Its number in a command and in the world, never 0.
    pub(crate) const fn number(self) -> u8 {
        match self {
            Verdict::Won => 1,
            Verdict::Lost => 2,
        }
    }

    pub(crate) const fn of(number: u8) -> Option<Verdict> {
        match number {
            1 => Some(Verdict::Won),
            2 => Some(Verdict::Lost),
            _ => None,
        }
    }
}

/// How fast a calm body goes where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalmPace {
    Walk,
    /// As fast as a player walks.
    Jog,
    /// For the last stretch to an exact place, which the calm walk cannot end on: a player's walk by the legs, the calm
    /// hold above, and he stands as soon as he lets the key go.
    Exact,
}

/// What the server commands. Each sets a state, so one that comes again before anything else has
/// happened changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// The next life of the body at `place`, good for one entry into the match. The next one of a place that is to
    /// leave is commanded once the games have played its leave: only then [`State::has`](crate::State::has) can tell
    /// two lives of the same rows apart.
    Spawn { place: Place, life: Life, comes: Comes },
    /// How the body at `place` goes while it is calm; none: it is not. In the life it lives or, while it is dead, in its
    /// next.
    Calm { place: Place, calm: Option<CalmPace> },
    /// The mission is over.
    End(Verdict),
    /// The fighting is over, before the mission is: from now on no clock and no key kills a player. That nobody is harmed
    /// from then on is the game's to give; the rule stops only its own clock and key.
    FightEnded,
    /// The trap lies armed at its point, until it is taken away.
    LayTrap(TrapRow),
    /// The trap is gone, whatever has become of it.
    TakeTrap(TrapRow),
    /// The calm body at `place` plays this motion from now on; none: he ends the one he holds, by its way out if it has
    /// one. The same one again goes on while it is still played.
    Motion { place: Place, motion: Option<MotionRow> },
    /// As [`Motion`](Self::Motion), for work of his hands: any place plays it, a player's too, calm or not, and it goes
    /// before a motion that he was told.
    Job { place: Place, motion: Option<MotionRow> },
    /// Two calm bodies play the two parts of one motion from now on, both begun at the same tick. [`Motion`](Self::Motion)
    /// without a motion ends either part.
    Pair { places: [Place; 2], motions: [MotionRow; 2] },
    /// The man at `place` has no gun to be seen from now on, or has it again.
    Stow { place: Place, stowed: bool },
    /// A short scene tells the player at `place` what to do with his own body; none: he is its actor no more.
    /// A scene's end and a restart do so for all.
    Direct { place: Place, direction: Option<Direction> },
    /// Whoever is at `place` stands at the point `to` from this tick on, looking its way, with the life he has: each game moves
    /// his body. None: his own picture goes black for a moment, before he is moved.
    Teleport { place: Place, to: Option<Landing> },
    /// The body at `place`, who begins a motion that is drawn for an exact place, is eased onto it from this tick on
    /// ([`Spot`]): each game moves it, unless it is too far off by then.
    Ease { place: Place, to: Spot },
    /// The sound plays at its point from now on, for as long as it has strokes or until it is ended. One that still
    /// has strokes goes on.
    BeginSound(SoundRow),
    EndSound(SoundRow),
    /// The row of scenery is in the other state than it began in, or back in that one.
    Turn { row: SceneryRow, turned: bool },
    /// The blast goes off at its point, now.
    Blast(BlastRow),
    /// The man says this recorded line from now on; it ends by itself, or with his life.
    Say(Utterance),
    /// What is to be of a door.
    Door(DoorRow, DoorWord),
    /// The players are held and nobody is hurt from now on, and they see this.
    Hold(View),
    /// The players are free again and see their own pictures.
    GoOn,
    /// The bodies at these places are not hurt from now on, and no others are kept so.
    Guard(Places),
    /// One number of where a player stood before a scene brought him from far off.
    Keep(Stood),
    /// The players at these places stand again where they stood, and nothing is kept of them any more.
    PutBack(Places),
    /// The track that every game hears from now on, or silence.
    Music(Cue),
    /// The light the world is turned to, and over how long.
    Light(Relight),
    /// The night vision that the squad has from now on; none: it has none.
    NightVision(Option<Issue>),
    /// The places whose players have their night vision goggles down from now on, and no others: each game says when
    /// its player switches them, and whoever watches him sees as he does (`night_vision::Watched`).
    GogglesDown(Places),
    /// The places whose men wear the closed goggles' bag on their backs from now on, and no others.
    BagsOn(Places),
    /// The mission's men at these places have their goggles pushed up on the brow from now on, and no others.
    GogglesUp(Places),
    /// Where the thing that is carried is from now on. One for hands is good for as long as he holds it: once it has left them,
    /// it lies where the game lets it fall.
    Thing(Moved),
    /// The players' lives begin at this row of the table of points and those after it from now on: a checkpoint. Whoever
    /// of them lies stands, and the games begin his life anew there, as they do a dead one's.
    PlayersFrom(PointRow),
    /// The run begins anew for the `nth` time, its players at the rows from `from`: the rule is as at a match's
    /// beginning, but the players stay held. Each restart is done once, in its turn.
    Restart { nth: u8, from: PointRow },
}

pub(crate) const PLACE_BITS: u32 = 5;
/// Where a spoken line's kind and take stand in its bits, above the place and the voice.
const SAY_KIND: u32 = PLACE_BITS + 1;
const SAY_TAKE: u32 = SAY_KIND + 3;
/// In the place of a line's take: it is a noise. A take is below [`TAKES`](crate::TAKES).
const NOISE: u16 = 7;
const _: () = assert!(crate::voices::TAKES as u16 <= NOISE);
/// Of a command about a door, below what it says of it.
const DOOR_ROW_BITS: u32 = 4;
const DOOR_WORD_BITS: u32 = 4;
/// The bits of a command about a door.
pub(crate) const DOOR_BITS: u32 = DOOR_ROW_BITS + DOOR_WORD_BITS;
const _: () = assert!(DOORS as u32 <= 1 << DOOR_ROW_BITS);
/// Of a command about the thing, below what it names.
const TURN_BITS: u32 = 1;
/// A track's number and one more for silence.
const TRACK_BITS: u32 = (Track::COUNT + 1).next_power_of_two().ilog2();
/// The bits of a music command: the track, and its fading.
pub(crate) const MUSIC_BITS: u32 = TRACK_BITS + u8::BITS;
/// The bits of a light command: the row, and the seconds of its fade.
pub(crate) const LIGHT_BITS: u32 = LightIndex::BITS + u8::BITS;
const NTH_BITS: u32 = u8::BITS;
/// The bits of a motion's number in a command about two bodies, which has to be as short as the longest command.
const MOTION_BITS: u32 = 7;
const _: () = assert!(MOTIONS < 1 << MOTION_BITS);
/// The bits of a command about two bodies: both places below both motions.
pub(crate) const PAIR_BITS: u32 = 2 * (PLACE_BITS + MOTION_BITS);
/// The bits of a restart.
pub(crate) const RESTART_BITS: u32 = NTH_BITS + PointRow::BITS;

impl Command {
    /// How many wire ticks a [`Command::Spawn`] takes.
    pub const SPAWN_TICKS: u32 = 1 + SPAWN_DATA as u32;

    /// Its values, in the order the server sends them, one a wire tick.
    pub fn values(self) -> impl Iterator<Item = Value> {
        let (code, payload) = self.pack();
        once(Value::Code(code)).chain(payload.values(code.data()))
    }

    /// The place it is about. None: it is about no one's.
    pub fn place(self) -> Option<Place> {
        match self {
            Command::Spawn { place, .. }
            | Command::Calm { place, .. }
            | Command::Motion { place, .. }
            | Command::Job { place, .. }
            | Command::Stow { place, .. }
            | Command::Direct { place, .. }
            | Command::Teleport { place, .. }
            | Command::Ease { place, .. } => Some(place),
            Command::Keep(stood) => Some(stood.place),
            // it is told on the first one's lane
            Command::Pair { places: [first, _], .. } => Some(first),
            Command::Say(said) => Some(said.place),
            Command::End(_)
            | Command::FightEnded
            | Command::LayTrap(_)
            | Command::TakeTrap(_)
            | Command::BeginSound(_)
            | Command::EndSound(_)
            | Command::Turn { .. }
            | Command::Blast(_)
            | Command::Door(..)
            | Command::Hold(_)
            | Command::GoOn
            | Command::Guard(_)
            | Command::PutBack(_)
            | Command::Music(_)
            | Command::Light(_)
            | Command::NightVision(_)
            | Command::GogglesDown(_)
            | Command::BagsOn(_)
            | Command::GogglesUp(_)
            | Command::Thing(_)
            | Command::PlayersFrom(_)
            | Command::Restart { .. } => None,
        }
    }

    /// Whether it sets what the `earlier` one set, so that nothing is left of that one.
    pub fn replaces(self, earlier: Command) -> bool {
        match self {
            Command::Spawn { place, .. } => {
                matches!(earlier, Command::Spawn { place: of, .. } if of == place)
            }
            // only a calm man plays a motion
            Command::Calm { place, calm: None } => {
                match earlier {
                    Command::Calm { place: of, .. } | Command::Motion { place: of, .. } => of == place,
                    Command::Pair { places, .. } => places.contains(&place),
                    _ => false,
                }
            }
            // neither of the two plays what he was told before
            Command::Pair { places, .. } => match earlier {
                Command::Motion { place: of, .. } => places.contains(&of),
                Command::Pair { places: of, .. } => of == places,
                _ => false,
            },
            Command::Calm { place, calm: Some(_) } => {
                matches!(earlier, Command::Calm { place: of, .. } if of == place)
            }
            Command::End(_) => matches!(earlier, Command::End(_)),
            Command::FightEnded => matches!(earlier, Command::FightEnded),
            Command::Thing(_) => matches!(earlier, Command::Thing(_)),
            Command::LayTrap(trap) | Command::TakeTrap(trap) => {
                matches!(earlier, Command::LayTrap(of) | Command::TakeTrap(of) if of == trap)
            }
            // who is told to end his part of a pair is not told the pair again, and nor is the other, who is told so too
            Command::Motion { place, .. } => match earlier {
                Command::Motion { place: of, .. } => of == place,
                Command::Pair { places, .. } => places.contains(&place),
                _ => false,
            },
            Command::Job { place, .. } => matches!(earlier, Command::Job { place: of, .. } if of == place),
            Command::Stow { place, .. } => matches!(earlier, Command::Stow { place: of, .. } if of == place),
            Command::Direct { place, .. } => matches!(earlier, Command::Direct { place: of, .. } if of == place),
            Command::Teleport { place, to } => {
                matches!(earlier, Command::Teleport { place: of, to: at } if of == place && at.is_some() == to.is_some())
            }
            Command::Ease { place, .. } => matches!(earlier, Command::Ease { place: of, .. } if of == place),
            Command::BeginSound(sound) | Command::EndSound(sound) => {
                matches!(earlier, Command::BeginSound(of) | Command::EndSound(of) if of == sound)
            }
            Command::Turn { row, .. } => matches!(earlier, Command::Turn { row: of, .. } if of == row),
            Command::Blast(blast) => matches!(earlier, Command::Blast(of) if of == blast),
            Command::Say(said) => matches!(earlier, Command::Say(of) if of.place == said.place),
            Command::Door(door, word) => matches!(earlier, Command::Door(of, said) if of == door && word.replaces(said)),
            Command::Hold(_) => matches!(earlier, Command::Hold(_) | Command::GoOn),
            // It releases the actors: what one of them was told must not come again after it.
            Command::GoOn => matches!(earlier, Command::Hold(_) | Command::GoOn | Command::Direct { .. }),
            Command::Guard(_) => matches!(earlier, Command::Guard(_)),
            Command::Keep(stood) => matches!(earlier, Command::Keep(of) if of.is_of(stood)),
            Command::PutBack(places) => match earlier {
                Command::Keep(of) => places.contains(of.place),
                Command::PutBack(of) => of == places,
                _ => false,
            },
            Command::Music(_) => matches!(earlier, Command::Music(_)),
            Command::Light(_) => matches!(earlier, Command::Light(_)),
            Command::NightVision(_) => matches!(earlier, Command::NightVision(_)),
            Command::GogglesDown(_) => matches!(earlier, Command::GogglesDown(_)),
            Command::BagsOn(_) => matches!(earlier, Command::BagsOn(_)),
            Command::GogglesUp(_) => matches!(earlier, Command::GogglesUp(_)),
            Command::PlayersFrom(_) => matches!(earlier, Command::PlayersFrom(_)),
            // nothing of what was commanded before stands, but whether the players are held and how it has ended
            Command::Restart { .. } => !matches!(earlier, Command::Hold(_) | Command::GoOn | Command::End(_)),
        }
    }

    fn pack(self) -> (Code, Payload) {
        match self {
            Command::Spawn { place, life, comes } => {
                let bits = u32::from(place.get()) | u32::from(life.bits()) << PLACE_BITS;
                (
                    Code::Spawn(comes, Bits::low(bits >> SPAWN_DATA_BITS)),
                    Payload(bits),
                )
            }
            Command::Calm { place, calm: Some(CalmPace::Jog) } => (Code::Jogs, Payload(u32::from(place.get()))),
            Command::Calm { place, calm: Some(CalmPace::Exact) } => (Code::Steps, Payload(u32::from(place.get()))),
            Command::Calm { place, calm } => {
                let bits = u32::from(place.get()) | u32::from(calm.is_some()) << PLACE_BITS;
                (Code::Calm, Payload(bits))
            }
            Command::End(verdict) => (Code::End, Payload(u32::from(verdict.number()))),
            Command::FightEnded => (Code::FightEnded, Payload(0)),
            Command::LayTrap(trap) => (Code::LayTrap, Payload(u32::from(trap.0))),
            Command::TakeTrap(trap) => (Code::TakeTrap, Payload(u32::from(trap.0))),
            Command::Motion { place, motion } => {
                let bits = u32::from(place.get()) | u32::from(MotionRow::number(motion)) << PLACE_BITS;
                (Code::Motion, Payload(bits))
            }
            Command::Job { place, motion } => {
                let bits = u32::from(place.get()) | u32::from(MotionRow::number(motion)) << PLACE_BITS;
                (Code::Job, Payload(bits))
            }
            Command::Pair { places: [first, second], motions: [one, other] } => {
                let places = u32::from(first.get()) | u32::from(second.get()) << PLACE_BITS;
                let motions = u32::from(MotionRow::number(Some(one))) | u32::from(MotionRow::number(Some(other))) << MOTION_BITS;
                (Code::Pair, Payload(places | motions << (2 * PLACE_BITS)))
            }
            Command::Direct { place, direction } => {
                (Code::Direct, Payload(u32::from(place.get()) | told_bits(direction) << PLACE_BITS))
            }
            Command::Stow { place, stowed } => {
                (Code::Stow, Payload(u32::from(place.get()) | u32::from(stowed) << PLACE_BITS))
            }
            Command::Teleport { place, to } => {
                let to = to.map_or(0, |to| {
                    1 | u32::from(to.point.0) << 1 | u32::from(to.aside.get()) << (1 + PointRow::BITS)
                });
                (Code::Teleport, Payload(u32::from(place.get()) | to << PLACE_BITS))
            }
            Command::Ease { place, to } => (Code::Ease, Payload(u32::from(place.get()) | to.bits() << PLACE_BITS)),
            Command::BeginSound(sound) => (Code::BeginSound, Payload(u32::from(sound.0))),
            Command::EndSound(sound) => (Code::EndSound, Payload(u32::from(sound.0))),
            Command::Turn { row, turned } => {
                let bits = u32::from(row.0) | u32::from(turned) << SceneryRow::BITS;
                (Code::Turn, Payload(bits))
            }
            Command::Blast(blast) => (Code::Blast, Payload(u32::from(blast.0))),
            Command::Say(said) => (Code::Say, Payload(u32::from(said.bits()))),
            Command::Door(door, word) => (Code::Door, Payload(u32::from(door.0) | (word as u32) << DOOR_ROW_BITS)),
            Command::Hold(view) => (Code::Hold, Payload(view.bits())),
            Command::GoOn => (Code::GoOn, Payload(0)),
            Command::Guard(places) => (Code::Guard, Payload(places.bits())),
            Command::PutBack(places) => (Code::PutBack, Payload(places.bits())),
            Command::Keep(Stood { place, along, told }) => {
                let number = along as u32 | told << ALONG_BITS;
                (Code::Keep, Payload(u32::from(place.get()) | number << PLACE_BITS))
            }
            Command::Music(Cue { track, fading }) => {
                // Nought is silence.
                let number = track.map_or(0, |track| u32::from(track.number()) + 1);
                (Code::Music, Payload(number | u32::from(fading.get()) << TRACK_BITS))
            }
            Command::Light(Relight { to, over_s }) => (Code::Light, Payload(u32::from(to.get()) | u32::from(over_s) << LightIndex::BITS)),
            Command::NightVision(issue) => (Code::NightVision, Payload(u32::from(issue_bits(issue)))),
            Command::GogglesDown(places) => (Code::GogglesDown, Payload(places.bits())),
            Command::BagsOn(places) => (Code::BagsOn, Payload(places.bits())),
            Command::GogglesUp(places) => (Code::GogglesUp, Payload(places.bits())),
            Command::Thing(Moved { to, turn }) => {
                let (code, number) = match to {
                    ThingTo::Nowhere => (Code::HideThing, 0),
                    ThingTo::Point(point) => (Code::LayThing, u32::from(point.0)),
                    ThingTo::Hands { place, strikes } => {
                        (Code::GiveThing, u32::from(place.get()) | u32::from(strikes) << PLACE_BITS)
                    }
                };
                (code, Payload(u32::from(turn) | number << TURN_BITS))
            }
            Command::PlayersFrom(row) => (Code::PlayersFrom, Payload(u32::from(row.0))),
            Command::Restart { nth, from } => (Code::Restart, Payload(u32::from(nth) | u32::from(from.0) << NTH_BITS)),
        }
    }

    /// The command whose code and payload these are; none for a place, a trap or a sound the match
    /// has not, a number that is no verdict's or bits that are no view's.
    pub(crate) fn unpack(code: Code, Payload(bits): Payload) -> Option<Command> {
        let place = Place::new((bits & ((1 << PLACE_BITS) - 1)) as u8);
        match code {
            Code::Spawn(comes, high) => {
                let bits = bits | u32::from(high.get()) << SPAWN_DATA_BITS;
                let place = place?;
                let life = Life::of((bits >> PLACE_BITS) as u16);
                Some(Command::Spawn { place, life, comes })
            }
            Code::Calm => Some(Command::Calm {
                place: place?,
                calm: (bits >> PLACE_BITS != 0).then_some(CalmPace::Walk),
            }),
            Code::Jogs => (bits >> PLACE_BITS == 0).then_some(Command::Calm {
                place: place?,
                calm: Some(CalmPace::Jog),
            }),
            Code::Steps => (bits >> PLACE_BITS == 0).then_some(Command::Calm {
                place: place?,
                calm: Some(CalmPace::Exact),
            }),
            Code::End => Verdict::of(bits as u8).map(Command::End),
            Code::FightEnded => (bits == 0).then_some(Command::FightEnded),
            Code::LayTrap => TrapRow::new(bits as u8).map(Command::LayTrap),
            Code::TakeTrap => TrapRow::new(bits as u8).map(Command::TakeTrap),
            Code::Motion => Some(Command::Motion {
                place: place?,
                motion: MotionRow::of_number((bits >> PLACE_BITS) as u8),
            }),
            Code::Job => Some(Command::Job {
                place: place?,
                motion: MotionRow::of_number((bits >> PLACE_BITS) as u8),
            }),
            Code::Pair => {
                let second = Place::new(((bits >> PLACE_BITS) & ((1 << PLACE_BITS) - 1)) as u8)?;
                let motions = bits >> (2 * PLACE_BITS);
                let [one, other] = [motions, motions >> MOTION_BITS].map(|number| MotionRow::of_number((number & ((1 << MOTION_BITS) - 1)) as u8));
                let places = [place?, second];
                (places[0] != second).then_some(Command::Pair { places, motions: [one?, other?] })
            }
            Code::Stow => Some(Command::Stow { place: place?, stowed: bits >> PLACE_BITS != 0 }),
            Code::Direct => {
                Some(Command::Direct { place: place?, direction: told_of_bits(bits >> PLACE_BITS)? })
            }
            Code::Teleport => {
                let to = bits >> PLACE_BITS;
                let row = to >> 1 & ((1 << PointRow::BITS) - 1);
                let aside = to >> (1 + PointRow::BITS);
                let to = match to & 1 {
                    0 if to == 0 => None,
                    0 => return None,
                    _ => Some(Landing {
                        point: PointRow::new(u16::try_from(row).ok()?)?,
                        aside: Aside::new(u8::try_from(aside).ok()?)?,
                    }),
                };
                Some(Command::Teleport { place: place?, to })
            }
            Code::Ease => Some(Command::Ease { place: place?, to: Spot::of_bits(bits >> PLACE_BITS)? }),
            Code::BeginSound => SoundRow::new(bits as u8).map(Command::BeginSound),
            Code::EndSound => SoundRow::new(bits as u8).map(Command::EndSound),
            Code::Turn => {
                let row = SceneryRow::new((bits & ((1 << SceneryRow::BITS) - 1)) as u8)?;
                let turned = bits >> SceneryRow::BITS;
                (turned <= 1).then_some(Command::Turn { row, turned: turned == 1 })
            }
            Code::Blast => BlastRow::new(bits as u8).map(Command::Blast),
            Code::Say => Utterance::of(u16::try_from(bits).ok()?).map(Command::Say),
            Code::Door => {
                let door = DoorRow::new((bits & ((1 << DOOR_ROW_BITS) - 1)) as u8)?;
                DoorWord::of(bits >> DOOR_ROW_BITS).map(|word| Command::Door(door, word))
            }
            Code::Hold => View::of(bits).map(Command::Hold),
            Code::GoOn => (bits == 0).then_some(Command::GoOn),
            Code::Guard => Places::of(bits).map(Command::Guard),
            Code::PutBack => Places::of(bits).map(Command::PutBack),
            Code::Keep => {
                let number = bits >> PLACE_BITS;
                let along = Along::ALL[(number & ((1 << ALONG_BITS) - 1)) as usize];
                let told = number >> ALONG_BITS;
                (told >> TOLD_BITS == 0).then_some(Command::Keep(Stood { place: place?, along, told }))
            }
            Code::Music => {
                let fading = Fading::tenths(u8::try_from(bits >> TRACK_BITS).ok()?);
                let track = match bits as u8 & ((1 << TRACK_BITS) - 1) {
                    0 => None,
                    number => Some(Track::of(number - 1)?),
                };
                Some(Command::Music(Cue { track, fading }))
            }
            Code::Light => Some(Command::Light(Relight {
                to: LightIndex::new(bits as u8 & (crate::light::LIGHTS - 1))?,
                over_s: u8::try_from(bits >> LightIndex::BITS).ok()?,
            })),
            Code::NightVision => issue_of(u8::try_from(bits).ok()?).map(Command::NightVision),
            Code::GogglesDown => Places::of(bits).map(Command::GogglesDown),
            Code::BagsOn => Places::of(bits).map(Command::BagsOn),
            Code::GogglesUp => Places::of(bits).map(Command::GogglesUp),
            Code::HideThing | Code::LayThing | Code::GiveThing => {
                let number = bits >> TURN_BITS;
                let to = match code {
                    Code::LayThing => ThingTo::Point(PointRow::new(number as u16)?),
                    Code::GiveThing => ThingTo::Hands {
                        place: Place::new((number & ((1 << PLACE_BITS) - 1)) as u8)?,
                        strikes: number >> PLACE_BITS != 0,
                    },
                    _ if number == 0 => ThingTo::Nowhere,
                    _ => return None,
                };
                let turn = bits & 1 == 1;
                Some(Command::Thing(Moved { to, turn }))
            }
            Code::PlayersFrom => PointRow::new(u16::try_from(bits).ok()?).map(Command::PlayersFrom),
            Code::Restart => {
                let from = PointRow::new(u16::try_from(bits >> NTH_BITS).ok()?)?;
                Some(Command::Restart { nth: bits as u8, from })
            }
        }
    }
}
