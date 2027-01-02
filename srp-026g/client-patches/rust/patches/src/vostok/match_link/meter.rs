//! Where the logic thread's time in the link's hooks goes, for the lines a connection ends with.
//!
//! One clock, the processor's time-stamp counter (read without a call), and one running stamp: each
//! [`Meter::lap`] gives the cycles since the last one to a part, so a hook's time is split without a gap
//! and nothing is counted twice. The game's own handlers are kept apart: a hook that runs inside one takes
//! its own time out of theirs.
//!
//! The time is said for a second of the connection and not for a frame, because no hook is called once a
//! frame: the hand-over runs each turn of the logic thread's loop, about one a millisecond while it waits
//! for the renderer (`Sleep(1)` at 0x1A55D), and the queue is sent only when a message waits or 100 ms
//! passed (0x27CF2E). What a frame can pay at once is the longest single call.
//!
//! Not in it: a message queued (`match_link.enqueue`, a few hundred instructions), the getters, and the
//! hooks' entries.

use super::super::{Thread, clock, log, log::Piece};

/// What a stretch of a hook's time went to.
#[derive(Clone, Copy)]
pub(super) enum Part {
    /// What came: the parse, the ACKs, the messages put by for the game.
    Taking,
    /// The send of the queue: what is due, the datagrams built.
    Queueing,
    /// The rest of the link's hooks: what the getters and the network thread read, a close.
    Keeping,
    /// The socket's calls that read a datagram.
    Reading,
    /// The socket's calls that send one.
    Sending,
    /// The socket's calls that found nothing, one a turn: most of them in turns of the thread's wait
    /// for the renderer, where it would sleep.
    Looking,
}

const PARTS: usize = 6;

#[derive(Clone, Copy, Default)]
struct Spent([u64; PARTS]);

impl Spent {
    fn of(&self, part: Part) -> u64 {
        self.0[part as usize]
    }

    fn link(&self) -> u64 {
        self.of(Part::Taking) + self.of(Part::Queueing) + self.of(Part::Keeping)
    }

    fn socket(&self) -> u64 {
        self.of(Part::Reading) + self.of(Part::Sending)
    }

    fn whole(&self) -> u64 {
        self.link() + self.socket() + self.of(Part::Looking)
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Meter {
    /// The stamp the next lap counts from.
    last: u64,
    /// The hook that runs now.
    call: Spent,
    all: Spent,
    /// The longest call of a hook.
    longest: Spent,
    /// The game's handlers of one hand-over, of all, and the longest.
    handlers: u64,
    all_handlers: u64,
    longest_handlers: u64,
    /// Turns of the logic thread's loop (the hand-over's hook), and sends of the queue.
    turns: u32,
    sends: u32,
    pub(super) datagrams_in: u32,
    pub(super) datagrams_out: u32,
    /// The performance counter and the cycle counter at the connect: the two clocks' pace.
    began: (u64, u64),
}

/// Which hook ran.
pub(super) enum Call {
    Turn,
    Send,
    /// A leave.
    Other,
}

impl Meter {
    /// A connection starts.
    pub(super) fn start(thread: &Thread) -> Self {
        let began = (clock::counter(thread), clock::cycles(thread));
        Self { last: began.1, began, ..Self::default() }
    }

    /// A hook starts, at `at`. Inside a handler of the game's the time until now was the handler's.
    pub(super) fn enter(&mut self, at: u64, in_handler: bool) {
        if in_handler {
            self.handlers += at.wrapping_sub(self.last);
        }
        self.last = at;
    }

    /// What was done since the last stamp was `part`.
    pub(super) fn lap(&mut self, thread: &Thread, part: Part) {
        let now = clock::cycles(thread);
        self.call.0[part as usize] += now.wrapping_sub(self.last);
        self.last = now;
    }

    /// The hook is over.
    pub(super) fn leave(&mut self, hook: Call) {
        match hook {
            Call::Turn => self.turns += 1,
            Call::Send => self.sends += 1,
            Call::Other => {}
        }
        let call = core::mem::take(&mut self.call);
        for (all, part) in self.all.0.iter_mut().zip(call.0) {
            *all += part;
        }
        if call.whole() > self.longest.whole() {
            self.longest = call;
        }
    }

    /// The game's handlers of one hand-over are over.
    pub(super) fn handed(&mut self, thread: &Thread) {
        let now = clock::cycles(thread);
        let handlers = core::mem::take(&mut self.handlers) + now.wrapping_sub(self.last);
        self.last = now;
        self.all_handlers += handlers;
        self.longest_handlers = self.longest_handlers.max(handlers);
    }

    /// The two lines of a connection's time, in microseconds.
    pub(super) fn report(&self, thread: &Thread) {
        // The connection's length in both clocks gives the cycles of a microsecond.
        let ticks = clock::counter(thread).wrapping_sub(self.began.0);
        let lasted = clock::divide(ticks.saturating_mul(1000 * 1000), clock::frequency(thread).max(1));
        let each = clock::divide(clock::cycles(thread).wrapping_sub(self.began.1), lasted.max(1)).max(1);
        let seconds = clock::divide(lasted, 1000 * 1000).max(1);
        let micros = |cycles: u64| Piece::Dec(clock::divide(cycles, each) as u32);
        let a_second = |cycles: u64| Piece::Dec(clock::divide(clock::divide(cycles, each), seconds) as u32);
        let split = |spent: &Spent, unit: &dyn Fn(u64) -> Piece<'static>| {
            [
                unit(spent.link()),
                Piece::Text(" (taking "),
                unit(spent.of(Part::Taking)),
                Piece::Text(" queueing "),
                unit(spent.of(Part::Queueing)),
                Piece::Text(" keeping "),
                unit(spent.of(Part::Keeping)),
                Piece::Text("), the socket "),
                unit(spent.socket()),
                Piece::Text(" (reading "),
                unit(spent.of(Part::Reading)),
                Piece::Text(" sending "),
                unit(spent.of(Part::Sending)),
                Piece::Text("), looks that found nothing "),
                unit(spent.of(Part::Looking)),
            ]
        };
        log::parts(&[
            &[
                Piece::Text("match link: "),
                Piece::Dec(seconds as u32),
                Piece::Text(" s, turns "),
                Piece::Dec(self.turns),
                Piece::Text(" sends "),
                Piece::Dec(self.sends),
                Piece::Text("; us a second: the link "),
            ],
            &split(&self.all, &a_second),
            &[Piece::Text("; the game's handlers "), a_second(self.all_handlers)],
        ]);
        log::parts(&[
            &[Piece::Text("match link: the longest call, us: the link ")],
            &split(&self.longest, &micros),
            &[Piece::Text("; the longest hand-over to the game's handlers "), micros(self.longest_handlers)],
        ]);
    }
}
