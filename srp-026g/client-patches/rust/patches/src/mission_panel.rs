//! Patch 601: the mission panel's link in the game (`docs/notes/mission_panel_link.md`). The match server
//! tells the panel lines (0xF6, `srp_validate::panel`), and the panel says some back:
//!
//! - a message with lines goes no further than the dispatch: each line, in its order, to the hud movie's
//!   `root.mission_line`;
//! - the movie's `ExternalInterface.call("srp_mission_line", line)` is a line back, sent at the next frame as a client
//!   report.
//!
//! What a line means is the server's and the movie's. Nothing the game simulates or hashes changes.
#![forbid(unsafe_code)]

use core::ffi::CStr;

use srp_validate::panel::{Line, Said};
use srp_validate::report::Report;

use crate::vostok::log::{self, Piece::Text};
use crate::vostok::match_message::Message;
use crate::vostok::packet_recovery::Connection;
use crate::vostok::{Context, Flow, GameCell, HudCall, MissionPanelOnHudCallExit, MissionPanelOnMessageExit, NoExit};

/// The hud movie's function that takes a line, one a call.
const TELL: &CStr = c"root.mission_line";
/// The hud movie's call that says one.
const SAY: &[u8] = b"srp_mission_line";

/// What the panel says, on its way to the match server.
#[derive(Clone, Copy)]
struct Sayings {
    /// The number of the next line. It goes on from match to match: a server takes a connection's first as it is.
    next: u16,
    /// The line that waits for its frame, or for room in the packet pool. The panel says one thing and waits for the
    /// server's words, so there is never a second.
    waiting: Option<Said>,
}

impl Sayings {
    const NONE: Sayings = Sayings { next: 0, waiting: None };

    /// With `line` said; `None` while another waits, or when no panel may say this one.
    fn say(self, line: &str) -> Option<Sayings> {
        if self.waiting.is_some() {
            return None;
        }
        let said = Said::new(self.next, Line::new(line)?)?;
        Some(Sayings { next: self.next.wrapping_add(1), waiting: Some(said) })
    }

    /// With nothing waiting.
    fn sent(self) -> Sayings {
        Sayings { waiting: None, ..self }
    }
}

static SAYINGS: GameCell<Sayings> = GameCell::new(Sayings::NONE);

/// A message at the dispatch, its form checked before (patch 114).
pub fn on_message(ctx: &mut Context<'_>) -> Flow<MissionPanelOnMessageExit> {
    let Some(message) = Message::at_dispatch(ctx) else { return Flow::Continue };
    let Some(lines) = message.panel_lines() else { return Flow::Continue };
    let hud = message.hud_movie();
    for line in lines.each() {
        let lost = match &hud {
            None => "there is no hud yet",
            Some(hud) if !hud.invoke_text(TELL, line) => "the hud has no root.mission_line",
            Some(_) => continue,
        };
        log::refusal(ctx.thread(), &[Text("mission_panel: a line is lost: "), Text(lost)]);
    }
    message.discard();
    Flow::Exit(MissionPanelOnMessageExit::Refused)
}

/// Every call of the hud movie: the panel's.
pub fn on_hud_call(ctx: &mut Context<'_>) -> Flow<MissionPanelOnHudCallExit> {
    let Some(call) = HudCall::at(ctx) else { return Flow::Continue };
    if call.method().to_bytes() != SAY {
        return Flow::Continue;
    }
    let line = call.string_argument(0).and_then(|line| line.to_str().ok());
    match line.and_then(|line| SAYINGS.get(call.thread()).say(line)) {
        Some(sayings) => SAYINGS.set(call.thread(), sayings),
        None => log::refusal(call.thread(), &[Text("mission_panel: a line of the panel not sent (no line, or one waits)")]),
    }
    Flow::Exit(MissionPanelOnHudCallExit::Done)
}

/// The match closes on the game: what its panel said and has not been sent goes with it.
pub fn on_close(ctx: &mut Context<'_>) -> Flow<NoExit> {
    SAYINGS.set(ctx.thread(), SAYINGS.get(ctx.thread()).sent());
    Flow::Continue
}

/// Each frame: what the panel said goes to the match server. Without one there is nobody to tell.
pub fn on_frame(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let sayings = SAYINGS.get(ctx.thread());
    let Some(said) = sayings.waiting else { return Flow::Continue };
    let done = Connection::at_game_tick(ctx).is_none_or(|connection| connection.tell(&Report::Panel(said)));
    if done {
        SAYINGS.set(ctx.thread(), sayings.sent());
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_numbered_and_one_waits_at_a_time() {
        let first = Sayings::NONE.say("L uk").unwrap();
        assert_eq!(first.waiting.map(|said| said.number), Some(0));
        assert!(first.say("P 1 2").is_none(), "one waits");
        let second = first.sent().say("P 1 2").unwrap();
        assert_eq!(second.waiting.as_ref().map(|said| (said.number, said.line())), Some((1, "P 1 2")));
        assert!(Sayings::NONE.say("").is_none(), "no line");
    }
}
