//! `srp_offline.exe` (`docs/notes/offline-mode.md`, `srp::offline`): srp's
//! servers on the player's own computer, against bots.
//!
//! ```text
//! srp_offline serve [--real <host:port>] [--real-key <64 hex>] [--game <folder>]
//! srp_offline sync  [--real <host:port>] [--real-key <64 hex>] [--game <folder>]
//! ```
//!
//! `--real`: the real login server; without it `serve` signs in locally
//! only and `sync` sends nothing. `--real-key`: its public key of the
//! sign-in cipher (default: the released game's, `sign_in_cipher::SKHID`).
//! `--game`: the game's folder (default: two above this program's).
//!
//! Exit codes: `serve` 0 once its standard input closed and everything is
//! written, 2 if it could not start; `sync` 0 when nothing waits or what
//! waited was answered for (or another `srp_offline` has the data), 1 when
//! the real server cannot be reached (or none is given), 2 on any other
//! failure. Its log: `game\logs\srp_offline.<UTC start>.log`.

use std::path::PathBuf;
use std::process::ExitCode;

use login_server::offline_sync::Real;
use login_server::sealed;
use srp::offline::{self, Folders};

const USAGE: &str =
    "usage: srp_offline serve|sync [--real <host:port>] [--real-key <64 hex>] [--game <folder>]";

enum Command {
    Serve,
    Sync,
}

struct Arguments {
    command: Command,
    real: Option<Real>,
    game: Option<PathBuf>,
}

fn arguments() -> Result<Arguments, String> {
    let mut words = std::env::args().skip(1);
    let command = match words.next().as_deref() {
        Some("serve") => Command::Serve,
        Some("sync") => Command::Sync,
        _ => return Err(USAGE.to_owned()),
    };
    let (mut address, mut key, mut game) = (None, sealed::SKHID, None);
    while let Some(word) = words.next() {
        let mut value = || {
            words
                .next()
                .ok_or_else(|| format!("{word} needs a value\n{USAGE}"))
        };
        match word.as_str() {
            "--real" => address = Some(value()?),
            "--real-key" => {
                key = sealed::parse_public_key(&value()?)
                    .ok_or_else(|| format!("--real-key: 64 hex characters\n{USAGE}"))?;
            }
            "--game" => game = Some(PathBuf::from(value()?)),
            _ => return Err(format!("{word}?\n{USAGE}")),
        }
    }
    Ok(Arguments {
        command,
        real: address.map(|address| Real { address, key }),
        game,
    })
}

fn main() -> ExitCode {
    let arguments = match arguments() {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let folders = match arguments.game {
        Some(game) => Ok(Folders::of_game(game)),
        None => Folders::of_program(),
    };
    let folders = match folders {
        Ok(folders) => folders,
        Err(error) => {
            eprintln!("srp_offline: {error}");
            return ExitCode::from(2);
        }
    };
    for (name, value) in folders.environment() {
        // SAFETY: the first thing the program does: no other thread runs
        // yet, so nothing reads or writes the environment meanwhile.
        unsafe { std::env::set_var(name, value) };
    }
    if let Err(error) = offline::start_log(&folders) {
        eprintln!(
            "srp_offline: no log in {}: {error}",
            folders.game.join("logs").display()
        );
    }
    match arguments.command {
        Command::Sync => ExitCode::from(offline::sync(&folders, arguments.real.as_ref()) as u8),
        Command::Serve => match offline::serve(&folders, arguments.real) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                log::error!("srp_offline: {error}");
                log::logger().flush();
                eprintln!("srp_offline: {error}");
                ExitCode::from(2)
            }
        },
    }
}
