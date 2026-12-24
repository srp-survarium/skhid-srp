// SPDX-License-Identifier: GPL-3.0-or-later
//! What the files name in one another, and the numbers out of all reason that are kept as they are.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::io::Write;

use game_files::material::{Layers, Look, Solid};
use game_files::mesh::Extra;
use game_files::project::Kind as ObjectKind;
use game_files::texture::Shape;
use game_files::{
    BindPose, Files, Material, Model, Path, SkeletonName, SkinnedName, StillName, Variant,
};

use crate::kinds::Parsed;
use crate::{Archives, Seen};

#[derive(Default)]
pub struct Links {
    nowhere: Seen,
    /// Materials with a number that no author meant.
    odd: Seen,
    kinds: Seen,
    textures: Seen,
    /// The bones of each skeleton. Skeletons come before models in the archive's order.
    skeletons: HashMap<String, HashSet<String>>,
    /// The numbers of the sets of materials of each still that a project asked for; `None` without a file.
    stills: HashMap<String, Option<Vec<Variant>>>,
    /// The folder looked at last, and how many bones its bind pose has.
    bones: Option<(String, usize)>,
}

impl Links {
    fn need(&mut self, files: &Archives, what: &str, named: &Path, by: &Path) {
        if files.stamp(named).is_none() {
            self.nowhere
                .add(format!("no {what}"), &format!("{by} -> {named}"));
        }
    }

    pub fn follow(
        &mut self,
        parsed: &Parsed<'_>,
        path: &Path,
        files: &mut Archives,
    ) -> Result<(), Box<dyn Error>> {
        match parsed {
            Parsed::Project(project) => {
                let stills = project.stills.iter().map(|still| &still.model);
                let of_modes = project.mode_stills.iter().map(|still| &still.model);
                for asked in stills.chain(of_modes) {
                    let name = asked.model.as_str();
                    if !self.stills.contains_key(name) {
                        let variants = variants(&asked.model, files)?;
                        self.stills.insert(name.to_owned(), variants);
                    }
                    let missing = match &self.stills[name] {
                        None => format!("no still {name}"),
                        Some(variants) if !variants.contains(&asked.variant) => {
                            format!("no variant {} of the still {name}", asked.variant.number())
                        }
                        Some(_) => continue,
                    };
                    self.nowhere.add(missing, path.as_str());
                }
                for object in &project.objects {
                    let debug = format!("{:?}", object.kind);
                    let kind = debug.split(['(', ' ']).next().unwrap_or_default();
                    self.kinds.add(kind.to_owned(), path.as_str());
                    match &object.kind {
                        ObjectKind::Moving(moving) => {
                            self.need(files, "skinned model", &moving.model.path(), path);
                        }
                        ObjectKind::EnvironmentProbe(probe) => {
                            for cube in [probe.cube.path(), probe.diffuse_cube().path()] {
                                self.need(files, "probe's cube", &cube, path);
                            }
                        }
                        ObjectKind::Decal(decal) => {
                            self.need(files, "decal's material", &decal.material.path(), path);
                        }
                        _ => {}
                    }
                }
            }
            Parsed::Model(model) => self.model(model, path, files)?,
            Parsed::Material(material) => {
                for texture in material.textures() {
                    self.need(files, "texture", &texture.path(), path);
                }
                self.odd_numbers(material, path);
            }
            Parsed::SkeletonName(name) => self.need(files, "skeleton", &name.path(), path),
            Parsed::ModelProperties(properties) => {
                for locator in &properties.locators {
                    if let Some(bone) = locator.bone
                        && bone as usize >= self.bones_of(path, files)?
                    {
                        self.nowhere
                            .add("no bone of a locator".to_owned(), path.as_str());
                    }
                }
            }
            Parsed::Mesh(mesh) => {
                let most = (mesh.vertices().iter())
                    .filter_map(|vertex| match vertex.extra {
                        Extra::Bones { bones, .. } => bones.into_iter().max(),
                        Extra::None | Extra::Colour(_) => None,
                    })
                    .max();
                if let Some(most) = most
                    && usize::from(most) >= self.bones_of(path, files)?
                {
                    self.nowhere
                        .add("no bone of a vertex".to_owned(), path.as_str());
                }
            }
            Parsed::Texture(texture) => {
                let shape = match texture.shape() {
                    Shape::Volume { .. } => "Volume",
                    Shape::Flat => "Flat",
                    Shape::Cube => "Cube",
                };
                let texture = format!("{:?} {shape} {:?}", texture.format(), texture.encoding());
                self.textures.add(texture, path.as_str());
            }
            Parsed::Skeleton(skeleton) => {
                let names = skeleton.bones().iter().map(|bone| bone.name.to_string());
                self.skeletons
                    .insert(path.as_str().to_owned(), names.collect());
            }
            Parsed::BindPose(pose) => self.pose(pose, path, files)?,
            Parsed::MeshProperties => {}
        }
        Ok(())
    }

    fn model(
        &mut self,
        model: &Model<'_>,
        path: &Path,
        files: &Archives,
    ) -> Result<(), Box<dyn Error>> {
        let name = (path.as_str().trim_start_matches("models/")).trim_end_matches("/settings");
        let mesh: Box<dyn Fn(&str) -> _> = match name.strip_suffix(".skinned_model") {
            Some(name) => {
                let name = SkinnedName::new(name)?;
                Box::new(move |surface| name.mesh(surface))
            }
            None => {
                let name = StillName::new(name.trim_end_matches(".model"))?;
                Box::new(move |surface| name.mesh(surface))
            }
        };
        for surface in model.levels().iter().flatten() {
            self.need(files, "mesh of a level's surface", &mesh(surface)?, path);
        }
        for (_, surfaces) in model.variants() {
            for (surface, material) in surfaces {
                self.need(
                    files,
                    "mesh of a surface with a material",
                    &mesh(surface)?,
                    path,
                );
                self.need(files, "material", &material.path(), path);
            }
        }
        Ok(())
    }

    fn pose(
        &mut self,
        pose: &BindPose<'_>,
        path: &Path,
        files: &mut Archives,
    ) -> Result<(), Box<dyn Error>> {
        let named = Path::new(path.as_str().replace("/render/bind_pose", "/skeleton"))?;
        let mut buffer = Vec::new();
        let skeleton = SkeletonName::parse(&named, files.read(&named, &mut buffer)?)?.path();
        let bones = (self.skeletons.get(skeleton.as_str())).ok_or("a skeleton after its model")?;
        for bone in &pose.bones {
            if !bones.contains(bone.name.as_ref()) {
                self.nowhere.add(
                    format!("no bone {} in the skeleton", bone.name),
                    path.as_str(),
                );
            }
            if bone
                .place
                .scale
                .0
                .iter()
                .any(|scale| (scale - 1.0).abs() > 1e-3)
            {
                self.odd
                    .add("a bone that is scaled".to_owned(), path.as_str());
            }
        }
        Ok(())
    }

    /// How many bones the model has that `path` is a file of.
    fn bones_of(&mut self, path: &Path, files: &mut Archives) -> Result<usize, Box<dyn Error>> {
        let (folder, _) = path
            .as_str()
            .split_once("/render/")
            .ok_or("no file of a model")?;
        if let Some((last, bones)) = &self.bones
            && last == folder
        {
            return Ok(*bones);
        }
        let pose = Path::new(format!("{folder}/render/bind_pose"))?;
        let mut buffer = Vec::new();
        let bones = BindPose::parse(&pose, files.read(&pose, &mut buffer)?)?
            .bones
            .len();
        self.bones = Some((folder.to_owned(), bones));
        Ok(bones)
    }

    fn odd_numbers(&mut self, material: &Material<'_>, path: &Path) {
        let Some(Solid {
            look: Look::Surface(surface),
            ..
        }) = &material.solid
        else {
            return;
        };
        if surface
            .cut
            .below
            .is_some_and(|below| below.alpha.abs() > 1.0)
        {
            self.odd.add(
                "a cut below an alpha that is none".to_owned(),
                path.as_str(),
            );
        }
        let weight = match &surface.layers {
            Layers::One => None,
            Layers::Two(second) => Some(&second.weight),
            Layers::Torn(weight) => Some(weight),
        };
        if weight.is_some_and(|weight| weight.strength < 0.0) {
            self.odd
                .add("a strength of a layer below 0".to_owned(), path.as_str());
        }
    }

    pub fn print(&self, out: &mut impl Write) -> std::io::Result<()> {
        self.kinds.print(out, "kinds of object")?;
        self.textures.print(out, "kinds of texture")?;
        self.nowhere.print(out, "names that lead nowhere")?;
        self.odd.print(out, "odd numbers, kept")
    }
}

fn variants(
    still: &StillName<'_>,
    files: &mut Archives,
) -> Result<Option<Vec<Variant>>, Box<dyn Error>> {
    let path = still.path();
    if files.stamp(&path).is_none() {
        return Ok(None);
    }
    let mut buffer = Vec::new();
    let model = Model::parse(&path, files.read(&path, &mut buffer)?)?;
    Ok(Some(model.variants().map(|(variant, _)| variant).collect()))
}
