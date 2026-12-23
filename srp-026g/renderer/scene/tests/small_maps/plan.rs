// SPDX-License-Identifier: GPL-3.0-or-later
//! A small project as plain numbers, and the files the game would have of it.

use std::collections::{BTreeSet, HashMap};

use binary_config_parser::ConfigValue::{self, Boolean, Float, Float3, Float4, Integer};
use game_files::{Files, Path, ReadError, Stamp};
use proptest::prelude::*;

/// Numbers between plans are places in the lists, taken by what is left after a division by their length.
#[derive(Clone, Debug)]
pub struct Plan {
    pub materials: Vec<Material>,
    pub meshes: Vec<Mesh>,
    pub models: Vec<Model>,
    pub stills: Vec<Still>,
}

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub stages: Stages,
    pub two_sided: bool,
    pub casts: bool,
    pub cut: bool,
    /// Texture `i` is 4 << `i` texels wide.
    pub base: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stages {
    Solid,
    Water,
    Both,
}

#[derive(Clone, Debug)]
pub struct Mesh {
    pub coloured: bool,
    pub places: Vec<[f32; 3]>,
    pub triangles: Vec<[u16; 3]>,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub surfaces: Vec<Surface>,
}

#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub mesh: usize,
    /// In the plain set and in set 1.
    pub materials: [usize; 2],
    pub levels: [bool; 3],
}

#[derive(Clone, Copy, Debug)]
pub struct Still {
    pub model: usize,
    pub variant: usize,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

fn material() -> impl Strategy<Value = Material> {
    let stages = prop_oneof![
        3 => Just(Stages::Solid),
        1 => Just(Stages::Water),
        1 => Just(Stages::Both),
    ];
    let base = prop::option::of(0..3_u32);
    (stages, any::<[bool; 3]>(), base).prop_map(|(stages, [two_sided, casts, cut], base)| {
        Material {
            stages,
            two_sided,
            casts,
            cut,
            base,
        }
    })
}

fn mesh() -> impl Strategy<Value = Mesh> {
    let places = prop::collection::vec(prop::array::uniform3(-9.0_f32..9.0), 1..6);
    let triangles = prop::collection::vec(prop::array::uniform3(any::<u16>()), 0..4);
    (any::<bool>(), places, triangles).prop_map(|(coloured, places, triangles)| {
        let vertices = u16::try_from(places.len()).expect("under 6");
        Mesh {
            coloured,
            places,
            triangles: triangles
                .into_iter()
                .map(|corners| corners.map(|corner| corner % vertices))
                .collect(),
        }
    })
}

fn still() -> impl Strategy<Value = Still> {
    let scale = prop_oneof![
        2 => Just([1.0; 3]),
        1 => prop::array::uniform3(prop_oneof![-3.0_f32..-0.01, 0.01_f32..3.0]),
    ];
    (
        any::<usize>(),
        0..2_usize,
        prop::array::uniform3(-900.0_f32..900.0),
        prop::array::uniform3(-7.0_f32..7.0),
        scale,
    )
        .prop_map(|(model, variant, position, rotation, scale)| Still {
            model,
            variant,
            position,
            rotation,
            scale,
        })
}

pub fn plans() -> impl Strategy<Value = Plan> {
    let surface = (any::<usize>(), any::<[usize; 2]>(), any::<[bool; 3]>()).prop_map(
        |(mesh, materials, levels)| Surface {
            mesh,
            materials,
            levels,
        },
    );
    let model = prop::collection::vec(surface, 0..5).prop_map(|surfaces| Model { surfaces });
    (
        prop::collection::vec(material(), 1..4),
        prop::collection::vec(mesh(), 1..4),
        prop::collection::vec(model, 1..4),
        prop::collection::vec(still(), 0..9),
    )
        .prop_map(|(materials, meshes, models, stills)| {
            let mut plan = Plan {
                materials,
                meshes,
                models,
                stills,
            };
            for surface in plan.models.iter_mut().flat_map(|model| &mut model.surfaces) {
                surface.mesh %= plan.meshes.len();
                surface.materials = surface.materials.map(|it| it % plan.materials.len());
            }
            for still in &mut plan.stills {
                still.model %= plan.models.len();
            }
            plan
        })
}

/// Files in memory, by path.
#[derive(Clone, Default)]
pub struct Archive(pub HashMap<String, Vec<u8>>);

impl Files for Archive {
    /// The checksum is how many different contents are less, so that no two have the same.
    fn stamp(&self, path: &Path) -> Option<Stamp> {
        let bytes = self.0.get(path.as_str())?;
        let less: BTreeSet<_> = self.0.values().filter(|other| *other < bytes).collect();
        Some(Stamp {
            size: u32::try_from(bytes.len()).expect("a small file"),
            checksum: u32::try_from(less.len()).expect("a small archive"),
        })
    }

    fn read<'buffer>(
        &mut self,
        path: &Path,
        into: &'buffer mut Vec<u8>,
    ) -> Result<&'buffer [u8], ReadError> {
        let bytes = self.0.get(path.as_str());
        *into = bytes.cloned().ok_or(ReadError::NoSuchFile(path.clone()))?;
        Ok(into)
    }
}

pub fn table(entries: &[(&str, ConfigValue)]) -> ConfigValue {
    let owned = |(name, value): &(&str, ConfigValue)| ((*name).to_owned(), value.clone());
    ConfigValue::Named(entries.iter().map(owned).collect())
}

fn text(text: impl Into<String>) -> ConfigValue {
    ConfigValue::String(text.into())
}

/// The parameters of an effect, or the state of a stage.
fn valued(entries: &[(&'static str, ConfigValue)]) -> Vec<(&'static str, ConfigValue)> {
    (entries.iter())
        .map(|(key, value)| (*key, table(&[("value", value.clone())])))
        .collect()
}

impl Material {
    fn file(&self, changes: &[(&'static str, ConfigValue)]) -> ConfigValue {
        const OFF: &[&str] = &[
            "alpha_test_consider_vertex_blend",
            "apply_sequence_to_normals_only",
            "use_alphablended_normal",
            "use_constant_mask_color",
            "use_detail_nmap",
            "use_displacement",
            "use_emissive",
            "use_fuzziness",
            "use_masked_diffuse_color",
            "use_nmap",
            "use_normal_waves",
            "use_olta",
            "use_parallax",
            "use_sequence",
            "use_subsurface_scattering",
            "use_tditail_diffuse",
            "use_tfresnel",
            "use_troughness",
            "use_tspecular_intensity",
            "use_ttranslucency",
            "use_uv_scrolling",
        ];
        let stage = |effect: &str, state: &[_], numbers: &[_]| {
            let mut inside = vec![("effect_id", text(effect))];
            inside.extend(valued(numbers));
            let mut stage = valued(state);
            stage.push(("effect", table(&inside)));
            table(&stage)
        };
        let mut stages = Vec::new();
        if self.stages != Stages::Water {
            let state = [
                ("is_cast_shadow", Boolean(self.casts)),
                ("with_particles", Boolean(false)),
                ("with_skeletal_meshes", Boolean(false)),
                ("with_static_vertex_color_meshes", Boolean(false)),
                ("with_vegetation", Boolean(false)),
            ];
            let mut numbers: Vec<_> = OFF.iter().map(|key| (*key, Boolean(false))).collect();
            let base = self.base.unwrap_or_default();
            numbers.extend([
                ("constant_diffuse", Float4([0.5, 1.0, 0.0, 0.25])),
                ("constant_fresnel", Float(0.04)),
                ("constant_roughness", Float(0.5)),
                ("constant_specular_color", Float4([0.5, 1.0, 1.0, 1.0])),
                ("constant_specular_color_multiplier", Float3([2.0; 3])),
                ("texture_diffuse", text(texture(base))),
                ("two_sided", Boolean(self.two_sided)),
                ("use_alpha_test", Boolean(self.cut)),
                ("use_tdiffuse", Boolean(self.base.is_some())),
                ("vertex_blend_technique", Integer(0)),
                ("wind_motion", Integer(0)),
            ]);
            for (key, value) in changes {
                numbers.retain(|(old, _)| old != key);
                numbers.push((key, value.clone()));
            }
            stages.push(("g_stage", stage("g_stage_default", &state, &numbers)));
        }
        if self.stages != Stages::Solid {
            let state = [
                ("draw_to_gbuffer", Boolean(false)),
                ("force_pre_distortion", Boolean(false)),
                ("two_sided", Boolean(false)),
            ];
            let numbers = [
                ("foam_intensity", Float(0.5)),
                ("soft_intersection_factor", Float(0.5)),
                ("water_fog_color", Float4([1.0; 4])),
                ("wave_fog_density", Float(1.0)),
            ];
            let water = stage("forward_default_simpe_water", &state, &numbers);
            stages.push(("forward", water));
        }
        table(&[("material", table(&stages))])
    }
}

impl Mesh {
    /// Vertex `i` has the byte 16 `i` + `k` in each place `k` of what is no position.
    pub fn rest(vertex: usize) -> [u8; 16] {
        std::array::from_fn(|k| (vertex * 16 + k) as u8)
    }

    pub fn colour(vertex: usize) -> [u8; 4] {
        [vertex as u8, 1, 2, 3]
    }

    fn file(&self) -> Vec<u8> {
        let mut vertices = (self.places.len() as u32).to_le_bytes().to_vec();
        for (vertex, place) in self.places.iter().enumerate() {
            vertices.extend(place.iter().flat_map(|number| number.to_le_bytes()));
            vertices.extend(Self::rest(vertex));
            if self.coloured {
                vertices.extend(Self::colour(vertex));
            }
        }
        let mut indices = (self.triangles.len() as u32 * 3).to_le_bytes().to_vec();
        let corners = self.triangles.iter().flatten();
        indices.extend(corners.flat_map(|index| index.to_le_bytes()));
        let chunk = |kind: u32, body: Vec<u8>| {
            [
                &kind.to_le_bytes()[..],
                &(body.len() as u32).to_le_bytes(),
                &body,
            ]
            .concat()
        };
        [chunk(3, vertices), chunk(4, indices)].concat()
    }
}

pub fn texture(number: u32) -> String {
    format!("t{number}")
}

/// A DXT1 file of one mip, `side` texels wide and high.
pub fn dds(side: u32, caps: u32) -> Vec<u8> {
    let mut file = vec![0; 128];
    let dxt1 = u32::from_le_bytes(*b"DXT1");
    let header = [
        (4, 124),
        (12, side),
        (16, side),
        (28, 1),
        (80, 4),
        (84, dxt1),
        (112, caps),
    ];
    for (at, value) in header {
        file[at..at + 4].copy_from_slice(&u32::to_le_bytes(value));
    }
    file[..4].copy_from_slice(b"DDS ");
    let faces = if caps == 0 { 1 } else { 6 };
    file.resize(128 + (side / 4 * (side / 4) * 8 * faces) as usize, 0);
    file.push(1);
    file
}

/// Deliberately smaller than most meshes, as the files' boxes are at times.
fn corners() -> (&'static str, ConfigValue) {
    let corners = [("min", Float3([-1.0; 3])), ("max", Float3([1.0; 3]))];
    ("bounding_box", table(&corners))
}

impl Plan {
    pub const PROJECT: &'static str = "projects/small/client_project";

    pub fn archive(&self) -> Archive {
        let mut files = HashMap::new();
        for number in 0..3 {
            files.insert(
                format!("textures/{}.dds", texture(number)),
                dds(4 << number, 0),
            );
        }
        let mut write = |path: String, value: &ConfigValue| {
            files.insert(path, value.to_bytes().expect("a small table"));
        };
        for (number, material) in self.materials.iter().enumerate() {
            write(
                format!("material_instances/m{number}.material"),
                &material.file(&[]),
            );
        }
        let mut meshes = Vec::new();
        for (number, model) in self.models.iter().enumerate() {
            let folder = format!("models/model{number}.model");
            let named = |level: usize| {
                let surfaces = (model.surfaces.iter().enumerate())
                    .filter(|(_, surface)| surface.levels[level])
                    .map(|(number, _)| text(format!("s{number}")));
                table(&[("surfaces", ConfigValue::Indexed(surfaces.collect()))])
            };
            let levels = [("LOD0", named(0)), ("LOD1", named(1)), ("LOD2", named(2))];
            let of = |set: usize| {
                let surfaces = model.surfaces.iter().enumerate().map(|(number, surface)| {
                    let material = text(format!("m{}", surface.materials[set]));
                    (format!("s{number}"), table(&[("material_name", material)]))
                });
                ConfigValue::Named(surfaces.collect())
            };
            let settings = table(&[
                ("lod_hierrarchy", table(&levels)),
                ("material_settings", of(0)),
                ("material_settings_1", of(1)),
            ]);
            write(format!("{folder}/settings"), &settings);
            let properties = table(&[corners(), ("src_filename", text("model.mb"))]);
            write(format!("{folder}/render/export_properties"), &properties);
            for (number, surface) in model.surfaces.iter().enumerate() {
                let mesh = &self.meshes[surface.mesh];
                let folder = format!("{folder}/render/s{number}");
                let layout = Integer(if mesh.coloured { 2 } else { 0 });
                let properties = table(&[corners(), ("type", layout)]);
                write(format!("{folder}/export_properties"), &properties);
                meshes.push((format!("{folder}/converted_model"), mesh.file()));
            }
        }
        let stills = self.stills.iter().map(|still| {
            table(&[
                ("lib_name", text("nothing")),
                ("visual_name", text(still.name())),
                ("position", Float3(still.position)),
                ("rotation", Float3(still.rotation)),
                ("scale", Float3(still.scale)),
            ])
        });
        let none = || ConfigValue::Indexed(Vec::new());
        let project = table(&[
            ("project_name", text("small")),
            ("render_visuals", ConfigValue::Indexed(stills.collect())),
            ("temporary_render_visuals", none()),
            ("collision_objects", none()),
            ("temporary_collision_objects", none()),
            ("client_objects", none()),
        ]);
        write(Self::PROJECT.to_owned(), &project);
        files.extend(meshes);
        Archive(files)
    }
}

impl Still {
    fn name(&self) -> String {
        match self.variant {
            0 => format!("model{}", self.model),
            set => format!("model{}[{set}]", self.model),
        }
    }
}

pub fn white(share: f32) -> ConfigValue {
    Float4([share; 4])
}

/// The file of a plain solid material with these parameters besides.
pub fn solid(changes: &[(&'static str, ConfigValue)]) -> Vec<u8> {
    let plain = Material {
        stages: Stages::Solid,
        two_sided: false,
        casts: true,
        cut: false,
        base: None,
    };
    plain.file(changes).to_bytes().expect("a small table")
}
