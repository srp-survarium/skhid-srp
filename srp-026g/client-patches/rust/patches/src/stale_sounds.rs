//! Patch 494: a sound already over when the game plays it after a stall is not started; one
//! partly over starts where it would be (client-patches/README.md, "Sounds already over are not
//! started after a stall").
//!
//! A frame that comes more than 2000 ms after the one before (the engine's "eating time") moves
//! its world over the whole gap at once, and every sound of those steps is played in that frame:
//! on 2026-12-18 14.75 s of a ten-player match asked the scene for more propagators than its 1024
//! ("can't allocate sound_propagator, memory pool is empty", 63 times in 22 ms).
//!
//! - The game's side ([`CatchUp`]): from the frame's clock (`game.frame_clock`) to its end
//!   (`game.frame_end`), the end of each simulated step ([`step`]), until the move that
//!   simulates them is over ([`steps_done`]: patch 522's run of the world tells both); a one-shot sound
//!   played by a step on the thread that steps is stamped with its lateness, the frame's clock
//!   less the step's end (`sound_scene.order_made`), in the dword of its order that the game
//!   writes 0 and never reads. A looped sound, one of the present step, one played outside a move
//!   (a packet's, the interface's, a drawn weapon's) or on another thread (an mt_draw task's), and
//!   every sound of a frame on time, keep the game's 0.
//! - The sound thread's ([`SoundSide`]): the order's stamp (`sound_scene.emit`); each layer of
//!   it ([`start`]): one whose start delay and length are both past is not made
//!   (`single_sound.emit`, as when the scene's pool is full); any other's new propagator starts
//!   its lateness into its life (`single_sound.propagator_made`): its sample from lateness -
//!   delay on, or its delay that much shorter. A sound none of whose layers is made gets its
//!   finished callback at once, the engine's own way for a sound with no propagator.
//! - SKHID_STALE_SOUND_LOG=on: a line for each frame after a stall, once the sound thread has
//!   emitted its orders (`sound_world.tick` with none late since the tick before).
//!
//! What the game computes does not change: sound only.

#![forbid(unsafe_code)]

use crate::vostok::log::{line, Piece::{self, Dec, Text}};
use crate::vostok::memory_profile::environment;
use crate::vostok::stale_sound::{emitted, Came, Frame, Lateness, Layer, Made, Play, Playback};
use crate::vostok::stale_sounds_gate_CatchUp as CATCH_UP;
use crate::vostok::types::GameTime;
use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, StaleSoundsOnLayerExit, Thread, ThreadId};

// ---- the rule

/// What a layer of a sound played late gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Start {
    /// Its delay and its sample are both past: no propagator.
    Over,
    /// It has begun: its sample from `offset_ms` on.
    Into { offset_ms: u32 },
    /// It has not begun: its delay `by_ms` shorter.
    Sooner { by_ms: u32 },
}

/// The layer `layer` of a sound played `lateness` after its step. Its propagator, when made,
/// starts `lateness` into its life in both cases (one elapsed for every layer of the sound, so
/// the engine's choice of the layer that ends last stays right).
pub(crate) fn start(lateness: Lateness, layer: Layer) -> Start {
    let late = u64::from(lateness.ms());
    let delay = u64::from(layer.delay_ms);
    if late >= delay + u64::from(layer.length_ms) {
        Start::Over
    } else if late >= delay {
        Start::Into { offset_ms: (late - delay) as u32 }
    } else {
        Start::Sooner { by_ms: lateness.ms() }
    }
}

// ---- the game's side

/// Whether the frame being ticked catches up after a stall: the gate of the steps' and the plays'
/// hooks, open while it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CatchUp {
    Live,
    CatchingUp(CatchingUp),
}

impl crate::vostok::GateState for CatchUp {
    const INACTIVE: Self = CatchUp::Live;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CatchingUp {
    /// The clock the frame moves its world to.
    clock: GameTime,
    /// The ms since the frame before's clock (None at the run's first frame).
    gap_ms: Option<u32>,
    /// The thread that ticks the frame, and simulates its steps.
    stepper: ThreadId,
    /// The end of the step being simulated; None outside a move of the world.
    step: Option<GameTime>,
    steps: u32,
    stamped: Stamped,
}

/// The sounds a frame stamped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stamped {
    None,
    Some { count: u32, least: Lateness, most: Lateness },
}

/// What the game's side sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A frame's clock, on the thread that ticks it.
    Frame { frame: Frame, gap_ms: Option<u32>, thread: ThreadId },
    /// A step about to be simulated to `end`.
    Step { end: GameTime },
    /// The move's steps are all simulated.
    StepsDone,
    /// The frame's end.
    FrameEnd,
}

/// A frame that caught up, as it ends: the diagnostic's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CaughtUp {
    clock: GameTime,
    gap_ms: Option<u32>,
    steps: u32,
    stamped: Stamped,
}

impl CatchUp {
    /// One event: the state after, and the frame that caught up when one ends (a frame's start
    /// ends the one before too, if a way of game::tick skipped its end).
    pub(crate) fn next(self, event: Event) -> (CatchUp, Option<CaughtUp>) {
        let ended = match self {
            CatchUp::CatchingUp(c) => Some(CaughtUp { clock: c.clock, gap_ms: c.gap_ms, steps: c.steps, stamped: c.stamped }),
            CatchUp::Live => None,
        };
        match (self, event) {
            (_, Event::Frame { frame: Frame { clock, came: Came::AfterStall }, gap_ms, thread }) => {
                let c = CatchingUp { clock, gap_ms, stepper: thread, step: None, steps: 0, stamped: Stamped::None };
                (CatchUp::CatchingUp(c), ended)
            }
            (_, Event::Frame { frame: Frame { came: Came::OnTime, .. }, .. }) | (_, Event::FrameEnd) => (CatchUp::Live, ended),
            (CatchUp::CatchingUp(c), Event::Step { end }) => {
                (CatchUp::CatchingUp(CatchingUp { step: Some(end), steps: c.steps.saturating_add(1), ..c }), None)
            }
            (CatchUp::CatchingUp(c), Event::StepsDone) => (CatchUp::CatchingUp(CatchingUp { step: None, ..c }), None),
            (CatchUp::Live, Event::Step { .. } | Event::StepsDone) => (CatchUp::Live, None),
        }
    }

    /// A sound played now on `thread`: how late it is, and the state counting it. Only a one-shot
    /// sound played by a step of a frame that catches up, on its thread, and behind its clock.
    pub(crate) fn play(self, playback: Playback, thread: ThreadId) -> (CatchUp, Option<Lateness>) {
        let CatchUp::CatchingUp(c) = self else { return (self, None) };
        let Some(step) = c.step.filter(|_| playback == Playback::Once && thread == c.stepper) else {
            return (self, None);
        };
        // a step past the clock (a replay reads up to the next 50 ms): on time
        let Some(lateness) = Some(step).filter(|step| step.not_after(c.clock)).and_then(|step| Lateness::new(c.clock.since(step)))
        else {
            return (self, None);
        };
        let stamped = match c.stamped {
            Stamped::None => Stamped::Some { count: 1, least: lateness, most: lateness },
            Stamped::Some { count, least, most } => {
                Stamped::Some { count: count.saturating_add(1), least: least.min(lateness), most: most.max(lateness) }
            }
        };
        (CatchUp::CatchingUp(CatchingUp { stamped, ..c }), Some(lateness))
    }
}

// ---- the sound thread's side

/// The sound thread's side: the stamp of the order it emits, and the diagnostic's count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SoundSide {
    emitting: Option<Lateness>,
    tally: Tally,
}

/// The diagnostic's count (SKHID_STALE_SOUND_LOG).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tally {
    /// The log is off, or not read yet.
    Off,
    /// On, nothing to count.
    Idle,
    /// Counting the layers of late orders; `frame` once the frame that stamped them has ended.
    Counting { frame: Option<CaughtUp>, layers: Layers, tick: Tick },
}

/// Whether the sound thread has emitted a late order since its last tick's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tick {
    Late,
    Quiet,
}

/// Layers of a counted span.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Layers {
    /// Late orders.
    orders: u32,
    over: u32,
    into: u32,
    sooner: u32,
    /// Layers of orders on time emitted meanwhile (loops, the present step's, the interface's).
    as_made: u32,
}

/// What the sound thread's side sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoundEvent {
    /// The log read on.
    LogOn,
    /// An order emitted, with its stamp.
    Emit(Option<Lateness>),
    /// A layer of the order about to get its propagator.
    Layer(Layer),
    /// That layer's new propagator.
    Made(Layer),
    /// The sound thread's tick, past its orders.
    Tick,
    /// A frame that caught up has ended (the game's thread).
    FrameOver(CaughtUp),
}

/// What the sound thread's side does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SoundAction {
    Nothing,
    /// The layer gets no propagator.
    Unmade,
    /// The new propagator starts this far into its life.
    StartInto(Lateness),
    /// The diagnostic's line of a frame.
    Write(CaughtUp, Layers),
}

impl SoundSide {
    pub(crate) const NEW: SoundSide = SoundSide { emitting: None, tally: Tally::Off };

    pub(crate) fn next(self, event: SoundEvent) -> (SoundSide, SoundAction) {
        let SoundSide { emitting, tally } = self;
        let counted = |tally: Tally, count: fn(&mut Layers)| match tally {
            Tally::Counting { frame, mut layers, tick } => {
                count(&mut layers);
                Tally::Counting { frame, layers, tick }
            }
            other => other,
        };
        match event {
            SoundEvent::LogOn => (SoundSide { emitting, tally: Tally::Idle }, SoundAction::Nothing),
            SoundEvent::Emit(stamp) => {
                let tally = match (tally, stamp) {
                    (Tally::Off, _) | (_, None) => tally,
                    (Tally::Idle, Some(_)) => {
                        Tally::Counting { frame: None, layers: Layers { orders: 1, ..Layers::default() }, tick: Tick::Late }
                    }
                    (Tally::Counting { frame, layers, .. }, Some(_)) => {
                        Tally::Counting { frame, layers: Layers { orders: layers.orders.saturating_add(1), ..layers }, tick: Tick::Late }
                    }
                };
                (SoundSide { emitting: stamp, tally }, SoundAction::Nothing)
            }
            SoundEvent::Layer(layer) => match emitting.map(|lateness| start(lateness, layer)) {
                Some(Start::Over) => {
                    (SoundSide { emitting, tally: counted(tally, |l| l.over = l.over.saturating_add(1)) }, SoundAction::Unmade)
                }
                Some(_) => (self, SoundAction::Nothing),
                None => {
                    (SoundSide { emitting, tally: counted(tally, |l| l.as_made = l.as_made.saturating_add(1)) }, SoundAction::Nothing)
                }
            },
            SoundEvent::Made(layer) => match emitting {
                Some(lateness) => {
                    let tally = match start(lateness, layer) {
                        Start::Into { .. } => counted(tally, |l| l.into = l.into.saturating_add(1)),
                        Start::Sooner { .. } => counted(tally, |l| l.sooner = l.sooner.saturating_add(1)),
                        // not made: the layer's hook refused it
                        Start::Over => tally,
                    };
                    (SoundSide { emitting, tally }, SoundAction::StartInto(lateness))
                }
                None => (self, SoundAction::Nothing),
            },
            SoundEvent::Tick => match tally {
                Tally::Counting { frame: Some(frame), layers, tick: Tick::Quiet } => {
                    (SoundSide { emitting, tally: Tally::Idle }, SoundAction::Write(frame, layers))
                }
                Tally::Counting { frame, layers, tick: Tick::Late } => {
                    (SoundSide { emitting, tally: Tally::Counting { frame, layers, tick: Tick::Quiet } }, SoundAction::Nothing)
                }
                _ => (self, SoundAction::Nothing),
            },
            // The frame's orders may still wait for the sound thread: a tick more before its line.
            SoundEvent::FrameOver(frame) => match tally {
                Tally::Off => (self, SoundAction::Nothing),
                Tally::Idle | Tally::Counting { frame: None, .. } => {
                    let layers = match tally {
                        Tally::Counting { layers, .. } => layers,
                        _ => Layers::default(),
                    };
                    (SoundSide { emitting, tally: Tally::Counting { frame: Some(frame), layers, tick: Tick::Late } }, SoundAction::Nothing)
                }
                // a frame after a stall again before the last one's line: that line now
                Tally::Counting { frame: Some(before), layers, .. } => (
                    SoundSide { emitting, tally: Tally::Counting { frame: Some(frame), layers: Layers::default(), tick: Tick::Late } },
                    SoundAction::Write(before, layers),
                ),
            },
        }
    }
}

// ---- the diagnostic

/// SKHID_STALE_SOUND_LOG, read at the first frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch {
    Unread,
    Off,
    On,
}

const VARIABLE: &[u8] = b"SKHID_STALE_SOUND_LOG\0";

fn parse(value: Option<&[u8]>) -> Switch {
    match value {
        Some(value) if value.eq_ignore_ascii_case(b"on") || value == b"1" => Switch::On,
        _ => Switch::Off,
    }
}

/// The line of a frame that caught up, its layers counted.
fn report(frame: CaughtUp, layers: Layers, mut write: impl FnMut(&[&[Piece<'_>]])) {
    let gap: [Piece<'_>; 2] = match frame.gap_ms {
        Some(gap) => [Dec(gap), Text(" ms after the one before")],
        None => [Text("the run's first"), Text("")],
    };
    let stamped: [Piece<'_>; 6] = match frame.stamped {
        Stamped::None => [Text("no sound played late"), Text(""), Text(""), Text(""), Text(""), Text("")],
        Stamped::Some { count, least, most } => {
            [Dec(count), Text(" sounds played late, "), Dec(least.ms()), Text(" to "), Dec(most.ms()), Text(" ms after their step")]
        }
    };
    write(&[
        &[Text("stale sounds: a frame ")],
        &gap,
        &[Text(" caught up to "), Dec(frame.clock.0), Text(" ms in "), Dec(frame.steps), Text(" steps: ")],
        &stamped,
        &[Text("; the sound thread: "), Dec(layers.orders), Text(" late orders, their layers "), Dec(layers.over),
          Text(" not made (over), "), Dec(layers.into), Text(" started into their sample, "), Dec(layers.sooner),
          Text(" with a shorter delay; "), Dec(layers.as_made), Text(" other layers made as usual")],
    ]);
}

// ---- the hooks

/// The ms of the frame before's clock (the game's thread).
static PREVIOUS: GameCell<Option<GameTime>> = GameCell::new(None);
static SWITCH: GameCell<Switch> = GameCell::new(Switch::Unread);
/// The sound thread's side; the game's thread hands it a frame that caught up.
static SOUND: Lock<SoundSide> = Lock::new(SoundSide::NEW);

fn sound(thread: &Thread, event: SoundEvent) -> SoundAction {
    let action = SOUND.with(thread, |side| {
        let (next, action) = side.next(event);
        *side = next;
        action
    });
    if let SoundAction::Write(frame, layers) = action {
        report(frame, layers, crate::vostok::log::parts);
    }
    action
}

/// A frame that caught up has ended: the diagnostic's, when on.
fn caught_up(thread: &Thread, frame: Option<CaughtUp>) {
    if let (Some(frame), Switch::On) = (frame, SWITCH.get(thread)) {
        sound(thread, SoundEvent::FrameOver(frame));
    }
}

/// game::tick's frame clock: a frame after a stall opens the catch-up.
pub fn on_frame_clock(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if SWITCH.get(thread) == Switch::Unread {
        let mut value = [0u8; 8];
        let switch = parse(environment(thread, VARIABLE, &mut value));
        SWITCH.set(thread, switch);
        if switch == Switch::On {
            line(&[Text("stale sound log: on (SKHID_STALE_SOUND_LOG)")]);
            sound(thread, SoundEvent::LogOn);
        }
    }
    let Some(frame) = Frame::at(ctx) else { return Flow::Continue };
    let gap_ms = PREVIOUS.get(thread).map(|before| frame.clock.since(before));
    PREVIOUS.set(thread, Some(frame.clock));
    let event = Event::Frame { frame, gap_ms, thread: ThreadId::current(thread) };
    let ended = CATCH_UP.transition(thread, |state| state.next(event));
    caught_up(thread, ended);
    Flow::Continue
}

/// game::tick's end.
pub fn on_frame_end(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let ended = CATCH_UP.transition(thread, |state| state.next(Event::FrameEnd));
    caught_up(thread, ended);
    Flow::Continue
}

/// A step of a frame that catches up, about to be simulated to `end`. Patch 522's run tells it of
/// every step (the game's own had the hook `world_core.step` at atomic_tick's start); only a frame
/// that catches up takes the lock.
pub fn step(thread: &Thread, end: GameTime) {
    if CATCH_UP.active() {
        CATCH_UP.transition(thread, |state| state.next(Event::Step { end }));
    }
}

/// The end of a move's steps in a frame that catches up (patch 522's run, as it ends; the game's
/// own had the hook `world_core.steps_done` at tick_events' end).
pub fn steps_done(thread: &Thread) {
    if CATCH_UP.active() {
        CATCH_UP.transition(thread, |state| state.next(Event::StepsDone));
    }
}

/// A play while a frame catches up: its order stamped.
pub fn on_order_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some(play) = Play::at(ctx) else { return Flow::Continue };
    let lateness = CATCH_UP.transition(thread, |state| state.play(play.playback(), ThreadId::current(thread)));
    if let Some(lateness) = lateness {
        play.stamp(lateness);
    }
    Flow::Continue
}

/// The sound thread emits an order.
pub fn on_emit(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let stamp = emitted(ctx);
    sound(ctx.thread(), SoundEvent::Emit(stamp));
    Flow::Continue
}

/// A layer about to get its propagator: none when its life is over.
pub fn on_layer(ctx: &mut Context<'_>) -> Flow<StaleSoundsOnLayerExit> {
    let Some(layer) = Layer::at(ctx) else { return Flow::Continue };
    match sound(ctx.thread(), SoundEvent::Layer(layer)) {
        SoundAction::Unmade => Flow::Exit(StaleSoundsOnLayerExit::Unmade),
        _ => Flow::Continue,
    }
}

/// A layer's new propagator: started into its life.
pub fn on_layer_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(made) = Made::at(ctx) else { return Flow::Continue };
    if let SoundAction::StartInto(lateness) = sound(ctx.thread(), SoundEvent::Made(made.layer())) {
        made.start_into(lateness);
    }
    Flow::Continue
}

/// The sound thread's tick, past its orders: the diagnostic's line once a frame's are emitted.
pub fn on_sound_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    sound(ctx.thread(), SoundEvent::Tick);
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn late(ms: u32) -> Lateness {
        Lateness::new(ms).unwrap()
    }

    fn layer(delay_ms: u32, length_ms: u32) -> Layer {
        Layer { delay_ms, length_ms }
    }

    const GAME_ID: u32 = 7;

    fn game() -> ThreadId {
        ThreadId::made_up(GAME_ID)
    }

    #[test]
    fn a_layer_over_is_not_made_one_partly_over_starts_into_it() {
        assert_eq!(start(late(500), layer(0, 500)), Start::Over);
        assert_eq!(start(late(499), layer(0, 500)), Start::Into { offset_ms: 499 });
        assert_eq!(start(late(1), layer(0, 500)), Start::Into { offset_ms: 1 });
        // a tail layer 300 ms after the shot, 9.5 s long
        assert_eq!(start(late(6002), layer(300, 9500)), Start::Into { offset_ms: 5702 });
        assert_eq!(start(late(9800), layer(300, 9500)), Start::Over);
        assert_eq!(start(late(100), layer(300, 9500)), Start::Sooner { by_ms: 100 });
        assert_eq!(start(late(300), layer(300, 9500)), Start::Into { offset_ms: 0 });
        assert_eq!(start(late(14_752), layer(0, 4200)), Start::Over);
        // no overflow at the ends of u32
        assert_eq!(start(late(u32::MAX), layer(u32::MAX, u32::MAX)), Start::Into { offset_ms: 0 });
        assert_eq!(start(late(u32::MAX - 1), layer(u32::MAX, 1)), Start::Sooner { by_ms: u32::MAX - 1 });
        assert_eq!(start(late(1), layer(0, 0)), Start::Over);
    }

    fn stalled(clock: u32) -> Event {
        Event::Frame { frame: Frame::made_up(clock, Came::AfterStall), gap_ms: Some(17_639), thread: game() }
    }

    #[test]
    fn only_a_frame_after_a_stall_catches_up() {
        let on_time = Event::Frame { frame: Frame::made_up(1000, Came::OnTime), gap_ms: Some(16), thread: game() };
        assert_eq!(CatchUp::Live.next(on_time), (CatchUp::Live, None));
        let (state, ended) = CatchUp::Live.next(stalled(171_002));
        assert!(matches!(state, CatchUp::CatchingUp(_)) && ended.is_none());
        let (state, ended) = state.next(Event::FrameEnd);
        assert_eq!(state, CatchUp::Live);
        assert_eq!(ended, Some(CaughtUp { clock: GameTime(171_002), gap_ms: Some(17_639), steps: 0, stamped: Stamped::None }));
        assert_eq!(CatchUp::Live.next(Event::Step { end: GameTime(50) }), (CatchUp::Live, None));
        assert_eq!(CatchUp::Live.next(Event::FrameEnd), (CatchUp::Live, None));
        // a frame's start ends a frame whose end was skipped
        let (state, _) = CatchUp::Live.next(stalled(5000));
        let (_, ended) = state.next(stalled(9000));
        assert_eq!(ended.map(|frame| frame.clock), Some(GameTime(5000)));
    }

    #[test]
    fn a_one_shot_sound_of_a_past_step_is_stamped_with_its_lateness() {
        let (state, _) = CatchUp::Live.next(stalled(171_002));
        // before the first step: on time
        assert_eq!(state.play(Playback::Once, game()).1, None);
        let (state, _) = state.next(Event::Step { end: GameTime(156_300) });
        let (state, stamp) = state.play(Playback::Once, game());
        assert_eq!(stamp, Some(late(14_702)));
        // never a looped sound, a stopped one, or one played on another thread
        assert_eq!(state.play(Playback::Looped, game()).1, None);
        assert_eq!(state.play(Playback::Other, game()).1, None);
        assert_eq!(state.play(Playback::Once, ThreadId::made_up(8)).1, None);
        let (state, _) = state.next(Event::Step { end: GameTime(170_950) });
        let (state, stamp) = state.play(Playback::Once, game());
        assert_eq!(stamp, Some(late(52)));
        // the present step's: on time; a step past the clock: on time
        let (state, _) = state.next(Event::Step { end: GameTime(171_002) });
        assert_eq!(state.play(Playback::Once, game()).1, None);
        let (state, _) = state.next(Event::Step { end: GameTime(171_050) });
        assert_eq!(state.play(Playback::Once, game()).1, None);
        // a move that ends behind the clock (the network's, to a whole step): what plays after it is
        // no step's, on time
        let (state, _) = state.next(Event::Step { end: GameTime(170_950) });
        let (state, _) = state.next(Event::StepsDone);
        assert_eq!(state.play(Playback::Once, game()).1, None);
        let (_, ended) = state.next(Event::FrameEnd);
        assert_eq!(ended.map(|frame| (frame.steps, frame.stamped)),
                   Some((5, Stamped::Some { count: 2, least: late(52), most: late(14_702) })));
    }

    #[test]
    fn the_clock_wraps_as_the_game_s() {
        let (state, _) = CatchUp::Live.next(stalled(100));
        let (state, _) = state.next(Event::Step { end: GameTime(u32::MAX - 899) });
        assert_eq!(state.play(Playback::Once, game()).1, Some(late(1000)));
    }

    #[test]
    fn the_sound_thread_makes_what_its_order_says() {
        let side = SoundSide::NEW;
        // an order on time: every layer as the game makes it
        let (side, _) = side.next(SoundEvent::Emit(None));
        assert_eq!(side.next(SoundEvent::Layer(layer(0, 100))).1, SoundAction::Nothing);
        assert_eq!(side.next(SoundEvent::Made(layer(0, 100))).1, SoundAction::Nothing);
        // a late one: over, or started into its life
        let (side, _) = side.next(SoundEvent::Emit(Some(late(2000))));
        assert_eq!(side.next(SoundEvent::Layer(layer(0, 1500))).1, SoundAction::Unmade);
        assert_eq!(side.next(SoundEvent::Layer(layer(0, 4200))).1, SoundAction::Nothing);
        assert_eq!(side.next(SoundEvent::Made(layer(0, 4200))).1, SoundAction::StartInto(late(2000)));
        assert_eq!(side.next(SoundEvent::Made(layer(2500, 100))).1, SoundAction::StartInto(late(2000)));
        // the log off: nothing counted, nothing written
        assert_eq!(side.next(SoundEvent::Tick).0.tally, Tally::Off);
    }

    #[test]
    fn the_log_says_a_frame_once_its_orders_are_emitted() {
        let (side, _) = SoundSide::NEW.next(SoundEvent::LogOn);
        let (side, _) = side.next(SoundEvent::Emit(Some(late(2000))));
        let (side, _) = side.next(SoundEvent::Layer(layer(0, 1500)));
        let (side, _) = side.next(SoundEvent::Layer(layer(0, 4200)));
        let (side, _) = side.next(SoundEvent::Made(layer(0, 4200)));
        let (side, _) = side.next(SoundEvent::Layer(layer(2500, 100)));
        let (side, _) = side.next(SoundEvent::Made(layer(2500, 100)));
        let (side, _) = side.next(SoundEvent::Emit(None));
        let (side, _) = side.next(SoundEvent::Layer(layer(0, 100)));
        // the frame not over yet: no line, however quiet
        let (side, action) = side.next(SoundEvent::Tick);
        let (side, action2) = side.next(SoundEvent::Tick);
        assert_eq!((action, action2), (SoundAction::Nothing, SoundAction::Nothing));
        let frame = CaughtUp { clock: GameTime(171_002), gap_ms: Some(17_639), steps: 295,
                               stamped: Stamped::Some { count: 1, least: late(2000), most: late(2000) } };
        let (side, action) = side.next(SoundEvent::FrameOver(frame));
        assert_eq!(action, SoundAction::Nothing);
        // a tick more for orders still waiting, then the line
        let (side, action) = side.next(SoundEvent::Tick);
        assert_eq!(action, SoundAction::Nothing);
        let (side, action) = side.next(SoundEvent::Tick);
        let layers = Layers { orders: 1, over: 1, into: 1, sooner: 1, as_made: 1 };
        assert_eq!(action, SoundAction::Write(frame, layers));
        assert_eq!(side.tally, Tally::Idle);
        let mut text = String::new();
        report(frame, layers, |parts| {
            for piece in parts.iter().flat_map(|part| part.iter()) {
                match *piece {
                    Text(t) => text.push_str(t),
                    Dec(n) => text.push_str(&n.to_string()),
                    _ => text.push('?'),
                }
            }
        });
        assert_eq!(text, "stale sounds: a frame 17639 ms after the one before caught up to 171002 ms in 295 steps: 1 sounds \
                          played late, 2000 to 2000 ms after their step; the sound thread: 1 late orders, their layers 1 not \
                          made (over), 1 started into their sample, 1 with a shorter delay; 1 other layers made as usual");
        // a frame that stamped nothing still gets its line
        let quiet = CaughtUp { stamped: Stamped::None, ..frame };
        let (side, _) = side.next(SoundEvent::FrameOver(quiet));
        let (side, _) = side.next(SoundEvent::Tick);
        assert_eq!(side.next(SoundEvent::Tick).1, SoundAction::Write(quiet, Layers::default()));
    }

    #[test]
    fn the_switch_reads_on_or_1() {
        assert_eq!(parse(Some(b"on")), Switch::On);
        assert_eq!(parse(Some(b"ON")), Switch::On);
        assert_eq!(parse(Some(b"1")), Switch::On);
        assert_eq!(parse(Some(b"off")), Switch::Off);
        assert_eq!(parse(None), Switch::Off);
    }
}
