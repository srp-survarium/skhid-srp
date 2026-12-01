//! Patch 101: a step first made by a re-simulation is heard
//! (docs/notes/footsteps.md; the players' B20 "footsteps randomly drop out").
//!
//! The game plays a step only the first time its tick is simulated
//! (`vostok::footstep`). Another player's input reaches a game late, so his
//! ticks are simulated again with it; a step that the prediction did not
//! have then falls at an already played time and is dropped: his steps go
//! silent whenever his movement changes under lag. 0.27d0 dropped that rule
//! (its effect keeps each foot's newest step time and plays a newer one at
//! the next frame, 0x29AFA0).
//!
//! The body and HUD clips can both report the same foot at the same time,
//! and a blend between two clips (into or out of a sprint, a change of
//! direction) plays both for 0.3 s, each reporting its own contacts at its
//! own phase. Data from the retail 0.69d foot effects (0x2002B5F05,
//! 0x2002B5F43) starts the sound once. Track each foot separately: on the
//! first pass a step less than `SAME_STEP` ms after its foot's last one is
//! that contact again (an earlier one is a match clock started again). A
//! re-simulated step plays when it is within `SAME_STEP` ms of the newest
//! played time and its foot played nothing in the `SAME_STEP` ms before it:
//! the same step again (its time moved by the correction) stays single, a
//! new one is heard, and a long re-simulated window (a resync) plays only
//! each foot's newest step, not a burst of them in one frame. Nothing of the
//! simulation: the step is a sound, a decal and particles.
//!
//! And a foot step in a logic state with no foot material (movement 0: on
//! site, dead) is dropped where `on_foot_step` would read the material
//! before the boots' table (a crash in step_manager::on_step, rev71).

#![forbid(unsafe_code)]

use crate::vostok::footstep::{EventLine, Foot, Movement, MovementCue, MovementEffect, MovementSubscription, Pass, SimTime, Step, StepSource};
use crate::vostok::log::{is_power_of_ten, line, parts, Piece::*};
use crate::vostok::{Context, Flow, FootstepsOnFootMaterialExit, FootstepsOnStepGuardExit, GameCell, Lock, NoExit, Thread};

/// Two steps of one foot closer than this are one step played twice: a foot
/// steps once a cycle, about 515 ms at the quickest measured (the sprint
/// clips' 18 frames, played faster than 30 a second), and a correction moves
/// a step by the input's lateness, under that.
const SAME_STEP: i32 = 250;
/// Sound effects remembered: three player objects a player (#148), 20 to
/// 32 players a match.
const SOURCES: usize = 128;

#[derive(Clone, Copy)]
struct Played {
    source: StepSource,
    /// Each foot's newest step played.
    last: [Option<SimTime>; 2],
}

struct Steps {
    played: [Option<Played>; SOURCES],
    /// The slot a new source takes when every one is in use.
    next: usize,
}

/// Whether a step plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Play,
    Skip,
}

impl Steps {
    const EMPTY: Steps = Steps { played: [None; SOURCES], next: 0 };

    fn decide(&mut self, step: Step) -> Decision {
        let slot = self.slot(step.source);
        let last = &mut slot.last[step.foot.index()];
        let play = match step.pass {
            Pass::First => last.is_none_or(|played| !(0..SAME_STEP).contains(&step.time.since(played))),
            Pass::Again { newest } => {
                newest.since(step.time) < SAME_STEP
                    && last.is_none_or(|played| step.time.since(played) >= SAME_STEP)
            }
        };
        if play {
            *last = Some(step.time);
            Decision::Play
        } else {
            Decision::Skip
        }
    }

    /// The source's record; a source not seen takes a free slot, or the
    /// oldest taken (a player object gone).
    fn slot(&mut self, source: StepSource) -> &mut Played {
        // Entries fill in order and are only ever replaced once the table is full.
        let at = self.played.iter().position(|p| p.is_none_or(|p| p.source == source)).unwrap_or(self.next);
        if self.played[at].is_none_or(|p| p.source != source) {
            self.next = (at + 1) % SOURCES;
            self.played[at] = Some(Played { source, last: [None; 2] });
        }
        self.played[at].as_mut().expect("the slot holds this source")
    }
}

static STEPS: Lock<Steps> = Lock::new(Steps::EMPTY);
static BODY_STEPS: Lock<Steps> = Lock::new(Steps::EMPTY);

/// Native contacts on an unedited animation still emit both kinds of effect.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Contact { Combined, Audio, Body }

static CONTACT: GameCell<Contact> = GameCell::new(Contact::Combined);

impl Contact {
    fn deliver(self, pulse: &crate::vostok::footstep::MovementPulse<'_>, foot: Foot) {
        let previous = CONTACT.get(pulse.thread);
        CONTACT.set(pulse.thread, self);
        pulse.contact(foot);
        CONTACT.set(pulse.thread, previous);
    }
}

/// A visual-only event skips acquiring the material sound reference.
pub fn on_contact_sound(ctx: &mut Context<'_>) -> Flow<crate::vostok::FootstepsOnContactSoundExit> {
    if CONTACT.get(ctx.thread()) == Contact::Body {
        Flow::Exit(crate::vostok::FootstepsOnContactSoundExit::Visuals)
    } else {
        Flow::Continue
    }
}

/// A retail audio event goes straight to the native sound-reference cleanup.
pub fn on_contact_visuals(ctx: &mut Context<'_>) -> Flow<crate::vostok::FootstepsOnContactVisualsExit> {
    if CONTACT.get(ctx.thread()) == Contact::Audio {
        Flow::Exit(crate::vostok::FootstepsOnContactVisualsExit::Cleanup)
    } else {
        Flow::Continue
    }
}

/// Whether `step` plays, by the rule above, and the step kept when it does:
/// the feet's steps here, and a patch's own steps of a player (a ladder's,
/// `Step::new` with `StepSource::player`; its two `Foot`s two limbs), which a
/// re-simulated tick makes again as it makes the feet's. Its own steps'
/// source is the player, so they never meet the feet's (the effects').
pub fn decide(thread: &Thread, step: Step) -> Decision {
    STEPS.with(thread, |steps| steps.decide(step))
}

pub fn on_sprint_listen(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(sub) = MovementSubscription::listening(ctx) {
        sub.listen(crate::vostok::footsteps_on_sprint_beat_entry());
    }
    Flow::Continue
}

pub fn on_sprint_remove(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(sub) = MovementSubscription::removing(ctx) {
        sub.remove();
    }
    Flow::Continue
}

/// The movement channels' contacts: a sprint clip's own (its markers on
/// `srp_movement_audio`, domains 0..2, are nothing), and the run and crouch
/// clips' that #3019 retimed.
pub fn on_sprint_beat(effect: &MovementEffect<'_>, event: &crate::vostok::reload::AnimationEvent<'_>) -> u32 {
    if let Some(pulse) = effect.pulse(event) {
        match pulse.cue {
            MovementCue::Sprint(foot) => Contact::Combined.deliver(&pulse, foot),
            MovementCue::LeftStrafe => Contact::Audio.deliver(&pulse, Foot::Left),
            MovementCue::Audio(foot) => Contact::Audio.deliver(&pulse, foot),
            MovementCue::Body(foot) => Contact::Body.deliver(&pulse, foot),
        }
    }
    0 // keep the native subscription
}

/// on_player_sound_event's time test (`player_sound.step_guard`).
pub fn on_step_guard(ctx: &mut Context<'_>) -> Flow<FootstepsOnStepGuardExit> {
    let event = if crate::step_ground::log_on(ctx.thread()) { EventLine::at_guard(ctx) } else { None };
    let Some(step) = Step::at_guard(ctx) else {
        if let Some(event) = event {
            log_event(event, event.or_dropped("the game's test"));
        }
        return Flow::Continue;
    };
    let decision = if CONTACT.get(ctx.thread()) == Contact::Body {
        BODY_STEPS.with(ctx.thread(), |steps| steps.decide(step))
    } else {
        decide(ctx.thread(), step)
    };
    if let Some(event) = event {
        log_event(event, match decision {
            Decision::Play => event.or_dropped("plays"),
            Decision::Skip => "skipped (duplicate or old footstep)",
        });
    }
    match decision {
        Decision::Play => Flow::Exit(FootstepsOnStepGuardExit::Play),
        Decision::Skip => Flow::Exit(FootstepsOnStepGuardExit::Skip),
    }
}

/// Foot steps dropped for a state with no foot material, this run.
static NO_FOOT_MATERIAL: GameCell<u32> = GameCell::new(0);

/// on_foot_step's read of the foot material (`player_sound.foot_material`),
/// which every foot step reaches (also one of a player with no world core,
/// which the guard never sees). A state with none ends the step there: no
/// sound, decal or particles. The log says so at the 1st, 10th, 100th, ..
/// of a run.
pub fn on_foot_material(ctx: &mut Context<'_>) -> Flow<FootstepsOnFootMaterialExit> {
    let movement = Movement::at_foot_material(ctx);
    if movement.has_foot_material() {
        return Flow::Continue;
    }
    let count = NO_FOOT_MATERIAL.get(ctx.thread()).saturating_add(1);
    NO_FOOT_MATERIAL.set(ctx.thread(), count);
    if is_power_of_ten(count) {
        line(&[
            Text("footsteps: a foot step in a state with no foot material (movement "),
            Dec(movement.id()),
            Text(") dropped, "),
            Dec(count),
            Text(" this run"),
        ]);
    }
    Flow::Exit(FootstepsOnFootMaterialExit::Skip)
}

/// The step log's event line (SKHID_STEP_LOG): `step event: <whose>, domain <n> (<foot or rustle>), time <t>
/// (max <m>), movement <id>, feet <read|not read>[, not its player's]: <what>`.
fn log_event(event: EventLine, what: &'static str) {
    let movement = match event.movement {
        Some(movement) => [Text(", movement "), Dec(movement.id())],
        None => [Text(", no logic state"), Text("")],
    };
    parts(&[
        &[
            Text("step event: "),
            Text(if event.own { "own" } else { "other's" }),
            Text(", effect "),
            Hex(event.effect),
            Text(", domain "),
            Dec(u32::from(event.domain)),
            Text(match event.domain {
                0 => " (left foot)",
                1 => " (right foot)",
                _ => " (rustle)",
            }),
            Text(", time "),
            Dec(event.time),
            Text(" (max "),
            Dec(event.newest),
            Text(")"),
        ],
        &movement,
        &[
            Text(if event.feet { ", feet read" } else { ", feet not read" }),
            Text(if event.ours { "" } else { ", not its player's" }),
            Text(": "),
            Text(what),
        ],
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vostok::footstep::Foot;

    fn step(source: u32, foot: Foot, time: u32, pass: Pass) -> Step {
        Step { source: StepSource::at(source), foot, time: SimTime::at(time), pass }
    }

    /// A re-simulated step whose time is the newest played (a window's end).
    fn again(time: u32) -> Pass {
        Pass::Again { newest: SimTime::at(time) }
    }

    #[test]
    fn first_pass_plays_each_foot_once_at_its_time() {
        let mut s = Steps::EMPTY;
        // 900: the effect's address in a new match, its clock started again
        for t in [1000, 1300, 900] {
            for (source, foot) in [(1, Foot::Left), (1, Foot::Right), (2, Foot::Left)] {
                assert_eq!(s.decide(step(source, foot, t, Pass::First)), Decision::Play);
                assert_eq!(s.decide(step(source, foot, t, Pass::First)), Decision::Skip);
            }
        }
    }

    #[test]
    fn a_blend_plays_one_contact_a_foot() {
        let mut s = Steps::EMPTY;
        // the outgoing clip's contact, then the incoming clip's of the same foot
        assert_eq!(s.decide(step(1, Foot::Left, 1000, Pass::First)), Decision::Play);
        assert_eq!(s.decide(step(1, Foot::Left, 1060, Pass::First)), Decision::Skip);
        assert_eq!(s.decide(step(1, Foot::Right, 1100, Pass::First)), Decision::Play);
        assert_eq!(s.decide(step(1, Foot::Left, 1249, Pass::First)), Decision::Skip);
        // the next stride is heard
        assert_eq!(s.decide(step(1, Foot::Left, 1515, Pass::First)), Decision::Play);
    }

    #[test]
    fn resimulated_copy_stays_single() {
        let mut s = Steps::EMPTY;
        assert_eq!(s.decide(step(1, Foot::Left, 1000, Pass::First)), Decision::Play);
        // the same step again, at its time, moved later or earlier
        for t in [1000, 1100, 1249, 950, 400] {
            assert_eq!(s.decide(step(1, Foot::Left, t, again(t))), Decision::Skip, "{t}");
        }
    }

    #[test]
    fn resimulated_new_step_plays() {
        let mut s = Steps::EMPTY;
        // never played: a player who started walking under lag
        assert_eq!(s.decide(step(1, Foot::Right, 2000, again(2000))), Decision::Play);
        assert_eq!(s.decide(step(1, Foot::Right, 2000, again(2000))), Decision::Skip);
        assert_eq!(s.decide(step(1, Foot::Right, 2600, again(2600))), Decision::Play);
        // the other foot and another player are their own
        assert_eq!(s.decide(step(1, Foot::Left, 2100, again(2100))), Decision::Play);
        assert_eq!(s.decide(step(2, Foot::Right, 2100, again(2100))), Decision::Play);
    }

    #[test]
    fn full_table_reuses_the_oldest() {
        let mut s = Steps::EMPTY;
        for source in 0..SOURCES as u32 + 5 {
            assert_eq!(s.decide(step(source, Foot::Left, 1000, Pass::First)), Decision::Play);
        }
        assert_eq!(s.played.iter().flatten().count(), SOURCES);
        // the newest kept: its copy stays single
        let newest = SOURCES as u32 + 4;
        assert_eq!(s.decide(step(newest, Foot::Left, 1000, again(1000))), Decision::Skip);
    }

    #[test]
    fn long_window_plays_one_step_per_foot() {
        let mut s = Steps::EMPTY;
        // a resync re-simulates 3 s: each foot stepped every 600 ms in it
        let newest = 5000;
        let mut played = [0; 2];
        for (i, t) in (2000..=newest).step_by(300).enumerate() {
            let foot = if i % 2 == 0 { Foot::Left } else { Foot::Right };
            if s.decide(step(1, foot, t, Pass::Again { newest: SimTime::at(newest) })) == Decision::Play {
                played[foot.index()] += 1;
            }
        }
        // only the window's last 250 ms plays: the left step at 5000; the right
        // one at 4700 is 300 ms behind
        assert_eq!(played, [1, 0]);
        // a step 250 ms or more before the newest played time stays silent
        assert_eq!(s.decide(step(2, Foot::Left, 4750, again(5000))), Decision::Skip);
        assert_eq!(s.decide(step(2, Foot::Left, 4751, again(5000))), Decision::Play);
    }

    #[test]
    fn clock_wrap() {
        let mut s = Steps::EMPTY;
        assert_eq!(s.decide(step(1, Foot::Left, u32::MAX - 100, Pass::First)), Decision::Play);
        assert_eq!(s.decide(step(1, Foot::Left, 50, again(50))), Decision::Skip);
        assert_eq!(s.decide(step(1, Foot::Left, 200, again(200))), Decision::Play);
    }
}
