//! The tool for whoever writes missions against bots.

mod check;
mod folder;
mod game;
mod given;
mod refusal;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::given::Given;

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
}

fn main() -> ExitCode {
    let Command::Check { given, out } = Arguments::parse().command;
    match check::check(&given, out.as_deref()) {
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
