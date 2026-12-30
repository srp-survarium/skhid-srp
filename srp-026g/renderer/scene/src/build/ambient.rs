// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;

use game_files::project::{Kind, Object, ObjectId, Project};
use game_files::texture::{Encoding, Format, Shape};
use game_files::weather::Weather as Settings;
use game_files::{Files, Path, Probe, Stamp, Texture, TextureName};
use shaders::ambient::{DIFFUSE_MIPS, DIFFUSE_SIDE};
use shaders::cells::LightKind;

use super::materials::Textures;
use crate::MapError;
use crate::ambient::{self, Ambient, Cube, Cubes, Placed};
use crate::cells::Cells;
use crate::ids::{Bits, Column, CubeId, Id};
use crate::space::WorldBox;
use crate::things::Objects;

/// `objects`: of the project, those that a match can have. `drawn` holds all that stands on the map.
pub fn ambient(
    files: &mut impl Files,
    path: &Path,
    (project, settings): (&Project<'_>, &Settings<'_>),
    objects: &Objects,
    drawn: Option<WorldBox>,
    textures: &mut Textures,
) -> Result<Ambient, MapError> {
    let object = |ObjectId(number): ObjectId| {
        let object: &Object<'_> = &project.objects[number as usize];
        let placed = Placed::of(&object.place).ok_or_else(|| MapError::FlatLight {
            project: path.clone(),
            number,
        });
        placed.map(|placed| (&object.kind, placed))
    };
    // The card takes the words of `Bits` as two each.
    let ambient_lights_from = Bits::none(&objects.probes).words().len() as u32 * 2;
    let row = ambient::around(&project.look, settings, ambient_lights_from)
        .map_err(|colour| no_light(path, colour))?;

    let mut taken = TakenCubes::default();
    let probes = objects.probes.try_map(|_, id| {
        let (Kind::EnvironmentProbe(probe), placed) = object(*id)? else {
            unreachable!("only probes are in the column of probes");
        };
        Ok::<_, MapError>((probe, placed, taken.take(files, path, probe)?))
    })?;
    let cubes = taken.finish();
    let rows = probes.map(|_, (probe, placed, id)| {
        let cube = &cubes.files[*id];
        let of_cube = (*id, cubes.first_mip(cube), cube.side);
        ambient::probe_row(probe, placed, (row.look, &settings.ambient), of_cube)
    });
    let mut order: Vec<_> = probes.iter().collect();
    // It keeps the order of equal ones.
    order.sort_by(|(_, (one, placed, _)), (_, (other, others, _))| {
        ambient::drawn_first((one, placed), (other, others))
    });
    let last_first = order.iter().rev();
    let of_probes = last_first.map(|(id, _)| (id.row() as u32, rows[*id].1));

    let lights = objects.ambient_lights.try_map(|_, id| {
        let (Kind::AmbientLight { light, .. }, placed) = object(*id)? else {
            unreachable!("only ambient lights are in the column of ambient lights");
        };
        let made = ambient::ambient_light_row(light, &placed);
        let (row, volume) = made.map_err(|colour| no_light(path, colour))?;
        Ok::<_, MapError>((light.radius.0, row, volume))
    })?;
    let mut order: Vec<_> = lights.iter().collect();
    // By chance too where the game finds two as wide (0x1C4339).
    order.sort_by(|(_, (one, ..)), (_, (other, ..))| other.total_cmp(one));
    let of_lights = order
        .iter()
        .map(|(id, (.., volume))| (id.row() as u32, *volume));

    const _: () = assert!(matches!(
        LightKind::ALL,
        [LightKind::Probe, LightKind::AmbientLight]
    ));
    let cells = Cells::new(drawn, &[of_probes.collect(), of_lights.collect()])?;
    let fresnel = TextureName::new("engine/env_brdf")?;
    Ok(Ambient {
        row,
        probes: rows.map(|_, (row, _)| *row),
        ambient_lights: lights.map(|_, (_, row, _)| *row),
        cells,
        cubes,
        fresnel: textures.need(files, path, "t_fresnel", &fresnel)?,
    })
}

fn no_light(project: &Path, colour: crate::material::NoLight) -> MapError {
    let by = project.clone();
    MapError::NoLight { by, colour }
}

/// The cubes taken so far.
#[derive(Default)]
struct TakenCubes {
    by_bytes: HashMap<[Stamp; 2], CubeId>,
    files: Column<CubeId, Cube>,
    /// Holds a file while its head is read.
    file: Vec<u8>,
}

impl TakenCubes {
    /// The cubes of a probe of the file `by`, read when they are asked for first.
    fn take(
        &mut self,
        files: &mut impl Files,
        by: &Path,
        probe: &Probe<'_>,
    ) -> Result<CubeId, MapError> {
        let [sharp, diffuse] = [probe.cube.path(), probe.diffuse_cube().path()];
        let stamp = |file: &Path| {
            files.stamp(file).ok_or_else(|| {
                let (by, file) = (by.clone(), file.clone());
                MapError::NoFile { by, file }
            })
        };
        let stamps = [stamp(&sharp)?, stamp(&diffuse)?];
        if let Some(taken) = self.by_bytes.get(&stamps) {
            return Ok(*taken);
        }
        let side = self.side(files, &sharp, |side, mips| {
            (32..=512).contains(&side) && mips == Cubes::mips(side)
        })?;
        self.side(files, &diffuse, |side, mips| {
            (side, mips) == (DIFFUSE_SIDE, DIFFUSE_MIPS)
        })?;
        let taken = self.files.push(Cube {
            sharp,
            side,
            diffuse,
        })?;
        self.by_bytes.insert(stamps, taken);
        Ok(taken)
    }

    /// Of the cube that a file is, which `fits` by its side and its number of mips.
    fn side(
        &mut self,
        files: &mut impl Files,
        path: &Path,
        fits: impl Fn(u32, u32) -> bool,
    ) -> Result<u32, MapError> {
        let texture = Texture::parse(path, files.read(path, &mut self.file)?)?;
        let side = texture.width();
        let is_one = texture.shape() == Shape::Cube
            && (texture.format(), texture.encoding()) == (Format::Bc3, Encoding::Linear)
            && side.is_power_of_two()
            && texture.height() == side
            && fits(side, texture.mips());
        let no_cube = || MapError::NoProbeCube { file: path.clone() };
        is_one.then_some(side).ok_or_else(no_cube)
    }

    fn finish(self) -> Cubes {
        let sides = self.files.rows().iter().map(|cube| cube.side);
        Cubes {
            side: sides.max().unwrap_or(32),
            files: self.files,
        }
    }
}
