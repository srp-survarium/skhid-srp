// SPDX-License-Identifier: GPL-3.0-or-later
//! The solid surfaces of a game folder's materials.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result};
use game_files::material::{Look, MadeFor, Surface};
use game_files::{Material, Path as GamePath};
use resources_db::overlay::Overlay;
use resources_db::{Archive, server};

pub struct Solid {
    pub name: String,
    pub made_for: MadeFor,
    pub surface: Surface<'static>,
}

pub fn surfaces(game: &Path) -> Result<Vec<Solid>> {
    let (base, patches) = server::archives_in(game)?;
    let (mut archives, mut names) = (Vec::new(), Vec::new());
    for path in std::iter::once(base).chain(patches) {
        archives.push(Archive::new(BufReader::new(File::open(&path)?))?);
        names.push(path.display().to_string());
    }
    let mut files = Overlay::new(archives, &names)?;
    let paths: Vec<String> = (files.files_under("material_instances"))
        .map(|(path, ..)| path.to_owned())
        .filter(|path| path.ends_with(".material"))
        .collect();
    let mut surfaces = Vec::new();
    for path in paths {
        let bytes = files.read(&path)?.context("it was listed")?;
        // As long as the program: every surface borrows its names from here.
        let bytes: &'static [u8] = bytes.leak();
        let material = Material::parse(&GamePath::new(path.as_str())?, bytes)?;
        let Some(solid) = material.solid else {
            continue;
        };
        let made_for = solid.also_for;
        if let Look::Surface(surface) = solid.look {
            surfaces.push(Solid {
                name: path,
                made_for,
                surface: *surface,
            });
        }
    }
    Ok(surfaces)
}
