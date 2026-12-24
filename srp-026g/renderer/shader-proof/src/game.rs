// SPDX-License-Identifier: GPL-3.0-or-later
//! The solid surfaces and the decals of a game folder's materials.

use std::path::Path;

use anyhow::Result;
use game_files::material::{Decal, Look, MadeFor, Surface};
use game_files::{Files, Material, Path as GamePath};
use host::GameFiles;

pub struct Solid {
    pub name: String,
    pub made_for: MadeFor,
    pub surface: Surface<'static>,
}

pub struct Paint {
    pub name: String,
    pub decal: Decal<'static>,
}

pub fn materials(game: &Path) -> Result<(Vec<Solid>, Vec<Paint>)> {
    let mut files = GameFiles::open(game, None)?;
    let (mut surfaces, mut paints) = (Vec::new(), Vec::new());
    for name in files.paths("material_instances/", ".material") {
        let path = GamePath::new(name.as_str())?;
        // As long as the program: every surface borrows its names from here.
        let bytes: &'static [u8] = files.read(&path, &mut Vec::new())?.to_vec().leak();
        let material = Material::parse(&path, bytes)?;
        if let Some(decal) = material.decal {
            let name = name.clone();
            paints.push(Paint { name, decal });
        }
        let Some(solid) = material.solid else {
            continue;
        };
        let made_for = solid.also_for;
        if let Look::Surface(surface) = solid.look {
            surfaces.push(Solid {
                name,
                made_for,
                surface: *surface,
            });
        }
    }
    Ok((surfaces, paints))
}
