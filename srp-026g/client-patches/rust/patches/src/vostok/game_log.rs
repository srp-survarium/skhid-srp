//! The engine's own log, the game's `Survarium_<user>.log`, which the
//! console shows (console_impl::tick draws that file): a line at
//! logging::log_message's start (`logging.message`), before it is written,
//! known by its format, the exe's own C string at every caller.

use super::Context;
use super::ui::c_string;
use crate::raw;

/// The engine lines this crate knows, by their format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line<'a> {
    /// "Unknown Client status received. type = %d": the lobby menu's default
    /// for a message it has no work for (every 98 and 9B, lobby.md).
    UnknownClientStatus,
    /// "  %dx%d": a display mode of a monitor, at the renderer's start.
    DisplayMode,
    /// "atmosphere recalculated (...)": at a scene's or the weather's change.
    AtmosphereRecalculated,
    /// "QOS_CONTROLLER ENABLED": at every connection.
    QosControllerEnabled,
    /// "Console command [%s] not found for options_item [%d]": a stock option
    /// no variable backs.
    UnboundOption,
    /// "%s, new id = %u" (an error): a baked texture loaded from its folder,
    /// a cache hit.
    BakedTextureLoaded,
    /// "cook of %s failed": a resource query failed; `query` its description,
    /// `'<name>' [quid Q][class C]`.
    CookFailed { query: &'a [u8] },
    /// Scaleform's "Missing \"<font>\" glyph '<c>' (0x<code>) in \"<field>\"." (then the font's
    /// ranges and its search), at every layout of a text with a letter its font has not: `glyph` that
    /// first line, which names the font, the letter and the text field.
    MissingGlyph { glyph: &'a [u8] },
    /// "cook(before erasing)" (an error): the grass cook's trace, at every grass world it makes.
    GrassCooked,
    /// "network_client::close_current_match [disconnected_by_initiator]" (an error): the player
    /// left the match from the menu (close_current_match's reason 2).
    MatchLeft,
    /// "--initiating_disconnection" (an error): the game closes its match link, at every match's
    /// end (udp_match_connection::disconnect).
    DisconnectStarted,
    Other,
}

/// The level of a line that tells of the game's ordinary work (has_passed_filters' verbosities:
/// 2 error, 3 warning, 4 info).
const INFO: u32 = 4;

/// The longest query description read: a name of up to 260 and its numbers.
const QUERY: usize = 0x200;

/// A log_string's room for its text (0xF0628), which its callers' lines point into.
const LOG_STRING: usize = 0x200;

/// Scaleform's message: scaleform_log_output's buffer_string holds 800h.
const SCALEFORM_MESSAGE: usize = 0x800;

/// The line log_message is about to write.
pub fn line<'c>(ctx: &'c Context<'_>) -> Line<'c> {
    // SAFETY: the site's ESP, log_message's cdecl arguments while it runs:
    // the format a C string of the exe at every caller; for "cook of %s
    // failed" the first argument the query's log_string, a C string its
    // caller (finish_query_impl 0xF0DBC) keeps until the call returns; the
    // file a C string of the exe, for scaleform_log_output's lines (format
    // "%s") the first argument its buffer_string's text, zero-terminated in
    // its frame until the call returns.
    unsafe {
        let Some(frame) = raw::site::logging_message::frame(ctx) else { return Line::Other };
        if frame.file() as usize as u32 == raw::image::SCALEFORM_FILE {
            return match c_string(frame.first(), SCALEFORM_MESSAGE) {
                Some(message) => scaleform(message.to_bytes()),
                None => Line::Other,
            };
        }
        match frame.format() as usize as u32 {
            raw::image::CLIENT_STATUS_FORMAT => Line::UnknownClientStatus,
            raw::image::DISPLAY_MODE_FORMAT => Line::DisplayMode,
            raw::image::ATMOSPHERE_FORMAT => Line::AtmosphereRecalculated,
            raw::image::QOS_CONTROLLER_FORMAT => Line::QosControllerEnabled,
            raw::image::UNBOUND_OPTION_FORMAT => Line::UnboundOption,
            raw::image::BAKED_TEXTURE_LOADED_FORMAT => Line::BakedTextureLoaded,
            raw::image::COOK_FAILED_FORMAT => match c_string(frame.first(), QUERY) {
                Some(query) => Line::CookFailed { query: query.to_bytes() },
                None => Line::Other,
            },
            raw::image::MATCH_CLOSED_FORMAT if frame.first() as usize as u32 == raw::image::CLOSED_BY_INITIATOR => {
                Line::MatchLeft
            }
            raw::image::DISCONNECT_STARTED_FORMAT => Line::DisconnectStarted,
            raw::image::GRASS_COOKED_FORMAT => Line::GrassCooked,
            _ => Line::Other,
        }
    }
}

/// The line log_message is about to write is written as information ("<info>"), whatever level
/// its caller gave it.
pub fn as_information(ctx: &mut Context<'_>) {
    // SAFETY: the site's ESP, log_message's cdecl arguments while it runs: the level is its own
    // argument, a dword it reads after the site (its callers free the arguments by size alone).
    unsafe {
        if let Some(frame) = raw::site::logging_message::frame(ctx) {
            frame.level().write(INFO);
        }
    }
}

/// Words after a failed cook's query ([`Line::CookFailed`]), cut at the room the query's text has.
pub fn add_to_query(ctx: &mut Context<'_>, words: &[&[u8]]) {
    // SAFETY: the site's frame; for this format the first argument is the text of the log_string
    // finish_query_impl made on its stack (0xF0DA3..0xF0DB4), a buffer of LOG_STRING bytes its text
    // begins (0xF0620), which nothing but this line reads.
    unsafe {
        let Some(frame) = raw::site::logging_message::frame(ctx) else { return };
        if frame.format() as usize as u32 != raw::image::COOK_FAILED_FORMAT {
            return;
        }
        let Some(mut at) = c_string(frame.first(), QUERY).map(|query| query.to_bytes().len()) else { return };
        let text = frame.first();
        for &byte in words.iter().copied().flatten() {
            if at + 1 >= LOG_STRING {
                break;
            }
            text.add(at).write(byte);
            at += 1;
        }
        text.add(at).write(0);
    }
}

/// A line of Scaleform's log (its message).
fn scaleform(message: &[u8]) -> Line<'_> {
    if !message.starts_with(b"Missing \"") {
        return Line::Other;
    }
    let first = message.iter().position(|&b| b == b'\n').unwrap_or(message.len());
    Line::MissingGlyph { glyph: &message[..first] }
}
