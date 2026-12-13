//! The weapon lab of a match (`docs/notes/weapon-lab.md`, `SRP_WEAPON_LAB`): the
//! tables in force and the one change under way, as one machine ([`Lab::step`]).
//!
//! A saver's table is announced to every game under the next version; when
//! each has answered that it holds it, the saver is told to play the switch
//! input, which every game plays at its tick. One change at a time; a save
//! that comes meanwhile waits, the newest per player. A saver that leaves before
//! its switch ends the change: the version stays free, and the next change
//! announces it again with a new serial.
//!
//! [`Lab::in_force_at`] is what the match's own computations (the bots'
//! weapon facts) read of the values at a tick.

use std::collections::{HashMap, VecDeque};

use survarium::v026g::match_msgs::static_info::WeaponLab;
use weapon_lab::wire::{Answer, Message, Place, SaveId, Serial};
use weapon_lab::{KEPT, Table, Version};

/// The lab server and its sealed client are built with the same profile file.
pub(super) fn patterns() -> &'static [u8] {
    static BANK: std::sync::OnceLock<&'static [u8]> = std::sync::OnceLock::new();
    BANK.get_or_init(|| {
        let Some(path) = std::env::var_os("SRP_LAB_RECOIL") else { return &[] };
        let bytes = std::fs::read(path).expect("read SRP_LAB_RECOIL").leak();
        let count = weapon_lab::pattern::validate(bytes).expect("invalid SRP_LAB_RECOIL");
        log::info!("weapon lab: {count} 0.69 recoil profiles");
        bytes
    })
}

/// `SRP_WEAPON_LAB` (default off): whether every match is a lab match.
pub fn from_env() -> WeaponLab {
    if session::switch("SRP_WEAPON_LAB", false) {
        let _ = patterns();
        log::warn!("SRP_WEAPON_LAB is on: every match is a weapon lab match, its games change weapon values");
        WeaponLab::On
    } else {
        WeaponLab::Off
    }
}

/// Places of a match, a bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Places(u32);

impl Places {
    pub fn with(self, place: Place) -> Self {
        Self(self.0 | 1 << place.get())
    }

    pub fn without(self, place: Place) -> Self {
        Self(self.0 & !(1 << place.get()))
    }

    pub fn has(self, place: Place) -> bool {
        self.0 & 1 << place.get() != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    fn each(self) -> impl Iterator<Item = Place> {
        (0..weapon_lab::wire::PLACES).filter_map(Place::new).filter(move |&place| self.has(place))
    }
}

/// A table in force from a tick on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switched {
    /// The switch input's time (match ms): the tick every game switched at.
    pub at: u32,
    pub version: Version,
    serial: Serial,
    saver: Place,
    pub table: Box<Table>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Saver {
    place: Place,
    save: SaveId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Announced {
    serial: Serial,
    version: Version,
    source: Waiting,
    table: Box<Table>,
}

impl Announced {
    fn message(&self) -> Message {
        Message::Table { serial: self.serial, version: self.version, saver: self.source.saver.place, table: *self.table }
    }
}

/// A save that waits for the change under way.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Waiting {
    saver: Saver,
    edit: Edit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Edit {
    File(Box<Table>),
    Reset,
}

/// Compare the editor's last applied file with their new file, then apply
/// just those changes to the current match. A stale copy of somebody else's
/// value must not restore it when the editor changes an unrelated setting.
/// Build separately so exceeding the limit cannot partially update a match.
fn merge(current: &Table, previous: &Table, file: &Table) -> Option<Box<Table>> {
    let mut result = Box::new(Table::EMPTY);
    let unchanged = |entry: &weapon_lab::Entry| {
        let read = |table: &Table| table.get_at(entry.weapon(), entry.stat(), entry.index()).map(f32::to_bits);
        read(previous) == read(file)
    };
    for &entry in current.entries().iter().filter(|e| unchanged(e))
        .chain(file.entries().iter().filter(|e| !unchanged(e)))
    {
        result.insert(entry).ok()?;
    }
    Some(result)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Change {
    Idle,
    /// Announced; these games have not answered yet.
    Asking { announced: Announced, games: Places },
    /// Every game holds it; the saver was told to switch.
    Switching { announced: Announced },
}

/// What happens to a lab match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A game's save, whole, of weapons the server knows.
    Saved { place: Place, save: SaveId, table: Box<Table> },
    /// An explicitly blank file resets the shared table.
    Reset { place: Place, save: SaveId },
    /// A game holds the table of an announcement.
    Holds { place: Place, serial: Serial },
    /// A game loaded the level: it is one of the games a change waits for,
    /// and gets the tables a world it is sent may name.
    Loaded { place: Place },
    /// A game left.
    Left { place: Place },
    /// The saver's switch input was relayed, for `at` (match ms).
    Switched { place: Place, at: u32 },
}

/// A message to one game, kept until acked.
#[derive(Clone, Debug, PartialEq)]
pub struct Send {
    pub to: Place,
    pub message: Message,
}

/// A lab match's tables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lab {
    /// The switches kept, the newest (in force) last; none: the game data.
    switched: VecDeque<Switched>,
    last_serial: Option<Serial>,
    change: Change,
    /// Only files whose changes actually took effect. Never advance on a
    /// rejected, superseded or abandoned save.
    files: HashMap<Place, Box<Table>>,
    waiting: VecDeque<Waiting>,
}

impl Default for Lab {
    fn default() -> Self {
        Self { switched: VecDeque::new(), last_serial: None, change: Change::Idle, files: HashMap::new(), waiting: VecDeque::new() }
    }
}

impl Lab {
    /// The version in force now and its table.
    pub fn in_force(&self) -> (Version, &Table) {
        self.switched.back().map_or((Version::GAME_DATA, &Table::EMPTY), |switched| (switched.version, &switched.table))
    }

    /// The version in force at `at` (match ms) and its table; `None`: older
    /// than the tables kept.
    pub fn in_force_at(&self, at: u32) -> Option<(Version, &Table)> {
        match self.switched.iter().rev().find(|switched| switched.at <= at) {
            Some(switched) => Some((switched.version, &switched.table)),
            None if self.switched.len() < KEPT => Some((Version::GAME_DATA, &Table::EMPTY)),
            None => None,
        }
    }

    /// Whether `place`'s switch input is the one awaited.
    pub fn may_switch(&self, place: Place) -> bool {
        matches!(&self.change, Change::Switching { announced, .. } if announced.source.saver.place == place)
    }

    /// The one transition. `games`: the games a new announcement waits for
    /// (loaded, connected, not a bot).
    pub fn step(&mut self, event: Event, games: Places) -> Vec<Send> {
        let mut sends = Vec::new();
        let active = std::mem::replace(&mut self.change, Change::Idle);
        let mut present = games;
        if active != Change::Idle
            && let Event::Saved { place, save, .. } | Event::Reset { place, save } = &event
        {
            sends.push(Send { to: *place, message: Message::Answer { save: *save, answer: Answer::Waits } });
        }
        self.change = match (active, event) {
            (change, Event::Saved { place, save, table }) => {
                self.enqueue(Waiting { saver: Saver { place, save }, edit: Edit::File(table) }, &mut sends);
                change
            }
            (change, Event::Reset { place, save }) => {
                self.enqueue(Waiting { saver: Saver { place, save }, edit: Edit::Reset }, &mut sends);
                change
            }
            (Change::Asking { announced, games }, Event::Holds { place, serial }) if serial == announced.serial => {
                Self::asked(announced, games.without(place), &mut sends)
            }
            (Change::Asking { announced, games }, Event::Loaded { place }) => {
                self.send_kept(place, Some(&announced), &mut sends);
                Change::Asking { announced, games: games.with(place) }
            }
            (Change::Switching { announced }, Event::Loaded { place }) => {
                self.send_kept(place, Some(&announced), &mut sends);
                Change::Switching { announced }
            }
            (Change::Idle, Event::Loaded { place }) => {
                self.send_kept(place, None, &mut sends);
                Change::Idle
            }
            (change, Event::Left { place }) => {
                self.files.remove(&place);
                self.waiting.retain(|w| w.saver.place != place);
                present = present.without(place);
                match change {
                    Change::Asking { announced, .. } | Change::Switching { announced }
                        if announced.source.saver.place == place => Change::Idle,
                    Change::Asking { announced, games } => Self::asked(announced, games.without(place), &mut sends),
                    other => other,
                }
            }
            (Change::Switching { announced }, Event::Switched { place, at }) if announced.source.saver.place == place => {
                match announced.source.edit {
                    Edit::File(file) => { self.files.insert(place, file); }
                    Edit::Reset => self.files.clear(),
                }
                if self.switched.len() == KEPT {
                    self.switched.pop_front();
                }
                self.switched.push_back(Switched {
                    at, version: announced.version, serial: announced.serial, saver: place, table: announced.table,
                });
                Change::Idle
            }
            (change, Event::Holds { .. } | Event::Switched { .. }) => change,
        };
        while self.change == Change::Idle {
            let Some(save) = self.waiting.pop_front() else { break };
            self.change = self.announce(save, present, &mut sends);
        }
        sends
    }

    /// Keep one queued file per editor. A superseding file goes to the back
    /// so the last edit to a contested field wins in server arrival order.
    fn enqueue(&mut self, save: Waiting, sends: &mut Vec<Send>) {
        let to = save.saver.place;
        if let Some(old) = self.waiting.iter().position(|w| w.saver.place == to).and_then(|i| self.waiting.remove(i)) {
            sends.push(Send { to, message: Message::Answer { save: old.saver.save, answer: Answer::Replaced } });
        }
        self.waiting.push_back(save);
    }

    fn announce(&mut self, source: Waiting, games: Places, sends: &mut Vec<Send>) -> Change {
        let place = source.saver.place;
        let table = match &source.edit {
            Edit::Reset => Box::new(Table::EMPTY),
            Edit::File(file) => {
                let previous = self.files.get(&place).map_or(&Table::EMPTY, Box::as_ref);
                let Some(table) = merge(self.in_force().1, previous, file) else {
                    sends.push(Send { to: place, message: Message::Answer { save: source.saver.save, answer: Answer::Full } });
                    return Change::Idle;
                };
                table
            }
        };
        let serial = self.last_serial.map_or(Some(Serial::FIRST), Serial::next);
        let version = self.in_force().0.next();
        let (Some(serial), Some(version)) = (serial, version) else {
            log::error!("A weapon lab match ran out of serials or versions; the save is not played");
            return Change::Idle;
        };
        self.last_serial = Some(serial);
        let announced = Announced { serial, version, source, table };
        for to in games.each() {
            sends.push(Send { to, message: announced.message() });
        }
        Self::asked(announced, games, sends)
    }

    fn asked(announced: Announced, games: Places, sends: &mut Vec<Send>) -> Change {
        if !games.is_empty() {
            return Change::Asking { announced, games };
        }
        sends.push(Send {
            to: announced.source.saver.place,
            message: Message::Switch { serial: announced.serial, version: announced.version },
        });
        Change::Switching { announced }
    }

    /// The tables a world sent to `place` may name, the one under way too.
    fn send_kept(&self, place: Place, announced: Option<&Announced>, sends: &mut Vec<Send>) {
        for switched in &self.switched {
            sends.push(Send {
                to: place,
                message: Message::Table {
                    serial: switched.serial,
                    version: switched.version,
                    saver: switched.saver,
                    table: *switched.table,
                },
            });
        }
        if let Some(announced) = announced {
            sends.push(Send { to: place, message: announced.message() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use weapon_lab::{Entry, Stat, WeaponId};

    fn place(n: u8) -> Place {
        Place::new(n).unwrap()
    }

    fn table(rpm: f32) -> Box<Table> {
        let mut table = Table::EMPTY;
        table.insert(Entry::new(WeaponId::new(5).unwrap(), Stat::Rpm, rpm).unwrap()).unwrap();
        Box::new(table)
    }

    /// One change of `saver` played through at `at`, with `games` answering.
    fn change(lab: &mut Lab, saver: Place, games: Places, at: u32) {
        lab.step(Event::Saved { place: saver, save: SaveId(at), table: table(at as f32) }, games);
        let serial = lab.last_serial.unwrap();
        for game in games.each() {
            lab.step(Event::Holds { place: game, serial }, games);
        }
        assert!(lab.may_switch(saver));
        lab.step(Event::Switched { place: saver, at }, games);
    }

    #[test]
    fn the_values_in_force_at_a_tick_are_the_last_switch_before_it() {
        let games = Places::default().with(place(0)).with(place(3));
        let mut lab = Lab::default();
        assert_eq!(lab.in_force_at(0), Some((Version::GAME_DATA, &Table::EMPTY)));
        for at in [1_000, 2_000, 3_000] {
            change(&mut lab, place(3), games, at);
        }
        assert_eq!(lab.in_force_at(999).map(|(version, _)| version), Some(Version::GAME_DATA));
        assert_eq!(lab.in_force_at(2_500), Some((Version::new(2), &*table(2_000.0))));
        assert_eq!(lab.in_force().0, Version::new(3));
        // Past the tables kept, an older tick has none.
        change(&mut lab, place(0), games, 4_000);
        change(&mut lab, place(0), games, 5_000);
        assert_eq!(lab.in_force_at(1_500), None);
        assert_eq!(lab.in_force_at(5_000).map(|(version, _)| version), Some(Version::new(5)));
    }

    #[test]
    fn a_game_that_leaves_is_no_longer_waited_for() {
        let games = Places::default().with(place(0)).with(place(1));
        let mut lab = Lab::default();
        let sends = lab.step(Event::Saved { place: place(0), save: SaveId(1), table: table(600.0) }, games);
        assert_eq!(sends.len(), 2);
        lab.step(Event::Holds { place: place(0), serial: Serial::FIRST }, games);
        let sends = lab.step(Event::Left { place: place(1) }, games.without(place(1)));
        assert_eq!(sends, [Send { to: place(0), message: Message::Switch { serial: Serial::FIRST, version: Version::new(1) } }]);
        assert!(lab.may_switch(place(0)) && !lab.may_switch(place(1)));
    }
}
