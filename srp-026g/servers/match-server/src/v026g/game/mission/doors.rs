//! The doors of a mission, as its match commands them and reads them from the worlds.
//!
//! How a door stands is the newest trusted world's word, with what the games have been told and no such world shows yet
//! laid over it: a door that has been told to open is open to whoever asks next, so two who come to it at once do not
//! undo each other. A shutting can wait or be given up, so only a world says that a door has shut.
//!
//! A man who is to open or shut one with his own hands comes to it, walks to the exact place from which his motion's
//! hand meets the leaf ([`place`]), turns square to it and plays the motion; the leaf moves at the motion's mark. One at
//! a time takes a door. One who cannot be at his place in time gives it up, and no leaf moves.

mod place;

use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Duration;

use ::mission::map::{Doorway, Map, Position};
use ::mission::story::DoorWord;
use ::mission::{Drawn, Motions, Name};
use mission_rule::{Command, Door, DoorRow, Leaf, MotionRow, State, Tables};
use mission_run::doors::DoorNow;

pub(super) use place::Stand;
use place::{Plan, Taking};

use crate::v026g::bots::BotDoor;
use crate::v026g::bots::kin::yaw_of;

/// So long a man whom the story sends has to come to his door, ms.
const SENT_MS: u32 = 60_000;

/// How near to the middle of the shut door a man's feet must be for him to go to his place at it, metres.
const AT_THE_DOOR_M: f64 = 1.6;

/// How near to his place a man is when he is at it, metres, and how near to square he is turned then, radians: the hand
/// of the motion is to meet the leaf.
const AT_PLACE_M: f64 = 0.05;
const TURNED_RAD: f32 = 0.05;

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
    reach: Reach,
}

/// How far a man has come with his door.
#[derive(Clone, Copy)]
enum Reach {
    /// He is not at the door yet, or another man has it.
    Coming,
    /// He walks to his place, which was found for him while he was in a fight or while he was calm.
    Stepping { plan: Plan, fights: bool },
    /// His motion plays until `ends`; `moves`: the leaf is to move then, and none once it has.
    Working { word: mission_rule::DoorWord, fights: bool, moves: Option<u32>, ends: u32 },
    /// One who asked has given the door up, and does not take it up again at once.
    GivenUp { until: u32 },
}

impl Reach {
    /// Whether the man has the door, so that no other can.
    fn holds_the_door(self) -> bool {
        matches!(self, Reach::Stepping { .. } | Reach::Working { .. })
    }
}

/// Why a man is to take a door.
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

/// A man of the mission who lives, as he is now.
#[derive(Clone, Copy, Debug)]
pub(super) struct ManNow {
    pub feet: Position,
    pub yaw: f32,
    pub stands_still: bool,
    /// Whether he is in a fight, or ready for one: he keeps his gun in his hands.
    pub fights: bool,
}

/// What a man's hand at a door comes to.
#[derive(Debug, PartialEq)]
pub(super) enum HandDoes {
    /// He is to walk to this place and turn so.
    Steps { man: usize, to: Stand },
    /// He is at his place: his motion begins. `motion`: its row and how long it plays, if the game has a clip of it.
    Begins { man: usize, at: Stand, motion: Option<(MotionRow, Duration)>, lasts: Duration },
    /// The leaf moves now.
    Moves { man: usize, door: Name, word: mission_rule::DoorWord },
    /// He lets the door go: he walks to it and stands at it no more. `plays`: his motion is under way and ends now.
    LetsGo { man: usize, plays: bool },
    /// One whom the story sent has done at his door, or given it up: he has his own duty again.
    IsFree { man: usize },
}

pub(super) struct Doors {
    /// Of the match, by which the worlds' doors are read.
    tables: Option<Arc<Tables>>,
    doors: BTreeMap<Name, OfTheMission>,
    now: BTreeMap<Name, DoorNow>,
    /// Words that the games have been told and no trusted world shows yet.
    told: Vec<(Name, mission_rule::DoorWord)>,
    /// Whether the locks that the mission begins with have been told.
    is_laid: bool,
    hands: Vec<Hand>,
    /// Men whom another has taken their door from, or whom a restart or a teleport has: they let it go at the next look.
    dropped: Vec<usize>,
    /// Doors that transitioned from shut to open since the last drain (`S-14` / `S-28`): `(row, at, starts_open, by_man)`.
    newly_opened: Vec<(DoorRow, Position, bool, Option<usize>)>,
}

/// The story's word as the match's rule has it.
fn of_the_rule(word: DoorWord) -> mission_rule::DoorWord {
    match word {
        DoorWord::Open => mission_rule::DoorWord::Open,
        DoorWord::Shut => mission_rule::DoorWord::Shut,
        DoorWord::ShutAtOnce => mission_rule::DoorWord::ShutAtOnce,
        DoorWord::Lock => mission_rule::DoorWord::Lock,
        DoorWord::Unlock => mission_rule::DoorWord::Unlock,
    }
}

/// What a word changes at once; a shutting is for the world to say.
fn lay_over(now: &mut DoorNow, word: mission_rule::DoorWord) {
    use mission_rule::DoorWord::{Draw, DrawFirst, DrawSecond, Lock, Open, OpenFirst, OpenSecond, Shut, ShutAtOnce, Unlock};
    match word {
        Open | OpenFirst | OpenSecond | Draw | DrawFirst | DrawSecond => *now = DoorNow { open: true, locked: false },
        Lock => now.locked = true,
        Unlock => now.locked = false,
        Shut | ShutAtOnce => {}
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
            told: locks.map(|(name, _)| (name.clone(), mission_rule::DoorWord::Lock)).collect(),
            is_laid: false,
            hands: Vec::new(),
            dropped: Vec::new(),
            newly_opened: Vec::new(),
        }
    }

    pub(super) fn now(&self) -> &BTreeMap<Name, DoorNow> {
        &self.now
    }

    /// For the tests: where the man of this number walks to, to take his door.
    #[cfg(test)]
    pub(super) fn stand_of(&self, man: usize) -> Option<Stand> {
        self.hands.iter().filter(|hand| hand.man == man).find_map(|hand| match hand.reach {
            Reach::Stepping { plan, .. } => Some(plan.stand),
            _ => None,
        })
    }

    /// The commands that lock the doors that begin locked; none once they have been given.
    pub(super) fn lay_out(&mut self) -> Vec<Command> {
        if std::mem::replace(&mut self.is_laid, true) {
            return Vec::new();
        }
        let locks = self.told.iter().filter_map(|(name, word)| Some(Command::Door(self.doors.get(name)?.row, *word)));
        locks.collect()
    }

    /// The run has begun anew, and the rule has every door as the mission draws it, none of them locked. Gives the words
    /// that bring each to how the checkpoint had it.
    pub(super) fn put_back(&mut self, kept: &BTreeMap<Name, DoorNow>) -> Vec<Command> {
        self.dropped.extend(self.hands.drain(..).map(|hand| hand.man));
        self.told.clear();
        self.newly_opened.clear();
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
        self.turn(door, of_the_rule(word))
    }

    /// [`Self::tell`] with a word of the rule's, which can also name one leaf.
    pub(super) fn turn(&mut self, door: &Name, word: mission_rule::DoorWord) -> Option<Command> {
        let row = self.doors.get(door)?.row;
        lay_over(self.now.get_mut(door)?, word);
        if word.is_opening() {
            self.told.retain(|(told, _)| told != door);
        }
        if !matches!(word, mission_rule::DoorWord::Shut | mission_rule::DoorWord::ShutAtOnce) {
            self.told.push((door.clone(), word));
        }
        Some(Command::Door(row, word))
    }

    /// The door of this row of the match's tables.
    pub(super) fn named(&self, row: DoorRow) -> Option<&Name> {
        self.doors.iter().find(|(_, door)| door.row == row).map(|(name, _)| name)
    }

    /// Drains doors that transitioned from shut to open since the last call (`S-14` / `S-28`).
    pub(super) fn take_newly_opened(&mut self) -> Vec<(DoorRow, Position, bool, Option<usize>)> {
        std::mem::take(&mut self.newly_opened)
    }

    /// Records that `man` triggered `door` to open (`S-14` / `S-28`).
    pub(super) fn note_opened_by(&mut self, door: &Name, man: usize) {
        if let Some(info) = self.doors.get(door)
            && !info.is_open
        {
            self.newly_opened.push((info.row, info.at, info.starts_open, Some(man)));
        }
    }

    /// Takes what a trusted world shows of the doors.
    pub(super) fn seen(&mut self, rule: &State) {
        let Some(tables) = &self.tables else { return };
        let doors = &self.doors;
        self.told.retain(|(name, word)| !rule.has(Command::Door(doors[name].row, *word)));
        for (name, door) in &mut self.doors {
            let shown = rule.door_open(tables, door.row).zip(rule.door_locked(tables, door.row));
            let Some((open, locked)) = shown else { continue };
            let was_open = door.is_open;
            if let Some(leaves) = rule.door_leaves(tables, door.row) {
                (door.leaves, door.is_open) = (leaves.collect(), open);
            }
            if !was_open && open {
                self.newly_opened.push((door.row, door.at, door.starts_open, None));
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
        let of_each = self.doors.iter().flat_map(|(name, door)| {
            let rules = &mission.doors[name];
            let has_key = rules.key.as_ref().is_some_and(|key| found.contains(key));
            let is_locked = self.now.get(name).is_some_and(|now| now.locked);
            let may = |side: &Name| rules.lets(side) && (!is_locked || (*side == mission.cast.players && has_key));
            let users = men.iter().filter(|(_, side)| may(side));
            let users = users.fold(0, |bits, &(place, _)| bits | u32::try_from(place).ok().and_then(|place| 1_u64.checked_shl(place)).unwrap_or(0));
            door.leaves.iter().map(move |&leaf| BotDoor { row: door.row, leaf, is_open: door.is_open, users })
        });
        of_each.collect()
    }

    /// This man, who stands at the door, is to open or shut it, unless somebody has it or he has just given it up.
    pub(super) fn asks(&mut self, door: &Name, word: DoorWord, man: usize, time: u32) {
        let stands_against = |hand: &Hand| match hand.reach {
            Reach::GivenUp { .. } => hand.man == man,
            Reach::Coming | Reach::Stepping { .. } | Reach::Working { .. } => true,
        };
        if !self.hands.iter().any(|hand| hand.door == *door && stands_against(hand)) {
            self.takes_up(door, word, man, Errand::Asked, time);
        }
    }

    /// The story sends this man to the door, to open or shut it with his own hands.
    pub(super) fn sends(&mut self, door: &Name, word: DoorWord, man: usize, time: u32) {
        let dropped = &mut self.dropped;
        self.hands.retain(|hand| {
            let stays = hand.man != man && (hand.door != *door || hand.word != word);
            if !stays {
                dropped.push(hand.man);
            }
            stays
        });
        self.takes_up(door, word, man, Errand::Sent, time);
    }

    fn takes_up(&mut self, door: &Name, word: DoorWord, man: usize, errand: Errand, time: u32) {
        if self.doors.contains_key(door) {
            self.hands.push(Hand { door: door.clone(), word, man, errand, since: time, reach: Reach::Coming });
        }
    }

    /// The man is somewhere else now: whatever door he had a hand at is let go, and his bot forgets it at the next look.
    /// Whether his motion at it was under way.
    pub(super) fn is_taken_away(&mut self, man: usize) -> bool {
        let his = |hand: &Hand| hand.man == man;
        let plays = self.hands.iter().any(|hand| his(hand) && matches!(hand.reach, Reach::Working { .. }));
        if self.hands.iter().any(his) {
            self.hands.retain(|hand| !his(hand));
            self.dropped.push(man);
        }
        plays
    }

    /// Where a man whom the story sends to a door is to go.
    pub(super) fn goes_to(&self, man: usize) -> Option<Position> {
        let sent = self.hands.iter().find(|hand| hand.man == man && hand.errand == Errand::Sent)?;
        Some(self.doors[&sent.door].point)
    }

    /// What the hands do at this time. `man`: a man of the mission who lives; `walks`: whether he can go straight from
    /// one place to another.
    pub(super) fn hands(
        &mut self,
        time: u32,
        motions: &Motions,
        man: impl Fn(usize) -> Option<ManNow>,
        walks: impl Fn(Position, Position) -> bool,
    ) -> Vec<HandDoes> {
        let mut does: Vec<HandDoes> = self.dropped.drain(..).map(|man| HandDoes::LetsGo { man, plays: false }).collect();
        let mut taken: BTreeSet<Name> = self.hands.iter().filter(|hand| hand.reach.holds_the_door()).map(|hand| hand.door.clone()).collect();
        let (doors, tables) = (&self.doors, self.tables.as_deref());
        self.hands.retain_mut(|hand| {
            // A dead man lets go: his body plays and walks no more.
            let Some(now) = man(hand.man) else {
                taken.remove(&hand.door);
                return false;
            };
            let of_the_door = &doors[&hand.door];
            let is_over = time.saturating_sub(hand.since) >= hand.errand.lasts_ms();
            let goes = match hand.reach {
                Reach::GivenUp { until } => return time < until,
                Reach::Coming if of_the_door.at.distance(now.feet) <= AT_THE_DOOR_M && !taken.contains(&hand.door) => {
                    let row = tables.and_then(|tables| tables.door(of_the_door.row));
                    let open: Vec<bool> = row.iter().flat_map(|row| row.leaves()).zip(&of_the_door.leaves).map(|(swing, leaf)| swing.line(true) == *leaf).collect();
                    let plan = row.as_ref().and_then(|door| {
                        let word = of_the_rule(hand.word);
                        Taking { door, open: &open, word, from: now.feet, fights: now.fights, motions }.plan(&walks)
                    });
                    plan.map(|plan| {
                        does.push(HandDoes::Steps { man: hand.man, to: plan.stand });
                        taken.insert(hand.door.clone());
                        Reach::Stepping { plan, fights: now.fights }
                    })
                }
                Reach::Coming => (!is_over).then_some(Reach::Coming),
                // Alarmed, or calm again: he lets go, and takes the door anew as he is now.
                Reach::Stepping { fights, .. } | Reach::Working { fights, moves: Some(_), .. } if fights != now.fights => {
                    does.push(HandDoes::LetsGo { man: hand.man, plays: matches!(hand.reach, Reach::Working { .. }) });
                    taken.remove(&hand.door);
                    Some(Reach::Coming)
                }
                Reach::Stepping { plan, fights } if is_at(&plan.stand, now) => {
                    let lasts = plan.by_hand.motion.map_or(plan.by_hand.mark, |(_, plays)| plays);
                    does.push(HandDoes::Begins { man: hand.man, at: plan.stand, motion: plan.by_hand.motion, lasts });
                    let until = |span: Duration| time.saturating_add(u32::try_from(span.as_millis()).unwrap_or(u32::MAX));
                    Some(Reach::Working { word: plan.word, fights, moves: Some(until(plan.by_hand.mark)), ends: until(lasts) })
                }
                Reach::Stepping { .. } if is_over => {
                    log::warn!("The man {} did not come to his place at the door '{}' in time: he lets it be", hand.man, hand.door);
                    does.push(HandDoes::LetsGo { man: hand.man, plays: false });
                    taken.remove(&hand.door);
                    None
                }
                Reach::Stepping { .. } => Some(hand.reach),
                // The leaf has moved, and whatever alarms him now takes him from what is left of the motion.
                Reach::Working { fights, moves: None, ends, .. } if fights != now.fights || time >= ends => {
                    if time < ends {
                        does.push(HandDoes::LetsGo { man: hand.man, plays: true });
                    }
                    taken.remove(&hand.door);
                    if hand.errand == Errand::Sent {
                        does.push(HandDoes::IsFree { man: hand.man });
                    }
                    return false;
                }
                Reach::Working { word, fights, moves, ends } => {
                    let is_due = moves.is_some_and(|at| time >= at);
                    if is_due {
                        does.push(HandDoes::Moves { man: hand.man, door: hand.door.clone(), word });
                    }
                    let moves = moves.filter(|_| !is_due);
                    if moves.is_none() && time >= ends {
                        taken.remove(&hand.door);
                        if hand.errand == Errand::Sent {
                            does.push(HandDoes::IsFree { man: hand.man });
                        }
                        return false;
                    }
                    Some(Reach::Working { word, fights, moves, ends })
                }
            };
            match (goes, hand.errand) {
                (Some(reach), _) => hand.reach = reach,
                (None, Errand::Asked) => hand.reach = Reach::GivenUp { until: time.saturating_add(hand.errand.lasts_ms()) },
                (None, Errand::Sent) => {
                    does.push(HandDoes::IsFree { man: hand.man });
                    return false;
                }
            }
            true
        });
        does
    }
}

/// Whether the man stands at his place, turned square to the leaf.
fn is_at(stand: &Stand, man: ManNow) -> bool {
    let [x, z] = stand.ahead.map(|part| part as f32);
    let turned = (man.yaw - yaw_of([x, z])).rem_euclid(TAU);
    man.stands_still && stand.off(man.feet) <= AT_PLACE_M && turned.min(TAU - turned) <= TURNED_RAD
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
