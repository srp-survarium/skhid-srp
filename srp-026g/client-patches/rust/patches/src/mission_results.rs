//! Patch 615: a mission's report on the results screen (`docs/notes/mission_report.md`). The lobby's message 0xA8,
//! the premium store's, which srp's server never makes, is taken before the client's handlers and kept. The lobby movie asks for its match's
//! report as it shows the results, `ExternalInterface.call("srp_mission_report", <match>)`, and is given it before
//! the call returns: `root.srp_mission_report(...)`, then `root.srp_mission_task(...)` for each task, every value
//! as text, and then what each found stash gave, as a drop card's item is given (`vostok::LobbyCall::show_item`). A
//! movie asked about another match, or one with no report, is given nothing.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use mission_report::{MESSAGE, MOST_BYTES, MOST_ITEM, MOST_TEXT, Outcome, Report, Task, Why};

use crate::vostok::log::{self, Piece};
use crate::vostok::scope_reticle::LobbyMessage;
use crate::vostok::{
    Context, Flow, GameBytes, LobbyCall, Lock, MissionResultsOnLobbyCallExit, MissionResultsOnLobbyMessageExit, Reg,
};

/// The lobby movie's call that asks for a match's report.
const ASK: &[u8] = b"srp_mission_report";
/// The movie's functions.
const HEAD: &CStr = c"root.srp_mission_report";
const TASK: &CStr = c"root.srp_mission_task";
const OUTCOME: &CStr = c"root.srp_mission_outcome";

/// The last report's body, as it came, in `B`: the game's heap, the arena having no room for the longest one.
struct Kept<B>(Option<B>);

impl<B: AsRef<[u8]>> Kept<B> {
    /// `copy` keeps the body. A body too long for a report is not kept, and the one before it goes too.
    fn keep(&mut self, body: &[u8], copy: impl FnOnce(&[u8]) -> Option<B>) {
        self.0 = None;
        if body.len() <= MOST_BYTES {
            self.0 = copy(body);
        }
    }

    /// The report kept, when it is of this match.
    fn of(&self, match_id: u32) -> Option<Report<'_>> {
        Report::read(self.0.as_ref()?.as_ref()).filter(|report| report.match_id == match_id)
    }
}

static KEPT: Lock<Kept<GameBytes>> = Lock::new(Kept(None));

/// Room for one call's arguments: three texts and seven numbers at most.
const ROOM: usize = 3 * (MOST_TEXT + 1) + 7 * 11;

/// A call's arguments as the movie is given them: strings ended by a NUL, one after another. A NUL inside a text
/// ends the text there.
struct Values {
    bytes: [u8; ROOM],
    length: usize,
}

impl Values {
    const NONE: Values = Values { bytes: [0; ROOM], length: 0 };

    fn push(&mut self, bytes: impl Iterator<Item = u8>) {
        for byte in bytes.take_while(|&byte| byte != 0).take(MOST_TEXT).chain([0]) {
            if let Some(room) = self.bytes.get_mut(self.length) {
                *room = byte;
                self.length += 1;
            }
        }
    }

    fn text(&mut self, text: &str) {
        self.push(text.bytes());
    }

    fn number(&mut self, mut value: u32) {
        let mut digits = [0; 10];
        let mut first = digits.len();
        loop {
            first -= 1;
            digits[first] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        self.push(digits[first..].iter().copied());
    }

    /// A number, or nothing.
    fn count(&mut self, value: Option<u32>) {
        match value {
            Some(value) => self.number(value),
            None => self.text(""),
        }
    }

    /// A reason's code and words, as in the message.
    fn reason(&mut self, why: Why) {
        let (code, words) = why.code();
        self.number(u32::from(code));
        self.text(words);
    }

    /// The first `N` strings.
    fn list<const N: usize>(&self) -> [&CStr; N] {
        let mut rest = &self.bytes[..self.length];
        core::array::from_fn(|_| {
            let text = CStr::from_bytes_until_nul(rest).unwrap_or(c"");
            rest = rest.get(text.to_bytes().len() + 1..).unwrap_or(&[]);
            text
        })
    }
}

/// The values of `root.srp_mission_report`: title, map, difficulty, why the mission was lost (code, words), seconds
/// played, restarts used and allowed, stashes found and all. A part the report does not have is empty.
const HEAD_VALUES: usize = 10;

fn head_values(report: &Report, values: &mut Values) {
    let head = report.head;
    values.text(head.map_or("", |head| head.title));
    values.text(head.map_or("", |head| head.map));
    values.count(head.map(|head| head.difficulty as u32));
    values.reason(head.map_or(Why::Nothing, |head| head.lost));
    values.count(report.time.map(|time| time.seconds));
    values.count(report.time.map(|time| u32::from(time.restarts_used)));
    values.count(report.time.map(|time| u32::from(time.restarts_allowed)));
    values.count(report.stashes.map(|stashes| u32::from(stashes.found)));
    values.count(report.stashes.map(|stashes| u32::from(stashes.total)));
}

/// The values of `root.srp_mission_task`: state, flags, so many of so many counted, title, why (code, words).
const TASK_VALUES: usize = 7;

fn task_values(task: &Task, values: &mut Values) {
    let (done, of) = task.counted.map_or((0, 0), |counted| (counted.done, counted.of.get()));
    values.number(task.state as u32);
    values.number(u32::from(task.optional) | u32::from(task.lost_the_mission) << 1);
    values.number(u32::from(done));
    values.number(u32::from(of));
    values.text(task.title);
    values.reason(task.why);
}

/// The values of `root.srp_mission_outcome`: good (0/1), label, value.
const OUTCOME_VALUES: usize = 3;

fn outcome_values(outcome: &Outcome, values: &mut Values) {
    values.number(u32::from(outcome.good));
    values.text(outcome.label);
    values.text(outcome.value);
}

/// One stash's item out of the kept report, for the game to read with the lock let go.
struct Stash {
    rarity: u8,
    length: usize,
    bytes: [u8; MOST_ITEM],
}

impl Stash {
    fn of(report: &Report, index: usize) -> Option<Stash> {
        let stash = report.items.iter().nth(index)?;
        let mut bytes = [0; MOST_ITEM];
        bytes.get_mut(..stash.item.len())?.copy_from_slice(stash.item);
        Some(Stash { rarity: stash.rarity, length: stash.item.len(), bytes })
    }

    fn item(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

/// Every lobby message: the report's is taken and kept, never given to the premium store's handler.
pub fn on_lobby_message(ctx: &mut Context<'_>) -> Flow<MissionResultsOnLobbyMessageExit> {
    let Some(message) = LobbyMessage::at(ctx) else { return Flow::Continue };
    if message.id() != MESSAGE {
        return Flow::Continue;
    }
    let body = message.body().remaining();
    KEPT.with(ctx.thread(), |kept| kept.keep(body, GameBytes::of));
    if Report::read(body).is_none() {
        log::refusal(ctx.thread(), &[Piece::Text("mission results: srp's A8 is no report: nothing of it is shown")]);
    }
    Flow::Exit(MissionResultsOnLobbyMessageExit::Done)
}

/// Every call of the lobby movie: the results screen's ask. The lock is not held while the movie is called.
pub fn on_lobby_call(ctx: &mut Context<'_>) -> Flow<MissionResultsOnLobbyCallExit> {
    {
        let Some(call) = LobbyCall::at(ctx) else { return Flow::Continue };
        if call.method().to_bytes() != ASK {
            return Flow::Continue;
        }
        let thread = call.thread();
        if let (Some(match_id), Some(movie)) = (call.uint_argument(0), call.movie()) {
            let mut values = Values::NONE;
            let counts = KEPT.with(thread, |kept| {
                let report = kept.of(match_id)?;
                head_values(&report, &mut values);
                Some((report.tasks.len(), report.items.len(), report.outcomes.len()))
            });
            if let Some((tasks, items, outcomes)) = counts {
                movie.invoke_strings(HEAD, &values.list::<HEAD_VALUES>());
                for index in 0..tasks {
                    values = Values::NONE;
                    KEPT.with(thread, |kept| {
                        if let Some(task) = kept.of(match_id).and_then(|report| report.tasks.iter().nth(index)) {
                            task_values(&task, &mut values);
                        }
                    });
                    movie.invoke_strings(TASK, &values.list::<TASK_VALUES>());
                }
                for index in 0..items {
                    let Some(stash) = KEPT.with(thread, |kept| Stash::of(&kept.of(match_id)?, index)) else { continue };
                    if !call.show_item(stash.item(), stash.rarity) {
                        log::refusal(thread, &[Piece::Text("mission results: a stash's item is none of the game's")]);
                    }
                }
                for index in 0..outcomes {
                    values = Values::NONE;
                    KEPT.with(thread, |kept| {
                        if let Some(outcome) = kept.of(match_id).and_then(|report| report.outcomes.iter().nth(index)) {
                            outcome_values(&outcome, &mut values);
                        }
                    });
                    movie.invoke_strings(OUTCOME, &values.list::<OUTCOME_VALUES>());
                }
            }
        }
    }
    // the menu's own handlers answer al 1, handled (GFx's caller drops it)
    ctx.set_reg(Reg::Eax, 1);
    Flow::Exit(MissionResultsOnLobbyCallExit::Done)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use std::vec::Vec;

    use mission_report::{Difficulty, Head, StashItem, Stashes, State, Time, write};

    use super::*;

    fn copy(body: &[u8]) -> Option<Vec<u8>> {
        Some(body.to_vec())
    }

    fn body(match_id: u32, out: &mut [u8]) -> usize {
        let head = Head { title: "The Courier", map: "level_01", difficulty: Difficulty::Hard, lost: Why::TimeOut };
        let time = Time { seconds: 872, restarts_used: 1, restarts_allowed: 2 };
        let task =
            Task { state: State::Failed, optional: true, lost_the_mission: true, counted: None, title: "Hold", why: Why::Died("Hawk") };
        let mut length = 0;
        let stashes = Some(Stashes { found: 1, total: 3 });
        let items = [StashItem { rarity: 2, item: &[1, 2, 3] }];
        let outcomes = [Outcome { good: true, label: "Camp", value: "Quiet" }];
        write(match_id, &head, &time, &[task], stashes, &items, &outcomes, &mut |piece| {
            out[length..length + piece.len()].copy_from_slice(piece);
            length += piece.len();
        });
        length
    }

    #[test]
    fn a_report_is_given_to_its_own_match_alone() {
        let mut bytes = [0; 256];
        let length = body(7, &mut bytes);
        let mut kept = Kept(None);
        assert!(kept.of(7).is_none(), "nothing kept");
        kept.keep(&bytes[..length], copy);
        assert!(kept.of(8).is_none());
        let report = kept.of(7).unwrap();
        let mut values = Values::NONE;
        head_values(&report, &mut values);
        assert_eq!(values.list(), [c"The Courier", c"level_01", c"2", c"1", c"", c"872", c"1", c"2", c"1", c"3"]);
        let stash = Stash::of(&report, 0).unwrap();
        assert_eq!((stash.rarity, stash.item()), (2, &[1, 2, 3][..]));
        assert!(Stash::of(&report, 1).is_none());
        let mut values = Values::NONE;
        task_values(&report.tasks.iter().next().unwrap(), &mut values);
        assert_eq!(values.list(), [c"2", c"3", c"0", c"0", c"Hold", c"3", c"Hawk"]);
        let mut values = Values::NONE;
        outcome_values(&report.outcomes.iter().next().unwrap(), &mut values);
        assert_eq!(values.list(), [c"1", c"Camp", c"Quiet"]);
    }

    #[test]
    fn a_body_too_long_takes_the_one_before_with_it() {
        let mut bytes = [0; 256];
        let length = body(7, &mut bytes);
        let mut kept = Kept(None);
        kept.keep(&bytes[..length], copy);
        kept.keep(&[0; MOST_BYTES + 1], copy);
        assert!(kept.of(7).is_none() && kept.0.is_none());
    }

    #[test]
    fn the_longest_texts_and_numbers_fit_a_call() {
        let long = [b'a'; MOST_TEXT];
        let long = core::str::from_utf8(&long).unwrap();
        let mut values = Values::NONE;
        for _ in 0..7 {
            values.number(u32::MAX);
        }
        for _ in 0..3 {
            values.text(long);
        }
        let texts: [&CStr; 10] = values.list();
        assert_eq!(texts[0], c"4294967295");
        assert_eq!(texts[9].to_bytes(), long.as_bytes());
    }

    #[test]
    fn a_nul_ends_its_text_and_no_more() {
        let mut values = Values::NONE;
        values.text("a\0b");
        values.number(0);
        assert_eq!(values.list(), [c"a", c"0"]);
    }
}
