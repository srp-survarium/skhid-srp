// SPDX-License-Identifier: GPL-3.0-or-later
//! What the card has drawn, into files.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use frame::{Frame, PassId, Plan, Shot, passes};
use gpu::{Card, Choice, Host};
use host::{GameFiles, processor};
use scene::{Built, Changing};
use shaders::target::Target;
use shaders::view::Depth;

use crate::arguments::{Arguments, name};
use crate::prepare;

pub fn draw(
    arguments: &Arguments,
    first: &Path,
    built: &Built,
    files: &mut GameFiles,
) -> Result<()> {
    let card = card(arguments)?;
    let plan = Plan::of(&passes(), &[Target::Shown])?;
    let host = Host::Reads(&[Target::Shown]);
    let renderer = prepare(&card, built, files, plan, host, arguments.size)?;
    let changing = Changing::at_first(&built.map);
    let there = changing.there();
    let mut frame = Frame::new(&built.map, there, arguments.shot);
    for &show in &arguments.shows {
        let shot = Shot {
            show,
            ..arguments.shot
        };
        frame.next(&built.map, there, shot);
        renderer.draw(&frame);
        let picture = renderer.read(Target::Shown)?;
        let file = match arguments.shows.as_slice() {
            [_] => first.to_owned(),
            _ => beside(first, &name(show))?,
        };
        write(&file, &picture)?;
        println!("{}", file.display());
    }
    Ok(())
}

fn card(arguments: &Arguments) -> Result<Card> {
    let choice = match &arguments.card {
        Some(card) => Choice::Named(card),
        None => {
            processor::is_the_only_card()?;
            Choice::Processor
        }
    };
    Ok(pollster::block_on(Card::alone(choice))?)
}

/// What a pixel holds after the decals: the stages of a frame that a recording of the game has too.
const STAGES: [Target; 7] = [
    Target::Depth,
    Target::Surface,
    Target::Light,
    Target::Albedo,
    Target::Normal,
    Target::ParamsA,
    Target::ParamsB,
];

/// Into a folder: each stage as the card has it, row after row from the top without gaps, and `frame.tsv` with their
/// formats and the camera.
pub fn stages(
    arguments: &Arguments,
    folder: &Path,
    built: &Built,
    files: &mut GameFiles,
) -> Result<()> {
    let card = card(arguments)?;
    // With what the surfaces emit alone in the light.
    let solid =
        (passes().into_iter()).filter(|pass| !matches!(pass.id, PassId::Ambient | PassId::Sky));
    let plan = Plan::of(&solid.collect::<Vec<_>>(), &STAGES)?;
    let renderer = prepare(
        &card,
        built,
        files,
        plan,
        Host::Reads(&STAGES),
        arguments.size,
    )?;
    let changing = Changing::at_first(&built.map);
    let there = changing.there();
    renderer.draw(&Frame::new(&built.map, there, arguments.shot));

    fs::create_dir_all(folder).with_context(|| folder.display().to_string())?;
    let camera = &arguments.shot.camera;
    let view = camera.view(camera);
    let mut table = String::new();
    writeln!(table, "map\t{}", arguments.project)?;
    writeln!(
        table,
        "size\t{}\t{}",
        arguments.size.width, arguments.size.height
    )?;
    for row in view.view_from_world.0 {
        writeln!(table, "view_from_world\t{}", numbers(&row))?;
    }
    for row in view.clip_from_view.rows() {
        writeln!(table, "clip_from_view\t{}", numbers(row))?;
    }
    writeln!(table, "depths\t0\t{}", Depth::WORLD)?;
    for target in STAGES {
        writeln!(table, "stage\t{}\t{:?}", target.name(), target.format())?;
        fs::write(folder.join(target.name()), renderer.read(target)?.bytes)?;
    }
    fs::write(folder.join("frame.tsv"), table)?;
    println!("{}", folder.display());
    Ok(())
}

fn numbers(row: &[f32]) -> String {
    let row: Vec<_> = row.iter().map(f32::to_string).collect();
    row.join("\t")
}

/// `first` with `-<name>` before its ending.
fn beside(first: &Path, name: &str) -> Result<PathBuf> {
    let stem = first.file_stem().and_then(|stem| stem.to_str());
    let stem = stem.context("--headless needs a file's name")?;
    Ok(first.with_file_name(format!("{stem}-{name}.png")))
}

fn write(file: &Path, picture: &gpu::Read) -> Result<()> {
    let out = File::create(file).with_context(|| file.display().to_string())?;
    let (width, height) = (picture.size.width.get(), picture.size.height.get());
    let mut encoder = png::Encoder::new(BufWriter::new(out), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&picture.bytes)?;
    writer.finish()?;
    Ok(())
}
