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
mod seats;
mod walked;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mission::Proof;

use crate::folder::Unusable;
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
        /// Leaves the search for a win out, which takes long. The file is marked as not proven, and a server offers it
        /// only with SRP_MISSIONS_TRIAL=1. Never for a release.
        #[arg(long)]
        trial: bool,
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
    /// Finds the places of the mission's map on which a man can sit, and writes the rows that its file of seats lacks.
    Seats {
        #[command(flatten)]
        given: Given,
        /// As for `reach`.
        #[arg(long, value_name = "FILE")]
        grid: PathBuf,
        #[arg(long, value_name = "FILE")]
        map: PathBuf,
        /// Only seats this near to a point of the map are looked for, metres.
        #[arg(long, value_name = "M", default_value_t = 12.0)]
        near: f32,
        /// The file of seats to which the rows are added; without it they are only said.
        #[arg(long, value_name = "FILE")]
        add_to: Option<PathBuf>,
        /// Where a picture of each new seat is drawn, as SVG.
        #[arg(long, value_name = "FILE")]
        sheet: Option<PathBuf>,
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
        Command::Check { given, out, trial } => {
            let proves = if *trial { Proof::ForTrial } else { Proof::Won };
            let mission = check::check(given, out.as_deref(), proves)?;
            let head = &mission.head;
            let found = match proves {
                Proof::Won => "no fault found, and it can be won in every order of play",
                Proof::ForTrial => "NOT PROVEN WINNABLE: for a trial only. No fault found in its files",
            };
            Ok(format!(
                "{} version {}: {found}. Not looked at: places, sight and fights, nor what its tests ask, which nothing \
                 plays yet. The hash of its files is {}",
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
        Command::Seats { given, grid, map, near, add_to, sheet } => {
            let found = seats::seats(given, grid, map, *near)?;
            if let Some(file) = sheet {
                std::fs::write(file, &found.sheet).map_err(Unusable::new(file))?;
            }
            let Some(file) = add_to else {
                return Ok(found.rows);
            };
            let kept = std::fs::read_to_string(file).map_err(Unusable::new(file))?;
            std::fs::write(file, kept + &found.rows).map_err(Unusable::new(file))?;
            Ok(format!("{} seats added to {}", found.count, file.display()))
        }
    }
}
