//! The match server's lines to the mission panel of a player's game (0xF6; the form is `srp_validate::panel`'s,
//! `docs/notes/mission_panel_link.md`).

use std::collections::VecDeque;

use srp_validate::panel::{Lines, TO_PANEL};

/// The lines one message brings, in their order: one or more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelLines(Vec<u8>);

impl PanelLines {
    /// As many of the first `waiting` lines as one message holds, taken out of it; none of no lines.
    pub fn take(waiting: &mut VecDeque<String>) -> Option<Self> {
        let mut payload = vec![TO_PANEL];
        while let Some(line) = waiting.pop_front_if(|line| payload.len() + line.len() < Lines::MAX_PAYLOAD) {
            payload.extend_from_slice(line.as_bytes());
            payload.push(0);
        }
        (payload.len() > 1).then_some(Self(payload))
    }

    /// The offset of the first line that is none, else.
    pub fn parse(payload: &[u8]) -> Result<Self, usize> {
        Lines::parse(payload).map(|_| Self(payload.to_vec()))
    }

    pub fn payload(&self) -> &[u8] {
        &self.0
    }

    pub fn lines(&self) -> Vec<String> {
        let lines = Lines::parse(&self.0).expect("made of lines");
        lines.each().map(|line| line.to_string_lossy().into_owned()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_holds_what_fits_and_leaves_the_rest_in_order() {
        let line = |number: usize| format!("{number}{}", "x".repeat(1999));
        let mut waiting: VecDeque<String> = (0..5).map(line).collect();
        let first = PanelLines::take(&mut waiting).unwrap();
        assert!(first.payload().len() <= Lines::MAX_PAYLOAD);
        assert_eq!(first.lines(), [line(0), line(1), line(2)]);
        assert_eq!(PanelLines::parse(first.payload()), Ok(first));
        assert_eq!(PanelLines::take(&mut waiting).unwrap().lines(), [line(3), line(4)]);
        assert_eq!(PanelLines::take(&mut waiting), None);
    }

    #[test]
    fn the_last_byte_of_a_message_is_used() {
        let filling = |last: usize| VecDeque::from([2000, 2000, 2000, last].map(|len| "a".repeat(len)));
        // The first byte, and a zero byte after each line.
        let room = Lines::MAX_PAYLOAD - 1 - 3 * 2001 - 1;
        assert_eq!(PanelLines::take(&mut filling(room)).unwrap().payload().len(), Lines::MAX_PAYLOAD);
        assert_eq!(PanelLines::take(&mut filling(room + 1)).unwrap().lines().len(), 3);
    }
}
