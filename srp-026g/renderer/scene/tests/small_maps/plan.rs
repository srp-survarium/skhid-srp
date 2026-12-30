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
    /// Those of the first station come after all that are of none, and so on.
    pub stills: Vec<Still>,
    pub objects: Vec<Object>,
    pub decals: Vec<Decal>,
    /// How many there are.
    pub lamps: usize,
    pub stations: usize,
}

/// What a thing is to a lamp or a station.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    /// It has nothing to do with one.
    Always,
    Whole(usize),
    Broken(usize),
    /// Of a still: it flies off.
    Loose(usize),
    Station(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Object {
    pub kind: ObjectKind,
    pub part: Part,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ObjectKind {
    Light,
    AmbientLight,
    Moving,
    Particle,
    Probe,
    Wires,
}

#[derive(Clone, Copy, Debug)]
pub struct Decal {
    /// 0 to 2. The last is of no decal.
    pub material: usize,
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub width: f32,
    pub depth: f32,
    pub priority: i32,
    pub on_stills: bool,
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
    pub part: Part,
}

fn part() -> impl Strategy<Value = Part> {
    prop_oneof![
        2 => Just(Part::Always),
        1 => any::<usize>().prop_map(Part::Whole),
        1 => any::<usize>().prop_map(Part::Broken),
        1 => any::<usize>().prop_map(Part::Loose),
        1 => any::<usize>().prop_map(Part::Station),
    ]
}

impl Part {
    /// The part of one of `lamps` or `stations`, by what is left after a division.
    fn among(self, lamps: usize, stations: usize) -> Self {
        match self {
            Self::Station(station) if stations > 0 => Self::Station(station % stations),
            Self::Whole(lamp) if lamps > 0 => Self::Whole(lamp % lamps),
            Self::Broken(lamp) if lamps > 0 => Self::Broken(lamp % lamps),
            Self::Loose(lamp) if lamps > 0 => Self::Loose(lamp % lamps),
            _ => Self::Always,
        }
    }
}

fn object() -> impl Strategy<Value = Object> {
    use ObjectKind::{AmbientLight, Light, Moving, Particle, Probe, Wires};
    let kinds = vec![Light, AmbientLight, Moving, Particle, Probe, Wires];
    (prop::sample::select(kinds), part()).prop_map(|(kind, part)| {
        let part = match (kind, part) {
            (AmbientLight | Probe, Part::Station(_)) => Part::Always,
            (Moving | Wires, Part::Whole(_) | Part::Broken(_) | Part::Loose(_)) => Part::Always,
            // Only a probe has another in its place.
            (Probe, Part::Broken(lamp)) => Part::Broken(lamp),
            (_, Part::Broken(lamp) | Part::Loose(lamp)) => Part::Whole(lamp),
            (_, part) => part,
        };
        Object { kind, part }
    })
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
        part(),
    )
        .prop_map(|(model, variant, position, rotation, scale, part)| Still {
            model,
            variant,
            position,
            rotation,
            scale,
            part,
        })
}

fn decal() -> impl Strategy<Value = Decal> {
    let place = (
        prop::array::uniform3(-900.0_f32..900.0),
        prop::array::uniform3(-7.0_f32..7.0),
    );
    // The first two are no deeper than where every box begins.
    let depth = prop::sample::select(vec![0.005, 0.01, 0.011, 0.5, 4.0]);
    (0..3_usize, place, 0.1_f32..9.0, depth, -1..2, any::<bool>()).prop_map(
        |(material, (position, rotation), width, depth, priority, on_stills)| Decal {
            material,
            position,
            rotation,
            width,
            depth,
            priority,
            on_stills,
        },
    )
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
        prop::collection::vec(object(), 0..12),
        prop::collection::vec(decal(), 0..9),
        (0..4_usize, 0..3_usize),
    )
        .prop_map(|(materials, meshes, models, stills, objects, decals, of)| {
            let (lamps, stations) = of;
            let mut plan = Plan {
                materials,
                meshes,
                models,
                stills,
                objects,
                decals,
                lamps,
                stations,
            };
            for surface in plan.models.iter_mut().flat_map(|model| &mut model.surfaces) {
                surface.mesh %= plan.meshes.len();
                surface.materials = surface.materials.map(|it| it % plan.materials.len());
            }
            for still in &mut plan.stills {
                still.model %= plan.models.len();
                still.part = still.part.among(lamps, stations);
            }
            plan.stills.sort_by_key(|still| match still.part {
                Part::Station(station) => Some(station),
                _ => None,
            });
            for object in &mut plan.objects {
                object.part = object.part.among(lamps, stations);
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

/// Decals' material `number` lets through that part of what is under it.
fn material_of_decals(number: usize) -> ConfigValue {
    let numbers = [
        ("blend_with_geometry_normals", Boolean(false)),
        ("constant_diffuse", white(1.0)),
        ("constant_fresnel", Float(0.04)),
        ("constant_smoothness", Float(0.5)),
        ("constant_specular_mask", Float(1.0)),
        ("diffuse_alpha", Float(number as f32)),
        ("normal_multiplier", Float3([1.0; 3])),
        ("use_nmap", Boolean(false)),
        ("use_normal_mask_texture", Boolean(false)),
        ("use_reflection", Boolean(false)),
        ("use_tdiffuse", Boolean(false)),
        ("use_tfresnel", Boolean(false)),
        ("use_tsmoothness", Boolean(false)),
        ("use_tspecular_mask", Boolean(false)),
    ];
    let mut inside = vec![("effect_id", text("decals_default"))];
    inside.extend(valued(&numbers));
    let stage = table(&[("effect", table(&inside))]);
    table(&[("material", table(&[("decals", stage)]))])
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

/// Six faces of DXT5 with `mips` each. No two of another side or number of mips have the same bytes.
pub fn cube_dds(side: u32, mips: u32) -> Vec<u8> {
    let mut file = dds(4, 0xFE00);
    file.truncate(128);
    let dxt5 = u32::from_le_bytes(*b"DXT5");
    for (at, value) in [(12, side), (16, side), (28, mips), (84, dxt5)] {
        file[at..at + 4].copy_from_slice(&u32::to_le_bytes(value));
    }
    let blocks: u32 = (0..mips).map(|mip| (side >> mip).div_ceil(4).pow(2)).sum();
    file.resize(128 + (blocks * 16 * 6) as usize, side as u8);
    file.push(0);
    file
}

/// Deliberately smaller than most meshes, as the files' boxes are at times.
fn corners() -> (&'static str, ConfigValue) {
    let corners = [("min", Float3([-1.0; 3])), ("max", Float3([1.0; 3]))];
    ("bounding_box", table(&corners))
}

impl Plan {
    pub const PROJECT: &'static str = "projects/small/client_project";

    /// What the probe that is the object `object` saw: of the first two files each has a side of its own.
    pub fn cube(object: usize) -> String {
        format!("probe{}", object % 2)
    }

    pub fn archive(&self) -> Archive {
        self.archive_under(&[environment(&[])])
    }

    pub fn archive_under(&self, weathers: &[ConfigValue]) -> Archive {
        let mut files = HashMap::new();
        for number in 0..3 {
            files.insert(
                format!("textures/{}.dds", texture(number)),
                dds(4 << number, 0),
            );
        }
        files.insert("textures/engine/env_brdf.dds".into(), dds(4, 0));
        for number in 0..2 {
            let cube = Self::cube(number);
            files.insert(
                format!("textures/{cube}.dds"),
                cube_dds(32 << number, 4 + number as u32),
            );
            files.insert(format!("textures/{cube}_diffuse.dds"), cube_dds(16, 3));
        }
        files.insert("material_instances/d2.material".into(), solid(&[]));
        let mut write = |path: String, value: &ConfigValue| {
            files.insert(path, value.to_bytes().expect("a small table"));
        };
        for (number, material) in self.materials.iter().enumerate() {
            write(
                format!("material_instances/m{number}.material"),
                &material.file(&[]),
            );
        }
        for number in 0..2 {
            write(
                format!("material_instances/d{number}.material"),
                &material_of_decals(number),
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
        let stands = |still: &&Still| !matches!(still.part, Part::Station(_));
        let stills = self.stills.iter().filter(stands).map(|still| {
            let mut entries = still.place();
            entries.push(("lib_name", text("nothing")));
            entries.push(("visual_name", text(still.name())));
            table(&entries)
        });
        // The other way round than the stations name them, after one that none names and whose model no archive has.
        let of_stations =
            (self.stills.iter().enumerate().rev()).filter(|(_, still)| !stands(still));
        let of_stations = of_stations.map(|(number, still)| {
            let mut entries = still.place();
            entries.push(("lib_name", text(still.name())));
            entries.push(("render_name", text(format!("render_still {number}"))));
            table(&entries)
        });
        let nobodys = table(&[
            ("lib_name", text("nowhere")),
            ("render_name", text("render_nobody's")),
            ("position", Float3([0.0; 3])),
            ("rotation", Float3([0.0; 3])),
            ("scale", Float3([1.0; 3])),
        ]);
        let of_stations = std::iter::once(nobodys).chain(of_stations);
        let none = || ConfigValue::Indexed(Vec::new());
        let project = table(&[
            ("project_name", text("small")),
            ("render_visuals", ConfigValue::Indexed(stills.collect())),
            (
                "temporary_render_visuals",
                ConfigValue::Indexed(of_stations.collect()),
            ),
            ("collision_objects", none()),
            ("temporary_collision_objects", none()),
            ("client_objects", self.objects(weathers)),
            ("srp_lamps", self.table_of_lamps()),
            (
                "server_objects",
                table(&[("victory_item_spawn_points", self.table_of_stations())]),
            ),
        ]);
        write(Self::PROJECT.to_owned(), &project);
        files.extend(meshes);
        Archive(files)
    }
}

impl Plan {
    /// The `n`-th object of a kind is at (`n`, 0, 0), so only the kind tells some apart.
    fn place_of(&self, object: usize) -> f32 {
        let kind = self.objects[object].kind;
        let before = (self.objects[..object].iter()).filter(|other| other.kind == kind);
        before.count() as f32
    }

    fn objects(&self, weathers: &[ConfigValue]) -> ConfigValue {
        let object = |kind: &str, name: String, x: f32, more: &[(&str, ConfigValue)]| {
            let every = [
                ("game_object_type", text(kind)),
                ("full_name", text(name)),
                ("position", Float3([x, 0.0, 0.0])),
                ("rotation", Float3([0.0; 3])),
                ("scale", Float3([1.0; 3])),
            ];
            table(&[&every, more].concat())
        };
        let waits = |waits| ("is_temporary", Boolean(waits));
        let on = |on| ("enabled", Boolean(on));
        let ambient_light = |is_on| {
            [
                on(is_on),
                ("attenuation_power", Integer(1)),
                ("color", Integer(-1)),
                ("dot_normal", Boolean(false)),
                ("geometry", Integer(0)),
                ("intensity", Float(0.5)),
                ("radius", Integer(2)),
                ("smart_attenuation", Boolean(false)),
            ]
        };
        // No match has either.
        let mut objects = vec![
            object("light", "nobody's".into(), -1.0, &[waits(true)]),
            object("ambient_light", "off".into(), -1.0, &ambient_light(false)),
        ];
        objects.extend(self.objects.iter().enumerate().map(|(number, it)| {
            let waits = waits(matches!(it.part, Part::Station(_)));
            let moving = [
                ("animation", text("turns")),
                ("animation_cyclic", Boolean(true)),
                ("animation_target_id", Integer(0)),
                ("animation_timescale", Integer(1)),
                ("is_combined", Boolean(false)),
                ("lib_name", text("mill")),
                ("particle", text("")),
                ("use_scale_anim_channel", Boolean(false)),
                waits.clone(),
            ];
            let ambient_light = ambient_light(true);
            // Every second one is a box, and each sees what the one before the last saw.
            let probe = [
                on(true),
                ("diffuse_multiplier", Integer(1)),
                ("geometry", Integer((number % 2) as i32)),
                ("radius", Integer(1 + number as i32)),
                ("specular_multiplier", Integer(1)),
                ("texture", text(Self::cube(number))),
            ];
            let (kind, more) = match it.kind {
                ObjectKind::Light => ("light", &[waits][..]),
                ObjectKind::AmbientLight => ("ambient_light", &ambient_light[..]),
                ObjectKind::Moving => ("skeleton_visual", &moving[..]),
                ObjectKind::Particle => ("particle", &[waits][..]),
                ObjectKind::Probe => ("environment_probe", &probe[..]),
                ObjectKind::Wires => ("wire_set", &[waits][..]),
            };
            let name = format!("object {number}");
            object(kind, name, self.place_of(number), more)
        }));
        objects.extend_from_slice(weathers);
        objects.extend(self.decals.iter().map(|decal| {
            table(&[
                ("game_object_type", text("decal")),
                ("full_name", text("a decal")),
                ("decal_material", text(format!("d{}", decal.material))),
                ("decal_width", Float(decal.width)),
                ("decal_far_distance", Float(decal.depth)),
                ("draw_priority", Integer(decal.priority)),
                ("projection_on_static_geometry", Boolean(decal.on_stills)),
                ("position", Float3(decal.position)),
                ("rotation", Float3(decal.rotation)),
                // The game takes no notice of it.
                ("scale", Float3([3.0, 0.0, -1.0])),
            ])
        }));
        ConfigValue::Indexed(objects)
    }

    fn table_of_stations(&self) -> ConfigValue {
        let station = |station: usize| {
            let part = Part::Station(station);
            let named = |names: Vec<String>| {
                let entries = names.into_iter().map(|name| table(&[("name", text(name))]));
                ConfigValue::Indexed(entries.collect())
            };
            let stills = (self.stills.iter().enumerate())
                .filter(|(_, still)| still.part == part)
                .map(|(number, _)| format!("still {number}"));
            let objects = |kind| {
                let of_kind = (self.objects.iter().enumerate())
                    .filter(|(_, object)| object.part == part && object.kind == kind)
                    .map(|(number, _)| format!("object {number}"));
                named(of_kind.collect())
            };
            let none = || named(Vec::new());
            table(&[
                ("layer", text("mode_3")),
                ("spawners_weight", Integer(1)),
                ("position", Float3([0.0; 3])),
                ("rotation", Float3([0.0; 3])),
                ("scale", Float3([1.0; 3])),
                (
                    "attached_objects",
                    table(&[
                        ("boxes", named(stills.collect())),
                        ("collision_geometries", none()),
                        ("spawners", none()),
                        ("wire_sets", objects(ObjectKind::Wires)),
                    ]),
                ),
                (
                    "attached_c_objects",
                    table(&[
                        ("collision_geometries", none()),
                        ("lights", objects(ObjectKind::Light)),
                        ("particles", objects(ObjectKind::Particle)),
                        ("skeletons", objects(ObjectKind::Moving)),
                        ("sounds", none()),
                    ]),
                ),
            ])
        };
        ConfigValue::Indexed((0..self.stations).map(station).collect())
    }

    fn table_of_lamps(&self) -> ConfigValue {
        let row = |lamp: usize| {
            let named = |entries: Vec<ConfigValue>| {
                let entry = |(number, value)| (format!("it{number}"), value);
                ConfigValue::Named(entries.into_iter().enumerate().map(entry).collect())
            };
            let visuals = self.stills.iter().enumerate().filter_map(|(index, still)| {
                let state = match still.part {
                    Part::Whole(of) if of == lamp => 0,
                    Part::Broken(of) if of == lamp => 1,
                    _ => return None,
                };
                let index = Integer(index as i32);
                Some(table(&[("index", index), ("state", Integer(state))]))
            });
            let loose = (self.stills.iter().enumerate())
                .filter(|(_, still)| still.part == Part::Loose(lamp))
                .map(|(index, _)| table(&[("index", Integer(index as i32))]));
            let objects = |kind: ObjectKind, part: Part| {
                let of_lamp = self.objects.iter().enumerate();
                let places = of_lamp
                    .filter(|(_, object)| object.kind == kind && object.part == part)
                    .map(|(number, _)| {
                        let x = Float(self.place_of(number));
                        table(&[("x", x), ("y", Float(0.0)), ("z", Float(0.0))])
                    });
                named(places.collect())
            };
            let struck = [
                "min_x",
                "min_y",
                "min_z",
                "max_x",
                "max_y",
                "max_z",
                "glass_from_x",
                "glass_from_y",
                "glass_from_z",
                "glass_to_x",
                "glass_to_y",
                "glass_to_z",
            ];
            let mut row: Vec<_> = struck.map(|key| (key, Float(0.0))).into();
            let whole = Part::Whole(lamp);
            row.extend([
                ("visuals", named(visuals.collect())),
                ("loose", named(loose.collect())),
                ("lights", objects(ObjectKind::Light, whole)),
                ("ambient_lights", objects(ObjectKind::AmbientLight, whole)),
                ("particles", objects(ObjectKind::Particle, whole)),
                ("probes", objects(ObjectKind::Probe, whole)),
                ("stand_ins", objects(ObjectKind::Probe, Part::Broken(lamp))),
            ]);
            (format!("lamp{lamp}"), table(&row))
        };
        table(&[
            ("version", Integer(3)),
            ("break_material", Integer(29)),
            ("effect_material", Integer(7)),
            (
                "lamps",
                ConfigValue::Named((0..self.lamps).map(row).collect()),
            ),
        ])
    }
}

/// Clear sky, no fog, and a last picture as light as the game's own.
pub fn environment(changes: &[(&'static str, ConfigValue)]) -> ConfigValue {
    const NUMBERS: [&str; 21] = [
        "atmosphere_miePi_multiplier",
        "atmosphere_mieSun_multiplier",
        "atmosphere_rayleighPi_multiplier",
        "atmosphere_rayleighSun_multiplier",
        "blueshift",
        "mie_fog_bias",
        "mie_fog_density",
        "mie_fog_far_distance",
        "mie_fog_near_distance",
        "rayleigh_fog_density",
        "rayleigh_fog_far_distance",
        "rayleigh_fog_near_distance",
        "sharpen_amount",
        "sky_clouds_rotation",
        "sky_clouds_rotation_speed",
        "stratosphere_rotation",
        "stratosphere_rotation_speed",
        "sun_angle",
        "sun_intensity",
        "sun_position_azimut",
        "vignette_effect_power",
    ];
    const OFF: [&str; 5] = [
        "use_color_grading_texture",
        "use_sharpen",
        "use_sky_clouds",
        "use_sky_clouds_lighting",
        "use_stratosphere",
    ];
    let names = [
        ("color_grading_texture", "t0"),
        ("sky_clouds_texture", "t1"),
        ("stratosphere_texture", "t2"),
    ];
    let mut entries: Vec<_> = NUMBERS.map(|key| (key, Float(1.0))).into();
    entries.extend(OFF.map(|key| (key, Boolean(false))));
    entries.extend(names.map(|(key, name)| (key, text(name))));
    let colours = ["mie_fog_color", "sky_clouds_color", "sun_color"];
    entries.extend(colours.map(|key| (key, white(1.0))));
    entries.push(("sky_clouds_blend_mode", Integer(1)));
    for (key, value) in changes {
        entries.retain(|(old, _)| old != key);
        entries.push((key, value.clone()));
    }
    table(&[
        ("game_object_type", text("environment")),
        ("full_name", text("weather")),
        ("position", Float3([0.0; 3])),
        ("rotation", Float3([0.0; 3])),
        ("scale", Float3([1.0; 3])),
        ("properties", table(&entries)),
    ])
}

impl Still {
    fn place(&self) -> Vec<(&'static str, ConfigValue)> {
        vec![
            ("position", Float3(self.position)),
            ("rotation", Float3(self.rotation)),
            ("scale", Float3(self.scale)),
        ]
    }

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
