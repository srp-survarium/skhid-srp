// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;

use game_files::decals::{CosineTimes90, Decal};
use game_files::material::Material;
use game_files::project::{Kind, Object};
use game_files::space::Metres;
use game_files::{Files, MaterialName, Path};
use shaders::decal::{BySlot, DecalRow};

use super::materials::Textures;
use crate::decals::{self, Decals, Looks};
use crate::ids::{Column, LookId};
use crate::space::{OwnBox, WorldFromOwn};
use crate::{MapError, Undrawn, Unseen, undrawn};

/// The decals of `objects` that lie on still models, and what they are painted with.
pub fn decals(
    files: &mut impl Files,
    project: &Path,
    objects: &[Object<'_>],
    textures: &mut Textures,
    undrawn: &mut Undrawn,
) -> Result<(Decals, Looks, Column<LookId, Path>), MapError> {
    let mut wanted: Vec<_> = (objects.iter())
        .filter_map(|object| match &object.kind {
            Kind::Decal(decal) => Some((decal, WorldFromOwn::turned(&object.place))),
            _ => None,
        })
        .filter(|(decal, _)| match not_painted(decal) {
            Some(why) => {
                undrawn.add(Unseen::Object(why));
                false
            }
            None => true,
        })
        .collect();
    // It keeps the order of equal ones.
    wanted.sort_by(|(one, _), (other, _)| one.priority.total_cmp(&other.priority));

    let (mut decals, mut looks) = (Decals::default(), TakenLooks::default());
    for (decal, world) in wanted {
        let Some(look) = looks.take(files, &decal.material, project, textures)? else {
            undrawn.add(Unseen::Object(undrawn::Object::DecalWithoutPaint));
            continue;
        };
        let row = row(decal, &world);
        let (across, along) = (row.width / 2.0, row.height / 2.0);
        decals.boxes.push(&world.enclose(&OwnBox {
            least: [-across, -along, DecalRow::BEGINS],
            most: [across, along, row.depth],
        }))?;
        decals.rows.push(row)?;
        decals.looks.push(look)?;
    }
    Ok((decals, looks.looks, looks.names))
}

fn not_painted(decal: &Decal<'_>) -> Option<undrawn::Object> {
    let Metres(depth) = decal.depth;
    if !decal.onto.stills {
        Some(undrawn::Object::DecalNotForStills)
    } else if depth <= DecalRow::BEGINS {
        Some(undrawn::Object::DecalWithoutBox)
    } else {
        None
    }
}

fn row(decal: &Decal<'_>, world: &WorldFromOwn) -> DecalRow {
    let axis = |axis: usize| world.rows().map(|row| row[axis]);
    let cosine = |CosineTimes90(times_90): CosineTimes90| times_90 / 90.0;
    DecalRow {
        right: axis(0),
        width: decal.width.0,
        up: axis(1),
        height: decal.height.0,
        at: axis(3),
        depth: decal.depth.0,
        clip: cosine(decal.clip),
        fade: cosine(decal.fade),
        unused: Default::default(),
        unused_too: Default::default(),
    }
}

/// The materials taken so far.
#[derive(Default)]
struct TakenLooks {
    by_name: HashMap<MaterialName<'static>, Option<LookId>>,
    looks: Looks,
    names: Column<LookId, Path>,
}

impl TakenLooks {
    /// The material `name` that the file `by` asks for, read when it is asked for first. `None`: it is of no decal.
    fn take(
        &mut self,
        files: &mut impl Files,
        name: &MaterialName<'_>,
        by: &Path,
        textures: &mut Textures,
    ) -> Result<Option<LookId>, MapError> {
        let name = name.clone().into_owned();
        if let Some(look) = self.by_name.get(&name) {
            return Ok(*look);
        }
        let file = name.path();
        if files.stamp(&file).is_none() {
            let by = by.clone();
            return Err(MapError::NoFile { by, file });
        }
        let mut bytes = Vec::new();
        let material = Material::parse(&file, files.read(&file, &mut bytes)?)?;
        let Some(decal) = &material.decal else {
            self.by_name.insert(name, None);
            return Ok(None);
        };
        let numbers = decals::numbers(decal).map_err(|colour| MapError::NoLight {
            material: file.clone(),
            colour,
        })?;
        let mut taken = BySlot::new(|_| None);
        for (slot, texture) in decals::textures(decal).iter() {
            taken[slot] = textures.of(files, &file, slot.name(), *texture)?;
        }
        let look = self.looks.numbers.push(numbers)?;
        self.looks.textures.push(taken)?;
        self.names.push(file)?;
        self.by_name.insert(name, Some(look));
        Ok(Some(look))
    }
}
