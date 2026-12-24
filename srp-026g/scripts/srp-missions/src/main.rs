//! The tool for whoever writes missions against bots.

mod check;
mod folder;
mod game;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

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
        /// The folder of the mission. The folders `shared` and `maps` stand beside it.
        mission: PathBuf,
        /// The names of the game's own data that a mission may use: one a line, its kind, a tab and the name.
        #[arg(long, value_name = "FILE")]
        game_names: PathBuf,
        /// The letters of the match screen: one a line, its number (hexadecimal, as in 0041), a tab and its
        /// width in 1/2048 of the letters' size.
        #[arg(long, value_name = "FILE")]
        letters: PathBuf,
        /// Where the compiled mission is written.
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let Command::Check {
        mission,
        game_names,
        letters,
        out,
    } = Arguments::parse().command;
    match check::check(&mission, &game_names, &letters, out.as_deref()) {
        Ok(mission) => {
            let head = &mission.head;
            println!(
                "{} version {}: nothing is wrong. The hash of its files is {}",
                head.name, head.version, mission.sources
            );
            ExitCode::SUCCESS
        }
        Err(refusal) => {
            eprintln!("{refusal}");
            ExitCode::FAILURE
        }
    }
}
