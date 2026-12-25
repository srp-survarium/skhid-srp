//! The tool for whoever writes missions against bots.

mod check;
mod folder;
mod game;
mod given;
mod pictures;
mod proof;
mod reach;
mod refusal;
mod translated;
mod walked;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::given::Given;
use crate::pictures::Drawing;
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
    /// Writes the tables of translations of a mission and of the shared files anew: a row for each line that players read.
    Texts {
        #[command(flatten)]
        given: Given,
    },
    /// Tells which places of a mission people cannot come to on its map, or cannot stay at, and which legs of its routes nobody walks.
    Reach {
        #[command(flatten)]
        given: Given,
        /// The walk grid of the map's project: grid-<key>.bin, one of the bots' map files.
        #[arg(long, value_name = "FILE")]
        grid: PathBuf,
        /// The project's map file, of which that grid was built: <project>.mapdata.
        #[arg(long, value_name = "FILE")]
        map: PathBuf,
    },
    /// Draws three pictures of each shot of the mission's short scenes, without the game.
    Preview {
        #[command(flatten)]
        given: Given,
        #[command(flatten)]
        drawing: Drawing,
    },
    /// Draws a film of each of the mission's short scenes, without the game.
    Film {
        #[command(flatten)]
        given: Given,
        #[command(flatten)]
        drawing: Drawing,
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

/// Gives what is said of a mission in which no fault is found.
fn run(command: &Command) -> Result<String, Refusal> {
    match command {
        Command::Check { given, out } => {
            let mission = check::check(given, out.as_deref())?;
            let head = &mission.head;
            Ok(format!(
                "{} version {}: no fault found, and it can be won in every order of play. Not looked at: places, sight \
                 and fights, nor what its tests ask, which nothing plays yet. The hash of its files is {}",
                head.name, head.version, mission.sources
            ))
        }
        Command::Texts { given } => translated::write(given),
        Command::Reach { given, grid, map } => {
            let (head, remarks) = reach::reach(given, grid, map)?;
            let good = format!("{} version {}: people can come to every place where it needs them", head.name, head.version);
            let remarks = remarks.iter().map(|remark| format!("to know: {remark}"));
            Ok(std::iter::once(good).chain(remarks).collect::<Vec<_>>().join("\n"))
        }
        Command::Preview { given, drawing } => pictures::draw(given, drawing, false),
        Command::Film { given, drawing } => pictures::draw(given, drawing, true),
    }
}
