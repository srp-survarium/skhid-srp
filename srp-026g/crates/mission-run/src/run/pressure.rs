//! The fights that go on while something holds: each keeps so many of its men in the fight, and lets one more come when one
//! is missing. Its men are a wave's, all of them held by the match from the start of the pressure.

use std::time::Duration;

use mission::condition::Condition;
use mission::story::{Pressure, Step};
use mission::Span;

use super::live::Layer;
use super::remarks::mixed;
use super::round::Playing;

/// A pressure that runs, under the number of its wave.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Running {
    /// Whose rule started it: it ends with that stage, chapter or track.
    pub of: Layer,
    keep: usize,
    holds: Condition,
    every: Option<Span>,
    /// When it started: the match holds its men once it has done the round's deeds, so it is not looked at before a later time.
    since: Duration,
    /// No man comes before it.
    next: Duration,
}

impl<'a> Playing<'a> {
    /// Gives whether it started: one that runs goes on as it did.
    pub(super) fn start_pressure(&mut self, wave: u16, pressure: &Pressure, of: Layer, at: Duration) -> bool {
        let is_new = !self.state.pressures.contains_key(&wave);
        if is_new {
            let Pressure { keep, per_player: _, holds, every } = pressure;
            let keep = usize::try_from(*keep).unwrap_or(0);
            let running = Running { of, keep, holds: holds.clone(), every: *every, since: at, next: at };
            self.state.pressures.insert(wave, running);
        }
        is_new
    }

    /// Ends the pressures whose condition no longer holds or whose men have all come, and lets one man come for each that
    /// lacks one. Asked before the story's steps: the match has then done the deeds that started them.
    pub(super) fn keep_pressures(&mut self, now: Duration) {
        let waves: Vec<u16> = self.state.pressures.keys().copied().collect();
        for wave in waves {
            let running = &self.state.pressures[&wave];
            if now <= running.since {
                continue;
            }
            let men = self.world.wave(wave);
            if !self.asked().holds(&running.holds) {
                self.end_pressure(wave);
            } else if men.held == 0 {
                self.state.pressures.remove(&wave);
            } else if men.fighting < running.keep && now >= running.next {
                let next = now.saturating_add(gap(running.every, wave, men.held));
                self.round.pressed.push(wave);
                self.state.pressures.get_mut(&wave).expect("it runs").next = next;
            }
        }
    }

    /// Whoever has not come for it yet never does.
    pub(super) fn end_pressure(&mut self, wave: u16) {
        self.state.pressures.remove(&wave);
        self.round.called_off.push(wave);
    }
}

/// How long until the next man may come: drawn between the two by the wave and the men who are left, so that a match that
/// is played again does the same.
fn gap(every: Option<Span>, wave: u16, held: usize) -> Duration {
    let Some(Span { low, high }) = every else {
        return Duration::ZERO;
    };
    let drawn = mixed((u64::from(wave) << 32) | held as u64);
    let part = drawn as f64 / u64::MAX as f64;
    Duration::from_secs_f64(low + (high - low) * part)
}

/// Whether this step starts a pressure, and which.
pub(super) fn of_step(step: &Step) -> Option<(u16, &Pressure)> {
    use mission::story::{Deed, Timing};
    match step {
        Step::Deed(Deed::Wave { wave, timing: Timing::Pressure(pressure), .. }) => Some((*wave, pressure)),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
