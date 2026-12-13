//! Client-report kind 7: a match's input timeline (client patch 316,
//! `docs/notes/match-input-timeline.md`), for diagnostics. Each key and
//! mouse button a player pressed and let go in a match, with its match time,
//! and a second at a time the mouse's movement and the view's turn the game
//! applied. The game sends it a piece at a time, numbered from 0, each piece
//! one carrier of whole seconds; the last piece says how the recording
//! ended. The server only logs it, one line a connection.
//!
//! ```text
//! u8 piece (0..=254)  u8 last (0 more follow, 1 finished, 2 closed, 3 full)  u8 seconds
//! second: u16 match second  i32 mouse x  i32 mouse y  f32 yaw  f32 pitch  u8 events  event*
//! event: 24 bits: the millisecond in its second (bits 0..9, under 1000), pressed (bit 10),
//!        the input (bits 11..19: 0..=255 a key's DirectInput code, 256..=263 a mouse button),
//!        bits 20..23 zero
//! ```
//!
//! Little-endian. Seconds rise within a piece; a second with nothing in it
//! is not written; the events of a second are in their order, their
//! milliseconds never falling. The turn's yaw is in radians and its pitch in
//! the game's look-pitch units (`player_input_handler` +338h's halves),
//! both finite. Piece 254 is the last one. Anything else refuses the piece.

/// A piece's body at most: one carrier's.
pub const MAX_BODY: usize = 465;
const HEAD: usize = 3;
const SECOND_HEAD: usize = 19;
const EVENT_SIZE: usize = 3;
/// The seconds a piece holds at most.
pub const MAX_SECONDS: usize = (MAX_BODY - HEAD) / SECOND_HEAD;
/// The events a piece holds at most, and so a second.
pub const MAX_EVENTS: usize = (MAX_BODY - HEAD - SECOND_HEAD) / EVENT_SIZE;
/// The last piece's number: a timeline is at most 255 pieces.
pub const LAST_PIECE: u8 = 254;
/// The first mouse button's input code; keys are below it.
const FIRST_BUTTON: u16 = 256;
const MS_PER_SECOND: u32 = 1000;

/// The match's clock: the world core's time, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatchTime(u32);

impl MatchTime {
    pub const fn from_ms(ms: u32) -> MatchTime {
        MatchTime(ms)
    }

    /// Its second; none past 65535 s.
    fn second(self) -> Option<MatchSecond> {
        u16::try_from(self.0.checked_div(MS_PER_SECOND)?).ok().map(MatchSecond)
    }

    fn offset(self) -> Offset {
        Offset(self.0.checked_rem(MS_PER_SECOND).and_then(|ms| u16::try_from(ms).ok()).unwrap_or(0))
    }
}

/// A second of the match's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatchSecond(u16);

impl MatchSecond {
    pub fn get(self) -> u16 {
        self.0
    }
}

/// The milliseconds into its second: under 1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Offset(u16);

impl Offset {
    pub fn new(ms: u16) -> Option<Offset> {
        (u32::from(ms) < MS_PER_SECOND).then_some(Offset(ms))
    }

    pub fn ms(self) -> u16 {
        self.0
    }
}

/// A mouse button by its number: 0 the left, 1 the right, 2 the middle, 3
/// and 4 the side buttons, up to 7 (DirectInput's rgbButtons).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Button(u8);

impl Button {
    pub const COUNT: u8 = 8;

    pub fn new(number: u8) -> Option<Button> {
        (number < Button::COUNT).then_some(Button(number))
    }

    pub fn number(self) -> u8 {
        self.0
    }
}

/// What was pressed or let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key, by its DirectInput code (`DIK_*`), bound to anything or not.
    Key(u8),
    Button(Button),
}

impl Input {
    fn code(self) -> u16 {
        match self {
            Input::Key(key) => u16::from(key),
            Input::Button(button) => FIRST_BUTTON | u16::from(button.0),
        }
    }

    fn of(code: u16) -> Option<Input> {
        match u8::try_from(code) {
            Ok(key) => Some(Input::Key(key)),
            Err(_) => Button::new(u8::try_from(code.checked_sub(FIRST_BUTTON)?).ok()?).map(Input::Button),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Press,
    Release,
}

/// One press or release in its second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: Offset,
    pub input: Input,
    pub edge: Edge,
}

impl Event {
    const NONE: Event = Event { at: Offset(0), input: Input::Key(0), edge: Edge::Release };
    const PRESSED: u32 = 1 << 10;
    const CODE_SHIFT: u32 = 11;
    const MS_MASK: u32 = 0x3FF;
    const CODE_MASK: u32 = 0x1FF;

    fn bytes(self) -> [u8; EVENT_SIZE] {
        let pressed = match self.edge {
            Edge::Press => Event::PRESSED,
            Edge::Release => 0,
        };
        let word = u32::from(self.at.0) | pressed | u32::from(self.input.code()) << Event::CODE_SHIFT;
        let [a, b, c, _] = word.to_le_bytes();
        [a, b, c]
    }

    fn of(bytes: [u8; EVENT_SIZE]) -> Option<Event> {
        let [a, b, c] = bytes;
        let word = u32::from_le_bytes([a, b, c, 0]);
        if word >> 20 != 0 {
            return None;
        }
        let at = Offset::new(u16::try_from(word & Event::MS_MASK).ok()?)?;
        let edge = if word & Event::PRESSED != 0 { Edge::Press } else { Edge::Release };
        let input = Input::of(u16::try_from(word >> Event::CODE_SHIFT & Event::CODE_MASK).ok()?)?;
        Some(Event { at, input, edge })
    }
}

/// A finite f32 (its bits: a second's sums compare exactly).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Angle(u32);

impl Angle {
    pub const ZERO: Angle = Angle(0);

    pub fn of(value: f32) -> Option<Angle> {
        value.is_finite().then_some(Angle(value.to_bits()))
    }

    pub fn get(self) -> f32 {
        f32::from_bits(self.0)
    }
}

/// A second of the timeline: the mouse's movement the game's polls read in
/// it (its counts, right and towards the player positive), the view's turn
/// the game's inputs carried in it, and how many of the piece's events are
/// its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Second {
    pub at: MatchSecond,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub yaw: Angle,
    pub pitch: Angle,
    events: u8,
}

impl Second {
    const NONE: Second =
        Second { at: MatchSecond(0), mouse_x: 0, mouse_y: 0, yaw: Angle::ZERO, pitch: Angle::ZERO, events: 0 };

    /// Nothing in it: never written.
    fn is_empty(&self) -> bool {
        self.events == 0 && self.mouse_x == 0 && self.mouse_y == 0 && self.yaw.get() == 0.0 && self.pitch.get() == 0.0
    }

    fn size(&self) -> usize {
        SECOND_HEAD.saturating_add(usize::from(self.events).saturating_mul(EVENT_SIZE))
    }
}

/// How a timeline ended: told by its last piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Last {
    /// The match was over (its results).
    Finished,
    /// The match closed on the game before it was over: the player left,
    /// or the connection was lost.
    Closed,
    /// Its 255 pieces were made: nothing after them was recorded.
    Full,
}

impl Last {
    pub fn word(self) -> &'static str {
        match self {
            Last::Finished => "finished",
            Last::Closed => "closed",
            Last::Full => "full",
        }
    }

    fn byte(last: Option<Last>) -> u8 {
        match last {
            None => 0,
            Some(Last::Finished) => 1,
            Some(Last::Closed) => 2,
            Some(Last::Full) => 3,
        }
    }

    fn of(byte: u8) -> Option<Option<Last>> {
        match byte {
            0 => Some(None),
            1 => Some(Some(Last::Finished)),
            2 => Some(Some(Last::Closed)),
            3 => Some(Some(Last::Full)),
            _ => None,
        }
    }
}

/// One piece of a timeline: whole seconds, with their events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    index: u8,
    last: Option<Last>,
    seconds: [Second; MAX_SECONDS],
    count: u8,
    events: [Event; MAX_EVENTS],
    event_count: u8,
}

impl Piece {
    fn empty(index: u8) -> Piece {
        Piece {
            index,
            last: None,
            seconds: [Second::NONE; MAX_SECONDS],
            count: 0,
            events: [Event::NONE; MAX_EVENTS],
            event_count: 0,
        }
    }

    /// Its number in the timeline, from 0.
    pub fn index(&self) -> u8 {
        self.index
    }

    /// How the timeline ended, for its last piece.
    pub fn last(&self) -> Option<Last> {
        self.last
    }

    /// Its seconds, each with its events.
    pub fn seconds(&self) -> impl Iterator<Item = (Second, &[Event])> + '_ {
        let events = self.events.get(..usize::from(self.event_count)).unwrap_or_default();
        self.seconds.iter().take(usize::from(self.count)).scan(events, |rest, second| {
            let (own, after) = rest.split_at_checked(usize::from(second.events))?;
            *rest = after;
            Some((*second, own))
        })
    }

    fn size(&self) -> usize {
        self.seconds().fold(HEAD, |size, (second, _)| size.saturating_add(second.size()))
    }

    /// `second` with `events` put after its others: false when it does not
    /// fit (the piece is as it was).
    fn push(&mut self, second: Second, events: &[Event]) -> bool {
        let count = usize::from(self.count);
        let first = usize::from(self.event_count);
        let fits = self.size().saturating_add(second.size()) <= MAX_BODY
            && usize::from(second.events) == events.len();
        let (Some(slot), Some(room)) = (self.seconds.get_mut(count), self.events.get_mut(first..first.saturating_add(events.len())))
        else {
            return false;
        };
        if !fits {
            return false;
        }
        *slot = second;
        room.copy_from_slice(events);
        self.count = self.count.saturating_add(1);
        self.event_count = self.event_count.saturating_add(second.events);
        true
    }

    pub(crate) fn write(&self, body: &mut [u8]) -> Option<usize> {
        let mut out = Out { bytes: body, at: 0 };
        out.put(&[self.index, Last::byte(self.last), self.count])?;
        for (second, events) in self.seconds() {
            out.put(&second.at.0.to_le_bytes())?;
            out.put(&second.mouse_x.to_le_bytes())?;
            out.put(&second.mouse_y.to_le_bytes())?;
            out.put(&second.yaw.0.to_le_bytes())?;
            out.put(&second.pitch.0.to_le_bytes())?;
            out.put(&[second.events])?;
            for event in events {
                out.put(&event.bytes())?;
            }
        }
        Some(out.at)
    }

    /// Exactly a piece's body, every rule of the format kept.
    pub(crate) fn parse(body: &[u8]) -> Option<Piece> {
        if body.len() > MAX_BODY {
            return None;
        }
        let mut bytes = Bytes(body);
        let [index, last, count] = bytes.take()?;
        let last = Last::of(last)?;
        if index > LAST_PIECE
            || (index == LAST_PIECE && last.is_none())
            || usize::from(count) > MAX_SECONDS
            || (count == 0 && last.is_none())
        {
            return None;
        }
        let mut piece = Piece::empty(index);
        piece.last = last;
        let mut previous: Option<MatchSecond> = None;
        for _ in 0..count {
            let at = MatchSecond(u16::from_le_bytes(bytes.take()?));
            let mouse_x = i32::from_le_bytes(bytes.take()?);
            let mouse_y = i32::from_le_bytes(bytes.take()?);
            let yaw = Angle::of(f32::from_le_bytes(bytes.take()?))?;
            let pitch = Angle::of(f32::from_le_bytes(bytes.take()?))?;
            let [n] = bytes.take()?;
            if previous.is_some_and(|previous| previous >= at) || usize::from(n) > MAX_EVENTS {
                return None;
            }
            let mut events = [Event::NONE; MAX_EVENTS];
            let mut latest = Offset(0);
            for slot in events.iter_mut().take(usize::from(n)) {
                let event = Event::of(bytes.take()?)?;
                if event.at < latest {
                    return None;
                }
                latest = event.at;
                *slot = event;
            }
            let second = Second { at, mouse_x, mouse_y, yaw, pitch, events: n };
            if second.is_empty() || !piece.push(second, events.get(..usize::from(n))?) {
                return None;
            }
            previous = Some(at);
        }
        bytes.0.is_empty().then_some(piece)
    }
}

/// A piece's length from its start alone (what follows it in a datagram
/// not read): its seconds' heads and their events. None past the most.
pub(crate) fn body_len(body: &[u8]) -> Option<usize> {
    let count = *body.get(2)?;
    let mut at = HEAD;
    for _ in 0..count {
        let events = *body.get(at.checked_add(SECOND_HEAD - 1)?)?;
        at = at.checked_add(SECOND_HEAD)?.checked_add(usize::from(events).checked_mul(EVENT_SIZE)?)?;
        if at > MAX_BODY {
            return None;
        }
    }
    Some(at)
}

struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_at_checked(N)?;
        self.0 = rest;
        taken.try_into().ok()
    }
}

struct Out<'a> {
    bytes: &'a mut [u8],
    at: usize,
}

impl Out<'_> {
    fn put(&mut self, data: &[u8]) -> Option<()> {
        let end = self.at.checked_add(data.len())?;
        self.bytes.get_mut(self.at..end)?.copy_from_slice(data);
        self.at = end;
        Some(())
    }
}

/// What the game saw at a moment of the match.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sample {
    /// A key or a mouse button pressed or let go.
    Event(Input, Edge),
    /// A poll's mouse movement, in its counts.
    Mouse { x: i32, y: i32 },
    /// A frame's input turn: the yaw in radians, the pitch in look-pitch units.
    Turn { yaw: f32, pitch: f32 },
}

/// The second being summed.
#[derive(Clone, Copy)]
struct Open {
    at: MatchSecond,
    mouse_x: i32,
    mouse_y: i32,
    yaw: f32,
    pitch: f32,
    events: [Event; MAX_EVENTS],
    count: u8,
}

impl Open {
    fn new(at: MatchSecond) -> Open {
        Open { at, mouse_x: 0, mouse_y: 0, yaw: 0.0, pitch: 0.0, events: [Event::NONE; MAX_EVENTS], count: 0 }
    }

    /// `sample`, at `offset` into the second. An event past the most a
    /// second holds is not kept; a turn that would make the sum infinite
    /// neither.
    fn add(&mut self, offset: Offset, sample: Sample) {
        match sample {
            Sample::Event(input, edge) => {
                if let Some(slot) = self.events.get_mut(usize::from(self.count)) {
                    *slot = Event { at: offset, input, edge };
                    self.count = self.count.saturating_add(1);
                }
            }
            Sample::Mouse { x, y } => {
                self.mouse_x = self.mouse_x.saturating_add(x);
                self.mouse_y = self.mouse_y.saturating_add(y);
            }
            Sample::Turn { yaw, pitch } => {
                let (yaw, pitch) = (self.yaw + yaw, self.pitch + pitch);
                if yaw.is_finite() && pitch.is_finite() {
                    (self.yaw, self.pitch) = (yaw, pitch);
                }
            }
        }
    }

    fn second(&self) -> Second {
        Second {
            at: self.at,
            mouse_x: self.mouse_x,
            mouse_y: self.mouse_y,
            yaw: Angle::of(self.yaw).unwrap_or(Angle::ZERO),
            pitch: Angle::of(self.pitch).unwrap_or(Angle::ZERO),
            events: self.count,
        }
    }

    fn events(&self) -> &[Event] {
        self.events.get(..usize::from(self.count)).unwrap_or_default()
    }
}

#[derive(Clone, Copy)]
enum Recording {
    /// Filling `piece`, `open` the second being summed; `latest` the
    /// latest moment taken (the clock never runs back in it).
    Filling { piece: Piece, open: Option<Open>, latest: MatchTime },
    /// The last piece went out.
    Done,
}

/// A match's timeline as the game makes it: samples in, pieces out, each
/// piece as soon as it is full, the last one at [`Recorder::end`].
#[derive(Clone, Copy)]
pub struct Recorder(Recording);

impl Recorder {
    pub fn new() -> Recorder {
        Recorder(Recording::Filling { piece: Piece::empty(0), open: None, latest: MatchTime(0) })
    }

    /// `sample` at `at`; a piece the second before it filled goes to `out`.
    /// A moment before the latest one counts as the latest (a resync's
    /// clock); one past 65535 s is not kept.
    pub fn add(&mut self, at: MatchTime, sample: Sample, out: &mut impl FnMut(Piece)) {
        let Recording::Filling { piece, open, latest } = &mut self.0 else { return };
        let at = at.max(*latest);
        *latest = at;
        let Some(second) = at.second() else { return };
        let mut current = match open.take() {
            Some(current) if current.at == second => current,
            Some(done) => {
                if !file(piece, &done, out) {
                    self.0 = Recording::Done;
                    return;
                }
                Open::new(second)
            }
            None => Open::new(second),
        };
        current.add(at.offset(), sample);
        *open = Some(current);
    }

    /// The timeline's end: the second being summed filed, the last piece
    /// (`how`) to `out`. Nothing more is recorded.
    pub fn end(&mut self, how: Last, out: &mut impl FnMut(Piece)) {
        let Recording::Filling { piece, open, .. } = &mut self.0 else { return };
        if open.take().is_none_or(|done| file(piece, &done, out)) {
            piece.last = Some(how);
            out(*piece);
        }
        self.0 = Recording::Done;
    }
}

/// `second` into `piece`; a full piece goes to `out` and the second into
/// the next one. False: the last piece went out full, the timeline is done.
fn file(piece: &mut Piece, second: &Open, out: &mut impl FnMut(Piece)) -> bool {
    let (entry, events) = (second.second(), second.events());
    if entry.is_empty() || piece.push(entry, events) {
        return true;
    }
    if piece.index >= LAST_PIECE {
        piece.last = Some(Last::Full);
        out(*piece);
        return false;
    }
    out(*piece);
    *piece = Piece::empty(piece.index.saturating_add(1));
    // An empty piece holds any second: its events are at most MAX_EVENTS.
    piece.push(entry, events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Body, Carrier, Report, carrier_len};
    use std::vec::Vec;

    fn record(samples: &[(u32, Sample)], how: Last) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut recorder = Recorder::new();
        for &(ms, sample) in samples {
            recorder.add(MatchTime::from_ms(ms), sample, &mut |piece| pieces.push(piece));
        }
        recorder.end(how, &mut |piece| pieces.push(piece));
        pieces
    }

    fn key(code: u8, edge: Edge) -> Sample {
        Sample::Event(Input::Key(code), edge)
    }

    fn round_trip(piece: &Piece) -> Piece {
        let report = Report::Timeline(*piece);
        let (bytes, len) = report.part(0x8123_4567, 0).unwrap();
        assert_eq!(carrier_len(&bytes), Some(len));
        assert!((0..len).all(|cut| Carrier::parse(&bytes[..cut]).is_none()));
        let mut longer = bytes[..len].to_vec();
        longer.push(0);
        assert!(Carrier::parse(&longer).is_none());
        let carrier = Carrier::parse(&bytes[..len]).unwrap();
        assert_eq!(carrier.key(), (7, piece.index(), 0));
        let Body::Timeline(back) = carrier.body else { panic!("{carrier:?}") };
        back
    }

    #[test]
    fn a_match_in_seconds_with_its_events() {
        let pieces = record(
            &[
                (61_020, key(0x11, Edge::Press)),
                (61_020, Sample::Mouse { x: 5, y: -2 }),
                (61_500, Sample::Turn { yaw: -0.25, pitch: 0.5 }),
                (61_480, key(0x11, Edge::Release)), // the clock ran back: the latest moment
                (61_999, Sample::Event(Input::Button(Button::new(0).unwrap()), Edge::Press)),
                (63_000, Sample::Mouse { x: 0, y: 0 }), // nothing: not written
                (64_001, Sample::Mouse { x: 1, y: 0 }),
            ],
            Last::Finished,
        );
        assert_eq!(pieces.len(), 1);
        let piece = round_trip(&pieces[0]);
        assert_eq!(piece, pieces[0]);
        assert_eq!((piece.index(), piece.last()), (0, Some(Last::Finished)));
        let seconds: Vec<_> = piece.seconds().collect();
        assert_eq!(seconds.len(), 2);
        let (first, events) = seconds[0];
        assert_eq!((first.at.get(), first.mouse_x, first.mouse_y), (61, 5, -2));
        assert_eq!((first.yaw.get(), first.pitch.get()), (-0.25, 0.5));
        let ms: Vec<_> = events.iter().map(|event| (event.at.ms(), event.input, event.edge)).collect();
        assert_eq!(
            ms,
            [
                (20, Input::Key(0x11), Edge::Press),
                (500, Input::Key(0x11), Edge::Release),
                (999, Input::Button(Button::new(0).unwrap()), Edge::Press)
            ]
        );
        assert_eq!((seconds[1].0.at.get(), seconds[1].0.mouse_x, seconds[1].1.len()), (64, 1, 0));
    }

    #[test]
    fn pieces_fill_in_order_and_the_last_says_how() {
        // A second of 40 events is 139 bytes: three a piece.
        let samples: Vec<_> = (0..10u32)
            .flat_map(|s| (0..40u32).map(move |e| (s * 1000 + e, key((e % 200) as u8, Edge::Press))))
            .collect();
        let pieces = record(&samples, Last::Closed);
        assert_eq!(pieces.iter().map(Piece::index).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert_eq!(pieces.iter().map(Piece::last).collect::<Vec<_>>(), [None, None, None, Some(Last::Closed)]);
        assert_eq!(pieces.iter().map(|p| p.seconds().count()).sum::<usize>(), 10);
        for piece in &pieces {
            assert!(piece.size() <= MAX_BODY);
            assert_eq!(&round_trip(piece), piece);
        }
        // nothing at all: one empty last piece
        let empty = record(&[], Last::Finished);
        assert_eq!(empty.len(), 1);
        assert_eq!(round_trip(&empty[0]).seconds().count(), 0);
    }

    #[test]
    fn a_full_timeline_ends_at_its_last_piece() {
        // 24 quiet seconds a piece: 255 pieces are 6120 seconds.
        let samples: Vec<_> = (0..7000u32).map(|s| (s * 1000, Sample::Mouse { x: 1, y: 1 })).collect();
        let pieces = record(&samples, Last::Finished);
        assert_eq!(pieces.len(), 255);
        assert_eq!(pieces[254].index(), LAST_PIECE);
        assert_eq!(pieces[254].last(), Some(Last::Full));
        assert!(pieces[..254].iter().all(|p| p.last().is_none()));
        assert_eq!(&round_trip(&pieces[254]), &pieces[254]);
    }

    #[test]
    fn a_second_keeps_at_most_its_events() {
        let samples: Vec<_> = (0..200u32).map(|e| (5_000 + e, key(1, Edge::Press))).collect();
        let pieces = record(&samples, Last::Finished);
        let (second, events) = pieces[0].seconds().next().unwrap();
        assert_eq!((second.at.get(), events.len()), (5, MAX_EVENTS));
        assert_eq!(&round_trip(&pieces[0]), &pieces[0]);
    }

    #[test]
    fn a_piece_that_breaks_a_rule_is_refused() {
        let pieces = record(
            &[(1_000, key(2, Edge::Press)), (2_000, Sample::Turn { yaw: 1.0, pitch: 0.0 })],
            Last::Finished,
        );
        let mut body = [0u8; MAX_BODY];
        let len = pieces[0].write(&mut body).unwrap();
        let good = body[..len].to_vec();
        assert!(Piece::parse(&good).is_some());
        let changed = |at: usize, values: &[u8]| {
            let mut bad = good.clone();
            bad[at..at + values.len()].copy_from_slice(values);
            Piece::parse(&bad).is_none()
        };
        let refused = |at: usize, value: u8| changed(at, &[value]);
        assert!(refused(0, 255), "a piece past the last");
        assert!(!refused(1, 0) && !refused(1, 2), "more to follow, or closed");
        assert!(refused(1, 4), "an ending of no kind");
        // first second: head at 3, its event at 22..25 (00 14 00: key 2 pressed at 0 ms);
        // the second second's head at 25
        assert!(refused(25, 1), "seconds not rising");
        assert!(changed(22, &[0xE8, 0x17]), "a millisecond of 1000");
        assert!(!changed(22, &[0xE7, 0x17]), "999 ms");
        assert!(refused(24, 0x10), "the top bits set");
        assert!(refused(24, 0x09), "an input code past the buttons");
        assert!(!refused(24, 0x08), "a mouse button (258)");
        // the turn of the second second made infinite
        let mut infinite = good.clone();
        infinite[35..39].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(Piece::parse(&infinite).is_none());
        // a second with nothing in it
        let mut empty = good.clone();
        empty[35..39].copy_from_slice(&0f32.to_le_bytes());
        assert!(Piece::parse(&empty).is_none());
        // piece 254 must be the last, and a more-follows piece holds a second
        let mut last = good.clone();
        last[0] = LAST_PIECE;
        assert!(Piece::parse(&last).is_some());
        last[1] = 0;
        assert!(Piece::parse(&last).is_none());
        assert!(Piece::parse(&[3, 0, 0]).is_none() && Piece::parse(&[3, 2, 0]).is_some());
        // events out of order in their second
        let two = record(&[(1_500, key(2, Edge::Press)), (1_600, key(2, Edge::Release))], Last::Closed);
        let len = two[0].write(&mut body).unwrap();
        let mut swapped = body[..len].to_vec();
        swapped.swap(22, 25);
        swapped.swap(23, 26);
        swapped.swap(24, 27);
        assert!(Piece::parse(&swapped).is_none());
        // a count of seconds past what the body holds, and past the most
        assert!(body_len(&[0, 0, 255]).is_none());
        assert_eq!(body_len(&good), Some(good.len()));
    }
}
