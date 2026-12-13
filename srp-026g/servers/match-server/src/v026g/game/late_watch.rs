//! What a bound on late inputs would do, measured and not done
//! (`docs/notes/clocks_and_late_inputs.md`, section 4 and step 3 of its
//! section 9).
//!
//! Today an input is relayed at its own tick while it is within the reach
//! of every other game's history (`Game::late_relay_reach`): 300 ms and
//! more behind the match clock. The bound proposed there gives each game
//! an allowance made of its own pings; an input past it would be moved to
//! the first tick inside the allowance, where its owner's game can take
//! that, and refused where it cannot.
//!
//! Nothing here changes what a game is sent. Each input is counted against
//! its game's allowance, with what the bound would have done with it, so
//! that live matches can size the bound before it acts. The counts go to
//! the server's log and the match's recording.

#![forbid(unsafe_code)]

use std::collections::VecDeque;

/// The fixed part of an allowance: a slow frame of the game and what the
/// clock's tolerance leaves open.
const FIXED_MS: u32 = 60;
/// No allowance is under this: a moved input must sit on a tick its owner's
/// game has left behind (`place`), which the first tick inside a shorter
/// allowance is not.
pub(super) const FLOOR_MS: u32 = 100;
/// ... and none over this: the longest way an input may take and still
/// land at its tick.
pub(super) const MOST_MS: u32 = 150;
/// A game's history: an input this far behind its owner's clock can be
/// neither taken back nor moved by its game any more (`discard_input`
/// 0x27D820 and `move_input` 0x27D2D0 refuse it: "cannot find game
/// state"), so whatever the server answers, that game is out of step and
/// is resynced. The bound does not change that.
const HISTORY_MS: u32 = 500;
/// How far past its allowance an input came: under 25, 50, 100, 200 ms,
/// and more.
const PAST_STEPS_MS: [u32; 4] = [25, 50, 100, 200];

/// How late an input of a game may reach the server and still land at its
/// own tick, by the proposed bound: half its usual round trip (the way
/// up), half the spread of its round trips (the 90th percentile less the
/// shortest), and [`FIXED_MS`]; from [`FLOOR_MS`] to [`MOST_MS`]. Made of
/// the pings alone: a game does not raise it by sending its inputs late.
/// `last` stands in while no round trip is kept.
pub(super) fn allowance(round_trips: &VecDeque<u32>, last: u32) -> u32 {
    let mut sorted: Vec<u32> = round_trips.iter().copied().collect();
    if sorted.is_empty() {
        sorted.push(last);
    }
    sorted.sort_unstable();
    let usual = sorted[sorted.len() / 2];
    let slow = sorted[(sorted.len() * 9 / 10).saturating_sub(1)];
    let spread = slow.saturating_sub(sorted[0]);
    (usual / 2 + spread / 2 + FIXED_MS).clamp(FLOOR_MS, MOST_MS)
}

/// What the bound would have done with an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Would {
    /// Within the allowance: relayed at its tick.
    Keep,
    /// Past it: moved to this tick.
    Move(u32),
    /// Past it, and no tick its owner's game could take it at: refused.
    Refuse,
}

/// One game's inputs against its allowance.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Tally {
    /// Inputs looked at.
    pub inputs: u32,
    /// Of them, past the allowance ...
    pub past: u32,
    /// ... while the game's clock was known to be behind the match clock
    /// by more than the clock's tolerance (it had just entered): late by
    /// its clock, not by its line.
    pub past_clock_behind: u32,
    pub would_move: u32,
    pub would_refuse: u32,
    /// ... and of them, [`HISTORY_MS`] and more behind the match clock:
    /// past what their game can take back or move.
    pub past_history: u32,
    /// How far past: by [`PAST_STEPS_MS`], the last for more.
    pub past_by: [u32; 5],
    /// The most an input was behind the match clock, ms.
    pub worst_ms: u32,
    /// The least and the most its allowance was when an input came.
    pub allowance: Option<(u32, u32)>,
}

/// One game's watch: its tally, and where its inputs would sit had the
/// bound acted (the time each was made for, the time the others would have
/// it at), which the next input's verdict goes by.
#[derive(Clone, Debug, Default)]
pub(super) struct Watch {
    pub would_be: VecDeque<(u32, u32)>,
    pub tally: Tally,
}

impl Watch {
    /// An input made for `time` came `late_ms` behind the match clock,
    /// with the game's allowance at `allowance`; the bound would have done
    /// `would` with it. `clock_behind`: its game's clock was known to be
    /// behind.
    pub fn input(&mut self, time: u32, late_ms: u32, allowance: u32, would: Would, clock_behind: bool) {
        let tally = &mut self.tally;
        tally.inputs += 1;
        tally.worst_ms = tally.worst_ms.max(late_ms);
        tally.allowance = Some(match tally.allowance {
            Some((least, most)) => (least.min(allowance), most.max(allowance)),
            None => (allowance, allowance),
        });
        match would {
            Would::Keep => self.would_be.push_back((time, time)),
            Would::Move(to) => {
                tally.would_move += 1;
                self.would_be.push_back((time, to));
            }
            Would::Refuse => tally.would_refuse += 1,
        }
        if would != Would::Keep {
            tally.past += 1;
            tally.past_clock_behind += u32::from(clock_behind);
            tally.past_history += u32::from(late_ms >= HISTORY_MS);
            let by = late_ms.saturating_sub(allowance);
            let step = PAST_STEPS_MS
                .iter()
                .position(|under| by < *under)
                .unwrap_or(PAST_STEPS_MS.len());
            tally.past_by[step] += 1;
        }
    }
}

impl Tally {
    /// For the server's log.
    pub fn summary(&self) -> String {
        let Some((least, most)) = self.allowance else {
            return "no input measured against a late-input bound".to_owned();
        };
        format!(
            "against a late-input bound (measured, not applied; allowance {least} to {most} ms): {} of {} \
             inputs past it ({} while its clock was behind), {} would be moved, {} refused, {} of them \
             past its game's history ({HISTORY_MS} ms: a resync whatever is answered); past it by \
             under 25 / 50 / 100 / 200 ms and more: {} / {} / {} / {} / {}; the latest {} ms",
            self.past,
            self.inputs,
            self.past_clock_behind,
            self.would_move,
            self.would_refuse,
            self.past_history,
            self.past_by[0],
            self.past_by[1],
            self.past_by[2],
            self.past_by[3],
            self.past_by[4],
            self.worst_ms
        )
    }

    /// For the match's recording.
    pub fn note(&self, place: usize) -> serde_json::Value {
        serde_json::json!({
            "place": place,
            "inputs": self.inputs,
            "past": self.past,
            "past_clock_behind": self.past_clock_behind,
            "would_move": self.would_move,
            "would_refuse": self.would_refuse,
            "past_history": self.past_history,
            "past_by_ms": { "25": self.past_by[0], "50": self.past_by[1], "100": self.past_by[2],
                            "200": self.past_by[3], "more": self.past_by[4] },
            "worst_ms": self.worst_ms,
            "allowance_ms": self.allowance.map(|(least, most)| [least, most]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(round_trips: &[u32]) -> u32 {
        allowance(&round_trips.iter().copied().collect(), 0)
    }

    #[test]
    fn an_allowance_is_made_of_the_pings_between_its_floor_and_its_most() {
        // A near game: 10 ms up and 60 ms, under the floor.
        assert_eq!(of(&[20; 32]), 100);
        // 100 ms of round trip: 50 + 60.
        assert_eq!(of(&[100; 32]), 110);
        // An uneven line: half of what its slow round trips take longer.
        let mut uneven = [100; 32];
        uneven[..6].fill(140);
        assert_eq!(of(&uneven), 130);
        // One slow round trip in 32 is not its spread.
        let mut spiked = [100; 32];
        spiked[3] = 900;
        assert_eq!(of(&spiked), 110);
        // A far game: the most.
        assert_eq!(of(&[250; 32]), 150);
        // No round trip kept yet: the last one.
        assert_eq!(allowance(&VecDeque::new(), 120), 120);
    }

    #[test]
    fn a_watch_counts_what_the_bound_would_have_done() {
        let mut watch = Watch::default();
        assert_eq!(watch.tally.summary(), "no input measured against a late-input bound");
        watch.input(1_000, 40, 110, Would::Keep, false);
        watch.input(1_050, 130, 110, Would::Move(1_100), false);
        watch.input(1_100, 400, 120, Would::Refuse, true);
        watch.input(1_150, 650, 120, Would::Refuse, false);
        let tally = &watch.tally;
        assert_eq!((tally.inputs, tally.past, tally.past_clock_behind), (4, 3, 1));
        assert_eq!((tally.would_move, tally.would_refuse), (1, 2));
        // 650 ms behind: past what its game can take back.
        assert_eq!(tally.past_history, 1);
        // 20 ms, 280 ms and 530 ms past.
        assert_eq!(tally.past_by, [1, 0, 0, 0, 2]);
        assert_eq!(tally.worst_ms, 650);
        assert_eq!(tally.allowance, Some((110, 120)));
        // Where its inputs would sit: the refused one nowhere.
        assert_eq!(watch.would_be, [(1_000, 1_000), (1_050, 1_100)]);
        assert!(tally.summary().contains("3 of 4 inputs past it (1 while its clock was behind)"));
        assert_eq!(tally.note(4)["past_by_ms"]["more"], 2);
        assert_eq!(tally.note(4)["past_history"], 1);
    }
}
