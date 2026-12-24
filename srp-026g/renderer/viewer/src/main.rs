// SPDX-License-Identifier: GPL-3.0-or-later
//! Shows a map as the renderer draws it: in a window with a free camera, or as a picture in a file.
//!
//! `cargo run --release -p viewer -- <folder with resources.db> <level>/<variant> --at x,y,z --look x,y,z`
//!
//! `--headless <file.png>` draws on the processor and needs `VK_DRIVER_FILES` to name lavapipe alone; `--card <part of
//! its name>` takes a graphics card instead. A window always needs `--card`.

#![forbid(unsafe_code)]

mod arguments;
mod picture;
mod window;

use anyhow::{Context, Result};
use frame::{Plan, passes};
use game_files::Path;
use host::GameFiles;
use scene::{Built, Part, Unseen};
use shaders::target::Target;

use arguments::{Arguments, Where};

fn main() -> Result<()> {
    let arguments = Arguments::parse(std::env::args().skip(1))?;
    let mut files = GameFiles::open(&arguments.game, arguments.over.as_deref())?;
    let path = Path::new(format!("projects/{}/client_project", arguments.project))?;
    let built = scene::build(&mut files, &path)?;
    say_what_is_missing(&built);

    let plan = Plan::of(&passes(), &[Target::Picture])?;
    match &arguments.to {
        Where::Files(first) => picture::draw(&arguments, first, &built, &mut files, plan),
        Where::Stages(folder) => picture::stages(&arguments, folder, &built, &mut files, plan),
        Where::Window => window::run(&arguments, &built, &mut files, plan),
    }
}

/// All that a player would see here in the game and the pictures do not have.
fn say_what_is_missing(built: &Built) {
    println!("not drawn, and nowhere in the picture:");
    for (unseen, count) in built.undrawn.counts() {
        match unseen {
            Unseen::Object(object) => println!("  {count:>6} {object:?}"),
            Unseen::Effect(effect) => println!("  {count:>6} surfaces' {effect:?}"),
            Unseen::Part(_) => {}
        }
    }
    println!("surfaces drawn without a part of their material, with stripes over them:");
    for (unseen, count) in built.undrawn.counts() {
        match unseen {
            Unseen::Part(Part::Wind) => {
                println!("  {count:>6} Wind, without stripes: they stand still")
            }
            Unseen::Part(part) => println!("  {count:>6} {part:?}"),
            Unseen::Object(_) | Unseen::Effect(_) => {}
        }
    }
    for missing in built.undrawn.no_file() {
        let (material, part) = (&missing.material, missing.part);
        println!(
            "  {material}: no {part:?}, no archive has {}",
            missing.texture
        );
    }
}

/// The game folder's files changed while the map was loaded, or the map does not fit a card.
const PREPARE: &str = "the map does not go onto the card";

fn prepare<'here>(
    card: &'here gpu::Card,
    built: &'here Built,
    files: &mut GameFiles,
    plan: Plan,
    back: &[Target],
    size: frame::Size,
) -> Result<gpu::Renderer<'here>> {
    println!("drawn by {}", card.name());
    let striped = |part: &Part| *part != Part::Wind;
    let lacking = (built.undrawn.parts()).map(|_, parts| parts.iter().any(striped));
    let renderer = pollster::block_on(gpu::Renderer::prepare(
        card, &built.map, files, &lacking, plan, back, size,
    ))
    .context(PREPARE)?;
    println!("{} pipelines\n{}", renderer.pipelines(), renderer.budget());
    Ok(renderer)
}
