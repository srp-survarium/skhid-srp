// SPDX-License-Identifier: GPL-3.0-or-later
//! Which parser a file is for, by its path.

use game_files::mesh::Layout;
use game_files::{
    BindPose, Files, Material, Mesh, MeshProperties, Model, ModelProperties, ParseError, Path,
    Project, Skeleton, SkeletonName, Texture,
};

use crate::Archives;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Project,
    Model,
    ModelProperties,
    MeshProperties,
    Mesh,
    Material,
    Texture,
    SkeletonName,
    Skeleton,
    BindPose,
}

pub enum Parsed<'bytes> {
    Project(Project<'bytes>),
    Model(Model<'bytes>),
    ModelProperties(ModelProperties<'bytes>),
    MeshProperties,
    Mesh(Mesh<'bytes>),
    Material(Box<Material<'bytes>>),
    Texture(Texture<'bytes>),
    SkeletonName(SkeletonName<'bytes>),
    Skeleton(Skeleton<'bytes>),
    BindPose(BindPose<'bytes>),
}

impl Kind {
    pub fn of(path: &Path) -> Option<Self> {
        let path = path.as_str();
        let parts: Vec<_> = path.rsplit('/').collect();
        let extension = |name: &str| {
            name.rsplit_once('.')
                .map(|(_, extension)| extension.to_owned())
        };
        let in_model = |folder: &str| {
            path.starts_with("models/")
                && matches!(
                    extension(folder).as_deref(),
                    Some("model" | "skinned_model")
                )
        };
        Some(match *parts.as_slice() {
            ["client_project", ..] => Self::Project,
            ["settings", folder, ..] if in_model(folder) => Self::Model,
            ["skeleton", folder, ..] if in_model(folder) => Self::SkeletonName,
            ["bind_pose", "render", folder, ..] if in_model(folder) => Self::BindPose,
            ["export_properties", "render", folder, ..] if in_model(folder) => {
                Self::ModelProperties
            }
            ["export_properties", _, "render", folder, ..] if in_model(folder) => {
                Self::MeshProperties
            }
            ["converted_model", _, "render", folder, ..] if in_model(folder) => Self::Mesh,
            [name, ..] => match extension(name)?.as_str() {
                "material" if path.starts_with("material_instances/") => Self::Material,
                "dds" if path.starts_with("textures/") => Self::Texture,
                "skeleton" => Self::Skeleton,
                _ => return None,
            },
            [] => return None,
        })
    }

    pub fn is_config(self) -> bool {
        !matches!(self, Self::Mesh | Self::Texture | Self::BindPose)
    }

    /// `layout` is of a mesh; no other kind looks at it.
    pub fn parse<'bytes>(
        self,
        path: &Path,
        layout: Layout,
        bytes: &'bytes [u8],
    ) -> Result<Parsed<'bytes>, ParseError> {
        Ok(match self {
            Self::Project => Parsed::Project(Project::parse(path, bytes)?),
            Self::Model => Parsed::Model(Model::parse(path, bytes)?),
            Self::ModelProperties => Parsed::ModelProperties(ModelProperties::parse(path, bytes)?),
            Self::MeshProperties => {
                MeshProperties::parse(path, bytes)?;
                Parsed::MeshProperties
            }
            Self::Mesh => Parsed::Mesh(Mesh::parse(path, layout, bytes)?),
            Self::Material => Parsed::Material(Box::new(Material::parse(path, bytes)?)),
            Self::Texture => Parsed::Texture(Texture::parse(path, bytes)?),
            Self::SkeletonName => Parsed::SkeletonName(SkeletonName::parse(path, bytes)?),
            Self::Skeleton => Parsed::Skeleton(Skeleton::parse(path, bytes)?),
            Self::BindPose => Parsed::BindPose(BindPose::parse(path, bytes)?),
        })
    }
}

/// The layout that the file beside a mesh gives it.
pub fn layout(
    kind: Kind,
    path: &Path,
    files: &mut Archives,
) -> Result<Layout, Box<dyn std::error::Error>> {
    if kind != Kind::Mesh {
        return Ok(Layout::Still);
    }
    let folder = path.as_str().trim_end_matches("converted_model");
    let beside = Path::new(format!("{folder}export_properties"))?;
    let mut buffer = Vec::new();
    let bytes = files.read(&beside, &mut buffer)?;
    Ok(MeshProperties::parse(&beside, bytes)?.layout)
}
