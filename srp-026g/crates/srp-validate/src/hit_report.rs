//! Client-report kind 8: a match's hit registration, as one player's game
//! saw it (client patch 286, `docs/notes/perf-readout.md`, "Hit
//! registration"): what its player fired, the hit markers it showed, the hits
//! its simulation confirmed, and where the two disagreed. Sent as the
//! performance summary is: cumulative, once a minute while the match's link
//! is up and once more at its close, by a game whose player ticked the
//! launcher's "Measure performance". The server keeps a connection's newest
//! and logs it once.
//!
//! ```text
//! u8 version (1)  u8 moment (modules::Moment: a minute or ended)
//! u32 shots fired  u32 markers shown  u32 hits confirmed
//! u32 markers with no confirmed hit  u32 confirmed hits with no marker
//! u16 markers not settled yet
//! u8 trial block's tag (0: none)  u8 its length  its bytes
//! ```
//! Little-endian.
//!
//! - **Shots fired:** the player's bullets the simulation emitted, one a
//!   fire time (a shotgun's pellets are one shot; a re-simulation emits the
//!   same shot again, at the same time).
//! - **Markers shown:** the white hit markers the hud was told to draw for a
//!   hit of the player's (after patch 167's rule for walls).
//! - **Hits confirmed:** the player's hits on another player in the world
//!   once it is past the event horizon (500 ms; the world the server hashes
//!   and that no late input can change): the game's own hit events (type 2,
//!   0x2DA06A) as the hud's walker hands them sealed.
//! - **A marker with no confirmed hit:** none of the hits it showed was
//!   confirmed by the time its own hit was sealed; **not settled:** its hit
//!   is not sealed yet at the report's moment.
//! - **A confirmed hit with no marker:** a sealed hit no marker showed (one
//!   first made by a re-simulation, a hit through a wall).
//!
//! The trial block is the room the coming "confirmed view" trial's own
//! counters take (`docs/notes/confirmed-view-trial.md`, "What the trial
//! counts"; exe patch 324 fills them): its tag names its version. Only "none"
//! is defined: a game with another tag is refused until this format knows
//! it. Sized for them ([`MAX_TRIAL`], the length a byte): 224 bytes as the
//! design stands,
//!
//! ```text
//! shown against final, 4 classes (jump or fall, reversal, abrupt stop, the rest):
//!   6 x u32 cm bins (2, 5, 10, 20, 40, over)  u32 cm sum  u16 cm greatest      4 x 30 = 120
//! shown from a place that later moved: u32 count  u32 cm sum                            8
//! rewound hits, the player shooting and the player hit apart:
//!   u32 count  u32 age ms sum  u16 age greatest  6 x u32 cm bins  u32 cm sum
//!   u16 cm greatest  u32 behind cover                                         2 x 44 = 88
//! markers with no kept hit of that bullet, kept hits with no marker: 2 x u32           8
//! ```
//!
//! and a carrier holds the counts and the whole block: 15 + 26 + 255 <= 480.

pub use crate::input_report::When;
use crate::modules::Moment;

/// The body's bytes before the trial block's.
const FIXED: usize = 24;
/// The trial block's bytes at most: its length is a byte.
pub const MAX_TRIAL: usize = u8::MAX as usize;
/// The body's bytes at most.
pub(crate) const MAX_BODY: usize = TRIAL_AT + MAX_TRIAL;
/// This format's version.
pub const VERSION: u8 = 1;
/// A count at most: four hours of a machine gun's 20 shots a second is
/// 288 000. The game counts past it as this ("at least").
pub const MAX_COUNT: u32 = 1_000_000;

/// The counts a match's hit registration is told in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub shots: u32,
    pub markers: u32,
    pub confirmed: u32,
    pub markers_unconfirmed: u32,
    pub confirmed_unmarked: u32,
    pub markers_unsettled: u16,
}

impl Counts {
    /// Each within [`MAX_COUNT`]; the markers' kinds no more than the markers,
    /// the confirmed hits with no marker no more than the confirmed.
    fn fits(self) -> bool {
        let Counts { shots, markers, confirmed, markers_unconfirmed, confirmed_unmarked, markers_unsettled } = self;
        [shots, markers, confirmed].iter().all(|&n| n <= MAX_COUNT)
            && u64::from(markers_unconfirmed).saturating_add(u64::from(markers_unsettled)) <= u64::from(markers)
            && confirmed_unmarked <= confirmed
    }
}

/// The trial's counters, by the version of its block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trial {
    /// No trial in this match (the tag 0, no bytes).
    #[default]
    None,
}

impl Trial {
    fn tag(self) -> u8 {
        match self {
            Trial::None => 0,
        }
    }

    fn write(self, _out: &mut [u8]) -> usize {
        match self {
            Trial::None => 0,
        }
    }

    fn parse(tag: u8, bytes: &[u8]) -> Option<Trial> {
        match (tag, bytes.len()) {
            (0, 0) => Some(Trial::None),
            _ => None,
        }
    }
}

/// A match's hit registration at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Summary {
    moment: When,
    counts: Counts,
    trial: Trial,
}

impl Summary {
    pub fn new(moment: When, counts: Counts, trial: Trial) -> Option<Summary> {
        counts.fits().then_some(Summary { moment, counts, trial })
    }

    pub fn moment(&self) -> When {
        self.moment
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    pub fn trial(&self) -> Trial {
        self.trial
    }

    pub(crate) fn write(&self, body: &mut [u8]) -> Option<usize> {
        let out = body.get_mut(..MAX_BODY)?;
        let c = self.counts;
        let words = [c.shots, c.markers, c.confirmed, c.markers_unconfirmed, c.confirmed_unmarked];
        let fixed = [VERSION, self.moment.wire().byte()]
            .into_iter()
            .chain(words.into_iter().flat_map(u32::to_le_bytes))
            .chain(c.markers_unsettled.to_le_bytes());
        let (head, rest) = out.split_at_mut_checked(FIXED)?;
        for (slot, byte) in head.iter_mut().zip(fixed) {
            *slot = byte;
        }
        let (block_head, block) = rest.split_first_chunk_mut::<2>()?;
        let len = self.trial.write(block);
        *block_head = [self.trial.tag(), u8::try_from(len).ok()?];
        TRIAL_AT.checked_add(len)
    }

    /// Exactly a summary of this version, every field within its bounds.
    pub(crate) fn parse(body: &[u8]) -> Option<Summary> {
        if body.len() != body_len(body)? {
            return None;
        }
        let (&[version, moment], rest) = body.split_first_chunk::<2>()?;
        if version != VERSION {
            return None;
        }
        let moment = match Moment::of(moment) {
            Moment::Minute(minute) => When::Minute(minute),
            Moment::Ended => When::Ended,
            Moment::Loaded => return None,
        };
        let mut rest = rest;
        let mut word = || {
            let (w, after) = rest.split_first_chunk::<4>()?;
            rest = after;
            Some(u32::from_le_bytes(*w))
        };
        let (shots, markers, confirmed, markers_unconfirmed, confirmed_unmarked) =
            (word()?, word()?, word()?, word()?, word()?);
        let (unsettled, rest) = rest.split_first_chunk::<2>()?;
        let counts =
            Counts { shots, markers, confirmed, markers_unconfirmed, confirmed_unmarked, markers_unsettled: u16::from_le_bytes(*unsettled) };
        let (&[tag, _len], block) = rest.split_first_chunk::<2>()?;
        let trial = Trial::parse(tag, block)?;
        Summary::new(moment, counts, trial)
    }
}

/// Where the trial block's tag and length are, and its bytes.
const LEN_AT: usize = FIXED + 1;
const TRIAL_AT: usize = FIXED + 2;

/// The body's length from its start: the fixed part, the trial block's tag
/// and length, and its bytes (at most [`MAX_TRIAL`]).
pub(crate) fn body_len(body: &[u8]) -> Option<usize> {
    let len = usize::from(*body.get(LEN_AT)?);
    (len <= MAX_TRIAL).then_some(TRIAL_AT.checked_add(len)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::Minute;
    use crate::report::{Body, Carrier, MAX_SIZE, Report, carrier_len};
    use std::vec::Vec;

    fn counts() -> Counts {
        Counts { shots: 1800, markers: 240, confirmed: 251, markers_unconfirmed: 9, confirmed_unmarked: 20, markers_unsettled: 1 }
    }

    fn bytes(summary: Summary) -> Vec<u8> {
        let (bytes, len) = Report::Hits(summary).part(0x0bad_f00d, 0).unwrap();
        bytes[..len].to_vec()
    }

    /// The carrier's body (past the report's header).
    const BODY: usize = 15;

    #[test]
    fn a_summary_round_trips_with_its_moment_in_its_key() {
        for moment in [When::Minute(Minute::FIRST), When::Ended] {
            let summary = Summary::new(moment, counts(), Trial::None).unwrap();
            let b = bytes(summary);
            assert_eq!(b.len(), BODY + FIXED + 2);
            assert!(b.len() <= MAX_SIZE);
            assert_eq!(carrier_len(&b), Some(b.len()));
            let carrier = Carrier::parse(&b).unwrap();
            assert_eq!(carrier.body, Body::Hits(summary));
            assert_eq!(carrier.key(), (8, moment.wire().byte(), 0));
        }
    }

    #[test]
    fn out_of_bounds_or_unknown_trial_is_refused() {
        assert_eq!(Summary::new(When::Ended, Counts { shots: MAX_COUNT + 1, ..counts() }, Trial::None), None);
        assert_eq!(Summary::new(When::Ended, Counts { markers_unconfirmed: 240, ..counts() }, Trial::None), None);
        assert_eq!(Summary::new(When::Ended, Counts { confirmed_unmarked: 252, ..counts() }, Trial::None), None);
        let good = bytes(Summary::new(When::Ended, counts(), Trial::None).unwrap());
        let refused = |what: &str, b: Vec<u8>| assert_eq!(Carrier::parse(&b), None, "{what}");
        let mut v = good.clone();
        v[BODY] = 2;
        refused("version 2", v);
        let mut loaded = good.clone();
        loaded[BODY + 1] = 0;
        refused("moment loaded", loaded);
        // a trial block of a version this format does not know, with its bytes
        let mut trial = good.clone();
        trial[BODY + FIXED] = 1;
        trial[BODY + FIXED + 1] = 4;
        trial.extend([1, 2, 3, 4]);
        assert_eq!(carrier_len(&trial), Some(trial.len()));
        refused("trial tag 1", trial);
        // tag none with bytes, a block past its most
        let mut stray = good.clone();
        stray[BODY + FIXED + 1] = 1;
        stray.push(0);
        refused("none with a byte", stray);
        // the whole block's room fits a carrier: the trial's design needs 224 bytes
        const { assert!(BODY + MAX_BODY <= MAX_SIZE && MAX_TRIAL >= 224) };
        refused("short", good[..good.len() - 1].to_vec());
        assert!((0..good.len()).all(|cut| carrier_len(&good[..cut]).is_none()));
    }
}
