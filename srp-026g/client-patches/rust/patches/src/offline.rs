//! Patch 389: offline mode (docs/notes/offline-mode.md, section 3).
//! The updater marks only the game it starts against srp_offline.exe with
//! SKHID_OFFLINE=1. The engine rejects unregistered switches before our
//! configs.start hook. Require both the marker and the loopback endpoint.
//! Local test servers started through PLAY keep the normal sign-in key.
//! At configs.start we select the key once for patch 139 and remember
//! whether to tell each lobby movie it is offline.

#![forbid(unsafe_code)]

use sign_in_cipher::{OFFLINE, SKHID, ServerPublicKey};

use crate::sign_in_cipher::seal_to;
use crate::vostok::{command_line, renderer};
use crate::vostok::lobby_camera::LobbyCamera;
use crate::vostok::lobby_menu::DrawnLobby;
use crate::vostok::log::{self, Piece};
use crate::vostok::{Context, Flow, Lock, NoExit};

/// The login endpoint of srp_offline.exe (updater_logic::offline::LOGIN).
const LOGIN: &[u8] = b"127.0.0.1:47234";

/// The server the game signs in to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Server {
    /// Skhid's own (the address the exe or `-server=` gives).
    Skhid,
    /// The player's own offline server.
    Offline,
}

impl Server {
    fn of_launch(line: &[u8], marker: &[u8]) -> Server {
        let mut servers = keys(line).filter(|key| key.name == b"server");
        match (marker, servers.next(), servers.next()) {
            (b"1", Some(Key { value: Some(LOGIN), .. }), None) => Server::Offline,
            _ => Server::Skhid,
        }
    }

    /// The public key its sign-in's cipher is sealed to (patch 139).
    pub fn sign_in_key(self) -> ServerPublicKey {
        match self {
            Server::Skhid => SKHID,
            Server::Offline => OFFLINE,
        }
    }
}

/// A key of the command line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key<'a> {
    name: &'a [u8],
    /// After `=`, quotes taken off.
    value: Option<&'a [u8]>,
}

/// A double quote and a backslash, by their codes (the layer check of
/// link_026g.py reads a quote in a comment or a byte literal as a string).
const QUOTE: u8 = 0x22;
const BACKSLASH: u8 = 0x5C;

fn is_space(byte: u8) -> bool {
    byte == b' ' || byte == b'\t'
}

/// The command line's keys, in order; a word that is no key (no `-`) is
/// skipped, as the engine refuses it.
fn keys(line: &[u8]) -> impl Iterator<Item = Key<'_>> {
    let mut at = 0;
    core::iter::from_fn(move || {
        loop {
            while line.get(at).copied().is_some_and(is_space) {
                at += 1;
            }
            let rest = line.get(at..).filter(|rest| !rest.is_empty())?;
            let word_end = |from: usize| rest[from..].iter().position(|&b| is_space(b)).map_or(rest.len(), |n| from + n);
            if rest[0] != b'-' {
                at += word_end(0);
                continue;
            }
            let start = if rest.get(1) == Some(&b'-') { 2 } else { 1 };
            let name_end = rest[start..].iter().position(|&b| is_space(b) || b == b'=').map_or(rest.len(), |n| start + n);
            let name = &rest[start..name_end];
            if rest.get(name_end) != Some(&b'=') {
                at += name_end;
                return Some(Key { name, value: None });
            }
            let from = name_end + 1;
            let (value, end) = if rest.get(from) == Some(&QUOTE) {
                let inner = from + 1;
                let close = (inner..rest.len()).find(|&i| rest[i] == QUOTE && rest[i - 1] != BACKSLASH);
                match close {
                    Some(close) => (&rest[inner..close], close + 1),
                    None => (&rest[inner..], rest.len()),
                }
            } else {
                let end = word_end(from);
                (&rest[from..end], end)
            };
            at += end;
            return Some(Key { name, value: Some(value) });
        }
    })
}

/// What the lobby is told: nothing online; offline, the lobby movie told
/// so, once (its id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lobby {
    Online,
    Offline { told: Option<usize> },
}

/// Online until the game's start reads the command line (`configs.start`).
static LOBBY: Lock<Lobby> = Lock::new(Lobby::Online);

/// The game's start (game::on_configs_loaded, before the login screen): the
/// command line read, the sign-in handed its server's key (patch 139), an
/// offline game's lobby to be told.
pub fn on_configs_start(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let mut marker = [0; 2];
    let len = renderer::get_environment(thread, c"SKHID_OFFLINE", &mut marker);
    let server = Server::of_launch(command_line::read(thread), &marker[..len]);
    seal_to(thread, server.sign_in_key());
    if server == Server::Offline {
        log::line(&[Piece::Text("offline mode: signs in to the offline server")]);
        LOBBY.with(thread, |lobby| *lobby = Lobby::Offline { told: None });
    }
    Flow::Continue
}

/// A frame of the lobby: an offline game's lobby movie told so, once a movie.
pub fn on_lobby_tick(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Lobby::Offline { told } = LOBBY.with(thread, |lobby| *lobby) else { return Flow::Continue };
    let Some((camera, _)) = LobbyCamera::at(ctx) else { return Flow::Continue };
    let Some(lobby) = DrawnLobby::of(&camera) else { return Flow::Continue };
    let Some(movie) = lobby.movie_id() else { return Flow::Continue };
    if told != Some(movie) {
        lobby.tell_offline();
        LOBBY.with(thread, |lobby| *lobby = Lobby::Offline { told: Some(movie) });
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key<'a>(name: &'a str, value: Option<&'a str>) -> Key<'a> {
        Key { name: name.as_bytes(), value: value.map(str::as_bytes) }
    }

    #[test]
    fn keys_are_parted_as_the_engine_parts_them() {
        let line = b" -server=127.0.0.1:47234\t--flag  stray -match_replay=\"D:\\My Games\\a -server=x.sur\" -x=\"a\\\"b\" -last";
        let got: Vec<Key<'_>> = keys(line).collect();
        assert_eq!(got, [
            key("server", Some("127.0.0.1:47234")),
            key("flag", None),
            key("match_replay", Some("D:\\My Games\\a -server=x.sur")),
            key("x", Some("a\\\"b")),
            key("last", None),
        ]);
        assert_eq!(keys(b"").count(), 0);
        assert_eq!(keys(b"   \t ").count(), 0);
        assert_eq!(keys(b"-open=\"no end").collect::<Vec<_>>(), [key("open", Some("no end"))]);
    }

    #[test]
    fn offline_requires_the_launchers_marker_and_the_only_server_to_be_its_own() {
        let line = b"-minimum_resources_memory_size=768 -server=127.0.0.1:47234";
        assert_eq!(Server::of_launch(line, b"1"), Server::Offline);
        assert_eq!(Server::of_launch(b"--server=\"127.0.0.1:47234\"", b"1"), Server::Offline);
        for marker in [&b""[..], b"0", b"11"] {
            assert_eq!(Server::of_launch(line, marker), Server::Skhid);
        }
        for line in [
            &b""[..],
            b"-server=skhid.link:47234",
            b"-server=127.0.0.1:4723",
            b"-server=127.0.0.1:472340",
            b"-server=x:1 -server=127.0.0.1:47234",
            b"-server=127.0.0.1:47234 -server=x:1",
            b"-match_replay=\"C:\\x -server=127.0.0.1:47234\"",
        ] {
            assert_eq!(Server::of_launch(line, b"1"), Server::Skhid, "{:?}", core::str::from_utf8(line));
        }
        assert_eq!(Server::Offline.sign_in_key(), OFFLINE);
        assert_eq!(Server::Skhid.sign_in_key(), SKHID);
    }
}
