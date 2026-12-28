//! Patch 174: the engine's log, and so the console (it shows that file),
//! without the engine's lines that tell a player or a bug report nothing
//! (the owner, 2026-11-21: "what about console having million garbage
//! lines?"). At log_message's start (`logging.message`) a line of a format
//! below is not written; every other line is, as before. Each is native, at
//! every start, match or connection, and has no cause the game data or the
//! server could take away:
//! - the lobby menu's "Unknown Client status received" for every 98 and 9B,
//!   messages it has no work for (lobby.md: the client's own flaw);
//! - the renderer's list of every display mode of every monitor;
//! - "atmosphere recalculated (...)" at each scene and weather change;
//! - "QOS_CONTROLLER ENABLED" at each connection;
//! - "Console command [..] not found for options_item": the stock options no
//!   variable backs (the main menu greys them);
//! - "<file>, new id = N", an error for a baked texture loaded from its
//!   folder, the cache's hit (patch 70);
//! - "cook of '' [quid N][class 107] failed": the camouflage baker's type
//!   query for a type it bakes nothing for asks with no name and fails at
//!   once, one or two a baked surface (client_patch.md, patch 70). A failed
//!   cook of anything else is written;
//! - Scaleform's "Missing \"<font>\" glyph '<c>' (0x<code>) in \"<field>\""
//!   after its first time: Scaleform writes it at every layout of a text
//!   with a letter its font has not, every frame for a player's name over
//!   his head that moves (a name may hold any letter; its own once-a-text
//!   flag does not hold over a layout), five console lines a frame for good.
//!   Each font, letter and field is written once (the last 256 kept);
//! - "cook(before erasing)", an error: the grass cook's trace, written with
//!   no condition for every grass world it makes (each map load, a lobby
//!   scene with grass). 0.30a3's grass cook no longer has it.
//!
//! One line is told what it is about: "cook of '' [quid N][class 108] failed", the bake of a
//! part's or a weapon's camouflage none of whose textures could be made (its surface has no
//! `_aoac`, say), says which: ` (camouflage bake of <its files' name>)`. It stays a warning.
//!
//! And two lines the engine writes as errors for its ordinary work are
//! written as information (the owner, 2026-12-22: "why there is still red in
//! console"; the console draws an error red):
//! - "network_client::close_current_match [disconnected_by_initiator]": the
//!   player left the match from the menu. A lost connection's and an expired
//!   message's (the same line with their names) stay errors;
//! - "--initiating_disconnection": the game closes its match link, at every
//!   match's end, left or played out.

#![forbid(unsafe_code)]

use crate::vostok::baker;
use crate::vostok::crc32;
use crate::vostok::game_log::{self, Line};
use crate::vostok::{Context, Flow, Lock, NoExit, QuietLogOnMessageExit};

/// The missing glyphs written, by their line's CRC-32 (any thread logs).
static WRITTEN: Lock<Written> = Lock::new(Written { lines: [None; WRITTEN_LINES], next: 0 });

/// The bake [`on_none_baked`] saw fail, until its line is written.
static NONE_BAKED: Lock<Option<BakeName>> = Lock::new(None);

/// `bake.none_baked`: the game is about to fail a camouflage bake's query, whose line is written
/// before this thread returns from it.
pub fn on_none_baked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let name = baker::none_baked(ctx).map(|name| BakeName::of(name.to_bytes()));
    NONE_BAKED.with(ctx.thread(), |kept| *kept = name);
    Flow::Continue
}

pub fn on_message(ctx: &mut Context<'_>) -> Flow<QuietLogOnMessageExit> {
    let fate = match game_log::line(ctx) {
        Line::MissingGlyph { glyph } if WRITTEN.with(ctx.thread(), |written| written.first_time(glyph)) => {
            Fate::Written
        }
        Line::MissingGlyph { .. } => Fate::Quiet,
        line => fate(line),
    };
    match fate {
        Fate::Named => {
            if let Some(name) = NONE_BAKED.with(ctx.thread(), Option::take) {
                game_log::add_to_query(ctx, &[b" (camouflage bake of ", name.bytes(), b")"]);
            }
            Flow::Continue
        }
        Fate::Quiet => Flow::Exit(QuietLogOnMessageExit::Quiet),
        Fate::Information => {
            game_log::as_information(ctx);
            Flow::Continue
        }
        Fate::Written => Flow::Continue,
    }
}

/// What becomes of a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    /// Written as its caller gave it.
    Written,
    /// Written with what it is about added.
    Named,
    /// Written as information, not as the error its caller made it.
    Information,
    /// Not written.
    Quiet,
}

fn fate(line: Line<'_>) -> Fate {
    match line {
        Line::UnknownClientStatus
        | Line::DisplayMode
        | Line::AtmosphereRecalculated
        | Line::QosControllerEnabled
        | Line::UnboundOption
        | Line::BakedTextureLoaded
        | Line::GrassCooked => Fate::Quiet,
        Line::CookFailed { query } if nameless(query, b"][class 107]") => Fate::Quiet,
        Line::CookFailed { query } if nameless(query, b"][class 108]") => Fate::Named,
        Line::MatchLeft | Line::DisconnectStarted => Fate::Information,
        Line::CookFailed { .. } | Line::MissingGlyph { .. } | Line::Other => Fate::Written,
    }
}

const WRITTEN_LINES: usize = 256;

/// The last lines written of a kind, by their CRC-32.
struct Written {
    lines: [Option<u32>; WRITTEN_LINES],
    next: usize,
}

impl Written {
    /// Whether `line` is not one of the kept, which it becomes.
    fn first_time(&mut self, line: &[u8]) -> bool {
        let hash = crc32::update(u32::MAX, line);
        if self.lines.contains(&Some(hash)) {
            return false;
        }
        self.lines[self.next] = Some(hash);
        self.next = (self.next + 1) % WRITTEN_LINES;
        true
    }
}

/// A query with no name, `'' [quid N][class C]`, of the class `class` ends it with: 107 (6Bh) one
/// type's texture of a camouflage bake, 108 (6Ch) the bake.
fn nameless(query: &[u8], class: &[u8]) -> bool {
    query.starts_with(b"'' [quid ") && query.ends_with(class)
}

/// A bake's files' name, as much of it as its line has room for.
struct BakeName {
    text: [u8; Self::LONGEST],
    len: usize,
}

impl BakeName {
    const LONGEST: usize = 160;

    fn of(name: &[u8]) -> BakeName {
        let len = name.len().min(Self::LONGEST);
        let mut text = [0; Self::LONGEST];
        text[..len].copy_from_slice(&name[..len]);
        BakeName { text, len }
    }

    fn bytes(&self) -> &[u8] {
        &self.text[..self.len]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_cook_is_quiet_only_for_the_bakers_nameless_type_query() {
        let cook = |query: &'static str| fate(Line::CookFailed { query: query.as_bytes() });
        assert_eq!(cook("'' [quid 74851][class 107]"), Fate::Quiet);
        assert_eq!(cook("'unused string' [quid 212119][class 116]"), Fate::Written);
        assert_eq!(cook("'resources/textures/a' [quid 3][class 107]"), Fate::Written);
        assert_eq!(cook("'' [quid 3][class 1070]"), Fate::Written);
        assert_eq!(cook("'' [quid 684359][class 108]"), Fate::Named);
        assert_eq!(fate(Line::Other), Fate::Written);
        assert_eq!(fate(Line::MissingGlyph { glyph: b"Missing" }), Fate::Written);
        assert_eq!(fate(Line::DisplayMode), Fate::Quiet);
        assert_eq!(fate(Line::GrassCooked), Fate::Quiet);
    }

    #[test]
    fn the_games_own_close_of_a_match_is_information() {
        assert_eq!(fate(Line::MatchLeft), Fate::Information);
        assert_eq!(fate(Line::DisconnectStarted), Fate::Information);
    }

    #[test]
    fn a_bakes_name_is_cut_at_its_room() {
        assert_eq!(BakeName::of(b"duty_03_torso_s1").bytes(), b"duty_03_torso_s1");
        assert_eq!(BakeName::of(&[b'a'; 300]).bytes(), &[b'a'; BakeName::LONGEST]);
    }

    #[test]
    fn a_missing_glyph_is_written_once() {
        let mut written = Written { lines: [None; WRITTEN_LINES], next: 0 };
        let line = b"Missing \"Open Sans\" glyph 'x' (0x158) in \"_root1.instance30.instance31.textField\".";
        assert!(written.first_time(line));
        assert!(!written.first_time(line));
        assert!(written.first_time(b"Missing \"Open Sans\" glyph 'x' (0x159) in \"_root1.instance30.instance31.textField\"."));
    }
}
