//! The lab in a match, one state and one transition: the tables this game holds, the version in
//! force in the state it simulates, this game's save on its way, the switch it was told to play.

use weapon_lab::wire::{Answer, Message, Place, SaveId, Serial};
use weapon_lab::{KEPT, Table, Version};

/// A version's table as this game holds it: of the newest announcement of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub version: Version,
    pub serial: Serial,
    pub saver: Place,
    pub table: Table,
}

/// The tables of the version in force and the ones before it ([`KEPT`]), and one past it on its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tables([Option<Held>; KEPT + 1]);

impl Tables {
    const NONE: Tables = Tables([None; KEPT + 1]);

    /// The table of `version`; version 0's is the game data (the empty table).
    pub fn get(&self, version: Version) -> Option<&Table> {
        if version == Version::GAME_DATA {
            return Some(&Table::EMPTY);
        }
        self.0.iter().flatten().find(|held| held.version == version).map(|held| &held.table)
    }

    /// The versions a world may name: the game data's and each held one.
    pub fn versions(&self) -> [Option<Version>; KEPT + 2] {
        let mut versions = [None; KEPT + 2];
        versions[0] = Some(Version::GAME_DATA);
        for (slot, held) in versions[1..].iter_mut().zip(&self.0) {
            *slot = held.map(|held| held.version);
        }
        versions
    }

    pub fn held(&self, version: Version) -> Option<&Held> {
        self.0.iter().flatten().find(|held| held.version == version)
    }

    /// Keeps an announcement: a version's newer serial replaces its table; a new version takes
    /// a free slot, else the oldest version's.
    fn keep(&mut self, held: Held) {
        let slots = &mut self.0;
        if let Some(slot) = slots.iter_mut().flatten().find(|h| h.version == held.version) {
            if held.serial.get() >= slot.serial.get() {
                *slot = held;
            }
            return;
        }
        let at = match slots.iter().position(Option::is_none) {
            Some(free) => free,
            None => {
                let oldest = slots.iter().flatten().map(|h| h.version).min();
                match slots.iter().position(|h| h.map(|h| h.version) == oldest) {
                    Some(at) if oldest.is_some_and(|oldest| oldest < held.version) => at,
                    _ => return,
                }
            }
        };
        if let Some(slot) = slots.get_mut(at) {
            *slot = Some(held);
        }
    }
}

/// This game's latest save, until all of its parts went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Save {
    None,
    Reset(SaveId),
    /// Its parts from `next` on are still to go (the pool had no room).
    Sending { id: SaveId, table: Table, next: u8 },
}

/// The switch the server told this game (the saver's) to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    None,
    /// To be queued as this place's profile input at a frame's end.
    Told(Version),
    /// Queued; played at its tick.
    Queued(Version),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct On {
    /// The version in force in the state this game simulates (a world's, then each switch played).
    pub version: Version,
    pub tables: Tables,
    pub save: Save,
    pub switch: Switch,
    /// The id the next save takes.
    next_save: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lab {
    Off,
    On(On),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event<'a> {
    /// A match's options: whether they carry the lab's entry.
    Options(bool),
    /// A message of the server, of this match.
    Message(&'a Message),
    /// The file was saved and read into a table.
    Saved(&'a Table),
    /// A blank file resets the match, including other editors' changes.
    Reset,
    /// A save's part went (`false`: the pool had no room; tried again next frame).
    PartSent(bool),
    /// A frame's end: `busy` when a profile input queued now could share the last one's wire tick.
    FrameEnd { busy: bool },
    /// The switch the frame's end asked for could not be queued (no match to queue it in).
    Unqueued,
    /// A tick plays the switch input of a place.
    Input,
    /// A world was loaded: its version.
    WorldLoaded(Version),
    /// The match is over.
    End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    None,
    /// Tell the server this game holds the announcement.
    Holds(Serial),
    /// Send the save's part `part` (all of them, one each frame's call, until they went).
    SendPart { id: SaveId, part: u8 },
    /// Queue the switch input.
    QueueSwitch,
    /// Bring every gun to the version in force (`fit`: a magazine holding more than its new size
    /// holds its new size, at a switch's tick only).
    Apply { version: Version, fit: bool },
    /// A switch input with no table for the next version: this game cannot play it.
    NoTable(Version),
    /// A world names a version this game does not hold (patch 87 refuses such a world first).
    UnknownWorld(Version),
    /// The server's answer to this game's save.
    Answered(Answer),
    /// A message with the lab off: dropped.
    Dropped,
}

impl Lab {
    pub fn step(&mut self, event: Event<'_>) -> Action {
        let (next, action) = match (*self, event) {
            (_, Event::Options(true)) => (
                Lab::On(On { version: Version::GAME_DATA, tables: Tables::NONE, save: Save::None,
                             switch: Switch::None, next_save: 1 }),
                Action::None,
            ),
            (_, Event::Options(false) | Event::End) => (Lab::Off, Action::None),
            (Lab::Off, Event::Message(_)) => (Lab::Off, Action::Dropped),
            (Lab::Off, _) => (Lab::Off, Action::None),
            (Lab::On(on), event) => {
                let (on, action) = on.step(event);
                (Lab::On(on), action)
            }
        };
        *self = next;
        action
    }
}

impl On {
    fn step(mut self, event: Event<'_>) -> (On, Action) {
        let action = match event {
            Event::Options(_) | Event::End => Action::None,
            Event::Message(&Message::Table { serial, version, saver, table }) => {
                self.tables.keep(Held { version, serial, saver, table });
                Action::Holds(serial)
            }
            Event::Message(&Message::Switch { serial, version }) => {
                // The next instruction can arrive before another player's
                // preceding switch has been simulated. Retain it until then,
                // without queuing a duplicated instruction a second time.
                let pending = match self.switch {
                    Switch::None => self.version,
                    Switch::Told(v) | Switch::Queued(v) => v,
                };
                if version > self.version && version > pending
                    && self.tables.held(version).is_some_and(|held| held.serial == serial)
                {
                    self.switch = Switch::Told(version);
                }
                Action::None
            }
            Event::Message(&Message::Answer { save, answer }) => match self.save {
                Save::Sending { id, .. } | Save::Reset(id) if id != save => Action::None,
                _ => Action::Answered(answer),
            },
            Event::Saved(_) | Event::Reset => {
                let id = SaveId(self.next_save);
                self.next_save = self.next_save.wrapping_add(1);
                self.save = if let Event::Saved(table) = event {
                    Save::Sending { id, table: *table, next: 0 }
                } else {
                    Save::Reset(id)
                };
                Action::SendPart { id, part: 0 }
            }
            Event::PartSent(went) => match self.save {
                Save::None => Action::None,
                Save::Reset(id) if !went => Action::SendPart { id, part: 0 },
                Save::Reset(_) => {
                    self.save = Save::None;
                    Action::None
                }
                Save::Sending { id, table, next } => {
                    let next = if went { next.saturating_add(1) } else { next };
                    if next >= weapon_lab::wire::parts_of(&table) {
                        self.save = Save::None;
                        Action::None
                    } else {
                        self.save = Save::Sending { id, table, next };
                        Action::SendPart { id, part: next }
                    }
                }
            },
            Event::FrameEnd { busy } => match self.switch {
                Switch::Told(version) if !busy && self.version.next() == Some(version) => {
                    self.switch = Switch::Queued(version);
                    Action::QueueSwitch
                }
                _ => Action::None,
            },
            Event::Unqueued => {
                if let Switch::Queued(version) = self.switch {
                    self.switch = Switch::Told(version);
                }
                Action::None
            }
            Event::Input => match self.version.next() {
                Some(next) if self.tables.get(next).is_some() => {
                    self.version = next;
                    if matches!(self.switch, Switch::Told(v) | Switch::Queued(v) if v <= next) {
                        self.switch = Switch::None;
                    }
                    Action::Apply { version: next, fit: true }
                }
                Some(next) => Action::NoTable(next),
                None => Action::None,
            },
            Event::WorldLoaded(version) if self.tables.get(version).is_some() => {
                self.version = version;
                if matches!(self.switch, Switch::Told(v) | Switch::Queued(v) if v <= version) {
                    self.switch = Switch::None;
                }
                Action::Apply { version, fit: false }
            }
            Event::WorldLoaded(version) => Action::UnknownWorld(version),
        };
        (self, action)
    }

    /// The versions a world may name in this game: 0 and every held one.
    #[cfg(test)]
    fn holds(&self, version: Version) -> bool {
        self.tables.get(version).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weapon_lab::{Entry, Stat, WeaponId};

    fn table(damage: f32) -> Table {
        let mut table = Table::EMPTY;
        table.insert(Entry::new(WeaponId::new(5).unwrap(), Stat::Damage, damage).unwrap()).unwrap();
        table
    }

    fn announce(lab: &mut Lab, serial: u32, version: u32, damage: f32) -> Action {
        let message = Message::Table { serial: Serial::new(serial).unwrap(), version: Version::new(version),
                                       saver: Place::new(2).unwrap(), table: table(damage) };
        lab.step(Event::Message(&message))
    }

    fn on(lab: &Lab) -> &On {
        match lab {
            Lab::On(on) => on,
            Lab::Off => panic!("off"),
        }
    }

    #[test]
    fn another_editors_switch_can_arrive_after_our_instruction() {
        let mut lab = Lab::Off;
        lab.step(Event::Options(true));
        announce(&mut lab, 1, 1, 0.4);
        announce(&mut lab, 2, 2, 0.5);
        let version = Version::new(2);
        let told = Message::Switch { serial: Serial::new(2).unwrap(), version };
        lab.step(Event::Message(&told));
        let frame = Event::FrameEnd { busy: false };
        assert_eq!(lab.step(frame), Action::None);
        assert_eq!(lab.step(Event::Input), Action::Apply { version: Version::new(1), fit: true });
        assert_eq!(lab.step(frame), Action::QueueSwitch);
        lab.step(Event::Message(&told));
        assert_eq!(lab.step(frame), Action::None);
        assert_eq!(lab.step(Event::Input), Action::Apply { version, fit: true });
        assert_eq!(on(&lab).switch, Switch::None);
    }

    #[test]
    fn a_blank_reset_retries_until_sent() {
        let mut lab = Lab::Off;
        lab.step(Event::Options(true));
        let part = Action::SendPart { id: SaveId(1), part: 0 };
        assert_eq!(lab.step(Event::Reset), part);
        assert_eq!(lab.step(Event::PartSent(false)), part);
        assert_eq!(lab.step(Event::PartSent(true)), Action::None);
        assert_eq!(on(&lab).save, Save::None);
    }

    #[test]
    fn off_takes_nothing() {
        let mut lab = Lab::Off;
        assert_eq!(announce(&mut lab, 1, 1, 0.5), Action::Dropped);
        assert_eq!(lab.step(Event::Input), Action::None);
        assert_eq!(lab.step(Event::WorldLoaded(Version::new(3))), Action::None);
        assert_eq!(lab, Lab::Off);
    }

    #[test]
    fn a_change_is_held_told_queued_and_played() {
        let mut lab = Lab::Off;
        lab.step(Event::Options(true));
        assert_eq!(announce(&mut lab, 1, 1, 0.5), Action::Holds(Serial::new(1).unwrap()));
        let stray = Message::Switch { serial: Serial::new(1).unwrap(), version: Version::new(1) };
        // A switch of an older serial than the table held is not played.
        assert_eq!(announce(&mut lab, 2, 1, 0.6), Action::Holds(Serial::new(2).unwrap()));
        lab.step(Event::Message(&stray));
        assert_eq!(on(&lab).switch, Switch::None);
        let told = Message::Switch { serial: Serial::new(2).unwrap(), version: Version::new(1) };
        lab.step(Event::Message(&told));
        assert_eq!(on(&lab).switch, Switch::Told(Version::new(1)));
        assert_eq!(lab.step(Event::FrameEnd { busy: true }), Action::None);
        assert_eq!(lab.step(Event::FrameEnd { busy: false }), Action::QueueSwitch);
        assert_eq!(lab.step(Event::FrameEnd { busy: false }), Action::None);
        assert_eq!(lab.step(Event::Input), Action::Apply { version: Version::new(1), fit: true });
        assert_eq!(on(&lab).switch, Switch::None);
        assert_eq!(on(&lab).tables.get(Version::new(1)), Some(&table(0.6)));
        // The next switch has no table yet.
        assert_eq!(lab.step(Event::Input), Action::NoTable(Version::new(2)));
    }

    #[test]
    fn a_world_sets_the_version_it_names_if_held() {
        let mut lab = Lab::Off;
        lab.step(Event::Options(true));
        assert_eq!(lab.step(Event::WorldLoaded(Version::new(1))), Action::UnknownWorld(Version::new(1)));
        announce(&mut lab, 1, 1, 0.5);
        lab.step(Event::Input);
        // A rollback to before the switch, and its replay.
        assert_eq!(lab.step(Event::WorldLoaded(Version::GAME_DATA)),
                   Action::Apply { version: Version::GAME_DATA, fit: false });
        assert_eq!(lab.step(Event::Input), Action::Apply { version: Version::new(1), fit: true });
        assert_eq!(lab.step(Event::WorldLoaded(Version::new(1))), Action::Apply { version: Version::new(1), fit: false });
    }

    #[test]
    fn the_newest_tables_are_kept() {
        let mut lab = Lab::Off;
        lab.step(Event::Options(true));
        for version in 1..=7 {
            announce(&mut lab, version, version, 0.5);
        }
        let on = on(&lab);
        assert!((1..=2).all(|v| !on.holds(Version::new(v))));
        assert!((3..=7).all(|v| on.holds(Version::new(v))));
        assert!(on.holds(Version::GAME_DATA));
        // An older version than every kept one is not kept.
        let before = *on;
        announce(&mut lab, 9, 1, 0.5);
        assert_eq!(lab, Lab::On(before));
    }

    #[test]
    fn a_save_goes_part_by_part_and_a_newer_one_replaces_it() {
        let mut lab = Lab::Off;
        lab.step(Event::Options(true));
        let mut big = Table::EMPTY;
        for n in 0..100u16 {
            big.insert(Entry::new(WeaponId::new(n + 1).unwrap(), Stat::Damage, 0.5).unwrap()).unwrap();
        }
        assert_eq!(lab.step(Event::Saved(&big)), Action::SendPart { id: SaveId(1), part: 0 });
        assert_eq!(lab.step(Event::PartSent(false)), Action::SendPart { id: SaveId(1), part: 0 });
        assert_eq!(lab.step(Event::PartSent(true)), Action::SendPart { id: SaveId(1), part: 1 });
        assert_eq!(lab.step(Event::Saved(&Table::EMPTY)), Action::SendPart { id: SaveId(2), part: 0 });
        assert_eq!(lab.step(Event::PartSent(true)), Action::None);
        assert_eq!(on(&lab).save, Save::None);
        let answer = Message::Answer { save: SaveId(2), answer: Answer::Waits };
        assert_eq!(lab.step(Event::Message(&answer)), Action::Answered(Answer::Waits));
        // A new match starts over, saves from 1.
        lab.step(Event::Options(true));
        assert_eq!(lab.step(Event::Saved(&Table::EMPTY)), Action::SendPart { id: SaveId(1), part: 0 });
        lab.step(Event::End);
        assert_eq!(lab, Lab::Off);
    }
}
