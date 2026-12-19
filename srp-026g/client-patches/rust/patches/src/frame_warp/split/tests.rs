//! The click split's tests: game times and counters as plain values (the
//! layer check reads a file up to its first `#[cfg(test)]`, as the game's
//! build drops it).

#[cfg(test)]
use std::string::String;
use std::vec::Vec;

use super::*;
use crate::by_frame::Frame as Drawn;
use crate::frame_warp::look::{Climb, Invert};
use crate::frame_warp::shown::Shown;
use crate::mouse_pitch::Pitch;
use crate::mouse_stream::testing::{moved, stream};
use crate::mouse_stream::{Reader, Writer};
use crate::vostok::mouse::View;
use crate::vostok::raw_mouse::{Button, Packet};

const WALK: ActionMask = ActionMask::FORWARD;
const FIRING: ActionMask = ActionMask::FORWARD.union(ActionMask::FIRE);

/// A clock of a counter of 1 MHz from the stream's start: a stamp of
/// `ms` x 1000 ticks is the game's `ms`.
const CLOCK: GameClock = GameClock { base: 0, start: 0, end: 0, held: 0, rate: 1.0, extra: 0.0, frequency: 1_000_000 };

fn factors() -> Factors {
    Factors { sensitivity: 1.0, fov_factor: 1.0, invert: Invert::Off, pitch: Pitch::Same, view: View::Up }
}

fn counted(moved: Counts) -> Turn {
    turn(look::Counts { x: moved.x, y: moved.y }, &factors())
}

fn down(button: Button) -> Packet {
    Packet { pressed: Buttons::only(button), ..moved(0, 0) }
}

fn up(button: Button) -> Packet {
    Packet { released: Buttons::only(button), ..moved(0, 0) }
}

/// A frame of a match: a stream whose packets are stamped at their game ms,
/// the simulation's look and poll, the pictures shown.
struct Scene {
    writer: Writer,
    reader: Reader,
    shown: Shown,
    look: Look,
    before: u32,
    from: Mark,
    resync: u32,
    first_own: u32,
    sent: ActionMask,
    newest: Option<ActionMask>,
}

impl Scene {
    /// The frame before's poll handed the game up to after a move at
    /// `before` - 5: the simulation's look has it.
    fn new(before: u32) -> Scene {
        let (mut writer, reader) = stream(Stamp::at(0));
        writer.push(moved(40, -12), Stamp::at(u64::from(before - 5) * 1000));
        let from = reader.newest();
        let look = Look { yaw: 1.0, pitch: 0.125, climb: Climb::Rested(0.0) };
        Scene { writer, reader, shown: Shown::EMPTY, look, before, from, resync: 0, first_own: 0, sent: WALK, newest: Some(WALK) }
    }

    fn at(&mut self, ms: u32, packet: Packet) {
        self.writer.push(packet, Stamp::at(u64::from(ms) * 1000));
    }

    /// The frame before's picture (the simulation's look), turned to the
    /// stream as it is now; its Present returned after that.
    fn picture(&mut self) -> Mark {
        let mark = self.reader.newest();
        let turn = counted(mark.moved_since(self.from));
        self.shown.drawn(Drawn(10), Showing::Turned { mark, turn, look: apply(self.look, turn) });
        self.shown.presented(mark.seq());
        mark
    }

    /// This frame at `now`, its poll the stream as it is now, its keys `keys`.
    fn frame(&self, now: u32, keys: ActionMask) -> Frame {
        let to = self.reader.newest();
        Frame {
            now: GameTime(now),
            before: GameTime(self.before),
            origin: GameTime(50),
            resync: GameTime(self.resync),
            first_own: GameTime(self.first_own),
            turn: counted(to.moved_since(self.from)),
            keys,
            sent: self.sent,
            newest: self.newest,
            look: self.look,
            factors: factors(),
            clock: CLOCK,
            from: self.from,
            to,
        }
    }

    fn cut(&self, frame: &Frame, rule: Rule) -> Cut {
        cut(frame, self.reader.events(frame.from, frame.to), || Buttons::only(Button::Left), rule, |seq| {
            self.shown.on_screen_at(seq)
        })
    }
}

fn split_of(cut: Cut) -> Split {
    match cut {
        Cut::Split(split) => split,
        other => panic!("a split, not {other:?}"),
    }
}

fn piece(at: u32, turn: Turn, keys: ActionMask) -> Piece {
    Piece { at: GameTime(at), turn, keys }
}

/// How far a look can end from today's: half a half's spacing of the rest's
/// turn, and of the single the look is.
fn rounding(rest: Half, look: f32) -> f32 {
    rest.to_f32().abs() / 2048.0 + look.abs().max(1.0) * f32::EPSILON
}

/// The look after the pieces, as the simulation applies them.
fn after(look: Look, split: &Split) -> Look {
    let look = split.turn.map_or(look, |piece| apply(look, piece.turn));
    match split.press {
        Press::Before { press, rest } => apply(apply(look, press.turn), rest.unwrap_or(Turn::ZERO)),
        Press::AtFrame { rest } => apply(look, rest),
    }
}

#[test]
fn no_press_reads_nothing() {
    let scene = Scene::new(57_716);
    let frame = scene.frame(57_733, WALK);
    let unread = core::iter::from_fn(|| -> Option<Step> { panic!("the stream read for a frame with no press") });
    let cut = cut(&frame, unread, || panic!("the binding asked"), Rule::Picture, |_| panic!("the pictures asked"));
    assert_eq!(cut, Cut::AsMade(AsMade::NoPress));
    // FIRE held since the last input: no press either
    let frame = Frame { sent: FIRING, ..scene.frame(57_733, FIRING) };
    assert_eq!(scene.cut(&frame, Rule::Picture), Cut::AsMade(AsMade::NoPress));
}

/// The common case: the mouse still. The press alone, at its millisecond:
/// no input more than today's.
#[test]
fn a_press_with_the_mouse_still_makes_only_the_press() {
    let mut scene = Scene::new(57_716);
    scene.picture();
    scene.at(57_725, down(Button::Left));
    let frame = scene.frame(57_733, FIRING);
    assert_eq!(frame.turn, Turn::ZERO);
    let split = split_of(scene.cut(&frame, Rule::Picture));
    assert_eq!(split.turn, None);
    assert_eq!(split.press, Press::Before { press: piece(57_725, Turn::ZERO, FIRING), rest: None });
    assert_eq!((split.extra(), split.at, split.back, split.dropped), (0, At::Picture, None, None));
}

/// The picture turned to a reading after the simulation's: the turn piece
/// takes the simulation to the picture's look, bit for bit; the rest after
/// the press ends where the frame's input ends today.
#[test]
fn a_picture_newer_than_the_simulation_is_taken_exactly() {
    let mut scene = Scene::new(57_716);
    scene.at(57_718, moved(-30, 7));
    scene.at(57_720, moved(-25, 5));
    scene.picture();
    scene.at(57_726, down(Button::Left));
    scene.at(57_729, moved(-12, 3));
    let frame = scene.frame(57_733, FIRING);
    let split = split_of(scene.cut(&frame, Rule::Picture));
    let turn = counted(Counts { x: -55, y: 12 });
    assert_eq!(split.turn, Some(piece(57_725, turn, WALK)));
    let Press::Before { press, rest: Some(rest) } = split.press else { panic!("{:?}", split.press) };
    assert_eq!(press, piece(57_726, Turn::ZERO, FIRING));
    let shown = apply(scene.look, turn);
    let at_press = apply(scene.look, split.turn.unwrap().turn);
    assert_eq!((at_press.yaw, at_press.pitch), (shown.yaw, shown.pitch), "the picture's look, bit for bit");
    // the frame ends where today's one input ends it, up to the rest's half
    let today = apply(scene.look, frame.turn);
    let end = after(scene.look, &split);
    assert!((end.yaw - today.yaw).abs() <= rounding(rest.yaw, today.yaw), "{end:?} / {today:?}");
    assert!((end.pitch - today.pitch).abs() <= rounding(rest.pitch, today.pitch), "{end:?} / {today:?}");
    // the move after the press to the left (more yaw) and towards the player (down)
    assert!(rest.yaw.to_f32() > 0.0 && rest.pitch.to_f32() < 0.0, "{rest:?}");
    assert_eq!((split.extra(), split.back), (2, None));
}

/// The picture on screen at the press older than what the simulation took
/// (a poll ran after its reading): the turn piece turns back to it, the rest
/// forward again.
#[test]
fn a_picture_older_than_the_simulation_turns_back_then_on() {
    let (mut writer, reader) = stream(Stamp::at(0));
    let ms = |ms: u32| Stamp::at(u64::from(ms) * 1000);
    writer.push(moved(10, 0), ms(57_690));
    // the frame two before, its poll at 57_700; its picture turned to a move at 57_702
    let two_before = reader.newest();
    let base = Look { yaw: 2.0, pitch: -0.25, climb: Climb::Kicked(0.0) };
    writer.push(moved(20, -4), ms(57_702));
    let mark = reader.newest();
    let mut shown = Shown::EMPTY;
    let shown_turn = counted(mark.moved_since(two_before));
    shown.drawn(Drawn(9), Showing::Turned { mark, turn: shown_turn, look: apply(base, shown_turn) });
    shown.presented(mark.seq());
    // the frame before's poll (57_716) took more: the simulation is past the picture
    writer.push(moved(30, -6), ms(57_710));
    let from = reader.newest();
    let look = apply(base, counted(from.moved_since(two_before)));
    writer.push(down(Button::Left), ms(57_722));
    writer.push(moved(8, 0), ms(57_728));
    let to = reader.newest();
    let frame = Frame {
        now: GameTime(57_733),
        before: GameTime(57_716),
        origin: GameTime(50),
        resync: GameTime(0),
        first_own: GameTime(0),
        turn: counted(to.moved_since(from)),
        keys: FIRING,
        sent: WALK,
        newest: Some(WALK),
        look,
        factors: factors(),
        clock: CLOCK,
        from,
        to,
    };
    let cut = cut(&frame, reader.events(from, to), || Buttons::only(Button::Left), Rule::Picture, |seq| shown.on_screen_at(seq));
    let split = split_of(cut);
    let back = split.turn.expect("a turn piece back");
    assert_eq!(back.at, GameTime(57_721));
    assert!(back.turn.yaw.to_f32() > 0.0, "back to the left: {:?}", back.turn.yaw.to_f32());
    // the simulation's yaw is the picture's as exactly as a half allows
    let picture = apply(base, shown_turn);
    let at_press = apply(look, back.turn);
    let ulp = (back.turn.yaw.to_f32().abs() / 2048.0).max(f32::EPSILON * 4.0);
    assert!((at_press.yaw - picture.yaw).abs() <= ulp, "{} / {}", at_press.yaw, picture.yaw);
    // the pitch the counts' turn back (towards the player: down)
    assert_eq!(back.turn.pitch, counted(Counts { x: -30, y: 6 }).pitch);
    let size = split.back.expect("a turn back counted");
    assert!((size - counted(Counts { x: 30, y: 0 }).yaw.to_f32().abs()).abs() < 1e-3, "{size}");
    // and on again: the frame ends where today's ends it
    let today = apply(look, frame.turn);
    let end = after(look, &split);
    let Press::Before { rest: Some(rest), .. } = split.press else { panic!("{:?}", split.press) };
    assert!((end.yaw - today.yaw).abs() <= rounding(rest.yaw, today.yaw), "{} / {}", end.yaw, today.yaw);
    assert_eq!(split.extra(), 2);
}

#[test]
fn two_presses_cut_at_the_first() {
    let mut scene = Scene::new(57_716);
    scene.picture();
    scene.at(57_719, moved(-5, 0));
    // a picture turned to that move on screen before the first press
    scene.picture();
    scene.at(57_721, down(Button::Left));
    scene.at(57_724, up(Button::Left));
    scene.at(57_727, moved(-5, 0));
    scene.at(57_729, down(Button::Left));
    let frame = scene.frame(57_733, FIRING);
    let split = split_of(scene.cut(&frame, Rule::Picture));
    let Press::Before { press, .. } = split.press else { panic!() };
    assert_eq!(press.at, GameTime(57_721));
    assert_eq!(split.turn.map(|piece| piece.at), Some(GameTime(57_720)));
}

#[test]
fn a_press_and_its_release_in_one_frame_cut_at_the_press() {
    let mut scene = Scene::new(57_716);
    scene.picture();
    scene.at(57_722, down(Button::Left));
    scene.at(57_726, up(Button::Left));
    scene.at(57_728, moved(3, 1));
    let frame = scene.frame(57_733, FIRING);
    let split = split_of(scene.cut(&frame, Rule::Picture));
    // nothing moved before the cut: no turn piece; the move after it is the frame's own input
    assert_eq!(split.turn, None);
    assert_eq!(split.press, Press::Before { press: piece(57_722, Turn::ZERO, FIRING), rest: Some(frame.turn) });
    assert_eq!(split.extra(), 1);
}

/// On the 50 ms grid a press is not precise (it would merge with the turn
/// before it): a millisecond later; at the frame's own time, one earlier.
#[test]
fn a_press_on_the_grid_moves_off_it() {
    let mut scene = Scene::new(57_733);
    scene.at(57_740, moved(-9, 2));
    scene.picture();
    scene.at(57_750, down(Button::Left));
    let split = split_of(scene.cut(&scene.frame(57_766, FIRING), Rule::Picture));
    assert_eq!(split.turn.map(|piece| piece.at), Some(GameTime(57_750)));
    let Press::Before { press, .. } = split.press else { panic!() };
    assert_eq!(press.at, GameTime(57_751));
    // the frame's own time on the grid: a millisecond earlier
    let split = split_of(scene.cut(&scene.frame(57_750, FIRING), Rule::Picture));
    let Press::Before { press, .. } = split.press else { panic!("{:?}", split.press) };
    assert_eq!((split.turn.map(|piece| piece.at), press.at), (Some(GameTime(57_748)), GameTime(57_749)));
    // a frame of a millisecond whose time is on the grid: no millisecond beside it
    let mut scene = Scene::new(57_749);
    scene.picture();
    scene.at(57_750, down(Button::Left));
    assert_eq!(scene.cut(&scene.frame(57_750, FIRING), Rule::Picture), Cut::AsMade(AsMade::Fallback(Fallback::OnGrid)));
}

/// The turn piece is after the frame before's own input: a press within two
/// milliseconds of it waits.
#[test]
fn a_press_right_after_the_frame_before_is_made_two_milliseconds_after_it() {
    let mut scene = Scene::new(57_716);
    scene.at(57_716, moved(-7, 0));
    scene.picture();
    scene.at(57_717, down(Button::Left));
    scene.at(57_720, moved(-2, 0));
    let split = split_of(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture));
    assert_eq!(split.turn.map(|piece| piece.at), Some(GameTime(57_717)));
    let Press::Before { press, .. } = split.press else { panic!() };
    assert_eq!(press.at, GameTime(57_718));
    // with nothing to turn before it, a millisecond after it is enough
    let mut scene = Scene::new(57_716);
    scene.picture();
    scene.at(57_716, down(Button::Left));
    let split = split_of(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture));
    assert_eq!(split.press, Press::Before { press: piece(57_717, Turn::ZERO, FIRING), rest: None });
}

/// A range the ring no longer holds: its clicks are not known, nothing is cut.
#[test]
fn a_lost_range_cuts_nothing() {
    let mut scene = Scene::new(57_716);
    scene.picture();
    for n in 0..crate::mouse_stream::SIZE as u32 + 8 {
        scene.writer.push(moved(1, 0), Stamp::at(57_717_000 + u64::from(n)));
    }
    scene.at(57_725, down(Button::Left));
    assert_eq!(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture), Cut::AsMade(AsMade::Lost));
}

#[test]
fn the_fire_button_is_the_bindings() {
    let mut scene = Scene::new(57_716);
    scene.picture();
    scene.at(57_722, down(Button::Right));
    let frame = scene.frame(57_733, FIRING);
    assert_eq!(scene.cut(&frame, Rule::Picture), Cut::AsMade(AsMade::NotInStream), "fire on the left");
    let cut = cut(&frame, scene.reader.events(frame.from, frame.to), || Buttons::only(Button::Right), Rule::Picture, |seq| {
        scene.shown.on_screen_at(seq)
    });
    assert!(matches!(cut, Cut::Split(_)), "{cut:?}");
}

/// The frame's turn not the counts' (the warmup's orbit took it): not cut,
/// and the stream not read.
#[test]
fn a_turn_not_the_counts_is_not_cut() {
    let mut scene = Scene::new(57_716);
    scene.at(57_720, moved(-9, 0));
    scene.picture();
    scene.at(57_722, down(Button::Left));
    let frame = Frame { turn: Turn::ZERO, ..scene.frame(57_733, FIRING) };
    let unread = core::iter::from_fn(|| -> Option<Step> { panic!("the stream read") });
    let cut = cut(&frame, unread, || panic!("the binding asked"), Rule::Picture, |_| panic!("the pictures asked"));
    assert_eq!(cut, Cut::AsMade(AsMade::OtherTurn));
}

/// The newest own input holds FIRE (a release merged away): change_input would
/// not make the press precise; nothing is cut.
#[test]
fn fire_held_in_the_list_cuts_nothing() {
    let mut scene = Scene::new(57_716);
    scene.newest = Some(FIRING);
    scene.at(57_722, down(Button::Left));
    assert_eq!(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture), Cut::AsMade(AsMade::HeldInList));
}

/// No picture record, an unturned one, or the hand's rule: the cut at the
/// press's place in the stream.
#[test]
fn without_a_picture_the_cut_is_at_the_press() {
    let mut scene = Scene::new(57_716);
    scene.at(57_719, moved(-6, 2));
    scene.at(57_722, down(Button::Left));
    scene.at(57_726, moved(-4, 0));
    let frame = scene.frame(57_733, FIRING);
    let up_to_press = Some(piece(57_721, counted(Counts { x: -6, y: 2 }), WALK));
    let split = split_of(scene.cut(&frame, Rule::Picture));
    assert_eq!((split.at, split.turn), (At::Hand(Hand::NoPicture), up_to_press));
    scene.shown.drawn(Drawn(10), Showing::Unturned);
    scene.shown.presented(scene.from.seq());
    let split = split_of(scene.cut(&frame, Rule::Picture));
    assert_eq!((split.at, split.turn), (At::Hand(Hand::Unturned), up_to_press));
    let mut scene = Scene::new(57_716);
    scene.at(57_718, moved(-6, 2));
    scene.picture();
    scene.at(57_719, moved(-9, 0));
    scene.at(57_722, down(Button::Left));
    let split = split_of(scene.cut(&scene.frame(57_733, FIRING), Rule::Hand));
    assert_eq!((split.at, split.turn.map(|piece| piece.turn)), (At::Hand(Hand::Chosen), Some(counted(Counts { x: -15, y: 2 }))));
}

/// A press after the frame's time was read: at the frame's time; with a turn
/// piece before it the frame's own input is the press, else it is today's.
#[test]
fn a_press_after_the_frames_time_is_at_the_frames_time() {
    let mut scene = Scene::new(57_716);
    scene.at(57_725, moved(-6, 0));
    scene.picture();
    scene.at(57_734, down(Button::Left));
    scene.at(57_735, moved(-2, 0));
    let frame = scene.frame(57_733, FIRING);
    let split = split_of(scene.cut(&frame, Rule::Picture));
    assert_eq!(split.turn, Some(piece(57_732, counted(Counts { x: -6, y: 0 }), WALK)));
    assert!(matches!(split.press, Press::AtFrame { rest } if rest.yaw.to_f32() > 0.0), "{:?}", split.press);
    let mut scene = Scene::new(57_716);
    scene.picture();
    scene.at(57_734, down(Button::Left));
    assert_eq!(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture), Cut::AsMade(AsMade::Fallback(Fallback::AtFrame)));
}

/// change_input's refusals: a turn piece at the last world loaded goes into
/// the press; a press there is made as today. So is a press before the game's
/// first own time.
#[test]
fn the_refusals_fall_back_as_the_proof_says() {
    let mut scene = Scene::new(57_716);
    scene.at(57_719, moved(-6, 2));
    scene.picture();
    scene.at(57_722, down(Button::Left));
    scene.resync = 57_721;
    let split = split_of(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture));
    let turn = counted(Counts { x: -6, y: 2 });
    assert_eq!((split.turn, split.dropped), (None, Some(Refused::Resync)));
    assert_eq!(split.press, Press::Before { press: piece(57_722, turn, FIRING), rest: None });
    scene.resync = 57_722;
    assert_eq!(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture), Cut::AsMade(AsMade::Fallback(Fallback::Refused(Refused::Resync))));
    scene.resync = 0;
    scene.first_own = 57_722;
    let split = split_of(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture));
    assert_eq!(split.dropped, Some(Refused::FirstOwn));
    scene.first_own = 57_723;
    assert_eq!(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture), Cut::AsMade(AsMade::Fallback(Fallback::Refused(Refused::FirstOwn))));
}

#[test]
fn a_frame_of_a_millisecond_is_today() {
    let mut scene = Scene::new(57_732);
    scene.at(57_732, moved(-6, 0));
    scene.picture();
    scene.at(57_733, down(Button::Left));
    assert_eq!(scene.cut(&scene.frame(57_733, FIRING), Rule::Picture), Cut::AsMade(AsMade::Fallback(Fallback::AtFrame)));
}

#[test]
fn a_clock_set_after_the_press_is_today() {
    let mut scene = Scene::new(57_716);
    scene.picture();
    scene.at(57_722, down(Button::Left));
    let frame = Frame { clock: GameClock { start: 57_725_000, base: 57_725_000, ..CLOCK }, ..scene.frame(57_733, FIRING) };
    assert_eq!(scene.cut(&frame, Rule::Picture), Cut::AsMade(AsMade::Fallback(Fallback::ClockSet)));
}

/// The clock: its rate, a correction's extra up to its end, a held counter.
#[test]
fn the_clocks_ms_are_its_ticks_at_its_rates() {
    let clock = GameClock { base: 5_000_000, start: 1_000_000, end: 1_300_000, held: 0, rate: 1.0, extra: 0.3, frequency: 1_000_000 };
    let at = |ticks: u64| clock.ms_at(Stamp::at(ticks)).map(|t| t.0);
    assert_eq!(at(1_000_000), Some(5_000));
    // 1.3 a tick during the correction: 100 ms of the counter is 130 of the clock
    assert_eq!(at(1_100_000), Some(5_130));
    // after its end the extra stays: 300 ms took 390, then 1 a tick
    assert_eq!(at(1_300_000), Some(5_390));
    assert_eq!(at(1_400_000), Some(5_490));
    // a slowing one
    let slow = GameClock { extra: -0.3, ..clock };
    assert_eq!(slow.ms_at(Stamp::at(1_100_000)).map(|t| t.0), Some(5_070));
    // before its start: no time
    assert_eq!(at(999_999), None);
    // held: every counter its held one's
    let held = GameClock { held: 1_200_000, ..clock };
    assert_eq!(held.ms_at(Stamp::at(9_999_999)).map(|t| t.0), Some(5_260));
    // the low 32 bits of a clock past 2^32 ms
    let late = GameClock { base: (1u64 << 32) * 1000 + 7_000, ..CLOCK };
    assert_eq!(late.ms_at(Stamp::at(0)).map(|t| t.0), Some(7));
}

/// The exe's own ms over drawn clocks: `clock_exe.tsv`, written by
/// `check_click_split_026g.py --write-clock` from the original exe's
/// floating_timer read (0x1EEA90 with QueryPerformanceCounter answering the
/// counter) in Unicorn; each row a clock, a counter and the game's ms.
#[test]
fn the_clocks_ms_are_the_exes() {
    let table = include_str!("../clock_exe.tsv");
    let mut rows = 0;
    for line in table.lines().filter(|line| !line.starts_with('#')) {
        let field: Vec<u64> = line.split('\t').map(|f| u64::from_str_radix(f, 16).unwrap()).collect();
        let clock = GameClock {
            base: field[0],
            start: field[1],
            end: field[2],
            held: 0,
            rate: f32::from_bits(field[3] as u32),
            extra: f32::from_bits(field[4] as u32),
            frequency: field[5],
        };
        assert_eq!(clock.ms_at(Stamp::at(field[6])), Some(GameTime(field[7] as u32)), "{line}");
        rows += 1;
    }
    assert!(rows >= 1000, "{rows} rows");
}

/// `nearest` is as exact as a half allows: its sum is never farther from the
/// target than the plain half of the difference's, and within half a half's
/// spacing there (2^-11 of the turn) and half the yaw's single precision.
#[test]
fn the_turn_to_a_look_is_as_exact_as_a_half_allows() {
    let mut seed = 0x1234_5678u32;
    let mut draw = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let mut worst: f64 = 0.0;
    for _ in 0..200_000 {
        let from = (draw() % 4_000_000) as f32 / 1000.0 - 2000.0;
        let turn = ((draw() % 2_000_001) as f32 / 1_000_000.0 - 1.0) * [1.0, 0.1, 0.01][(draw() % 3) as usize];
        let to = from + turn;
        let half = nearest(from, to);
        let got = f64::from(from + half.to_f32());
        let plain = f64::from(from + Half::from_f32(to - from).to_f32());
        let error = (got - f64::from(to)).abs();
        assert!(error <= (plain - f64::from(to)).abs(), "{from} {to}");
        // half a half's spacing, half a single's at the yaw (twice: the target is one too), a denormal half's
        let bound = f64::from(turn.abs()) / 2048.0 + f64::from(from.abs().max(1.0)) * f64::from(f32::EPSILON) + 3e-8;
        assert!(error <= bound, "{from} {to}: {error} over {bound}");
        if from.abs() < 4.0 && turn.abs() >= 1e-3 {
            worst = worst.max(error / f64::from(turn.abs()));
        }
    }
    // at yaws under 4 rad and turns over a milliradian, the half's rounding alone: 2^-11 of the turn
    assert!(worst <= 1.0 / 2048.0 + 1e-4, "{worst}");
}

#[test]
fn the_tally_counts_each_kind() {
    let mut tally = Tally::ZERO;
    tally.count(&Cut::AsMade(AsMade::NoPress));
    assert_eq!(tally, Tally::ZERO);
    let still = Split { turn: None, press: Press::Before { press: piece(5, Turn::ZERO, FIRING), rest: None }, at: At::Picture, dropped: None, back: None };
    let back = Split { turn: Some(piece(4, Turn::ZERO, WALK)), back: Some(0.25), at: At::Hand(Hand::Unturned), ..still };
    tally.count(&Cut::Split(still));
    tally.count(&Cut::Split(back));
    tally.count(&Cut::Split(Split { back: Some(0.75), ..back }));
    tally.count(&Cut::AsMade(AsMade::Fallback(Fallback::OnGrid)));
    tally.count(&Cut::AsMade(AsMade::Lost));
    assert_eq!((tally.split, tally.by_picture, tally.by_hand, tally.still, tally.extra), (3, 1, [0, 0, 2], 1, 2));
    assert_eq!((tally.back, tally.back_mean(), tally.back_worst), (2, 0.5, 0.75));
    assert_eq!((tally.fallback, tally.lost), ([0, 0, 1, 0, 0], 1));
}

/// The pieces the cut makes in the frames of the proof
/// (`check_click_split_026g.py`), written as `split_cases.tsv`: the check runs
/// them through the game's change_local_input, snaps and sender in Unicorn.
/// `SKHID_WRITE_SPLIT_CASES=1` writes the table anew; otherwise it must be
/// what the cut makes now.
#[test]
fn the_cases_the_check_runs_are_what_the_cut_makes() {
    let rows = cases();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/frame_warp/split_cases.tsv");
    if std::env::var("SKHID_WRITE_SPLIT_CASES").as_deref() == Ok("1") {
        std::fs::write(path, &rows).unwrap();
    }
    assert_eq!(std::fs::read_to_string(path).unwrap_or_default(), rows, "split_cases.tsv is not what the cut makes");
}

/// An input as the table writes it: time, the two halves as one word (the
/// yaw's low), the keys.
fn input(at: GameTime, turn: Turn, keys: ActionMask) -> String {
    let rotation = u32::from(turn.yaw.to_bits()) | u32::from(turn.pitch.to_bits()) << 16;
    std::format!("{},{:08X},{:X}", at.0, rotation, keys.bits())
}

/// One frame of the proof's: the frame before's own input at `before` (its
/// keys WALK), this one at `now`, a move before the press, the press, a move
/// after it, the picture turned to the move before.
struct Case {
    name: &'static str,
    before: u32,
    now: u32,
    turned: Option<u32>,
    press: u32,
    after: Option<u32>,
    resync: u32,
}

fn cases() -> String {
    let all = [
        Case { name: "off the grid, the frame before in its tick", before: 57_716, now: 57_733, turned: Some(57_720), press: 57_730, after: Some(57_731), resync: 0 },
        Case { name: "off the grid, the frame before in the tick before", before: 57_699, now: 57_733, turned: Some(57_720), press: 57_730, after: Some(57_731), resync: 0 },
        Case { name: "off the grid, no rest of the turn", before: 57_716, now: 57_733, turned: Some(57_720), press: 57_730, after: None, resync: 0 },
        Case { name: "the mouse still", before: 57_716, now: 57_733, turned: None, press: 57_730, after: None, resync: 0 },
        Case { name: "nothing before the press, a move after", before: 57_716, now: 57_733, turned: None, press: 57_724, after: Some(57_728), resync: 0 },
        Case { name: "the press on the grid", before: 57_733, now: 57_766, turned: Some(57_740), press: 57_750, after: Some(57_760), resync: 0 },
        Case { name: "the turn piece on the grid", before: 57_733, now: 57_766, turned: Some(57_740), press: 57_751, after: Some(57_760), resync: 0 },
        Case { name: "a frame over two ticks, the frame before's input waiting in the first", before: 57_690, now: 57_790, turned: Some(57_700), press: 57_705, after: Some(57_780), resync: 0 },
        Case { name: "a press a millisecond after the frame before", before: 57_716, now: 57_733, turned: Some(57_716), press: 57_717, after: Some(57_725), resync: 0 },
        Case { name: "a press after the frame's time", before: 57_716, now: 57_733, turned: Some(57_725), press: 57_735, after: Some(57_736), resync: 0 },
        Case { name: "the turn piece at the last world loaded", before: 57_716, now: 57_733, turned: Some(57_720), press: 57_730, after: Some(57_731), resync: 57_729 },
        Case { name: "the press at the frame's time on the grid", before: 57_733, now: 57_750, turned: Some(57_740), press: 57_752, after: None, resync: 0 },
    ];
    let mut out = String::from(
        "# check_click_split_026g.py's frames, as frame_warp/split.rs cuts them (its test writes this table)\n\
         # name\tbefore (time,rotation,keys)\tnow\tresync\tour inputs, each snapped at its time (;)\tthe frame's own input (or skip)\tthe press (time,rotation,keys)\n",
    );
    for case in all {
        let mut scene = Scene::new(case.before);
        scene.resync = case.resync;
        let before_turn = counted(Counts { x: 40, y: -12 });
        if let Some(at) = case.turned {
            scene.at(at, moved(-20, 6));
        }
        scene.picture();
        scene.at(case.press, down(Button::Left));
        if let Some(at) = case.after {
            scene.at(at, moved(-8, 2));
        }
        let frame = scene.frame(case.now, FIRING);
        let cut = scene.cut(&frame, Rule::Picture);
        let now = GameTime(case.now);
        let (ours, own, press): (Vec<Piece>, Option<Turn>, Piece) = match cut {
            Cut::AsMade(_) => (Vec::new(), Some(frame.turn), Piece { at: now, turn: frame.turn, keys: FIRING }),
            Cut::Split(split) => {
                let mut ours: Vec<Piece> = split.turn.into_iter().collect();
                match split.press {
                    Press::Before { press, rest } => {
                        ours.push(press);
                        (ours, rest, press)
                    }
                    Press::AtFrame { rest } => (ours, Some(rest), Piece { at: now, turn: rest, keys: FIRING }),
                }
            }
        };
        let ours: Vec<String> = ours.iter().map(|p| input(p.at, p.turn, p.keys)).collect();
        let own = own.map_or(String::from("skip"), |turn| input(now, turn, FIRING));
        out += &std::format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            case.name,
            input(GameTime(case.before), before_turn, WALK),
            case.now,
            case.resync,
            ours.join(";"),
            own,
            input(press.at, press.turn, press.keys)
        );
    }
    out
}
