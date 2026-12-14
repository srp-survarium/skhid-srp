//! Patch 393: the shot sound log (`docs/notes/shot-sound-log.md`). With SKHID_SHOT_SOUND_LOG=on in
//! the game's environment (read once, at the first weapon sound), the run's log
//! (`srp_patches.<run>.log`) says what became of each sound a weapon's delayed callbacks queue
//! handed over (`vostok::shot_sound`):
//!
//! - each shot (a fire state's sound) played: whose gun, which view, its shot's time and the
//!   time it played at (late when it waited in the queue);
//! - each shot whose proxy the scene could not make (no sound instance);
//! - each weapon sound the queue dropped (a shot or not): its chain past its cap, or the queue
//!   full (patch 25);
//! - a dying player's weapon with sounds still waiting, which patch 391 ends unplayed.
//!
//! A shot the fx history takes for a rollback's repeat of one it holds (a re-simulated tick's
//! event) gets no line: its first pass has one. At most [`PER_SECOND`] lines a second of game time
//! and [`PER_RUN`] in all; what is held back is counted in a line. It only reads.

#![forbid(unsafe_code)]

use crate::vostok::log::{line, Piece, Piece::*};
use crate::vostok::memory_profile::environment;
use crate::vostok::shot_sound::{self, Kind, Owner, Proxy, Queue, Sound, View};
use crate::vostok::{Context, Flow, NoExit, Thread};

/// Lines a second of game time at most.
const PER_SECOND: u16 = 40;
/// Lines a run at most.
const PER_RUN: u32 = 50_000;

const VARIABLE: &[u8] = b"SKHID_SHOT_SOUND_LOG\0";

/// How many lines may go out: a window of one second of game time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Budget {
    second: u32,
    written: u16,
    held: u32,
    total: u32,
}

/// What [`Budget::admit`] says of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Admit {
    Write,
    /// The run's last line: the limit's.
    Last,
    Hold,
}

impl Budget {
    const NEW: Budget = Budget { second: 0, written: 0, held: 0, total: 0 };

    /// A line at `ms`: whether it goes out, and the lines held back in the window it leaves.
    fn admit(self, ms: u32) -> (Budget, Admit, Option<(u32, u32)>) {
        let second = ms / 1000;
        let (mut next, left) = if second == self.second {
            (self, None)
        } else {
            let left = (self.held > 0).then_some((self.second, self.held));
            (Budget { second, written: 0, held: 0, total: self.total }, left)
        };
        let admit = if next.total >= PER_RUN {
            Admit::Hold
        } else if next.written >= PER_SECOND {
            next.held += 1;
            Admit::Hold
        } else {
            next.written += 1;
            next.total += 1;
            if next.total == PER_RUN { Admit::Last } else { Admit::Write }
        };
        (next, admit, left)
    }
}

/// The log's state: not read yet, off, or on with its budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Log {
    Unread,
    Off,
    On(Budget),
}

use crate::vostok::shot_sound_log_gate_Log as LOG;

impl crate::vostok::GateState for Log {
    const INACTIVE: Self = Self::Off;
    const FIRST_CALL: Option<Self> = Some(Self::Unread);
}

fn parse(value: Option<&[u8]>) -> Log {
    match value {
        Some(value) if value.eq_ignore_ascii_case(b"on") || value == b"1" => Log::On(Budget::NEW),
        _ => Log::Off,
    }
}

/// What the log says of a sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Played(Sound, View),
    NoInstance(Sound, View),
    Dropped(Sound, Queue),
    /// A dying holder's weapon with this many sounds and effects waiting.
    Ended(Owner, u32, u32),
}

impl Event {
    fn ms(self) -> u32 {
        match self {
            Event::Played(sound, _) | Event::NoInstance(sound, _) | Event::Dropped(sound, _) => sound.at_ms,
            Event::Ended(_, _, ms) => ms,
        }
    }
}

/// One event through the log: the state after, the lines it writes.
fn take(log: Log, event: Event, mut write: impl FnMut(&[&[Piece<'_>]])) -> Log {
    let Log::On(budget) = log else { return log };
    let (budget, admit, left) = budget.admit(event.ms());
    if let Some((second, held)) = left {
        write(&[&[Text("shot sound: "), Dec(held), Text(" lines held back in second "), Dec(second)]]);
    }
    if admit != Admit::Hold {
        write_event(event, &mut write);
    }
    if admit == Admit::Last {
        write(&[&[Text("shot sound log: "), Dec(PER_RUN), Text(" lines, no more this run")]]);
    }
    Log::On(budget)
}

fn owner_pieces(owner: Owner) -> [Piece<'static>; 3] {
    match owner {
        Owner::Own(place) => [Text("place "), Dec(u32::from(place.get())), Text(" (own gun)")],
        Owner::Other(place) => [Text("place "), Dec(u32::from(place.get())), Text("")],
        Owner::Nobody => [Text("a gun with no holder"), Text(""), Text("")],
    }
}

fn view_text(view: View) -> &'static str {
    match view {
        View::First => ", first person",
        View::Third => ", third person",
    }
}

fn write_event(event: Event, write: &mut impl FnMut(&[&[Piece<'_>]])) {
    match event {
        Event::Played(sound, view) => {
            let late = sound.at_ms.wrapping_sub(sound.event_ms) as i32;
            let head = sound_head(sound);
            if late > 0 {
                write(&[&head, &[Text(view_text(view)), Text(": played at "), Dec(sound.at_ms), Text(", "),
                                 Dec(late as u32), Text(" ms late")]]);
            } else {
                write(&[&head, &[Text(view_text(view)), Text(": played at "), Dec(sound.at_ms)]]);
            }
        }
        Event::NoInstance(sound, view) => {
            write(&[&sound_head(sound), &[Text(view_text(view)),
                    Text(": not played, the scene gave no sound instance (its pool full)")]]);
        }
        Event::Dropped(sound, Queue::Full) => {
            write(&[&sound_head(sound), &[Text(": dropped at "), Dec(sound.at_ms),
                    Text(", the weapon's sound queue full (64): every new sound of this gun is dropped until it empties")]]);
        }
        Event::Dropped(sound, Queue::Room { items }) => {
            write(&[&sound_head(sound), &[Text(": dropped at "), Dec(sound.at_ms), Text(", more than "),
                    Dec(sound.owner.chain_cap()), Text(" of its kind already waiting behind the one before (queue "),
                    Dec(items), Text(" of 64)")]]);
        }
        Event::Ended(owner, waiting, ms) => {
            write(&[&[Text("shot sound: ")], &owner_pieces(owner), &[Text(" died at "), Dec(ms), Text(" with "),
                    Dec(waiting), Text(" weapon sounds or effects waiting: ended unplayed (patch 391)")]]);
        }
    }
}

/// "shot sound: place 3, its shot at 12345 ms" or "weapon sound: ..., a sound at ...".
fn sound_head(sound: Sound) -> [Piece<'static>; 7] {
    let [a, b, c] = owner_pieces(sound.owner);
    match sound.kind {
        Kind::Shot => [Text("shot sound: "), a, b, c, Text(", its shot at "), Dec(sound.event_ms), Text(" ms")],
        Kind::Other => [Text("weapon sound: "), a, b, c, Text(", a sound at "), Dec(sound.event_ms), Text(" ms")],
    }
}

fn log_event(thread: &Thread, event: Event) {
    // The first event reads the switch; lines go out under the lock, so each thread's are whole
    // and the budget is one.
    LOG.transition(thread, |log| {
        let log = match log {
            Log::Unread => {
                let mut value = [0u8; 8];
                let read = parse(environment(thread, VARIABLE, &mut value));
                if let Log::On(_) = read {
                    line(&[Text("shot sound log: on (SKHID_SHOT_SOUND_LOG)")]);
                }
                read
            }
            known => known,
        };
        (take(log, event, crate::vostok::log::parts), ())
    });
}

/// play_sound_callback's entry: a sound the queue dropped.
pub fn on_callback(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((sound, queue)) = shot_sound::dropped(ctx) {
        log_event(ctx.thread(), Event::Dropped(sound, queue));
    }
    Flow::Continue
}

/// play_sound_callback with its proxy: a shot played, or one with no sound instance.
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    match shot_sound::made(ctx) {
        Some((sound, view, Proxy::Made)) if sound.kind == Kind::Shot => log_event(ctx.thread(), Event::Played(sound, view)),
        Some((sound, view, Proxy::None)) => log_event(ctx.thread(), Event::NoInstance(sound, view)),
        _ => {}
    }
    Flow::Continue
}

/// A dying holder's weapon, before patch 391 ends what it has waiting.
pub fn on_holder_death(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some((owner, waiting, ms)) = shot_sound::waiting_at_death(ctx).filter(|&(_, waiting, _)| waiting > 0) {
        log_event(ctx.thread(), Event::Ended(owner, waiting, ms));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::types::Place;

    fn shot(at_ms: u32, event_ms: u32) -> Sound {
        Sound { kind: Kind::Shot, owner: Owner::Other(Place::new(3).unwrap()), event_ms, at_ms }
    }

    fn text(parts: &[&[Piece<'_>]]) -> String {
        let mut out = String::new();
        for piece in parts.iter().flat_map(|part| part.iter()) {
            match *piece {
                Text(t) => out.push_str(t),
                Dec(n) => out.push_str(&n.to_string()),
                _ => out.push('?'),
            }
        }
        out
    }

    fn lines(log: Log, event: Event) -> (Log, Vec<String>) {
        let mut out = Vec::new();
        let log = take(log, event, |parts| out.push(text(parts)));
        (log, out)
    }

    #[test]
    fn off_writes_nothing() {
        let (log, out) = lines(Log::Off, Event::Played(shot(1000, 1000), View::Third));
        assert_eq!((log, out.len()), (Log::Off, 0));
    }

    #[test]
    fn each_fate_has_its_line() {
        let on = Log::On(Budget::NEW);
        let (_, out) = lines(on, Event::Played(shot(1000, 1000), View::Third));
        assert_eq!(out, ["shot sound: place 3, its shot at 1000 ms, third person: played at 1000"]);
        let (_, out) = lines(on, Event::Played(shot(1420, 1000), View::Third));
        assert_eq!(out, ["shot sound: place 3, its shot at 1000 ms, third person: played at 1420, 420 ms late"]);
        let own = Sound { owner: Owner::Own(Place::new(0).unwrap()), ..shot(1000, 1000) };
        let (_, out) = lines(on, Event::Dropped(own, Queue::Room { items: 9 }));
        assert_eq!(out, ["shot sound: place 0 (own gun), its shot at 1000 ms: dropped at 1000, more than 2 of its kind \
                          already waiting behind the one before (queue 9 of 64)"]);
        let (_, out) = lines(on, Event::Dropped(Sound { kind: Kind::Other, ..shot(1000, 1000) }, Queue::Full));
        assert!(out[0].starts_with("weapon sound: place 3, a sound at 1000 ms: dropped at 1000, the weapon's sound queue full"));
    }

    #[test]
    fn a_second_holds_its_lines_past_the_limit_and_says_so() {
        let mut log = Log::On(Budget::NEW);
        let mut written = 0;
        for i in 0..u32::from(PER_SECOND) + 5 {
            let (next, out) = lines(log, Event::Played(shot(5000 + i, 5000), View::Third));
            written += out.len();
            log = next;
        }
        assert_eq!(written, usize::from(PER_SECOND));
        let (_, out) = lines(log, Event::Played(shot(6000, 6000), View::Third));
        assert_eq!(out[0], "shot sound: 5 lines held back in second 5");
    }
}
