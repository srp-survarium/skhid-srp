// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;

use game_files::material::{self as file, ForwardLook, Lit};
use game_files::texture::Shape;
use game_files::{Files, MaterialName, Path, Stamp, Texture, TextureName};
use shaders::surface::BySlot;

use crate::ids::{ClassId, Column, MaterialId, TextureId};
use crate::material;
use crate::texture::{self, Class};
use crate::undrawn::{Effect, Part};
use crate::{MapError, NoFile, Undrawn, Unseen};

/// The materials taken so far, and their textures.
#[derive(Default)]
pub struct Materials {
    by_name: HashMap<MaterialName<'static>, Look>,
    pub columns: material::Materials,
    pub names: Column<MaterialId, Path>,
    pub textures: Textures,
}

/// What a surface of a material shows.
pub struct Look {
    pub solid: Option<MaterialId>,
    /// And what else, which the map does not have.
    pub unseen: Vec<Unseen>,
}

impl Materials {
    /// The material `name` that the file `by` asks for, read when it is asked for first.
    pub fn take(
        &mut self,
        files: &mut impl Files,
        name: &MaterialName<'_>,
        by: &Path,
        undrawn: &mut Undrawn,
    ) -> Result<&Look, MapError> {
        let name = name.clone().into_owned();
        if !self.by_name.contains_key(&name) {
            let file = name.path();
            if files.stamp(&file).is_none() {
                return Err(MapError::NoFile {
                    by: by.clone(),
                    file,
                });
            }
            let look = self.read(files, &file, undrawn)?;
            self.by_name.insert(name.clone(), look);
        }
        Ok(&self.by_name[&name])
    }

    fn read(
        &mut self,
        files: &mut impl Files,
        path: &Path,
        undrawn: &mut Undrawn,
    ) -> Result<Look, MapError> {
        let mut bytes = Vec::new();
        let material = file::Material::parse(path, files.read(path, &mut bytes)?)?;
        let mut unseen: Vec<_> = effects(&material).map(Unseen::Effect).collect();
        let solid = match &material.solid {
            Some(file::Solid {
                look: file::Look::Surface(surface),
                casts,
                also_for: _,
            }) => {
                let absent = no_heights(files, path, surface);
                let parts: Box<[_]> = material::undrawn(surface)
                    .filter(|part| *part != Part::Relief || absent.is_none())
                    .collect();
                unseen.extend(parts.iter().copied().map(Unseen::Part));
                undrawn.parts.push(parts)?;
                if let Some(absent) = absent {
                    undrawn.lacks(absent);
                }
                let numbers = material::numbers(surface).map_err(|colour| MapError::NoLight {
                    by: path.clone(),
                    colour,
                })?;
                let mut textures = BySlot::new(|_| None);
                for (slot, texture) in material::textures(surface).iter() {
                    textures[slot] = (self.textures).of(files, path, slot.name(), *texture)?;
                }
                self.names.push(path.clone())?;
                let key = material::key(surface);
                Some(self.columns.push(key, numbers, textures, *casts)?)
            }
            Some(file::Solid {
                look: file::Look::Terrain(_),
                ..
            })
            | None => None,
        };
        Ok(Look { solid, unseen })
    }
}

/// All that a material draws besides a solid surface.
fn effects(material: &file::Material<'_>) -> impl Iterator<Item = Effect> {
    let file::Material {
        solid,
        decal,
        lit,
        forward,
        distortion,
        // Only the editor draws them.
        wires: _,
    } = material;
    let terrain = (solid.as_ref()).and_then(|solid| match solid.look {
        file::Look::Terrain(_) => Some(Effect::Terrain),
        file::Look::Surface(_) => None,
    });
    let lit = lit.as_ref().map(|lit| match lit.effect {
        Lit::Glass(_) => Effect::Glass,
        Lit::Smoke(_) => Effect::Smoke,
    });
    let forward = forward.as_ref().map(|forward| match forward.look {
        ForwardLook::Unlit(_) => Effect::Unlit,
        ForwardLook::Fire(_) => Effect::Fire,
        ForwardLook::Sprite(_) => Effect::Sprite,
        ForwardLook::ByAngle(..) => Effect::ByAngle,
        ForwardLook::Cone(_) => Effect::Cone,
        ForwardLook::Ball(_) => Effect::Ball,
        ForwardLook::Water(_) => Effect::Water,
        ForwardLook::SkyDome(_) => Effect::SkyDome,
        ForwardLook::Sky(_) => Effect::Sky,
        ForwardLook::FalseTranslucency(_) => Effect::FalseTranslucency,
        ForwardLook::OntoSphere(_) => Effect::OntoSphere,
    });
    let decal = decal.as_ref().map(|_| Effect::Decal);
    let distortion = distortion.as_ref().map(|_| Effect::Distortion);
    [terrain, decal, lit, forward, distortion]
        .into_iter()
        .flatten()
}

/// The heights of a relief that are in no archive, as in `tiled/trash/debrisstone_s`: no build has them, and the surface
/// is the author's without them.
fn no_heights(files: &impl Files, path: &Path, surface: &file::Surface<'_>) -> Option<NoFile> {
    let texture = surface.relief.as_ref()?.heights.path();
    files.stamp(&texture).is_none().then(|| NoFile {
        material: path.clone(),
        part: Part::Relief,
        texture,
    })
}

#[derive(Default)]
pub struct Textures {
    /// `None` for a file that is no flat picture.
    by_bytes: HashMap<Stamp, Option<TextureId>>,
    pub rows: Column<TextureId, texture::Texture>,
    pub names: Column<TextureId, Path>,
    by_class: HashMap<Class, ClassId>,
    pub classes: Column<ClassId, Class>,
    /// Holds a file while its head is read.
    file: Vec<u8>,
}

impl Textures {
    /// The texture `name` that the file `by` has in the slot of the name `slot`, read when it is asked for first.
    pub fn of(
        &mut self,
        files: &mut impl Files,
        by: &Path,
        slot: &'static str,
        name: Option<&TextureName<'_>>,
    ) -> Result<Option<TextureId>, MapError> {
        name.map(|name| self.need(files, by, slot, name))
            .transpose()
    }

    /// The same of one that has to be there.
    pub fn need(
        &mut self,
        files: &mut impl Files,
        by: &Path,
        slot: &'static str,
        name: &TextureName<'_>,
    ) -> Result<TextureId, MapError> {
        let texture = name.path();
        let Some(stamp) = files.stamp(&texture) else {
            return Err(MapError::NoFile {
                by: by.clone(),
                file: texture,
            });
        };
        let taken = self.take(files, &texture, stamp)?;
        taken.ok_or_else(|| MapError::NotFlat {
            by: by.clone(),
            slot,
            texture,
        })
    }

    /// `None`: the file is no flat picture.
    fn take(
        &mut self,
        files: &mut impl Files,
        path: &Path,
        stamp: Stamp,
    ) -> Result<Option<TextureId>, MapError> {
        if let Some(taken) = self.by_bytes.get(&stamp) {
            return Ok(*taken);
        }
        let texture = Texture::parse(path, files.read(path, &mut self.file)?)?;
        let taken = match texture.shape() {
            Shape::Flat => {
                let class = Class {
                    format: texture.format(),
                    width: texture.width(),
                    height: texture.height(),
                    mips: texture.mips(),
                };
                let class = match self.by_class.get(&class) {
                    Some(known) => *known,
                    None => {
                        let new = self.classes.push(class)?;
                        self.by_class.insert(class, new);
                        new
                    }
                };
                self.names.push(path.clone())?;
                Some(self.rows.push(texture::Texture {
                    class,
                    encoding: texture.encoding(),
                })?)
            }
            Shape::Cube | Shape::Volume { .. } => None,
        };
        self.by_bytes.insert(stamp, taken);
        Ok(taken)
    }
}
