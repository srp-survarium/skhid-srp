//! A mission's report to one player, lobby message `0xA8` (`mission_report`,
//! `docs/notes/mission_report.md`). A game without patch 615 takes it for a premium offer, so it is
//! made only for a session whose game said that its mission panel is there.

use srp_validate::panel::Said;

use super::{ServerId, ServerMessage};

/// The two letters of the language a mission panel reads, from its first word, `L uk`.
pub fn panel_language(line: &str) -> Option<&str> {
    let code = line.strip_prefix("L ")?;
    (code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_lowercase())).then_some(code)
}

// the patch takes the id the server sends
const _: () = assert!(mission_report::MESSAGE == ServerId::MissionReport as u8);

/// Proof that the mission panel of a session's game spoke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelSpoke {
    session_id: u32,
}

impl PanelSpoke {
    /// From the panel's first word, what it said as the match server read it; None for any other line.
    pub fn by(session_id: u32, said: &Said) -> Option<Self> {
        panel_language(said.line()).map(|_| Self { session_id })
    }
}

impl ServerMessage {
    /// A mission's report, `body` as `mission_report::write` makes it, for the session `asking`:
    /// none unless that is the session whose panel spoke. The one maker of the message.
    pub fn mission_report(spoke: PanelSpoke, asking: u32, body: Vec<u8>) -> Option<Self> {
        (spoke.session_id == asking).then_some(Self { id: ServerId::MissionReport, body })
    }
}

#[cfg(test)]
mod tests {
    use srp_validate::panel::Line;

    use super::*;

    fn said(line: &str) -> Said {
        Said::new(1, Line::new(line).unwrap()).unwrap()
    }

    #[test]
    fn a_report_is_made_for_the_session_whose_panel_spoke_alone() {
        let spoke = PanelSpoke::by(7, &said("L uk")).unwrap();
        let message = ServerMessage::mission_report(spoke, 7, vec![1, 2]).unwrap();
        assert_eq!((message.id(), message.body()), (ServerId::MissionReport, &[1, 2][..]));
        assert_eq!(ServerMessage::mission_report(spoke, 8, vec![1, 2]), None);
    }

    #[test]
    fn only_the_panels_first_word_is_proof() {
        for line in ["hello", "L", "L ", "L english", "L EN", "L u1", " L uk", "P 1 2"] {
            assert_eq!(PanelSpoke::by(7, &said(line)), None, "{line:?}");
        }
    }
}
