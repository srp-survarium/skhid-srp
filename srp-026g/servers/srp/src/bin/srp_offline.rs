//! `srp_offline.exe` (`docs/notes/offline-mode.md`, `srp::offline`): srp's
//! servers on the player's own computer, against bots.
//!
//! ```text
//! srp_offline serve [--real <host:port>] [--real-key <64 hex>] [--game <folder>]
//! srp_offline sync  [--real <host:port>] [--real-key <64 hex>] [--game <folder>]
//! srp_offline range --setup <file> [--game <folder>]
//! srp_offline prepare-range [--game <folder>]
//! srp_offline check [--game <folder>]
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
//! failure; `range` (`srp::range_host`, the shooting range's local host: the setup at `--setup` read and deleted, one
//! match, `ready <port>` on its standard output and nothing else) 0 once its match is over, 2 if it could not start,
//! 1 if its match server stopped before its match was over;
//! `check` 0 when a map can be played against bots with the files in `game\offline\mapdata`, 1 when none can
//! (`offline::plays_bots`; the updater asks it), 2 when that cannot be told. Its log:
//! `game\logs\srp_offline.<UTC start>.log`.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use login_server::offline_sync::Real;
use login_server::sealed;
use srp::offline::{self, Folders};

const USAGE: &str =
    "usage: srp_offline serve|sync [--real <host:port>] [--real-key <64 hex>] [--game <folder>]";
const PREPARE_USAGE: &str = "usage: srp_offline prepare-range [--game <folder>]";
const CHECK_USAGE: &str = "usage: srp_offline check [--game <folder>]";
const RANGE_USAGE: &str = "usage: srp_offline range --setup <file> [--game <folder>]";

enum Command {
    Serve,
    Sync,
    PrepareRange,
    Check,
    /// The setup's file.
    Range(PathBuf),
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
        Some("range") => return range_arguments(words),
        Some("prepare-range") => return game_arguments(Command::PrepareRange, words, PREPARE_USAGE),
        Some("check") => return game_arguments(Command::Check, words, CHECK_USAGE),
        _ => return Err(format!("{USAGE}\n{RANGE_USAGE}\n{PREPARE_USAGE}\n{CHECK_USAGE}")),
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

/// Of a command that takes `--game` alone.
fn game_arguments(command: Command, mut words: impl Iterator<Item = String>, usage: &str) -> Result<Arguments, String> {
    let game = match words.next().as_deref() {
        None => None,
        Some("--game") => Some(PathBuf::from(words.next().ok_or("--game needs a folder")?)),
        _ => return Err(usage.to_owned()),
    };
    if words.next().is_some() {
        return Err(usage.to_owned());
    }
    Ok(Arguments { command, real: None, game })
}

/// `range`'s: `--setup` once, `--game` at most once, nothing else.
fn range_arguments(mut words: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let (mut setup, mut game) = (None, None);
    while let Some(word) = words.next() {
        let slot = match word.as_str() {
            "--setup" => &mut setup,
            "--game" => &mut game,
            _ => return Err(format!("{word}?\n{RANGE_USAGE}")),
        };
        let value = words
            .next()
            .ok_or_else(|| format!("{word} needs a value\n{RANGE_USAGE}"))?;
        if slot.replace(PathBuf::from(value)).is_some() {
            return Err(format!("{word} twice\n{RANGE_USAGE}"));
        }
    }
    let setup = setup.ok_or_else(|| format!("--setup is needed\n{RANGE_USAGE}"))?;
    Ok(Arguments {
        command: Command::Range(setup),
        real: None,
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
    if let Err(error) = offline::start_log(&folders) {
        eprintln!(
            "srp_offline: no log in {}: {error}",
            folders.game.join("logs").display()
        );
    }
    match arguments.command {
        Command::Range(setup) => range(&folders, &setup),
        Command::PrepareRange => match offline::prepare_range(&folders) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                log::error!("srp_offline prepare-range: {error}");
                eprintln!("srp_offline prepare-range: {error}");
                ExitCode::from(2)
            }
        },
        Command::Check => match offline::plays_bots(&folders) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::from(1),
            Err(error) => {
                log::error!("srp_offline check: {error}");
                eprintln!("srp_offline check: {error}");
                ExitCode::from(2)
            }
        },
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

/// `srp_offline range`. Its standard output carries the ready line and nothing else, ever: the updater that reads it
/// is gone once it has the line, so a later write there would fail. Everything else goes to the log; a failure before
/// the line also to the standard error, if there is one, and never in a way that can panic.
fn range(folders: &Folders, setup: &std::path::Path) -> ExitCode {
    use srp::range_host::Failed;
    let ended = offline::range(folders, setup, std::io::stdout().lock());
    let code = match &ended {
        Ok(end) => {
            log::info!("srp_offline range: over ({end:?})");
            0
        }
        Err(error) => {
            log::error!("srp_offline range: {error}");
            if let Failed::Start(_) = error {
                let _ = writeln!(std::io::stderr(), "srp_offline range: {error}");
                2
            } else {
                1
            }
        }
    };
    log::logger().flush();
    ExitCode::from(code)
}
