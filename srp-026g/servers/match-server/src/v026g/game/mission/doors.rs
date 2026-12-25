//! The doors of a mission, as its match commands them and reads them from the worlds.
//!
//! How a door stands is the newest trusted world's word, with what the games have been told and no such world shows yet
//! laid over it: a door that has been told to open is open to whoever asks next, so two who come to it at once do not
//! undo each other. A shutting can wait or be given up, so only a world says that a door has shut.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ::mission::map::{Doorway, Map, Position};
use ::mission::story::DoorWord;
use ::mission::{Drawn, Name};
use mission_rule::{Command, Door, DoorRow, Leaf, State, Tables};
use mission_run::doors::DoorNow;

use crate::v026g::bots::BotDoor;

/// So long a man whom the story sends has to come to his door, ms.
const SENT_MS: u32 = 60_000;

/// How near to the middle of the shut door a man's feet must be to take its handle, metres.
const AT_THE_HANDLE_M: f64 = 1.6;

struct OfTheMission {
    row: DoorRow,
    /// The middle of the shut door's foot.
    at: Position,
    /// The mission's point of the door: where a man who is sent to it goes.
    point: Position,
    /// Where the newest trusted world has its leaves, and whether the door is open: the mission's start before any.
    leaves: Vec<Leaf>,
    is_open: bool,
    starts_open: bool,
}

/// A man who is to open or shut a door with his own hands.
struct Hand {
    door: Name,
    word: DoorWord,
    /// By the mission's list of its people.
    man: usize,
    errand: Errand,
    since: u32,
    /// When his motion has moved the leaf; none: he has not begun it.
    moves_at: Option<u32>,
}

/// Why a man is to take a door's handle.
#[derive(Clone, Copy, PartialEq)]
enum Errand {
    /// He stands at it on his way and asks.
    Asked,
    /// The story sends him to it, from wherever he is.
    Sent,
}

impl Errand {
    fn lasts_ms(self) -> u32 {
        match self {
            Errand::Asked => Door::WAITS_MS,
            Errand::Sent => SENT_MS,
        }
    }
}

/// What a man's hand at a door comes to.
#[derive(Debug, PartialEq)]
pub(super) enum HandDoes {
    /// He is at the door and takes the handle: his motion begins. `at`: the middle of the shut door, which he faces.
    Begins { man: usize, at: Position },
    /// The leaf moves now.
    Moves { man: usize, door: Name, word: DoorWord },
    /// One whom the story sent has done at his door, or given it up: he has his own duty again.
    IsFree { man: usize },
}

pub(super) struct Doors {
    /// Of the match, by which the worlds' doors are read.
    tables: Option<Arc<Tables>>,
    doors: BTreeMap<Name, OfTheMission>,
    now: BTreeMap<Name, DoorNow>,
    /// Words that the games have been told and no trusted world shows yet.
    told: Vec<(Name, DoorWord)>,
    /// Whether the locks that the mission begins with have been told.
    is_laid: bool,
    hands: Vec<Hand>,
}

fn row_command(row: DoorRow, word: DoorWord) -> Command {
    let word = match word {
        DoorWord::Open => mission_rule::DoorWord::Open,
        DoorWord::Shut => mission_rule::DoorWord::Shut,
        DoorWord::ShutAtOnce => mission_rule::DoorWord::ShutAtOnce,
        DoorWord::Lock => mission_rule::DoorWord::Lock,
        DoorWord::Unlock => mission_rule::DoorWord::Unlock,
    };
    Command::Door(row, word)
}

/// What a word changes at once; a shutting is for the world to say.
fn lay_over(now: &mut DoorNow, word: DoorWord) {
    match word {
        DoorWord::Open => *now = DoorNow { open: true, locked: false },
        DoorWord::Lock => now.locked = true,
        DoorWord::Unlock => now.locked = false,
        DoorWord::Shut | DoorWord::ShutAtOnce => {}
    }
}

impl Doors {
    pub(super) fn of(mission: &Drawn, tables: Option<Arc<Tables>>) -> Doors {
        let doors = mission.doors.iter().enumerate().filter_map(|(row, (name, door))| {
            let at = shut_middle(&mission.map, door.doorway(&mission.map)?);
            let row = DoorRow::new(u8::try_from(row).ok()?)?;
            let leaves = tables.as_ref()?.door(row)?.leaves().map(|leaf| leaf.line(door.starts_open)).collect();
            let point = mission.map.points[&door.at].position;
            let (is_open, starts_open) = (door.starts_open, door.starts_open);
            Some((name.clone(), OfTheMission { row, at, point, leaves, is_open, starts_open }))
        });
        let doors: BTreeMap<_, _> = doors.collect();
        let now = mission.doors.iter().map(|(name, door)| {
            (name.clone(), DoorNow { open: door.starts_open, locked: door.locked })
        });
        let locks = mission.doors.iter().filter(|(_, door)| door.locked);
        Doors {
            tables,
            doors,
            now: now.collect(),
            told: locks.map(|(name, _)| (name.clone(), DoorWord::Lock)).collect(),
            is_laid: false,
            hands: Vec::new(),
        }
    }

    pub(super) fn now(&self) -> &BTreeMap<Name, DoorNow> {
        &self.now
    }

    /// The commands that lock the doors that begin locked; none once they have been given.
    pub(super) fn lay_out(&mut self) -> Vec<Command> {
        if std::mem::replace(&mut self.is_laid, true) {
            return Vec::new();
        }
        let locks = self.told.iter().filter_map(|(name, word)| Some(row_command(self.doors.get(name)?.row, *word)));
        locks.collect()
    }

    /// The run has begun anew, and the rule has every door as the mission draws it, none of them locked. Gives the words
    /// that bring each to how the checkpoint had it.
    pub(super) fn put_back(&mut self, kept: &BTreeMap<Name, DoorNow>) -> Vec<Command> {
        self.hands.clear();
        self.told.clear();
        self.is_laid = true;
        for (name, door) in &mut self.doors {
            if let Some(stands) = self.tables.as_ref().and_then(|tables| tables.door(door.row)) {
                door.leaves = stands.leaves().map(|leaf| leaf.line(door.starts_open)).collect();
                door.is_open = door.starts_open;
            }
            self.now.insert(name.clone(), DoorNow { open: door.starts_open, locked: false });
        }
        let mut words = Vec::new();
        for (name, kept) in kept {
            let Some(door) = self.doors.get(name) else { continue };
            if kept.open != door.starts_open {
                words.push((name, if kept.open { DoorWord::Open } else { DoorWord::Shut }));
            }
            if kept.locked {
                words.push((name, DoorWord::Lock));
            }
        }
        words.into_iter().filter_map(|(name, word)| self.tell(name, word)).collect()
    }

    /// The command that tells the games this word of the door; none for a door the mission has not.
    pub(super) fn tell(&mut self, door: &Name, word: DoorWord) -> Option<Command> {
        let row = self.doors.get(door)?.row;
        lay_over(self.now.get_mut(door)?, word);
        if word == DoorWord::Open {
            self.told.retain(|(told, _)| told != door);
        }
        if !matches!(word, DoorWord::Shut | DoorWord::ShutAtOnce) {
            self.told.push((door.clone(), word));
        }
        Some(row_command(row, word))
    }

    /// The door of this row of the match's tables.
    pub(super) fn named(&self, row: DoorRow) -> Option<&Name> {
        self.doors.iter().find(|(_, door)| door.row == row).map(|(name, _)| name)
    }

    /// Takes what a trusted world shows of the doors.
    pub(super) fn seen(&mut self, rule: &State) {
        let Some(tables) = &self.tables else { return };
        let doors = &self.doors;
        self.told.retain(|(name, word)| !rule.has(row_command(doors[name].row, *word)));
        for (name, door) in &mut self.doors {
            let shown = rule.door_open(tables, door.row).zip(rule.door_locked(tables, door.row));
            let Some((open, locked)) = shown else { continue };
            if let Some(leaves) = rule.door_leaves(tables, door.row) {
                (door.leaves, door.is_open) = (leaves.collect(), open);
            }
            let mut now = DoorNow { open, locked };
            let told = self.told.iter().filter(|(told, _)| told == name);
            told.for_each(|&(_, word)| lay_over(&mut now, word));
            self.now.insert(name.clone(), now);
        }
    }

    /// The leaves of the doors as bots are to know them: `men` are those with a body, each by his place in the match and his side.
    /// A man may open what his side may, and a locked one if the squad is of his side and has found its key.
    pub(super) fn of_bots(&self, mission: &Drawn, found: &BTreeSet<Name>, men: &[(usize, &Name)]) -> Vec<BotDoor> {
        let of_door = |(name, door): (&Name, &OfTheMission)| {
            let rules = &mission.doors[name];
            let has_key = rules.key.as_ref().is_some_and(|key| found.contains(key));
            let is_locked = self.now.get(name).is_some_and(|now| now.locked);
            let may = |side: &Name| rules.lets(side) && (!is_locked || (*side == mission.cast.players && has_key));
            let users = men.iter().filter(|(_, side)| may(side));
            let users = users.fold(0, |bits, &(place, _)| bits | u32::try_from(place).ok().and_then(|place| 1_u64.checked_shl(place)).unwrap_or(0));
            door.leaves.iter().map(move |&leaf| BotDoor { row: door.row, leaf, is_open: door.is_open, users })
        };
        self.doors.iter().flat_map(of_door).collect()
    }

    /// This man, who stands at the door, is to open or shut it, unless somebody is about to.
    pub(super) fn asks(&mut self, door: &Name, word: DoorWord, man: usize, time: u32) {
        let is_about_to_be_done = self.hands.iter().any(|hand| hand.door == *door && hand.word == word);
        if !is_about_to_be_done {
            self.takes_up(door, word, man, Errand::Asked, time);
        }
    }

    /// The story sends this man to the door, to open or shut it with his own hands.
    pub(super) fn sends(&mut self, door: &Name, word: DoorWord, man: usize, time: u32) {
        self.hands.retain(|hand| hand.man != man && (hand.door != *door || hand.word != word));
        self.takes_up(door, word, man, Errand::Sent, time);
    }

    fn takes_up(&mut self, door: &Name, word: DoorWord, man: usize, errand: Errand, time: u32) {
        if self.doors.contains_key(door) {
            self.hands.push(Hand { door: door.clone(), word, man, errand, since: time, moves_at: None });
        }
    }

    /// Where a man whom the story sends to a door is to go.
    pub(super) fn goes_to(&self, man: usize) -> Option<Position> {
        let sent = self.hands.iter().find(|hand| hand.man == man && hand.errand == Errand::Sent)?;
        Some(self.doors[&sent.door].point)
    }

    /// What the hands do at this time; `feet`: where a man of the mission stands who lives; `mark_ms`: so long after he
    /// takes the handle the leaf moves. One who is not at his door in the time that his errand lasts is let off.
    pub(super) fn hands(&mut self, time: u32, mark_ms: u32, feet: impl Fn(usize) -> Option<Position>) -> Vec<HandDoes> {
        let mut does = Vec::new();
        let doors = &self.doors;
        self.hands.retain_mut(|hand| {
            let Some(feet) = feet(hand.man) else { return false };
            let goes_on = match hand.moves_at {
                Some(at) if time >= at => {
                    does.push(HandDoes::Moves { man: hand.man, door: hand.door.clone(), word: hand.word });
                    false
                }
                Some(_) => true,
                None if doors[&hand.door].at.distance(feet) <= AT_THE_HANDLE_M => {
                    hand.moves_at = Some(time.saturating_add(mark_ms));
                    does.push(HandDoes::Begins { man: hand.man, at: doors[&hand.door].at });
                    true
                }
                None => time.saturating_sub(hand.since) < hand.errand.lasts_ms(),
            };
            if !goes_on && hand.errand == Errand::Sent {
                does.push(HandDoes::IsFree { man: hand.man });
            }
            goes_on
        });
        does
    }
}

/// The middle of a shut door's foot: of its one leaf, or between its two.
fn shut_middle(map: &Map, doorway: Doorway) -> Position {
    let middles = doorway.leaves().map(|leaf| map.leaves[leaf].middle(false));
    let count = doorway.leaves().count() as f64;
    let none = Position { x: 0.0, y: 0.0, z: 0.0 };
    middles.fold(none, |sum, at| Position { x: sum.x + at.x / count, y: sum.y + at.y / count, z: sum.z + at.z / count })
}

#[cfg(test)]
mod tests;
