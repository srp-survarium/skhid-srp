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
//! u8 version (2)  u8 moment (modules::Moment: a minute or ended)
//! u32 shots fired  u32 markers shown  u32 hits confirmed
//! u32 markers with no confirmed hit  u32 confirmed hits with no marker
//! u16 markers not settled yet
//! u16 kills  u16 deaths  u16 deaths with the killer killed too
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
//! - **Kills, deaths:** the world's kill events (type 0) of the player on
//!   another and of another on the player, handed sealed as the hits are.
//! - **Both died:** a death of the player within [`TRADE_MS`] of his own
//!   kill of his killer, either first: the trades, which a match that plays
//!   the trial and one that does not are compared on. Version 1 had no kills.
//!
//! The trial block is the "confirmed view" trial's own counters
//! (`docs/notes/confirmed-view-trial.md`, "What the trial counts"): its tag
//! names its version, its length is a byte ([`MAX_TRIAL`]).
//!
//! - tag 0, no bytes: no trial in this match: what every match that does
//!   not play the trial sends.
//! - tag 1, [`confirmed::SIZE`] bytes: what exe patch 324 counted in a match
//!   that plays it ([`confirmed`], which lays the bytes out).
//!
//! A game with another tag, or a block its tag's parse refuses, is refused
//! whole. A carrier holds the counts and the whole block: 15 + 32 + 255 <= 480.

pub mod confirmed;

pub use crate::input_report::When;
use crate::modules::Moment;

/// The body's bytes before the trial block's.
const FIXED: usize = 30;
/// The trial block's bytes at most: its length is a byte.
pub const MAX_TRIAL: usize = u8::MAX as usize;
/// The body's bytes at most.
pub(crate) const MAX_BODY: usize = TRIAL_AT + MAX_TRIAL;
/// This format's version.
pub const VERSION: u8 = 2;
/// A count at most: four hours of a machine gun's 20 shots a second is
/// 288 000. The game counts past it as this ("at least").
pub const MAX_COUNT: u32 = 1_000_000;
/// Kills, or deaths, at most.
pub const MAX_KILLS: u16 = 10_000;
/// A kill and a death of the two same players this near, ms, are a trade.
pub const TRADE_MS: u32 = 100;

/// The counts a match's hit registration is told in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub shots: u32,
    pub markers: u32,
    pub confirmed: u32,
    pub markers_unconfirmed: u32,
    pub confirmed_unmarked: u32,
    pub markers_unsettled: u16,
    pub kills: u16,
    pub deaths: u16,
    pub both_died: u16,
}

impl Counts {
    /// Each within [`MAX_COUNT`]; the markers' kinds no more than the markers,
    /// the confirmed hits with no marker no more than the confirmed; the
    /// kills and deaths within [`MAX_KILLS`], the trades no more than either.
    fn fits(self) -> bool {
        let Counts { shots, markers, confirmed, markers_unconfirmed, confirmed_unmarked, markers_unsettled, .. } = self;
        let Counts { kills, deaths, both_died, .. } = self;
        [shots, markers, confirmed].iter().all(|&n| n <= MAX_COUNT)
            && u64::from(markers_unconfirmed).saturating_add(u64::from(markers_unsettled)) <= u64::from(markers)
            && confirmed_unmarked <= confirmed
            && kills.max(deaths) <= MAX_KILLS
            && both_died <= kills.min(deaths)
    }
}

/// The trial's counters, by the version of its block.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trial {
    /// No trial in this match (the tag 0, no bytes).
    #[default]
    None,
    /// What the game counted in a match that plays the confirmed view (the
    /// tag 1).
    ConfirmedView(confirmed::Counters),
}

impl Trial {
    fn tag(self) -> u8 {
        match self {
            Trial::None => 0,
            Trial::ConfirmedView(_) => 1,
        }
    }

    fn write(self, out: &mut [u8]) -> Option<usize> {
        match self {
            Trial::None => Some(0),
            Trial::ConfirmedView(counters) => counters.write(out),
        }
    }

    fn parse(tag: u8, bytes: &[u8]) -> Option<Trial> {
        match (tag, bytes.len()) {
            (0, 0) => Some(Trial::None),
            (1, _) => confirmed::Counters::parse(bytes).map(Trial::ConfirmedView),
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
            .chain([c.markers_unsettled, c.kills, c.deaths, c.both_died].into_iter().flat_map(u16::to_le_bytes));
        let (head, rest) = out.split_at_mut_checked(FIXED)?;
        for (slot, byte) in head.iter_mut().zip(fixed) {
            *slot = byte;
        }
        let (block_head, block) = rest.split_first_chunk_mut::<2>()?;
        let len = self.trial.write(block)?;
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
        let mut half = || {
            let (h, after) = rest.split_first_chunk::<2>()?;
            rest = after;
            Some(u16::from_le_bytes(*h))
        };
        let (markers_unsettled, kills, deaths, both_died) = (half()?, half()?, half()?, half()?);
        let counts =
            Counts { shots, markers, confirmed, markers_unconfirmed, confirmed_unmarked, markers_unsettled, kills, deaths, both_died };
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
        Counts {
            shots: 1800,
            markers: 240,
            confirmed: 251,
            markers_unconfirmed: 9,
            confirmed_unmarked: 20,
            markers_unsettled: 1,
            kills: 14,
            deaths: 11,
            both_died: 2,
        }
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
        assert_eq!(Summary::new(When::Ended, Counts { kills: MAX_KILLS + 1, ..counts() }, Trial::None), None);
        assert_eq!(Summary::new(When::Ended, Counts { deaths: MAX_KILLS + 1, ..counts() }, Trial::None), None);
        assert_eq!(Summary::new(When::Ended, Counts { both_died: 12, ..counts() }, Trial::None), None, "more trades than deaths");
        assert_eq!(Summary::new(When::Ended, Counts { kills: 1, ..counts() }, Trial::None), None, "more trades than kills");
        let good = bytes(Summary::new(When::Ended, counts(), Trial::None).unwrap());
        let refused = |what: &str, b: Vec<u8>| assert_eq!(Carrier::parse(&b), None, "{what}");
        let mut v = good.clone();
        v[BODY] = 1;
        refused("version 1", v);
        let mut loaded = good.clone();
        loaded[BODY + 1] = 0;
        refused("moment loaded", loaded);
        // a trial block of a version this format does not know, with its bytes
        let mut trial = good.clone();
        trial[BODY + FIXED] = 2;
        trial[BODY + FIXED + 1] = 4;
        trial.extend([1, 2, 3, 4]);
        assert_eq!(carrier_len(&trial), Some(trial.len()));
        refused("trial tag 2", trial);
        // tag none with bytes, a block past its most
        let mut stray = good.clone();
        stray[BODY + FIXED + 1] = 1;
        stray.push(0);
        refused("none with a byte", stray);
        // the whole block's room fits a carrier, and the confirmed view's counters fill it
        const { assert!(BODY + MAX_BODY <= MAX_SIZE && confirmed::SIZE <= MAX_TRIAL) };
        refused("short", good[..good.len() - 1].to_vec());
        assert!((0..good.len()).all(|cut| carrier_len(&good[..cut]).is_none()));
    }

    #[test]
    fn a_report_without_a_trial_is_these_bytes() {
        // the carrier's magic, match, kind 8, part 0 of 1; version 2, ended; the counts; the kills;
        // the block "none". Revision 92's exe sent version 1: these bytes without the kills' six.
        let pinned: [u8; BODY + FIXED + 2] = [
            255, 255, 255, 255, 255, 255, 3, 0, 0x0d, 0xf0, 0xad, 0x0b, 8, 0, 1, //
            2, 1, 0x08, 0x07, 0, 0, 240, 0, 0, 0, 251, 0, 0, 0, 9, 0, 0, 0, 20, 0, 0, 0, 1, 0, //
            14, 0, 11, 0, 2, 0, //
            0, 0,
        ];
        assert_eq!(bytes(Summary::new(When::Ended, counts(), Trial::None).unwrap()), pinned);
    }

    #[test]
    fn the_confirmed_views_counters_round_trip_and_a_broken_block_refuses_the_report() {
        let counters = confirmed::tests::counted();
        let summary = Summary::new(When::Ended, counts(), Trial::ConfirmedView(counters)).unwrap();
        let b = bytes(summary);
        assert_eq!(b.len(), BODY + FIXED + 2 + confirmed::SIZE);
        assert!(b.len() <= MAX_SIZE);
        assert_eq!((b[BODY + FIXED], b[BODY + FIXED + 1]), (1, 254));
        assert_eq!(carrier_len(&b), Some(b.len()));
        assert_eq!(Carrier::parse(&b).map(|carrier| carrier.body), Some(Body::Hits(summary)));
        assert_eq!(summary.trial(), Trial::ConfirmedView(counters));
        // a tick under the final place in a block with no tick shown: the whole report
        let empty = Summary::new(When::Ended, counts(), Trial::ConfirmedView(confirmed::Counters::EMPTY)).unwrap();
        let mut broken = bytes(empty);
        assert_eq!(Carrier::parse(&broken).map(|carrier| carrier.body), Some(Body::Hits(empty)));
        broken[BODY + FIXED + 2 + 97] = 1;
        assert_eq!(Carrier::parse(&broken), None);
        // the tag with another length
        let mut cut = b.clone();
        cut[BODY + FIXED + 1] = 253;
        cut.pop();
        assert_eq!(carrier_len(&cut), Some(cut.len()));
        assert_eq!(Carrier::parse(&cut), None);
        let mut none = b;
        none[BODY + FIXED] = 0;
        assert_eq!(Carrier::parse(&none), None, "the tag none with a block's bytes");
    }
}
