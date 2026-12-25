//! Kept runs of the rule: what comes to a match, tick by tick, and what a game's world holds of the
//! rule after it. Whoever plays the rule plays the same runs and must come to the same worlds: the
//! stand-in game by its own step, the exe patch by the game's.
//!
//! A run is a text (`runs/*.txt`). A line that begins with `#` is a remark; any other is of a tick,
//! in ms, and one of these:
//!
//! | line | what |
//! |---|---|
//! | `<ms> value <lane> <byte>` | a value of the lane's profile inputs, in hex, played in the tick |
//! | `<ms> enters <place>` | the server lets the place into the match: who comes, if anybody does, says [`State::entry`] |
//! | `<ms> leaves <place>` | the server takes the place out of the match |
//! | `<ms> dies <place>` | who lives at the place dies |
//! | `<ms> world <bytes>` | the rule in the world after the tick, in hex: [`State::encode`] |
//!
//! The ticks go up. Each is one a game has, a multiple of [`TICK_MS`], and ends with its world. A
//! run does not say which comes first within a tick: no command ends in a tick in which the place
//! it names enters or dies, so every order comes to the same world.
//!
//! In every run place 0 is a player's and all others are bodies ([`bodies`]), and the match has
//! three points and three characters.

use std::format;
use std::string::String;
use std::vec::Vec;

use match_place::{PLACES, Place};

use crate::{ClipSlot, During, HandTimes, LeftHand, Motion, Part, Places, Played, State, Value};

/// The length of a game's tick.
pub const TICK_MS: u32 = 50;

const COMMANDS: &str = include_str!("../runs/commands.txt");
const LIVES: &str = include_str!("../runs/lives.txt");
const ENTRIES: &str = include_str!("../runs/entries.txt");

/// What comes to a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Value { lane: Place, value: Value },
    Enters(Place),
    Leaves(Place),
    Dies(Place),
}

/// A tick in which something comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tick {
    pub ms: u32,
    pub events: Vec<Event>,
    pub world: [u8; State::BYTES],
}

/// The run of commands alone: whole and broken off, on one lane and on several.
pub fn commands() -> Vec<Tick> {
    read(COMMANDS)
}

/// The run of bodies that enter, die and enter again, with their commands.
pub fn lives() -> Vec<Tick> {
    read(LIVES)
}

/// The run of places that are let in with a whole life and without one.
pub fn entries() -> Vec<Tick> {
    read(ENTRIES)
}

/// The bodies of a run's match.
pub fn bodies() -> Places {
    (1..PLACES).filter_map(Place::new).collect()
}

/// The motions of a run's match: one that is played once, one that is held and has its ways in and out.
pub fn motions() -> [Motion; 2] {
    let part = |clip, ms| Part { clip, ms };
    let [once, into, held, out] = [0, 1, 2, 3].map(|slot| ClipSlot::new(slot).expect("a slot"));
    let sits = Played::Held { into: Some(part(into, 1_000)), held, out: Some(part(out, 800)) };
    let (during, left, times) = (During::Stands, LeftHand::OnTheWeapon, HandTimes::default());
    [Played::Once(part(once, 1_500)), sits].map(|played| Motion { during, left, times, played })
}

/// The ticks of a run. It panics at a line that is none: the runs are the crate's own.
fn read(run: &str) -> Vec<Tick> {
    let mut ticks: Vec<Tick> = Vec::new();
    let mut events = Vec::new();
    for line in run.lines().filter(|line| !line.starts_with('#')) {
        let (ms, what) = line.split_once(' ').expect(line);
        let ms: u32 = ms.parse().expect(line);
        match event(what) {
            Some(event) => events.push((ms, event)),
            None => {
                let before = ticks.last().map_or(0, |tick| tick.ms);
                assert!(ms > before && ms.is_multiple_of(TICK_MS), "{line}");
                assert!(events.iter().all(|&(of, _)| of == ms), "{line}");
                ticks.push(Tick {
                    ms,
                    events: events.drain(..).map(|(_, event)| event).collect(),
                    world: world(what).expect(line),
                });
            }
        }
    }
    assert!(events.is_empty(), "the last tick has no world");
    ticks
}

fn event(what: &str) -> Option<Event> {
    let place = |number: &str| number.parse().ok().and_then(Place::new);
    match what.split(' ').collect::<Vec<_>>()[..] {
        ["value", lane, byte] => Some(Event::Value {
            lane: place(lane)?,
            value: Value::parse(u8::from_str_radix(byte, 16).ok()?)?,
        }),
        ["enters", number] => place(number).map(Event::Enters),
        ["leaves", number] => place(number).map(Event::Leaves),
        ["dies", number] => place(number).map(Event::Dies),
        _ => None,
    }
}

fn world(what: &str) -> Option<[u8; State::BYTES]> {
    let digits = what.strip_prefix("world ")?;
    let bytes: Option<Vec<u8>> = (0..digits.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok())
        .collect();
    bytes?.try_into().ok()
}

/// A world as a run has it.
pub fn hex(world: &[u8; State::BYTES]) -> String {
    world.iter().map(|byte| format!("{byte:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Entry, Tables};

    /// The rule of a match, and who is in it.
    struct Match {
        tables: Tables,
        state: State,
        present: [bool; PLACES as usize],
    }

    impl Match {
        fn begin() -> Match {
            let tables = Tables::of(bodies(), &[Default::default(); 3], &[Default::default(); 3], &[]);
            Match {
                tables: tables.unwrap().with_motions(&motions()).unwrap(),
                state: State::EMPTY,
                present: [false; PLACES as usize],
            }
        }

        fn play(&mut self, ms: u32, event: Event) {
            match event {
                Event::Value { lane, value } => {
                    self.state.step(&self.tables, ms, lane, value);
                }
                Event::Enters(place) => {
                    let present = &mut self.present[usize::from(place.get())];
                    if !*present && self.state.entry(place, &self.tables) != Entry::Nobody {
                        *present = true;
                        self.state.entered(place);
                    }
                }
                Event::Leaves(place) => {
                    if std::mem::take(&mut self.present[usize::from(place.get())]) {
                        self.state.left(place, None);
                    }
                }
                Event::Dies(place) => self.state.died(place),
            }
        }
    }

    /// The run with the worlds that the rule makes of it.
    fn with_worlds(run: &str) -> String {
        let mut game = Match::begin();
        let mut written = String::new();
        for line in run.lines() {
            let what = line.split_once(' ').map_or("", |(_, what)| what);
            match (what.strip_prefix("world"), event(what)) {
                (Some(_), _) => {
                    let ms = line.strip_suffix(what).expect(line);
                    written += &format!("{ms}world {}", hex(&game.state.encode()));
                }
                (None, Some(event)) => {
                    let (ms, _) = line.split_once(' ').expect(line);
                    game.play(ms.parse().expect(line), event);
                    written += line;
                }
                (None, None) => written += line,
            }
            written.push('\n');
        }
        written
    }

    /// `SRP_WRITE_GOLDEN=<folder>` writes the runs there with the rule's worlds; a line `<ms> world`
    /// is enough for a new one.
    #[test]
    fn the_worlds_of_the_runs_are_the_rules() {
        let runs = [("commands.txt", COMMANDS), ("lives.txt", LIVES), ("entries.txt", ENTRIES)];
        let written = runs.map(|(name, run)| (name, run, with_worlds(run)));
        if let Some(folder) = std::env::var_os("SRP_WRITE_GOLDEN") {
            for (name, _, written) in &written {
                std::fs::write(std::path::Path::new(&folder).join(name), written).unwrap();
            }
        }
        for (name, run, written) in written {
            assert_eq!(written, run, "{name}: write the runs anew if this is meant");
        }
    }

    #[test]
    fn the_order_within_a_tick_is_all_one() {
        for run in [commands(), lives(), entries()] {
            let mut game = Match::begin();
            for tick in run {
                for &event in tick.events.iter().rev() {
                    game.play(tick.ms, event);
                }
                assert_eq!(hex(&game.state.encode()), hex(&tick.world), "{} ms", tick.ms);
            }
        }
    }

    /// An entry of that run which brought nobody would be a slip in the run.
    #[test]
    fn in_the_run_of_lives_everybody_comes() {
        let mut game = Match::begin();
        for tick in lives() {
            for event in tick.events {
                game.play(tick.ms, event);
                if let Event::Enters(place) = event {
                    assert!(game.present[usize::from(place.get())], "{} ms", tick.ms);
                }
            }
        }
    }

    /// Who plays the commands alone needs no player that enters or dies.
    #[test]
    fn the_run_of_commands_has_nothing_else() {
        for tick in commands() {
            for event in tick.events {
                assert!(matches!(event, Event::Value { .. }), "{} ms", tick.ms);
            }
        }
    }
}
