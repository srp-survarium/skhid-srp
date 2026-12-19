//! Patch 316: a match's input timeline, for diagnostics
//! (`docs/notes/match-input-timeline.md`): each key and mouse button the
//! player pressed and let go in a match, with its match time, keys bound to
//! nothing too (their DirectInput code), and a second at a time the mouse's
//! movement the game's polls read and the view's turn its inputs carried, so
//! the two can be laid side by side. Sent to the match server a piece at a
//! time (client report kind 7, `srp_validate::timeline`), each as soon as it
//! is full and the last one at the match's end or close; the server logs one
//! line a connection, by the match's id, beside the match's replay.
//!
//! Recorded only from the connection's first world to the match's end or
//! close, never in a replay, and nothing while a text input has the keyboard
//! (the chat being typed in): the keys are the game world's, which the chat,
//! the console and the menu take before it (priority 5, before its 7), and
//! every sample is dropped while the game counts a text input open. So no
//! text typed is ever in it.
#![forbid(unsafe_code)]

use crate::vostok::match_input::{MouseRead, match_time, text_input_open};
use crate::vostok::packet_recovery::Connection;
use crate::vostok::raw_mouse::{MatchCursor, MatchView};
use crate::vostok::{Context, Flow, GameWorldKey, InputHandler, KeyKind, Lock, NoExit, Thread};
use srp_validate::report::Report;
use srp_validate::timeline::{Button, Edge, Input, Last, MatchTime, Piece, Recorder, Sample};

/// A connection: its client and match seed (`Connection::key`).
type Key = (usize, u32);

/// When a sample came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moment {
    At(MatchTime),
    /// Not recorded: a text input has the keyboard, or the world has no
    /// match clock.
    Quiet,
}

/// Pieces made and not sent yet (the packet pool had no room), the oldest
/// first. One made while it is full is lost: the server sees its number
/// missing.
#[derive(Clone, Copy)]
struct Outbox([Option<Piece>; Outbox::ROOM]);

impl Outbox {
    const ROOM: usize = 8;
    const EMPTY: Outbox = Outbox([None; Outbox::ROOM]);

    fn push(&mut self, piece: Piece) {
        if let Some(slot) = self.0.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(piece);
        }
    }

    /// As many as the link takes now, in order.
    fn send(&mut self, link: &impl Link) {
        while let Some(Some(first)) = self.0.first().copied() {
            if !link.send(&first) {
                return;
            }
            self.0.rotate_left(1);
            if let Some(last) = self.0.last_mut() {
                *last = None;
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }
}

#[derive(Clone, Copy)]
enum State {
    Idle,
    /// From the connection's first world: `held` the mouse's buttons at
    /// the last poll (none before the first).
    Recording { key: Key, recorder: Recorder, held: Option<u8>, outbox: Outbox },
    /// The match is over, its last piece made: what is left to send.
    Sending { key: Key, outbox: Outbox },
    /// Done with this connection: another world of it (a resync) starts
    /// nothing.
    Ended(Key),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    Loaded(Key),
    Key { moment: Moment, key: u8, edge: Edge },
    /// A poll of the mouse; `looking` while the view follows it (no cursor
    /// of the match's own, the world the active scene).
    Mouse { moment: Moment, read: MouseRead, looking: bool },
    /// A frame's input turn: yaw in radians, pitch in look-pitch units.
    Turn { moment: Moment, yaw: f32, pitch: f32 },
    /// A frame, the game's connection now.
    Frame(Option<Key>),
    Finished,
    Closed(Key),
}

/// Where pieces go.
trait Link {
    fn send(&self, piece: &Piece) -> bool;
}

impl State {
    fn step(&mut self, event: Event, link: &impl Link) {
        match (&mut *self, event) {
            (State::Recording { key, .. } | State::Sending { key, .. } | State::Ended(key), Event::Loaded(same))
                if *key == same => {}
            (_, Event::Loaded(key)) => {
                *self = State::Recording { key, recorder: Recorder::new(), held: None, outbox: Outbox::EMPTY };
            }
            (State::Recording { recorder, outbox, .. }, Event::Key { moment: Moment::At(at), key, edge }) => {
                recorder.add(at, Sample::Event(Input::Key(key), edge), &mut |piece| outbox.push(piece));
            }
            (State::Recording { recorder, held, outbox, .. }, Event::Mouse { moment, read, looking }) => {
                let before = held.replace(read.buttons);
                let Moment::At(at) = moment else { return };
                let mut out = |piece| outbox.push(piece);
                if let Some(before) = before {
                    for button in (0..Button::COUNT).filter_map(Button::new) {
                        let bit = 1u8 << button.number();
                        if (before ^ read.buttons) & bit != 0 {
                            let edge = if read.buttons & bit != 0 { Edge::Press } else { Edge::Release };
                            recorder.add(at, Sample::Event(Input::Button(button), edge), &mut out);
                        }
                    }
                }
                if looking && (read.x, read.y) != (0, 0) {
                    recorder.add(at, Sample::Mouse { x: read.x, y: read.y }, &mut out);
                }
            }
            (State::Recording { recorder, outbox, .. }, Event::Turn { moment: Moment::At(at), yaw, pitch }) => {
                if yaw.is_finite() && pitch.is_finite() && (yaw != 0.0 || pitch != 0.0) {
                    recorder.add(at, Sample::Turn { yaw, pitch }, &mut |piece| outbox.push(piece));
                }
            }
            (State::Recording { key, recorder, outbox, .. }, Event::Finished) => {
                recorder.end(Last::Finished, &mut |piece| outbox.push(piece));
                *self = State::Sending { key: *key, outbox: *outbox };
            }
            (State::Recording { key, recorder, outbox, .. }, Event::Closed(closing)) if *key == closing => {
                recorder.end(Last::Closed, &mut |piece| outbox.push(piece));
                outbox.send(link);
                *self = State::Ended(closing);
            }
            (State::Sending { key, outbox }, Event::Closed(closing)) if *key == closing => {
                outbox.send(link);
                *self = State::Ended(closing);
            }
            (State::Recording { key, outbox, .. }, Event::Frame(Some(now))) if *key == now => outbox.send(link),
            (State::Sending { key, outbox }, Event::Frame(Some(now))) if *key == now => {
                outbox.send(link);
                if outbox.is_empty() {
                    *self = State::Ended(now);
                }
            }
            // The connection gone without a close: what was not sent is lost.
            (State::Recording { key, .. } | State::Sending { key, .. }, Event::Frame(_)) => *self = State::Ended(*key),
            _ => {}
        }
    }
}

/// The match's connection, when there is one.
struct Live<'a>(Option<Connection<'a>>);

impl Link for Live<'_> {
    fn send(&self, piece: &Piece) -> bool {
        self.0.as_ref().is_some_and(|connection| connection.tell(&Report::Timeline(*piece)))
    }
}

/// No connection at hand: pieces wait for the next frame.
struct Later;

impl Link for Later {
    fn send(&self, _: &Piece) -> bool {
        false
    }
}

static STATE: Lock<State> = Lock::new(State::Idle);

fn apply(thread: &Thread, event: Event, link: &impl Link) {
    STATE.with(thread, |state| state.step(event, link));
}

fn recording(thread: &Thread) -> bool {
    STATE.with(thread, |state| matches!(state, State::Recording { .. }))
}

/// Now, as the samples of a hook of the game's logic are timed.
fn moment(thread: &Thread) -> Moment {
    if text_input_open(thread) {
        return Moment::Quiet;
    }
    match_time(thread).map_or(Moment::Quiet, Moment::At)
}

pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(connection) = Connection::at_loaded(ctx) {
        apply(ctx.thread(), Event::Loaded(connection.key()), &Later);
    }
    Flow::Continue
}

pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if STATE.with(thread, |state| matches!(state, State::Recording { .. } | State::Sending { .. })) {
        let connection = Connection::at_game_tick(ctx);
        let key = connection.as_ref().map(Connection::key);
        apply(thread, Event::Frame(key), &Live(connection));
    }
    Flow::Continue
}

pub fn on_finish(ctx: &mut Context<'_>) -> Flow<NoExit> {
    apply(ctx.thread(), Event::Finished, &Later);
    Flow::Continue
}

pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(connection) = Connection::at_close(ctx) {
        let key = connection.key();
        apply(ctx.thread(), Event::Closed(key), &Live(Some(connection)));
    }
    Flow::Continue
}

pub fn on_mouse(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if recording(thread)
        && let Some(read) = MouseRead::at(ctx)
    {
        let view = MatchView::now(thread, crate::range_desk_menu::is_open(thread));
        let looking = view.active && view.cursor() == MatchCursor::Hidden;
        apply(thread, Event::Mouse { moment: moment(thread), read, looking }, &Later);
    }
    Flow::Continue
}

pub fn on_key(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if !recording(ctx.thread()) {
        return Flow::Continue;
    }
    let Some(key) = GameWorldKey::at_start(ctx) else { return Flow::Continue };
    let edge = match key.kind() {
        KeyKind::Down => Edge::Press,
        KeyKind::Up => Edge::Release,
        KeyKind::Held => return Flow::Continue,
    };
    let (code, thread) = (key.key().code(), key.thread());
    apply(thread, Event::Key { moment: moment(thread), key: code, edge }, &Later);
    Flow::Continue
}

pub fn on_turn(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if recording(thread)
        && let Some(handler) = InputHandler::at_builder_end(ctx)
    {
        let (yaw, pitch) = handler.turn().values();
        apply(thread, Event::Turn { moment: moment(thread), yaw, pitch }, &Later);
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::{Cell, RefCell};
    use std::vec::Vec;

    /// A link with room for `room` more pieces.
    #[derive(Default)]
    struct Probe {
        room: Cell<usize>,
        sent: RefCell<Vec<Piece>>,
    }

    impl Link for Probe {
        fn send(&self, piece: &Piece) -> bool {
            let room = self.room.get();
            if room > 0 {
                self.room.set(room - 1);
                self.sent.borrow_mut().push(*piece);
            }
            room > 0
        }
    }

    fn at(ms: u32) -> Moment {
        Moment::At(MatchTime::from_ms(ms))
    }

    fn mouse(moment: Moment, x: i32, buttons: u8, looking: bool) -> Event {
        Event::Mouse { moment, read: MouseRead { x, y: 0, buttons }, looking }
    }

    /// Every second's events of the pieces, as (second, ms, input, edge).
    fn events(pieces: &[Piece]) -> Vec<(u16, u16, Input, Edge)> {
        pieces
            .iter()
            .flat_map(|piece| piece.seconds().flat_map(|(s, e)| e.iter().map(move |e| (s.at.get(), e.at.ms(), e.input, e.edge))))
            .collect()
    }

    #[test]
    fn a_match_from_its_first_world_to_its_end() {
        let (probe, key) = (Probe::default(), (7, 9));
        let mut state = State::Idle;
        // nothing before the first world
        state.step(Event::Key { moment: at(1_000), key: 0x11, edge: Edge::Press }, &probe);
        state.step(Event::Loaded(key), &probe);
        state.step(mouse(at(2_000), 0, 0b01, true), &probe); // the first poll: buttons held then are no press
        state.step(Event::Key { moment: at(2_100), key: 0x11, edge: Edge::Press }, &probe);
        state.step(Event::Key { moment: Moment::Quiet, key: 0x23, edge: Edge::Press }, &probe); // typing
        state.step(mouse(at(2_200), 7, 0b10, true), &probe);
        state.step(mouse(Moment::Quiet, 9, 0b00, true), &probe); // typing: the release not told, but kept
        state.step(mouse(at(2_300), 4, 0b00, false), &probe); // a cursor shown: the move not counted
        state.step(Event::Turn { moment: at(2_400), yaw: -0.5, pitch: 0.0 }, &probe);
        state.step(Event::Loaded(key), &probe); // a resync
        state.step(Event::Finished, &probe);
        assert!(matches!(state, State::Sending { .. }));
        state.step(Event::Frame(Some(key)), &probe); // no room
        assert!(probe.sent.borrow().is_empty());
        probe.room.set(5);
        state.step(Event::Frame(Some(key)), &probe);
        assert!(matches!(state, State::Ended(k) if k == key));
        state.step(Event::Loaded(key), &probe);
        state.step(Event::Key { moment: at(9_000), key: 0x11, edge: Edge::Release }, &probe);
        assert!(matches!(state, State::Ended(_)));
        let sent = probe.sent.borrow();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].last(), Some(Last::Finished));
        let left = Input::Button(Button::new(0).unwrap());
        let right = Input::Button(Button::new(1).unwrap());
        assert_eq!(
            events(&sent),
            [(2, 100, Input::Key(0x11), Edge::Press), (2, 200, left, Edge::Release), (2, 200, right, Edge::Press)]
        );
        let (second, _) = sent[0].seconds().next().unwrap();
        assert_eq!((second.mouse_x, second.yaw.get()), (7, -0.5));
    }

    #[test]
    fn a_close_sends_what_it_can_and_a_lost_link_ends_it() {
        let (probe, key) = (Probe::default(), (7, 9));
        let mut state = State::Idle;
        state.step(Event::Loaded(key), &probe);
        state.step(Event::Key { moment: at(5_000), key: 0x1E, edge: Edge::Press }, &probe);
        state.step(Event::Closed((7, 10)), &probe); // another connection's close
        probe.room.set(1);
        state.step(Event::Closed(key), &probe);
        assert!(matches!(state, State::Ended(_)));
        assert_eq!(probe.sent.borrow()[0].last(), Some(Last::Closed));
        // a new connection; its link gone without a close
        state.step(Event::Loaded((8, 1)), &probe);
        state.step(Event::Frame(None), &probe);
        assert!(matches!(state, State::Ended((8, 1))));
    }

    #[test]
    fn full_pieces_go_out_frame_by_frame() {
        let (probe, key) = (Probe::default(), (1, 1));
        let mut state = State::Idle;
        state.step(Event::Loaded(key), &probe);
        for s in 0..100u32 {
            state.step(Event::Turn { moment: at(s * 1000), yaw: 0.01, pitch: 0.0 }, &probe);
        }
        let State::Recording { outbox, .. } = state else { panic!() };
        assert!(!outbox.is_empty());
        probe.room.set(100);
        state.step(Event::Frame(Some(key)), &probe);
        assert_eq!(probe.sent.borrow().iter().map(Piece::index).collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert!(probe.sent.borrow().iter().all(|piece| piece.last().is_none()));
    }
}
