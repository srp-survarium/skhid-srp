//! The tool for whoever writes missions against bots.

mod check;
mod folder;
mod game;
mod given;
mod mode;
mod reach;
mod refusal;
mod walked;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::given::Given;
use crate::refusal::Refusal;

#[derive(Parser)]
#[command(about = "Reads the files of the missions against bots.")]
struct Arguments {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Tells what is wrong with a mission, each fault with its file and line, or compiles it.
    Check {
        #[command(flatten)]
        given: Given,
        /// Where the compiled mission is written.
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Tells which places of a mission people cannot come to on its map, and whether a match there ends
    /// before the mission can.
    Reach {
        #[command(flatten)]
        given: Given,
        /// The walk grid of the map's project: grid-<key>.bin, one of the bots' map files.
        #[arg(long, value_name = "FILE")]
        grid: PathBuf,
        /// The config of the map's mode, one of the files in gameplay/game_modes.
        #[arg(long, value_name = "FILE")]
        mode: PathBuf,
    },
}

fn main() -> ExitCode {
    match run(&Arguments::parse().command) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(refusal) => {
            eprintln!("{refusal}");
            ExitCode::FAILURE
        }
    }
}

/// Gives what is said of a mission with nothing wrong.
fn run(command: &Command) -> Result<String, Refusal> {
    match command {
        Command::Check { given, out } => {
            let mission = check::check(given, out.as_deref())?;
            let head = &mission.head;
            Ok(format!(
                "{} version {}: nothing is wrong. The hash of its files is {}",
                head.name, head.version, mission.sources
            ))
        }
        Command::Reach { given, grid, mode } => {
            let head = reach::reach(given, grid, mode)?;
            Ok(format!(
                "{} version {}: people can come to every place where it needs them, and a match on its map is long enough",
                head.name, head.version
            ))
        }
    }
}
