//! The confirmed-view trial's block of a player's state
//! (`confirmed-view-trial.md`, "What is in a world"): the tag 0x57, then
//! `rewind::Record`'s 73 bytes (its layout in the crate), no length prefix.
//! It comes right after `m_respawn_disabled`, first of the blocks our patches
//! add (the observer turn's record, the carry snapshot, the second sights, the
//! shared Spring move), and the match's rule decides it: every state of a
//! match whose static info has the entry `{13, 2, cap, forward}`, the dead's
//! too, carries it; no state of any other match does.
use super::inventory::{Fault, short};
use crate::Reason;
use crate::reader::Reader;
use rewind::{Record, Time, View};

/// The block's first byte: the record's tag (0x53..=0x56 are the shared
/// Spring move's and the observer turn's, 2 the carry snapshot's version).
pub(super) const TAG: u8 = Record::TAG;

/// A place's record of the confirmed view: its player's ring of grid places
/// and the age in force for his shots, as a world of the match holds them.
#[derive(Clone, Copy, Debug)]
pub struct ConfirmedView(Record);

impl ConfirmedView {
    pub fn record(self) -> Record {
        self.0
    }

    /// The block at `reader`'s cursor (after `m_respawn_disabled`) in a
    /// match of `view`, of a world at `now`: the record in a confirmed-view
    /// match, nothing in any other; the reader past it.
    pub(super) fn read(reader: &mut Reader<'_>, view: View, now: u32) -> Result<Option<ConfirmedView>, Fault> {
        let at = reader.at();
        let tagged = reader.rest().first() == Some(&TAG);
        match (view, tagged) {
            (View::Present, false) => Ok(None),
            (View::Present, true) => Err((at, Reason::TailConfirmedViewOutside)),
            (View::Confirmed(_), false) => Err((at, Reason::TailNoConfirmedView)),
            (View::Confirmed(_), true) => {
                reader.skip(1).map_err(short)?;
                let record = reader.array::<{ Record::SIZE }>().map_err(short)?;
                Record::decode(&record, Time(now))
                    .map(|record| Some(ConfirmedView(record)))
                    .map_err(|fault| (at.saturating_add(1), Reason::TailConfirmedView(fault)))
            }
        }
    }
}

/// Equal when their bytes are: the record's places are the game's floats,
/// kept bit for bit.
impl PartialEq for ConfirmedView {
    fn eq(&self, other: &Self) -> bool {
        self.0.encode() == other.0.encode()
    }
}

impl Eq for ConfirmedView {}
