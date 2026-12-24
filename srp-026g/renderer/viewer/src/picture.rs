// SPDX-License-Identifier: GPL-3.0-or-later
//! A picture into a file.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use frame::{Frame, Plan, Shot};
use gpu::{Card, Choice};
use host::{GameFiles, processor};
use scene::{Built, Changing};
use shaders::target::Target;

use crate::arguments::{Arguments, name};
use crate::prepare;

pub fn draw(
    arguments: &Arguments,
    first: &Path,
    built: &Built,
    files: &mut GameFiles,
    plan: Plan,
) -> Result<()> {
    let choice = match &arguments.card {
        Some(card) => Choice::Named(card),
        None => {
            processor::is_the_only_card()?;
            Choice::Processor
        }
    };
    let card = pollster::block_on(Card::alone(choice))?;
    let back = [Target::Picture];
    let renderer = prepare(&card, built, files, plan, &back, arguments.size)?;
    let changing = Changing::at_first(&built.map);
    let there = &changing.there().stills;
    let mut frame = Frame::new(&built.map, there, arguments.shot);
    for &show in &arguments.shows {
        let shot = Shot {
            show,
            ..arguments.shot
        };
        frame.next(&built.map, there, shot);
        renderer.draw(&frame);
        let picture = renderer.read(Target::Picture)?;
        let file = match arguments.shows.as_slice() {
            [_] => first.to_owned(),
            _ => beside(first, &name(show))?,
        };
        write(&file, &picture)?;
        println!("{}", file.display());
    }
    Ok(())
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
