// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;

use game_files::material::{self as file, ForwardLook, Lit};
use game_files::space::Authored;
use game_files::texture::Shape;
use game_files::{Files, MaterialName, Path, Stamp, Texture, TextureName};

use crate::ids::{ClassId, Column, MaterialId, TextureId};
use crate::material::{
    Amount, Base, BlendedOver, Cut, DetailColour, DetailNormal, Emission, Layers, Light, Mapped,
    Material, Relief, Second, TiledMask, Tint, TintBy, Waves, Weight,
};
use crate::texture::{self, Class};
use crate::undrawn::{Effect, Part};
use crate::{MapError, NoFile, Slot, Undrawn, Unseen};

/// The materials taken so far, and their textures.
#[derive(Default)]
pub struct Materials {
    by_name: HashMap<MaterialName<'static>, Look>,
    pub rows: Column<MaterialId, Material>,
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
    pub fn get(&self, material: MaterialId) -> &Material {
        &self.rows[material]
    }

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
                unseen.extend(parts(surface).map(Unseen::Part));
                let mut reader = Reader {
                    files,
                    path,
                    textures: &mut self.textures,
                    undrawn,
                };
                let row = reader.surface(surface, *casts)?;
                self.names.push(path.clone())?;
                Some(self.rows.push(row)?)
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

/// All that a material draws and [`Material`] is not.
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

fn parts(surface: &file::Surface<'_>) -> impl Iterator<Item = Part> {
    [
        surface.skin.as_ref().map(|_| Part::Skin),
        surface.sequence.as_ref().map(|_| Part::Sequence),
        surface.displacement.as_ref().map(|_| Part::Displacement),
    ]
    .into_iter()
    .flatten()
}

/// Turns the effect of one material file into a [`Material`].
struct Reader<'taking, F> {
    files: &'taking mut F,
    path: &'taking Path,
    textures: &'taking mut Textures,
    undrawn: &'taking mut Undrawn,
}

impl<F: Files> Reader<'_, F> {
    fn surface(
        &mut self,
        surface: &file::Surface<'_>,
        casts: file::Casts,
    ) -> Result<Material, MapError> {
        // Every field is named, so that a new one is not overlooked. The last three are in `parts`.
        let file::Surface {
            sides,
            base,
            tint,
            cut,
            layers,
            roughness,
            fresnel,
            specular: (specular_colour, specular_multiplier),
            specular_map,
            normal,
            detail_normal,
            detail_colour,
            translucency,
            emission,
            rim,
            drift,
            relief,
            wind,
            blended_over,
            waves,
            skin: _,
            sequence: _,
            displacement: _,
        } = surface;
        let tint = match tint {
            Some(tint) => Some(Tint {
                mask: self.texture(Slot::TintMask, &tint.mask)?,
                by: match tint.by {
                    file::TintBy::Colour(colour) => TintBy::Colour(self.light(colour)?),
                    file::TintBy::Hue(turn) => TintBy::Hue(turn),
                },
            }),
            None => None,
        };
        let emission = match emission {
            Some(emission) => {
                let colour = self.light(emission.paint.colour)?.shares();
                Some(Emission {
                    texture: self.optional(Slot::Emission, emission.paint.texture.as_ref())?,
                    light: self.shares(colour.map(|share| share * emission.multiplier))?,
                    flicker: emission.flicker,
                })
            }
            None => None,
        };
        let detail_normal = match detail_normal {
            Some(detail) => Some(DetailNormal {
                texture: self.texture(Slot::DetailNormal, &detail.texture)?,
                scale: detail.scale,
                tile: detail.tile,
            }),
            None => None,
        };
        let detail_colour = match detail_colour {
            Some(detail) => Some(DetailColour {
                texture: self.texture(Slot::DetailColour, &detail.texture)?,
                tile: detail.tile,
            }),
            None => None,
        };
        let blended_over = match blended_over {
            Some(over) => Some(BlendedOver {
                normal: self.texture(Slot::BlendedNormal, &over.normal)?,
                base: self.texture(Slot::BlendedBase, &over.base)?,
            }),
            None => None,
        };
        let waves = match waves {
            Some(waves) => Some(Waves {
                texture: self.texture(Slot::Waves, &waves.texture)?,
                speed: waves.speed,
                intensity: waves.intensity,
                tile: waves.tile,
            }),
            None => None,
        };
        let specular_map = match specular_map {
            Some(map) => Some(self.mapped(Slot::Specular, map)?),
            None => None,
        };
        Ok(Material {
            sides: *sides,
            casts,
            base: Base {
                texture: self.optional(Slot::Base, base.texture.as_ref())?,
                colour: self.light(base.colour)?,
                alpha: base.colour.0[3],
            },
            tint,
            cut: Cut {
                below: cut.below,
                pattern: self.optional(Slot::Holes, cut.pattern.as_ref())?,
            },
            layers: self.layers(layers)?,
            roughness: self.amount(Slot::Roughness, roughness)?,
            fresnel: self.amount(Slot::Fresnel, fresnel)?,
            specular: self.light(*specular_colour)?.shares()[0] * specular_multiplier[0],
            specular_map,
            normal: self.optional(Slot::Normal, normal.as_ref())?,
            detail_normal,
            detail_colour,
            translucency: self.optional(Slot::Translucency, translucency.as_ref())?,
            emission,
            rim: *rim,
            drift: *drift,
            relief: self.relief(relief.as_ref())?,
            wind: *wind,
            blended_over,
            waves,
        })
    }

    fn layers(&mut self, layers: &file::Layers<'_>) -> Result<Layers, MapError> {
        Ok(match layers {
            file::Layers::One => Layers::One,
            file::Layers::Two(second) => Layers::Two(Second {
                base: self.texture(Slot::SecondBase, &second.base)?,
                normal: self.optional(Slot::SecondNormal, second.normal.as_ref())?,
                tile: second.tile,
                weight: self.weight(&second.weight)?,
            }),
            file::Layers::Torn(weight) => Layers::Torn(self.weight(weight)?),
        })
    }

    fn weight(&mut self, weight: &file::Weight<'_>) -> Result<Weight, MapError> {
        let mask = match &weight.mask {
            Some(mask) => Some(TiledMask {
                texture: self.texture(Slot::WeightMask, &mask.texture)?,
                scale: mask.scale,
                turn: mask.turn,
            }),
            None => None,
        };
        Ok(Weight {
            falloff: weight.falloff,
            strength: weight.strength,
            mask,
        })
    }

    /// Off where its heights are in no archive, as in `tiled/trash/debrisstone_s`: no build has them, and the surface
    /// is the author's without them.
    fn relief(&mut self, relief: Option<&file::Relief<'_>>) -> Result<Option<Relief>, MapError> {
        let Some(relief) = relief else {
            return Ok(None);
        };
        let texture = relief.heights.path();
        if self.files.stamp(&texture).is_none() {
            self.undrawn.lacks(NoFile {
                material: self.path.clone(),
                slot: Slot::Relief,
                texture,
            });
            return Ok(None);
        }
        Ok(Some(Relief {
            heights: self.texture(Slot::Relief, &relief.heights)?,
            scale: relief.scale,
        }))
    }

    /// The program computes `from + (to - from) * texture`, so a range of nothing is one number and needs no texture.
    fn amount<T: Copy + PartialEq>(
        &mut self,
        slot: Slot,
        amount: &file::Amount<'_, T>,
    ) -> Result<Amount<T>, MapError> {
        Ok(match amount {
            file::Amount::Same(number) => Amount::Same(*number),
            file::Amount::Mapped(range) if range.from == range.to => Amount::Same(range.from),
            file::Amount::Mapped(mapped) => Amount::Mapped(self.mapped(slot, mapped)?),
        })
    }

    fn mapped<T: Copy>(
        &mut self,
        slot: Slot,
        mapped: &file::Mapped<'_, T>,
    ) -> Result<Mapped<T>, MapError> {
        Ok(Mapped {
            texture: self.texture(slot, &mapped.texture)?,
            from: mapped.from,
            to: mapped.to,
        })
    }

    fn optional(
        &mut self,
        slot: Slot,
        name: Option<&TextureName<'_>>,
    ) -> Result<Option<TextureId>, MapError> {
        name.map(|name| self.texture(slot, name)).transpose()
    }

    fn texture(&mut self, slot: Slot, name: &TextureName<'_>) -> Result<TextureId, MapError> {
        let texture = name.path();
        let Some(stamp) = self.files.stamp(&texture) else {
            return Err(MapError::NoFile {
                by: self.path.clone(),
                file: texture,
            });
        };
        (self.textures.take(self.files, &texture, stamp)?).ok_or_else(|| MapError::NotFlat {
            material: self.path.clone(),
            slot,
            texture,
        })
    }

    /// The game raises what the author saw to 2.2 (0x1BFCB0).
    fn light(&self, Authored([red, green, blue, _]): Authored) -> Result<Light, MapError> {
        // Of a number less than 0 the power is no number.
        self.shares([red, green, blue].map(|share| f64::from(share).powf(2.2) as f32))
    }

    fn shares(&self, shares: [f32; 3]) -> Result<Light, MapError> {
        Light::new(shares).ok_or_else(|| MapError::NoLight {
            material: self.path.clone(),
            shares,
        })
    }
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
