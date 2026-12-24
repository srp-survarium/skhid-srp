// SPDX-License-Identifier: GPL-3.0-or-later
//! Builds the still map of a project, prints what it has, and holds its draw list to a plain walk over the project; then
//! prints what of it is there as a match begins, after lamps break and with battery stations in play, and holds that to a
//! plain reading too.
//!
//! `cargo run --release -p map-table -- <folder with resources.db> <level>/<variant> [folder of files laid over it]`
//!
//! `all` for the project builds every project of the archives and says in a line each what came of it.
//!
//! Ends with 1 where a plain way finds something else, or a project is no map.

mod files;
mod states;
mod table;
mod walk;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Context;
use game_files::{Files, Path, Project};

use files::GameFiles;

fn main() -> anyhow::Result<ExitCode> {
    let mut arguments = std::env::args().skip(1);
    let usage = "which game folder, and which project?";
    let game = PathBuf::from(arguments.next().context(usage)?);
    let project = arguments.next().context(usage)?;
    let mut files = GameFiles::open(&game, arguments.next().map(PathBuf::from).as_deref())?;

    if project == "all" {
        return every(&mut files);
    }
    let path = Path::new(format!("projects/{project}/client_project"))?;
    let built = scene::build(&mut files, &path)?;
    table::print(&built);
    let mut bytes = Vec::new();
    let project = Project::parse(&path, files.read(&path, &mut bytes)?)?;
    let walk = walk::walk(&mut files, &project, &built.map)?;
    println!("{walk}");
    let states = states::check(&project, &built.map, Some(&walk.by_still))?;
    println!("{states}");
    Ok(if walk.agrees() && states.agrees() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn every(files: &mut GameFiles) -> anyhow::Result<ExitCode> {
    let mut end = ExitCode::SUCCESS;
    let mut bytes = Vec::new();
    for project in files.projects() {
        let path = Path::new(project)?;
        match scene::build(files, &path) {
            Ok(built) => {
                let project = Project::parse(&path, files.read(&path, &mut bytes)?)?;
                let states = states::check(&project, &built.map, None)?;
                if !states.agrees() {
                    end = ExitCode::FAILURE;
                }
                println!("{path}: {}; {}", table::line(&built), states.line());
            }
            Err(error) => {
                println!("{path}: NO MAP: {error}");
                end = ExitCode::FAILURE;
            }
        }
    }
    Ok(end)
}
