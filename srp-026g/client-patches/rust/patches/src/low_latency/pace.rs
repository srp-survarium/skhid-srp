//! The logic's tick started just in time (patch 349 with its setting off and
//! `SKHID_LOGIC_JUST_IN_TIME=on`; docs/notes/low-latency.md, "Just in time").
//!
//! With the lead of one frame the logic may tick frame n+1 once the render
//! has ended n-1, and the render takes n+1's commands when it has ended n.
//! When the render's frame is the longer, a tick started at once waits for
//! the render with its input already read. Here the tick is held in the
//! stock wait (its turns: the loop's work, Sleep(1), the test) until about
//! when it still ends before the render ends n: from the render's end of
//! n-1, the shortest of its last WINDOW frames, less the longest tick, a
//! millisecond and the longest turn (the test after the last held turn may
//! come that much later). The longest tick and turn fade by 1/FADE at each
//! new one: a spike (a rollback's re-run ticks, a model cooked) keeps the
//! holds short for hundreds of ticks, not WINDOW.
//!
//! It errs early: a tick longer than any of late, or a render frame shorter
//! than the last WINDOW, eats the millisecond first. A held tick that ends
//! after the render ended the frame before it (the render waited for it)
//! backs off at once: no tick is held for WINDOW frames. A tick, a turn or a
//! render frame of 100 ms or more (a load, a pause, a window put away)
//! forgets all. With no history (the first frames, and after those) every
//! tick starts as the stock's.

use crate::vostok::clock::divide;

/// The ticks, render frames and turns measured before a prediction, and the
/// render frames it takes the shortest of.
pub const WINDOW: usize = 16;

/// The longest tick and turn lose 1/FADE at each new one (half in 177).
const FADE: u64 = 256;

/// A moment of the performance counter, in its ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment(pub u64);

/// A length of time, in the counter's ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span(pub u64);

impl Moment {
    /// The time from `earlier` to this moment (none when it is not later).
    pub fn since(self, earlier: Moment) -> Span {
        Span(self.0.saturating_sub(earlier.0))
    }

    fn after(self, span: Span) -> Moment {
        Moment(self.0.saturating_add(span.0))
    }
}

/// A frame's number: the logic's frames ticked (engine world +2ECh) and the
/// render's frames ended count alike (the frame the logic ticked as n is the
/// one the render ends as n), wrapping as the game's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame(pub u32);

impl Frame {
    pub fn next(self) -> Frame {
        Frame(self.0.wrapping_add(1))
    }

    fn before(self) -> Frame {
        Frame(self.0.wrapping_sub(1))
    }

    /// Whether this is `other` or later (the two are never 2^31 apart).
    fn reached(self, other: Frame) -> bool {
        self.0.wrapping_sub(other.0) < 1 << 31
    }
}

/// The counter's rate and the pacing's lengths in its ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scale {
    /// Ticks a second (QueryPerformanceFrequency).
    pub second: u64,
    /// What a held tick keeps in hand beyond the longest tick and turn:
    /// 1 ms (DXVK's latencyTolerance).
    tolerance: Span,
    /// A tick or a render frame this long starts the measures again: 100 ms.
    stall: Span,
}

impl Scale {
    pub fn of(second: u64) -> Scale {
        Scale { second, tolerance: Span(divide(second, 1000)), stall: Span(divide(second, 10)) }
    }
}

/// The render's end of a frame (`render.frame_ended`, its count just up).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub frame: Frame,
    pub at: Moment,
}

/// How the next tick starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// The stock wait: at the first test the render allows.
    Stock,
    /// Held until just in time.
    JustInTime,
}

/// What the game's own test (the setting's lead applied) says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allows {
    Tick,
    Wait,
}

/// One of engine_world::logic's tests of its lead over the render.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Test {
    pub now: Moment,
    /// The logic's frames ticked.
    pub ticked: Frame,
    /// The render's frames ended (the test's register).
    pub rendered: Frame,
    pub allows: Allows,
    pub path: Path,
    /// The render's newest end of a frame, once there is one.
    pub shown: Option<Shown>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The test right after a tick (0x1A404).
    TickEnded(Test),
    /// The test after a turn of the wait (0x1A593).
    Tested(Test),
}

/// What the test does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The game's own test.
    Stock,
    /// Wait, though the render allows the tick.
    Hold,
}

/// How a tick started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    AtOnce,
    Held,
}

/// A held tick's end against the render.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lateness {
    InTime,
    /// The render had ended the frame before it: it waited for the tick.
    Late,
}

/// A tick that ended at this test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickDone {
    pub start: Start,
    pub lateness: Lateness,
}

/// A render frame's end, learned at this test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameDone {
    /// From the render's end of the frame before.
    pub period: Span,
    /// The tick's commands in that long after the end of the frame before
    /// (the render's wait for them, at most).
    pub waited: Span,
    /// From the tick's start (its input read) to this end, when the pacing
    /// saw the tick begin.
    pub age: Option<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub verdict: Verdict,
    pub tick: Option<TickDone>,
    pub frame: Option<FrameDone>,
}

/// The longest of a measure's lengths, fading by 1/FADE at each new one;
/// none until WINDOW are seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Longest {
    seen: u8,
    longest: Span,
}

impl Longest {
    const NONE: Longest = Longest { seen: 0, longest: Span(0) };

    fn push(&mut self, span: Span) {
        self.longest = Span(span.0.max(self.longest.0 - self.longest.0 / FADE));
        self.seen = (self.seen + 1).min(WINDOW as u8);
    }

    fn value(&self) -> Option<Span> {
        (usize::from(self.seen) == WINDOW).then_some(self.longest)
    }

    /// Measured again from now, the longest kept.
    fn again(self) -> Longest {
        Longest { seen: 0, ..self }
    }
}

/// The shortest of the last WINDOW lengths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shortest {
    items: [u32; WINDOW],
    len: u8,
    next: u8,
}

impl Shortest {
    const NONE: Shortest = Shortest { items: [0; WINDOW], len: 0, next: 0 };

    fn push(&mut self, span: Span) {
        self.items[usize::from(self.next)] = u32::try_from(span.0).unwrap_or(u32::MAX);
        self.next = (self.next + 1) % WINDOW as u8;
        self.len = (self.len + 1).min(WINDOW as u8);
    }

    fn value(&self) -> Option<Span> {
        (usize::from(self.len) == WINDOW).then(|| Span(u64::from(self.items.iter().fold(u32::MAX, |a, &b| a.min(b)))))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Measures {
    /// The logic's ticks: from the test that let one go (the input read
    /// right after) to the test after it.
    ticks: Longest,
    /// The wait's turns: from one test to the next.
    turns: Longest,
    /// The render's own frames: from one end of a frame to the next, less
    /// the wait for the tick's commands.
    frames: Shortest,
}

impl Measures {
    const NONE: Measures = Measures { ticks: Longest::NONE, turns: Longest::NONE, frames: Shortest::NONE };

    /// The moment from which a test lets the held tick go, for the render
    /// that ended the frame before at `ended`: None with no history, or no
    /// hold left.
    fn release(&self, ended: Moment, scale: Scale) -> Option<Moment> {
        let frame = self.frames.value()?;
        let tick = self.ticks.value()?;
        let turn = self.turns.value()?;
        let hold = frame.0.checked_sub(tick.0)?.checked_sub(scale.tolerance.0)?.checked_sub(turn.0)?;
        (hold > 0).then(|| ended.after(Span(hold)))
    }

    /// After a late tick: nothing held until measured again, the longest
    /// tick and turn kept.
    fn back_off(self) -> Measures {
        Measures { ticks: self.ticks.again(), turns: self.turns.again(), frames: Shortest::NONE }
    }
}

/// A tick the pacing saw from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Done {
    frame: Frame,
    started: Moment,
    ended: Moment,
}

/// Where the logic thread is in its loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// A tick the pacing did not see begin (the first; the replay journal's
    /// tick, 0x1A3E3, which skips the tests).
    Unseen,
    /// Ticking `frame` from `started` (the input read right after).
    Ticking { frame: Frame, started: Moment, start: Start },
    /// Its tick done, the stock wait (the render has not ended the frame
    /// before).
    Waiting { tested: Moment },
    /// The render ended the frame before; the tick held until the first test
    /// at `release` or later.
    Holding { tested: Moment, release: Moment },
}

/// The logic thread's pacing. No history and backing off are its measures'
/// state: until each has WINDOW samples again (after the start, a stall or a
/// late tick), nothing is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pacer {
    scale: Scale,
    phase: Phase,
    measures: Measures,
    /// The ticks done last, by their frame (4 slots: the render is at most
    /// two frames behind a tick's end).
    done: [Option<Done>; 4],
    /// The render's last end of a frame taken in.
    shown: Option<Shown>,
}

impl Pacer {
    pub fn new(scale: Scale) -> Pacer {
        Pacer { scale, phase: Phase::Unseen, measures: Measures::NONE, done: [None; 4], shown: None }
    }

    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// The transition: the pacing after `event`, and what the test does.
    pub fn step(mut self, event: Event) -> (Pacer, Step) {
        let (test, tick) = match event {
            Event::TickEnded(test) => (test, self.tick_ended(&test)),
            Event::Tested(test) => {
                self.turned(test.now);
                (test, None)
            }
        };
        let frame = self.take(test.shown);
        let verdict = self.decide(&test);
        (self, Step { verdict, tick, frame })
    }

    fn tick_ended(&mut self, test: &Test) -> Option<TickDone> {
        let phase = core::mem::replace(&mut self.phase, Phase::Waiting { tested: test.now });
        let Phase::Ticking { frame, started, start } = phase else { return None };
        if frame != test.ticked {
            // the game moved its frame id meanwhile (0x1A4EB)
            return None;
        }
        let lateness = match start {
            Start::Held if test.rendered.reached(frame.before()) => Lateness::Late,
            Start::Held | Start::AtOnce => Lateness::InTime,
        };
        let length = test.now.since(started);
        self.done[(frame.0 & 3) as usize] = Some(Done { frame, started, ended: test.now });
        if length >= self.scale.stall {
            self.measures = Measures::NONE;
        } else {
            if lateness == Lateness::Late {
                self.measures = self.measures.back_off();
            }
            self.measures.ticks.push(length);
        }
        Some(TickDone { start, lateness })
    }

    fn turned(&mut self, now: Moment) {
        let (Phase::Waiting { tested } | Phase::Holding { tested, .. }) = self.phase else { return };
        let length = now.since(tested);
        if length >= self.scale.stall {
            self.measures = Measures::NONE;
        } else {
            self.measures.turns.push(length);
        }
    }

    /// The render's newest end of a frame: when it is the next after the one
    /// taken last, its own time (the period less the wait for the tick).
    fn take(&mut self, shown: Option<Shown>) -> Option<FrameDone> {
        let shown = shown?;
        let last = self.shown.replace(shown)?;
        if shown.frame != last.frame.next() {
            return None;
        }
        let period = shown.at.since(last.at);
        let done = self.done[(shown.frame.0 & 3) as usize].filter(|d| d.frame == shown.frame);
        let waited = done.map_or(Span(0), |d| d.ended.since(last.at));
        let own = Span(period.0.saturating_sub(waited.0));
        if own >= self.scale.stall {
            self.measures = Measures::NONE;
        } else {
            self.measures.frames.push(own);
        }
        Some(FrameDone { period, waited, age: done.map(|d| shown.at.since(d.started)) })
    }

    fn decide(&mut self, test: &Test) -> Verdict {
        if test.allows == Allows::Wait {
            self.phase = Phase::Waiting { tested: test.now };
            return Verdict::Stock;
        }
        let holding = match self.phase {
            Phase::Holding { release, .. } => Some(release),
            Phase::Unseen | Phase::Ticking { .. } | Phase::Waiting { .. } => None,
        };
        let release = match (test.path, holding) {
            (Path::Stock, _) => None,
            (Path::JustInTime, Some(release)) => Some(release),
            (Path::JustInTime, None) => self.release(test.ticked),
        };
        // the render ended the logic's last frame: it waits for the next now
        let render_waits = test.rendered.reached(test.ticked);
        match release {
            Some(release) if !render_waits && test.now < release => {
                self.phase = Phase::Holding { tested: test.now, release };
                Verdict::Hold
            }
            Some(_) | None => {
                let start = if holding.is_some() { Start::Held } else { Start::AtOnce };
                self.phase = Phase::Ticking { frame: test.ticked.next(), started: test.now, start };
                Verdict::Stock
            }
        }
    }

    /// When the tick after `ticked` is let go: from the render's end of the
    /// frame before `ticked` (it draws `ticked` now).
    fn release(&self, ticked: Frame) -> Option<Moment> {
        let shown = self.shown.filter(|s| s.frame == ticked.before())?;
        self.measures.release(shown.at, self.scale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 1 tick = 1 us: a millisecond is 1000.
    const MS: u64 = 1000;

    fn scale() -> Scale {
        Scale::of(1_000_000)
    }

    /// The game's loop with the lead of one frame, as engine_world::logic
    /// runs it (the tests after the tick and after each turn), with the
    /// render's frames of `render` and the ticks of `tick` (in us) and turns
    /// of `turn`. Returns, per frame, the tick's start, its end, the render's
    /// end and the verdicts.
    struct Game {
        pacer: Pacer,
        path: Path,
        now: u64,
        ticked: u32,
        /// The render's ends, by frame (frame 0 at 0).
        ends: Vec<u64>,
        starts: Vec<u64>,
        tick_ends: Vec<u64>,
        held: Vec<bool>,
        late: Vec<bool>,
    }

    impl Game {
        fn new(path: Path) -> Game {
            Game { pacer: Pacer::new(scale()), path, now: 0, ticked: 0, ends: vec![0], starts: vec![0],
                   tick_ends: vec![0], held: vec![false], late: vec![false] }
        }

        fn rendered_at(&self, t: u64) -> u32 {
            (self.ends.iter().filter(|&&e| e <= t).count() - 1) as u32
        }

        fn shown_at(&self, t: u64) -> Option<Shown> {
            let n = self.rendered_at(t);
            (n > 0).then(|| Shown { frame: Frame(n), at: Moment(self.ends[n as usize]) })
        }

        fn test(&self) -> Test {
            let rendered = self.rendered_at(self.now);
            Test {
                now: Moment(self.now),
                ticked: Frame(self.ticked),
                rendered: Frame(rendered),
                allows: if self.ticked <= rendered + 1 { Allows::Tick } else { Allows::Wait },
                path: self.path,
                shown: self.shown_at(self.now),
            }
        }

        /// One frame: the tests until the tick goes, the tick, the render's
        /// frame of it.
        fn frame(&mut self, tick: u64, render: u64, turn: u64) {
            let mut event = Event::TickEnded(self.test());
            let mut held = false;
            loop {
                let (pacer, step) = self.pacer.step(event);
                self.pacer = pacer;
                if let Some(done) = step.tick {
                    *self.late.last_mut().unwrap() = done.lateness == Lateness::Late;
                }
                let goes = self.test().allows == Allows::Tick && step.verdict == Verdict::Stock;
                if goes {
                    break;
                }
                held |= step.verdict == Verdict::Hold;
                self.now += turn;
                event = Event::Tested(self.test());
            }
            let start = self.now;
            self.now += tick;
            self.ticked += 1;
            // the render draws this frame once it ended the one before and the tick is in
            let begin = self.ends[self.ends.len() - 1].max(self.now);
            self.ends.push(begin + render);
            self.starts.push(start);
            self.tick_ends.push(self.now);
            self.held.push(held);
            self.late.push(false);
        }
    }

    #[test]
    fn never_holds_without_history() {
        let mut game = Game::new(Path::JustInTime);
        for _ in 0..WINDOW {
            game.frame(MS, 10 * MS, MS);
        }
        assert!(game.held.iter().all(|&h| !h), "{:?}", game.held);
        // then, with a frame of 10 ms and a tick of 1, it holds
        for _ in 0..8 {
            game.frame(MS, 10 * MS, MS);
        }
        assert!(game.held[game.held.len() - 4..].iter().all(|&h| h), "{:?}", game.held);
    }

    #[test]
    fn a_held_tick_is_in_before_the_render_wants_it_and_starts_later() {
        let (mut stock, mut jit) = (Game::new(Path::Stock), Game::new(Path::JustInTime));
        for _ in 0..60 {
            stock.frame(2 * MS, 10 * MS, MS);
            jit.frame(2 * MS, 10 * MS, MS);
        }
        let ages = |g: &Game| (40..60).map(|f| g.ends[f] - g.starts[f]).sum::<u64>() / 20;
        // the frame rate is the render's in both
        assert_eq!(jit.ends[59] - jit.ends[40], stock.ends[59] - stock.ends[40]);
        assert!(jit.late.iter().all(|&l| !l));
        // the input on screen fresher by the render's frame less the tick, 1 ms and a turn
        assert_eq!(ages(&stock) - ages(&jit), 10 * MS - 2 * MS - MS - MS);
        for f in 40..60 {
            assert!(jit.tick_ends[f] <= jit.ends[f - 1], "frame {f}: in before the render wants it");
        }
    }

    #[test]
    fn the_hold_is_bounded_by_one_render_frame() {
        let mut game = Game::new(Path::JustInTime);
        for _ in 0..40 {
            game.frame(10, 10 * MS, 100);
        }
        for f in 20..40 {
            // the tick starts after the render ended the frame two before, by less than a frame
            let hold = game.starts[f] - game.ends[f - 2];
            assert!(game.held[f] && hold < 10 * MS, "frame {f}: {hold}");
        }
        let measures = game.pacer.measures;
        let release = measures.release(Moment(0), scale()).unwrap();
        assert!(release.0 < measures.frames.value().unwrap().0);
    }

    #[test]
    fn a_late_tick_backs_off_at_once() {
        let mut game = Game::new(Path::JustInTime);
        for _ in 0..30 {
            game.frame(MS, 10 * MS, MS);
        }
        assert!(game.held[30]);
        // tick 31, of 9 ms, held: it ends after the render wanted it
        game.frame(9 * MS, 10 * MS, MS);
        game.frame(MS, 10 * MS, MS);
        assert!(game.held[31] && game.late[31]);
        // backed off at once: the next WINDOW ticks start at once
        for _ in 0..WINDOW - 1 {
            game.frame(MS, 10 * MS, MS);
        }
        assert!(game.held[32..32 + WINDOW].iter().all(|&h| !h), "{:?}", &game.held[31..]);
        // and then held as far as the 9 ms tick, fading, leaves room
        for _ in 0..100 {
            game.frame(MS, 10 * MS, MS);
        }
        let first = (32..game.held.len()).find(|&f| game.held[f]).unwrap();
        // the 9 ms tick down to 8 ms (a frame of 10 less 1 ms and a turn): 31 ticks on
        assert!(first == 63 && game.held[game.held.len() - 1], "held again from frame {first}");
        assert!(game.late[32..].iter().all(|&l| !l));
    }

    #[test]
    fn a_spike_that_comes_back_is_late_once() {
        // every 30th tick 6 ms (past the 16 a window would keep): late the first time only
        let mut game = Game::new(Path::JustInTime);
        for f in 1..=400u32 {
            game.frame(if f % 30 == 0 { 6 * MS } else { MS }, 10 * MS, MS);
        }
        assert_eq!(game.late.iter().filter(|&&l| l).count(), 1);
        let periods = game.ends.windows(2).skip(40).map(|w| w[1] - w[0]);
        assert!(periods.clone().filter(|&p| p > 10 * MS).count() <= 1, "{:?}", periods.collect::<Vec<_>>());
    }

    #[test]
    fn the_stock_path_never_holds() {
        // the setting on (its lead none), or SKHID_LOGIC_JUST_IN_TIME not on (the default): Path::Stock
        let mut game = Game::new(Path::Stock);
        for _ in 0..60 {
            game.frame(MS, 10 * MS, MS);
        }
        assert!(game.held.iter().all(|&h| !h));
        // the stock: the tick at the first test after the render's end of the frame two before
        for f in 2..60 {
            assert!(game.starts[f] >= game.ends[f - 2] && game.starts[f] < game.ends[f - 2].max(game.tick_ends[f - 1]) + MS);
        }
    }

    #[test]
    fn a_logic_slower_than_the_render_is_never_held() {
        let mut game = Game::new(Path::JustInTime);
        for _ in 0..60 {
            game.frame(8 * MS, 6 * MS, MS);
        }
        assert!(game.held.iter().all(|&h| !h));
    }

    #[test]
    fn a_stall_starts_the_measures_again() {
        let mut game = Game::new(Path::JustInTime);
        for _ in 0..30 {
            game.frame(MS, 10 * MS, MS);
        }
        // a render frame of 150 ms (a load, a window put away): no hold until measured again
        game.frame(MS, 150 * MS, MS);
        for _ in 0..WINDOW + 1 {
            game.frame(MS, 10 * MS, MS);
        }
        assert!(game.held[31] && !game.late[31]);
        assert!(game.held[33..33 + WINDOW].iter().all(|&h| !h), "{:?}", &game.held[30..]);
        // a tick of 150 ms not held (measured on the stock path), the same
        let mut game = Game::new(Path::Stock);
        for _ in 0..30 {
            game.frame(MS, 10 * MS, MS);
        }
        game.frame(150 * MS, 10 * MS, MS);
        game.path = Path::JustInTime;
        for _ in 0..WINDOW {
            game.frame(MS, 10 * MS, MS);
        }
        assert!(game.held[31..].iter().all(|&h| !h), "{:?}", &game.held[30..]);
    }

    #[test]
    fn the_render_waiting_ends_a_hold() {
        let mut pacer = Pacer::new(scale());
        pacer.measures.frames = Shortest { items: [10 * MS as u32; WINDOW], len: WINDOW as u8, next: 0 };
        pacer.measures.ticks = Longest { seen: WINDOW as u8, longest: Span(MS) };
        pacer.measures.turns = Longest { seen: WINDOW as u8, longest: Span(MS) };
        pacer.shown = Some(Shown { frame: Frame(9), at: Moment(100 * MS) });
        let test = |now, rendered: u32, shown| Test {
            now: Moment(now), ticked: Frame(10), rendered: Frame(rendered), allows: Allows::Tick,
            path: Path::JustInTime, shown: Some(Shown { frame: Frame(rendered), at: Moment(shown) }),
        };
        let (pacer, step) = pacer.step(Event::TickEnded(test(100 * MS + 10, 9, 100 * MS)));
        assert_eq!(step.verdict, Verdict::Hold);
        // the render ended frame 10 sooner than ever: the tick goes
        let (pacer, step) = pacer.step(Event::Tested(test(101 * MS, 10, 101 * MS)));
        assert_eq!(step.verdict, Verdict::Stock);
        assert_eq!(pacer.phase, Phase::Ticking { frame: Frame(11), started: Moment(101 * MS), start: Start::Held });
        // a frame the render ended; what the stats see of it
        let done = step.frame.unwrap();
        assert_eq!(done.period, Span(MS));
    }

    #[test]
    fn frames_are_taken_one_after_another() {
        let mut pacer = Pacer::new(scale());
        let shown = |frame, at| Some(Shown { frame: Frame(frame), at: Moment(at) });
        assert_eq!(pacer.take(shown(5, 0)), None);
        pacer.done[2] = Some(Done { frame: Frame(6), started: Moment(1000), ended: Moment(3000) });
        assert_eq!(pacer.take(shown(6, 10_000)),
                   Some(FrameDone { period: Span(10_000), waited: Span(3000), age: Some(Span(9000)) }));
        assert_eq!(pacer.measures.frames.items[0], 7000);
        // the same frame again, then one missed
        assert_eq!(pacer.take(shown(6, 10_000)), None);
        assert_eq!(pacer.take(shown(8, 30_000)), None);
        assert_eq!(pacer.measures.frames.len, 1);
    }

    #[test]
    fn frame_numbers_wrap() {
        assert!(Frame(0).reached(Frame(u32::MAX)));
        assert!(!Frame(u32::MAX).reached(Frame(0)));
        assert_eq!(Frame(0).before(), Frame(u32::MAX));
        assert_eq!(Frame(u32::MAX).next(), Frame(0));
    }
}
