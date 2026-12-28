//! The mission panel's link (`docs/notes/mission_panel_link.md`): lines from the match server to the panel of a
//! player's game and lines back, in order and each once, for as long as the game is connected. The link tells the
//! panel one thing itself, that this match is a mission; every other line is the mission's.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use srp_validate::panel::{Line, Said};
use survarium::v026g::match_msgs::ServerMessage;
use survarium::v026g::lobby::PanelSpoke;
use survarium::v026g::match_msgs::panel::PanelLines;
use udp_transport::Transport;

use super::refusal_log::{self, RefusalLog};
use crate::v026g::beyond::Beyond;
use super::{Game, Stage};

/// "This match is a mission": the panel answers with its language.
const MISSION: &str = "M|";

/// The most lines that wait for one panel. All that a player should see is some fifteen lines, so a game this far
/// behind has no use for them one by one.
const WAITING: usize = 64;

/// The most lines a second that are taken from one panel, which says one for a press of a key.
const HEARD_A_SECOND: u32 = 10;

/// What a panel was told and has not been sent.
enum Waiting {
    Lines(VecDeque<String>),
    /// It missed lines, more than [`WAITING`]: it begins anew once its game takes a message again.
    Missed,
}

/// The panel of a connected game, once the game has its first world: it empties its panel as it loads.
pub(super) struct PanelLink {
    waiting: Waiting,
    /// The message on its way. One at a time: the match link keeps no order between two.
    on_its_way: Option<u64>,
    /// Optional match-clock time (ms) until which queued panel lines wait so menus/captions align with camera cuts.
    hold_until: Option<u32>,
    /// The panel's first line, its answer to [`MISSION`], at which it is told all it should show.
    answer: Option<String>,
    /// The number of the newest line the panel said.
    newest: Option<u16>,
    /// Proof that this panel spoke, for the player's mission report.
    spoke: Option<PanelSpoke>,
    /// The second that began with a line of the panel's, and the lines taken in it.
    second: Option<(Instant, u32)>,
    /// The log of the lines over [`HEARD_A_SECOND`].
    log: RefusalLog,
    /// For tests: every line the mission heard.
    #[cfg(test)]
    heard: Vec<String>,
}

/// What comes of a line the panel said.
#[derive(Debug, PartialEq, Eq)]
enum Taken {
    New,
    /// Sent again until it was acked.
    Copy,
    /// One too many in this second.
    Dropped,
}

impl PanelLink {
    fn open() -> Self {
        Self {
            waiting: Waiting::Lines(VecDeque::new()),
            on_its_way: None,
            hold_until: None,
            answer: None,
            newest: None,
            spoke: None,
            second: None,
            log: RefusalLog::default(),
            #[cfg(test)]
            heard: Vec::new(),
        }
    }

    pub(super) fn hold_until(&mut self, clock_ms: u32) {
        let later = self.hold_until.is_none_or(|prev| (clock_ms.wrapping_sub(prev) as i32) > 0);
        if later {
            self.hold_until = Some(clock_ms);
        }
    }

    fn tell(&mut self, line: Line<'_>) {
        match &mut self.waiting {
            Waiting::Lines(lines) if lines.len() < WAITING => lines.push_back(line.as_str().to_owned()),
            Waiting::Lines(_) | Waiting::Missed => self.waiting = Waiting::Missed,
        }
    }

    /// Once the game has the last message, what the panel was told goes out in one. True for a panel that missed lines
    /// and can be told again: it has to begin anew.
    pub(super) fn send(&mut self, transport: &mut Transport, clock_ms: u32) -> bool {
        if let Some(until) = self.hold_until {
            if (until.wrapping_sub(clock_ms) as i32) > 0 {
                return false;
            }
            self.hold_until = None;
        }
        if self.on_its_way.is_some_and(|serial| !transport.is_delivered(serial)) {
            return false;
        }
        let Waiting::Lines(lines) = &mut self.waiting else {
            (self.waiting, self.on_its_way) = (Waiting::Lines(VecDeque::new()), None);
            return true;
        };
        self.on_its_way = PanelLines::take(lines).and_then(|lines| {
            let message = ServerMessage::PanelLines(lines);
            // A game that is leaving takes nothing more.
            transport.send(message.id(), &message.payload()).ok()
        });
        false
    }

    fn take(&mut self, said: &Said, now: Instant) -> Taken {
        if self.newest.is_some_and(|newest| !(1..0x8000).contains(&said.number.wrapping_sub(newest))) {
            return Taken::Copy;
        }
        self.newest = Some(said.number);
        let (since, taken) = self
            .second
            .filter(|(since, _)| now.saturating_duration_since(*since) < Duration::from_secs(1))
            .unwrap_or((now, 0));
        if taken == HEARD_A_SECOND {
            return Taken::Dropped;
        }
        self.second = Some((since, taken + 1));
        self.answer.get_or_insert_with(|| said.line().to_owned());
        Taken::New
    }
}

impl Game {
    /// The panel of the player at `index`; `None` without a game that has one.
    fn panel(&mut self, index: usize) -> Option<&mut PanelLink> {
        self.peers.get_mut(index)?.as_mut()?.panel.as_mut()
    }

    /// The game at `index` has its first world: in a mission, its panel hears lines from now on.
    pub(super) fn open_panel(&mut self, index: usize) {
        if matches!(self.formed.beyond, Beyond::Mission { .. })
            && let Some(peer) = self.peers.get_mut(index).and_then(Option::as_mut)
        {
            peer.panel = Some(PanelLink::open());
            if let Some(story) = self.own.story_mut() {
                story.panel_opens(index);
            }
            self.begin_panel(index);
        }
    }

    /// The panel at `index` is empty, or has missed lines: it is told that this is a mission, and once it has answered
    /// that, the mission hears its answer again.
    pub(super) fn begin_panel(&mut self, index: usize) {
        match self.panel(index).and_then(|panel| panel.answer.clone()) {
            Some(answer) => self.hear_panel(index, &answer),
            None => self.tell_panel(index, Line::new(MISSION).expect("a line")),
        }
    }

    /// The panel at `index` has been told of a run that has ended: it is emptied, and told all anew when it answers.
    pub(super) fn begin_panel_anew(&mut self, index: usize) {
        self.tell_panel(index, Line::new(MISSION).expect("a line"));
    }

    /// Tells the panel of the player at `index` a line. Without a panel there nobody is told: one that opens is empty,
    /// and is told all it should show when it answers.
    pub(in crate::v026g) fn tell_panel(&mut self, index: usize, line: Line<'_>) {
        if let Some(panel) = self.panel(index) {
            panel.tell(line);
        }
    }

    /// Defers queued panel lines for every connected player until `clock_ms` so menus/captions land with a camera cut.
    pub(in crate::v026g) fn hold_panels_until(&mut self, clock_ms: u32) {
        for peer in self.peers.iter_mut().flatten() {
            if let Some(panel) = peer.panel.as_mut() {
                panel.hold_until(clock_ms);
            }
        }
    }

    /// Of the players who are here, the places whose panel spoke, each with its proof.
    pub(super) fn panels_that_spoke(&self) -> Vec<(usize, PanelSpoke)> {
        let here = self.peers.iter().enumerate().filter_map(|(index, peer)| {
            let peer = peer.as_ref().filter(|peer| peer.stage != Stage::Gone)?;
            Some((index, peer.panel.as_ref()?.spoke?))
        });
        here.collect()
    }

    /// The player at `index` leaves: what a mission shows him now is kept for his results.
    pub(super) fn keep_mission_page(&mut self, index: usize) {
        let spoke = self.peers.get(index).and_then(Option::as_ref).and_then(|peer| peer.panel.as_ref()?.spoke);
        if let (Some(spoke), Some(story)) = (spoke, self.own.story_mut()) {
            story.keep_page(index, spoke);
        }
    }

    /// The panel of the player at `index` says a line.
    pub(super) fn panel_said(&mut self, index: usize, said: &Said, now: Instant) {
        let id = self.id;
        let Some(session_id) = self.peers.get(index).and_then(Option::as_ref).map(|peer| peer.session_id) else {
            return;
        };
        let Some(panel) = self.panel(index) else {
            return;
        };
        match panel.take(said, now) {
            Taken::New => {
                panel.spoke = panel.spoke.or_else(|| PanelSpoke::by(session_id, said));
                self.hear_panel(index, said.line());
            }
            Taken::Copy => {}
            Taken::Dropped => {
                if let Some(unlogged) = panel.log.refuse(now) {
                    log::warn!(
                        "Match {id:#x}: the mission panel of player {index} says more than {HEARD_A_SECOND} lines a \
                         second: dropped{}",
                        refusal_log::since(unlogged)
                    );
                }
            }
        }
    }

    /// The mission hears a line of the panel at `index`, at the story's next look. At the panel's answer it tells it all it
    /// should show.
    fn hear_panel(&mut self, index: usize, line: &str) {
        #[cfg(test)]
        if let Some(panel) = self.panel(index) {
            panel.heard.push(line.to_owned());
        }
        log::debug!("Match {:#x}: the mission panel of player {index} says {line:?}", self.id);
        if let Some(story) = self.own.story_mut() {
            story.panel_says(index, line);
        }
    }

    /// For tests: what the mission heard of the panel of the player at `index`; `None` without a panel.
    #[cfg(test)]
    pub fn heard_of_panel(&self, index: usize) -> Option<&[String]> {
        Some(&self.peers[index].as_ref()?.panel.as_ref()?.heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(number: u16) -> Said {
        Said::new(number, Line::new("P 1 2").unwrap()).unwrap()
    }

    #[test]
    fn a_line_said_is_taken_once_whatever_its_first_number() {
        for first in [0, 7, u16::MAX - 1] {
            let mut link = PanelLink::open();
            let taken = [0, 0, 1, 0, 2, 1, 3]
                .map(|after: u16| link.take(&said(first.wrapping_add(after)), Instant::now()) == Taken::New);
            assert_eq!(taken, [true, false, true, false, true, false, true], "{first}");
        }
    }

    #[test]
    fn a_panel_that_says_too_much_is_taken_again_in_the_next_second() {
        let mut link = PanelLink::open();
        let start = Instant::now();
        let mut taken_at = |number: u16, ms: u64| link.take(&said(number), start + Duration::from_millis(ms));
        for number in 0..HEARD_A_SECOND as u16 {
            assert_eq!(taken_at(number, 90 * u64::from(number)), Taken::New);
        }
        assert_eq!(taken_at(10, 999), Taken::Dropped);
        assert_eq!(taken_at(11, 999), Taken::Dropped);
        assert_eq!(taken_at(12, 1_000), Taken::New);
    }

    #[test]
    fn hold_until_defers_sending_until_the_clock_reaches_the_cut() {
        let mut link = PanelLink::open();
        let mut transport = Transport::new(udp_transport::Table::Match, Instant::now());
        link.tell(Line::new("C 1").unwrap());
        link.hold_until(1_000);
        assert!(!link.send(&mut transport, 500));
        assert!(link.on_its_way.is_none(), "must stay queued before hold_until");
        assert!(!link.send(&mut transport, 999));
        assert!(link.on_its_way.is_none(), "must stay queued 1 ms before hold_until");
        assert!(!link.send(&mut transport, 1_000));
        assert!(link.hold_until.is_none(), "hold_until clears once reached");
        assert!(link.on_its_way.is_some(), "queued lines go out at hold_until");
    }
}
