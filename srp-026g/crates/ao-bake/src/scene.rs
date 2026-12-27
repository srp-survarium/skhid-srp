//! A map project's static geometry: the faces the game draws for it that never move.
//!
//! `projects/<level>/<weather>_<mode>/client_project` lists every placed model in `render_visuals[]`
//! (`visual_name` or `lib_name`, `position`, `rotation`, `scale`). A model is `models/<name>.model`: its `settings` name
//! the surfaces of its most detailed level (`lod_hierrarchy.LOD0.surfaces`) and each surface's material
//! (`material_settings.<surface>.material_name`, a `material_instances/<name>.material`); a surface's mesh is
//! `render/<surface>/converted_model`, chunks of `u32 kind, u32 size`: 3 the vertices (`u32 count`, then `count`
//! vertices of 28 or 32 bytes: the position's three floats first, the texture coordinate's two half floats at 24),
//! 4 the indices (`u32 count`, `u16` each).
//!
//! What is not in it: players, items, particles and grass (not render visuals), skinned models (they move with
//! their bones), the surfaces whose material is not drawn into the G-buffer (blended glass: light passes, and panes
//! break), and the see-through texels of one-layer-transparency materials (window glass in the G-buffer).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use binary_config_parser::ConfigValue;
use resources_db::Archive;
use resources_db::overlay::Overlay;
use sha2::{Digest, Sha256};

use crate::bvh::{AlphaMap, Blend, Face, Mask, Mix, Sides, Skin, Test, write_face};
use crate::dds::{self, Alpha, Channel, Texels};
use crate::math::{Placement, Vec3};
use crate::paint::{Detail, Gives, Over, Paint, Picture, Second, Tint, TintBy};

#[derive(Debug)]
pub struct Error(pub String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// The game's files: `resources.db` and its patches laid over it in their numbers' order, as the game mounts them.
pub struct Resources {
    overlay: Overlay<BufReader<File>>,
    paths: HashMap<String, String>,
}

impl Resources {
    /// `layers` in mount order (a later one's file wins).
    pub fn open(layers: &[PathBuf]) -> Result<Self, Error> {
        let mut archives = Vec::new();
        let mut names = Vec::new();
        for path in layers {
            let at = |error: &dyn fmt::Display| Error(format!("{}: {error}", path.display()));
            let file = File::open(path).map_err(|error| at(&error))?;
            archives.push(Archive::new(BufReader::new(file)).map_err(|error| at(&error))?);
            names.push(path.display().to_string());
        }
        let overlay = Overlay::new(archives, &names).map_err(|error| Error(error.to_string()))?;
        let paths = overlay
            .files_under("")
            .map(|(path, _, _)| (path.to_ascii_lowercase(), path.to_owned()))
            .collect();
        Ok(Self { overlay, paths })
    }

    pub fn of_game(folder: &Path) -> Result<Self, Error> {
        Self::open(&Self::layers_of(folder)?)
    }

    /// A game folder's `resources.db` and every `resources.db.patch_<n>` beside it, by `n`.
    pub fn layers_of(folder: &Path) -> Result<Vec<PathBuf>, Error> {
        let mut patches = Vec::new();
        let listing = std::fs::read_dir(folder)
            .map_err(|error| Error(format!("{}: {error}", folder.display())))?;
        for entry in listing {
            let entry = entry.map_err(|error| Error(error.to_string()))?;
            let name = entry.file_name();
            let number = name
                .to_str()
                .and_then(|name| name.strip_prefix("resources.db.patch_"))
                .and_then(|n| n.parse::<u32>().ok());
            if let Some(number) = number {
                patches.push((number, entry.path()));
            }
        }
        patches.sort();
        let mut layers = vec![folder.join("resources.db")];
        layers.extend(patches.into_iter().map(|(_, path)| path));
        Ok(layers)
    }

    pub fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(stored) = self.paths.get(&path.to_ascii_lowercase()) else {
            return Ok(None);
        };
        self.overlay
            .read(stored)
            .map_err(|error| Error(format!("{path}: {error}")))
    }

    /// The plants' files of a project folder.
    pub fn vegetation(&self, folder: &str) -> Vec<String> {
        let of = |path: &&String| path.starts_with(&format!("{folder}/")) && path.ends_with(".veg");
        self.paths.keys().filter(of).cloned().collect()
    }

    /// Every file in a folder.
    pub(crate) fn files(&self, folder: &str) -> Vec<String> {
        let of = |path: &&String| path.starts_with(&format!("{folder}/"));
        self.paths.keys().filter(of).cloned().collect()
    }

    pub(crate) fn config(&mut self, path: &str) -> Result<Option<ConfigValue>, Error> {
        match self.read(path)? {
            Some(bytes) => ConfigValue::parse(&bytes)
                .map(Some)
                .map_err(|error| Error(format!("{path}: {error}"))),
            None => Ok(None),
        }
    }

    /// Every project (`<level>/<weather>_<mode>`) the files hold.
    pub fn projects(&self) -> Vec<String> {
        let mut projects: Vec<String> = self
            .paths
            .keys()
            .filter_map(|path| {
                path.strip_prefix("projects/")?
                    .strip_suffix("/client_project")
                    .map(str::to_owned)
            })
            .collect();
        projects.sort();
        projects
    }
}

/// How the game draws a surface, by its material.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Material {
    drawn: Drawn,
    /// `two_sided` of its G-buffer effect (the exe's 0x135F9B reads it last, over the other stages').
    sides: Sides,
    /// Whether light comes through it (`use_ttranslucency`): leaves.
    thin: bool,
    /// `None`: one of its textures was not read, and it is taken to give no light back.
    paint: Option<Paint>,
}

/// Where a surface is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Drawn {
    /// Drawn into the G-buffer whole.
    Solid,
    /// Drawn into the G-buffer where its diffuse texture's alpha (map `map` of the scene's) is at least `reference`
    /// (the alpha test's), or see-through under it (one-layer transparency).
    Cutout { map: u32, reference: u8 },
    /// Drawn into the G-buffer where its vertices' blend weight passes.
    Blended(Blend),
    /// Not in the G-buffer (glass and the other blended materials).
    Clear,
}

/// The opacity from which a one-layer-transparency material's texel is a surface.
const OLTA_OPAQUE: f32 = 0.975;

/// The scene's alpha maps by their texture, and the textures that gave none.
#[derive(Default)]
struct Textures {
    maps: Vec<AlphaMap>,
    /// A texture's map; `None` for one that is opaque (or was not read, and is taken for opaque).
    by_name: HashMap<(String, Channel), Option<u32>>,
    pictures: Vec<Picture>,
    /// A texture's picture; `None` for one that was not read.
    pictures_by_name: HashMap<(String, Texels), Option<u32>>,
    unread: BTreeMap<String, String>,
}

impl Textures {
    fn map(
        &mut self,
        resources: &mut Resources,
        texture: &str,
        channel: Channel,
    ) -> Result<Option<u32>, Error> {
        let name = (texture.to_owned(), channel);
        if let Some(&known) = self.by_name.get(&name) {
            return Ok(known);
        }
        let found = match resources.read(&format!("textures/{texture}.dds"))? {
            None => {
                self.unread
                    .insert(texture.to_owned(), "no such texture".into());
                None
            }
            Some(data) => match dds::read(&data, channel) {
                Alpha::Opaque => None,
                Alpha::Map(map) => {
                    self.maps.push(map);
                    Some(self.maps.len() as u32 - 1)
                }
                Alpha::Unread(why) => {
                    self.unread.insert(texture.to_owned(), why);
                    None
                }
            },
        };
        self.by_name.insert(name, found);
        Ok(found)
    }

    /// The number of a texture's picture.
    fn picture(
        &mut self,
        resources: &mut Resources,
        texture: &str,
        of: Texels,
    ) -> Result<Option<u32>, Error> {
        let name = (texture.to_owned(), of);
        if let Some(&known) = self.pictures_by_name.get(&name) {
            return Ok(known);
        }
        let read = match resources.read(&format!("textures/{texture}.dds"))? {
            None => Err("no such texture".into()),
            Some(data) => dds::picture(&data, of),
        };
        let found = match read {
            Ok(picture) => {
                self.pictures.push(picture);
                Some(self.pictures.len() as u32 - 1)
            }
            Err(why) => {
                self.unread.insert(texture.to_owned(), why);
                None
            }
        };
        self.pictures_by_name.insert(name, found);
        Ok(found)
    }
}

/// A material's effect in the G-buffer, read as the game compiles it (0x1DDD50, the ground's 0x1E47C0).
struct Effect<'a> {
    material: &'a str,
    fields: &'a ConfigValue,
}

impl<'a> Effect<'a> {
    fn value(&self, key: &str) -> Option<&'a ConfigValue> {
        self.fields.get(key).and_then(|entry| entry.get("value"))
    }

    fn need<T>(&self, key: &str, read: impl Fn(&'a ConfigValue) -> Option<T>) -> Result<T, Error> {
        let value = self.value(key).and_then(read);
        value.ok_or_else(|| Error(format!("{}: `{key}` is not there", self.material)))
    }

    fn flag(&self, key: &str) -> bool {
        self.value(key).and_then(ConfigValue::as_bool) == Some(true)
    }

    fn number(&self, key: &str) -> Result<f32, Error> {
        self.need(key, ConfigValue::as_f32)
    }

    /// A colour as the game sends it to its programs: to the power of 2.2 (0x1DFA08, 0x1BFCB0).
    fn colour(&self, key: &str) -> Result<[f32; 3], Error> {
        self.need(key, |value| match value {
            ConfigValue::Float4([r, g, b, _]) => Some([r, g, b].map(|part| part.powf(2.2))),
            _ => None,
        })
    }

    /// A texture's name; an empty one is the game's own (0x3D98F9).
    fn texture(&self, key: &str) -> Result<&'a str, Error> {
        let name = self.need(key, ConfigValue::as_str)?;
        Ok(if name.is_empty() {
            "editor/default"
        } else {
            name
        })
    }

    /// The diffuse texture, for a material that has one.
    fn diffuse(&self) -> Result<Option<&'a str>, Error> {
        self.flag("use_tdiffuse")
            .then(|| self.texture("texture_diffuse"))
            .transpose()
    }

    /// How its vertices' weights are sharpened, for a material that blends by them.
    fn mix(&self, resources: &mut Resources, textures: &mut Textures) -> Result<Mix, Error> {
        let mask = if self.flag("use_tiled_vertex_blended_mask") {
            let name = self.texture("texture_vertex_blended_tiled_mask")?;
            // Degrees, as the exe turns them (0x1DF849).
            let turn = self.number("constant_tiled_mask_uv_rotation")?.to_radians();
            let scale = self.number("constant_tiled_mask_uv_scale")?;
            let map = textures.map(resources, name, Channel::Red)?;
            map.map(|map| Mask {
                map,
                scale,
                sine: turn.sin(),
                cosine: turn.cos(),
            })
        } else {
            None
        };
        let alpha = match self.diffuse()? {
            Some(diffuse) => textures.map(resources, diffuse, Channel::Alpha)?,
            None => None,
        };
        Ok(Mix {
            mask,
            alpha,
            falloff: self.number("constant_vertex_blended_falloff")?,
            strength: self.number("constant_vertex_blended_strength")?,
        })
    }

    /// How it colours its surface; `mix` for one that mixes a second texture in.
    fn paint(
        &self,
        resources: &mut Resources,
        textures: &mut Textures,
        mix: Option<Mix>,
    ) -> Result<Option<Paint>, Error> {
        let mut picture = |texture: &str, of: Texels| textures.picture(resources, texture, of);
        if self.value("texture_diffuse_0").is_some() {
            let Some(mask) = picture(self.texture("texture_mask")?, Texels::All)? else {
                return Ok(None);
            };
            let mut layers = [(0, 1.0); 4];
            for (at, layer) in layers.iter_mut().enumerate() {
                let texture = self.texture(&format!("texture_diffuse_{at}"))?;
                let Some(picture) = picture(texture, Texels::All)? else {
                    return Ok(None);
                };
                *layer = (picture, self.number(&format!("constant_tile_{at}"))?);
            }
            let detail = if self.flag("use_tdetail") {
                let Some(picture) = picture(self.texture("texture_detail_0")?, Texels::All)? else {
                    return Ok(None);
                };
                Some(Detail {
                    picture,
                    tile: self.number("constant_detail_tile_0")?,
                    over: match self.need("terrain_blend_mode", ConfigValue::as_i32)? {
                        0 => Over::Half,
                        1 => Over::Overlay,
                        other => {
                            return Err(Error(format!(
                                "{}: a ground's blend mode {other}",
                                self.material
                            )));
                        }
                    },
                })
            } else {
                None
            };
            return Ok(Some(Paint::Ground {
                mask,
                layers,
                detail,
            }));
        }
        // Its alpha is its opacity for these alone.
        let of = if self.flag("use_alpha_test") || self.flag("use_olta") {
            Texels::Drawn
        } else {
            Texels::All
        };
        let diffuse = match self.diffuse()? {
            Some(diffuse) => {
                let Some(picture) = picture(diffuse, of)? else {
                    return Ok(None);
                };
                Some(picture)
            }
            None => None,
        };
        let second = match mix {
            Some(mix) => {
                let texture = self.texture("texture_vertex_blended_diffuse")?;
                let Some(picture) = picture(texture, Texels::All)? else {
                    return Ok(None);
                };
                Some(Second {
                    picture,
                    tile: self.number("constant_vertex_blended_textures_tile")?,
                    mix,
                })
            }
            None => None,
        };
        let tint = if self.flag("use_masked_diffuse_color") {
            // A name in spite of its key.
            let mask = self.texture("use_diffuse_color_mask_texture")?;
            let by = if self.flag("use_constant_mask_color") {
                TintBy::Colour(self.colour("constant_diffuse_color_mask_color")?)
            } else {
                TintBy::hue(self.number("constant_diffuse_masked_hue")?)
            };
            let Some(mask) = textures.map(resources, mask, Channel::Red)? else {
                return Ok(None);
            };
            Some(Tint { mask, by })
        } else {
            None
        };
        let translucency = if self.flag("use_ttranslucency") {
            let name = self.texture("texture_translucency")?;
            textures.map(resources, name, Channel::Red)?
        } else {
            None
        };
        Ok(Some(Paint::Surface {
            base: self.colour("constant_diffuse")?,
            diffuse,
            tint,
            second,
            translucency,
        }))
    }
}

fn material_of(
    resources: &mut Resources,
    textures: &mut Textures,
    name: &str,
) -> Result<Material, Error> {
    let config = resources.config(&format!("material_instances/{name}.material"))?;
    let Some(fields) = config
        .as_ref()
        .and_then(|config| config.get("material"))
        .and_then(|stages| stages.get("g_stage"))
        .and_then(|stage| stage.get("effect"))
    else {
        return Ok(Material {
            drawn: Drawn::Clear,
            sides: Sides::Front,
            thin: false,
            paint: None,
        });
    };
    let effect = Effect {
        material: name,
        fields,
    };
    // Which of the vertex blend's cuts the pixel program is compiled with; technique 1 alone mixes two textures.
    let technique = effect
        .value("vertex_blend_technique")
        .and_then(ConfigValue::as_i32);
    let mix = if matches!(technique, Some(1 | 2)) {
        Some(effect.mix(resources, textures)?)
    } else {
        None
    };
    let paint = effect.paint(resources, textures, mix.filter(|_| technique == Some(1)))?;
    let material = |drawn: Drawn| Material {
        drawn,
        sides: if effect.flag("two_sided") {
            Sides::Both
        } else {
            Sides::Front
        },
        thin: effect.flag("use_ttranslucency"),
        paint,
    };
    // One without a number is cut at a quarter (0x1DEE03).
    let alpha_test = effect
        .flag("use_alpha_test")
        .then(|| match effect.value("alpha_ref") {
            Some(_) => effect.number("alpha_ref"),
            None => Ok(0.25),
        })
        .transpose()?;
    let test = match (technique, alpha_test) {
        (Some(2), None) => Some(Test::Weight),
        (Some(2), Some(reference)) => Some(Test::Product(reference)),
        (Some(1), Some(reference)) if effect.flag("alpha_test_consider_vertex_blend") => {
            Some(Test::Between(reference))
        }
        _ => None,
    };
    if let (Some(mix), Some(test)) = (mix, test) {
        return Ok(material(Drawn::Blended(Blend { mix, test })));
    }
    // One-layer transparency (`use_olta`: window glass in the G-buffer) lets light through wherever its texture
    // is not opaque; its texels of [`OLTA_OPAQUE`] and above are surfaces (a frame, a bar), as the game draws them.
    let (texture, reference) = if effect.flag("use_olta") {
        (Some(effect.texture("texture_transparency")?), OLTA_OPAQUE)
    } else if let Some(reference) = alpha_test {
        (effect.diffuse()?, reference)
    } else {
        return Ok(material(Drawn::Solid));
    };
    let reference = (reference.clamp(0.0, 1.0) * 255.0).ceil() as u8;
    let map = match texture {
        Some(texture) => textures.map(resources, texture, Channel::Alpha)?,
        None => None,
    };
    Ok(material(match map {
        // The test cuts nothing of a texture whose every alpha passes it.
        Some(map) if textures.maps[map as usize].lowest() < reference => {
            Drawn::Cutout { map, reference }
        }
        _ => Drawn::Solid,
    }))
}

/// One surface's mesh in its model's frame.
struct Mesh {
    vertices: Vec<Vec3>,
    /// The vertices' normals as the game's vertex program reads them (bytes z, y, x, each `* 2 - 1`), not unit.
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    /// The vertices' blend weights: the colour's alpha, or the texture coordinate's u in a mesh with no colours.
    weights: Vec<f32>,
    triangles: Vec<[u16; 3]>,
}

impl Mesh {
    /// Six times the volume its triangles enclose, about its first vertex: positive when the normals
    /// `(b - a) × (c - a)` of a closed mesh face out.
    fn volume(&self) -> f64 {
        let Some(&about) = self.vertices.first() else {
            return 0.0;
        };
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|index| self.vertices[usize::from(index)] - about);
                f64::from(a.dot(b.cross(c)))
            })
            .sum()
    }
}

enum MeshError {
    /// A skinned mesh (48 bytes a vertex): it moves with its bones.
    Skinned,
    Malformed(&'static str),
}

/// IEEE 754 binary16.
fn half(bits: u16) -> f32 {
    let (sign, exponent, fraction) = (bits >> 15, (bits >> 10) & 31, f32::from(bits & 1023));
    let value = match exponent {
        0 => fraction * 2f32.powi(-24),
        31 => f32::INFINITY,
        exponent => (1.0 + fraction / 1024.0) * 2f32.powi(i32::from(exponent) - 15),
    };
    if sign == 1 { -value } else { value }
}

fn parse_mesh(data: &[u8]) -> Result<Mesh, MeshError> {
    let (mut vertices, mut triangles) = (None, None);
    let mut at = 0;
    while at + 8 <= data.len() {
        let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize;
        let (kind, size) = (word(at), word(at + 4));
        let body = at
            .checked_add(8)
            .and_then(|start| data.get(start..start.checked_add(size)?))
            .ok_or(MeshError::Malformed("a chunk past the file's end"))?;
        match kind {
            3 => {
                let count = body
                    .get(..4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
                    .ok_or(MeshError::Malformed("no vertex count"))?;
                let stride = (size - 4).checked_div(count).unwrap_or(28);
                match stride {
                    28 | 32 => {}
                    48 => return Err(MeshError::Skinned),
                    _ => {
                        return Err(MeshError::Malformed(
                            "a vertex stride that is none of 28, 32, 48",
                        ));
                    }
                }
                vertices = Some(
                    body[4..]
                        .chunks_exact(stride)
                        .map(|vertex| {
                            let float = |at: usize| {
                                f32::from_le_bytes(vertex[at..at + 4].try_into().unwrap())
                            };
                            let uv =
                                |at: usize| half(u16::from_le_bytes([vertex[at], vertex[at + 1]]));
                            let signed = |at: usize| f32::from(vertex[at]) / 255.0 * 2.0 - 1.0;
                            (
                                Vec3::new(float(0), float(4), float(8)),
                                Vec3::new(signed(14), signed(13), signed(12)),
                                [uv(24), uv(26)],
                                vertex
                                    .get(31)
                                    .map_or_else(|| uv(24), |&alpha| f32::from(alpha) / 255.0),
                            )
                        })
                        .collect::<Vec<_>>(),
                );
            }
            4 => {
                let count = body
                    .get(..4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
                    .ok_or(MeshError::Malformed("no index count"))?;
                if size != 4 + 2 * count || count % 3 != 0 {
                    return Err(MeshError::Malformed(
                        "an index chunk that is not whole triangles",
                    ));
                }
                triangles = Some(
                    body[4..]
                        .chunks_exact(6)
                        .map(|t| {
                            [
                                u16::from_le_bytes([t[0], t[1]]),
                                u16::from_le_bytes([t[2], t[3]]),
                                u16::from_le_bytes([t[4], t[5]]),
                            ]
                        })
                        .collect::<Vec<_>>(),
                );
            }
            _ => {}
        }
        at += 8 + size;
    }
    let (Some(vertices), Some(triangles)) = (vertices, triangles) else {
        return Err(MeshError::Malformed("no vertex or no index chunk"));
    };
    if triangles
        .iter()
        .flatten()
        .any(|&index| usize::from(index) >= vertices.len())
    {
        return Err(MeshError::Malformed("an index past the vertices"));
    }
    let mut mesh = Mesh {
        vertices: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        weights: Vec::new(),
        triangles,
    };
    for (vertex, normal, uv, weight) in vertices {
        mesh.vertices.push(vertex);
        mesh.normals.push(normal);
        mesh.uvs.push(uv);
        mesh.weights.push(weight);
    }
    Ok(mesh)
}

/// One surface of a model.
struct Surface {
    mesh: Mesh,
    material: Material,
    /// 0 the most detailed: the one that occludes.
    lod: u8,
    /// Its place in the level's list of surfaces.
    place: u16,
    name: String,
    material_name: String,
}

/// A model's surfaces in its own frame, and what was counted of it.
#[derive(Default)]
struct Model {
    meshes: Vec<Surface>,
    /// Counted once a model.
    once: BTreeMap<&'static str, usize>,
    /// Counted for each of its placements.
    each: BTreeMap<&'static str, usize>,
}

/// The model a placement is drawn as: `visual_name` where it has one, else `lib_name` (0x22C611).
fn asked(visual: &ConfigValue) -> Option<&str> {
    (visual.get("visual_name").or_else(|| visual.get("lib_name"))).and_then(ConfigValue::as_str)
}

/// The model's folder, and the key in its settings of the materials its name asks for: `<model>[<number>]` for others
/// than its first (`translate_query`, 0x1232A6).
fn folder_and_materials(name: &str) -> (String, String) {
    match name.strip_suffix(']').and_then(|name| name.split_once('[')) {
        Some((model, number)) => (
            format!("models/{model}.model"),
            format!("material_settings_{number}"),
        ),
        None => (format!("models/{name}.model"), "material_settings".into()),
    }
}

/// The names of a level's surfaces: a list, or a table's keys.
fn surfaces_of<'a>(settings: &'a ConfigValue, level: &str) -> Vec<&'a str> {
    let surfaces = settings
        .get("lod_hierrarchy")
        .and_then(|levels| levels.get(level))
        .and_then(|level| level.get("surfaces"));
    match surfaces {
        Some(ConfigValue::Indexed(names)) => names.iter().filter_map(ConfigValue::as_str).collect(),
        Some(table) => table
            .entries()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect(),
        None => Vec::new(),
    }
}

fn load_model(
    resources: &mut Resources,
    textures: &mut Textures,
    name: &str,
) -> Result<Model, Error> {
    let mut model = Model::default();
    let (folder, materials) = folder_and_materials(name);
    let Some(settings) = resources.config(&format!("{folder}/settings"))? else {
        model.once.insert("models with no settings", 1);
        return Ok(model);
    };
    let surfaces: Vec<(u8, u16, &str)> = ["LOD0", "LOD1", "LOD2"]
        .into_iter()
        .zip(0u8..)
        .flat_map(|(name, lod)| {
            surfaces_of(&settings, name)
                .into_iter()
                .zip(0u16..)
                .map(move |(surface, place)| (lod, place, surface))
        })
        .collect();
    if !surfaces.iter().any(|&(lod, _, _)| lod == 0) {
        model.once.insert("models with no LOD0 surface", 1);
    }
    for (lod, place, surface) in surfaces {
        let material_name = settings
            .get(&materials)
            .and_then(|materials| materials.get(surface))
            .and_then(|entry| entry.get("material_name"))
            .and_then(ConfigValue::as_str)
            .unwrap_or("");
        let material = material_of(resources, textures, material_name)?;
        let Some(data) = resources.read(&format!("{folder}/render/{surface}/converted_model"))?
        else {
            *model.once.entry("surfaces with no mesh").or_default() += 1;
            continue;
        };
        match parse_mesh(&data) {
            Ok(mesh) if lod > 0 => {
                if material.drawn != Drawn::Clear {
                    *model
                        .each
                        .entry("triangles of less detailed levels")
                        .or_default() += mesh.triangles.len();
                    model.meshes.push(Surface {
                        mesh,
                        material,
                        lod,
                        place,
                        name: surface.to_owned(),
                        material_name: material_name.to_owned(),
                    });
                }
            }
            Ok(mesh) => {
                let name = match material.drawn {
                    Drawn::Solid => "solid triangles",
                    Drawn::Cutout { .. } => "alpha-tested triangles",
                    Drawn::Blended(_) => "triangles cut by their vertices' blend",
                    Drawn::Clear => "blended triangles (left out)",
                };
                *model.each.entry(name).or_default() += mesh.triangles.len();
                if material.drawn != Drawn::Clear {
                    *model
                        .once
                        .entry(if mesh.volume() >= 0.0 {
                            "meshes whose stored normals face out"
                        } else {
                            "meshes whose stored normals face in"
                        })
                        .or_default() += 1;
                    model.meshes.push(Surface {
                        mesh,
                        material,
                        lod,
                        place,
                        name: surface.to_owned(),
                        material_name: material_name.to_owned(),
                    });
                }
            }
            Err(MeshError::Skinned) if lod > 0 => {}
            Err(MeshError::Skinned) => {
                *model.each.entry("skinned surfaces (left out)").or_default() += 1
            }
            Err(MeshError::Malformed(why)) => {
                return Err(Error(format!(
                    "{folder}/render/{surface}/converted_model: {why}"
                )));
            }
        }
    }
    Ok(model)
}

fn float3(value: &ConfigValue, key: &str) -> Option<Vec3> {
    value
        .get(key)
        .and_then(ConfigValue::as_float3)
        .map(Vec3::from_array)
}

/// A model as a thing that may move: what it casts its occlusion by.
pub struct Movable {
    /// Its bounds as the game's model holds them (render_model::load_properties 0x1582C0 and set_children
    /// 0x158630): its own `bounding_box` and every surface's, joined; the lowest corner first.
    pub bounds: [f32; 6],
    /// Every surface's triangle count, of every level.
    pub counts: Vec<u32>,
    /// How many bones its bind pose has, 0 without one.
    pub bones: usize,
    /// The triangles of its most detailed level that are not blended, each with the bone that moves its first
    /// corner the most.
    pub triangles: Vec<([Vec3; 3], u8)>,
}

/// The rigging scene's exports, which the game gives a box of its own (0x158309).
const RIGGING: &str = "pm_rigging.mb";

fn bounding_box(resources: &mut Resources, folder: &str) -> Result<Option<(Vec3, Vec3)>, Error> {
    let Some(properties) = resources.config(&format!("{folder}/export_properties"))? else {
        return Ok(None);
    };
    if properties.get("src_filename").and_then(ConfigValue::as_str) == Some(RIGGING) {
        return Ok(Some((
            Vec3::new(-0.1, -0.1, -0.1),
            Vec3::new(0.1, 0.1, 0.1),
        )));
    }
    let bounds = properties.get("bounding_box");
    Ok(bounds.and_then(|bounds| float3(bounds, "min").zip(float3(bounds, "max"))))
}

impl Resources {
    /// Every model's folder (`models/....model`, `.skinned_model`).
    pub fn models(&self) -> Vec<String> {
        let ending = "/render/export_properties";
        let mut models: Vec<String> = self
            .paths
            .keys()
            .filter_map(|path| path.strip_suffix(ending))
            .filter(|path| path.starts_with("models/") && path.ends_with("model"))
            .map(str::to_owned)
            .collect();
        models.sort();
        models
    }

    /// The model of `folder` as a thing that may move; none without bounds.
    pub fn movable(&mut self, folder: &str, surfaces: &[String]) -> Result<Option<Movable>, Error> {
        let Some((mut low, mut high)) = bounding_box(self, &format!("{folder}/render"))? else {
            return Ok(None);
        };
        let mut counts = Vec::new();
        for surface in surfaces {
            let mesh = self.read(&format!("{folder}/render/{surface}/converted_model"))?;
            counts.extend(mesh.as_deref().and_then(triangle_count));
            if let Some((l, h)) = bounding_box(self, &format!("{folder}/render/{surface}"))? {
                (low, high) = (low.min(l), high.max(h));
            }
        }
        let bones = self
            .read(&format!("{folder}/render/bind_pose"))?
            .and_then(|bytes| {
                Some(usize::from(u16::from_le_bytes([
                    *bytes.first()?,
                    *bytes.get(1)?,
                ])))
            })
            .unwrap_or(0);
        let settings = self.config(&format!("{folder}/settings"))?;
        let detailed = settings
            .as_ref()
            .map(|settings| surfaces_of(settings, "LOD0"))
            .unwrap_or_default();
        let mut textures = Textures::default();
        let mut triangles = Vec::new();
        for surface in detailed {
            let material = settings
                .as_ref()
                .and_then(|settings| settings.get("material_settings"))
                .and_then(|materials| materials.get(surface))
                .and_then(|entry| entry.get("material_name"))
                .and_then(ConfigValue::as_str)
                .unwrap_or("");
            if material_of(self, &mut textures, material)?.drawn == Drawn::Clear {
                continue;
            }
            let path = format!("{folder}/render/{surface}/converted_model");
            let Some(data) = self.read(&path)? else {
                continue;
            };
            match parse_mesh(&data) {
                Ok(mesh) => triangles.extend(
                    mesh.triangles
                        .iter()
                        .map(|t| (t.map(|index| mesh.vertices[usize::from(index)]), 0)),
                ),
                Err(_) => triangles.extend(
                    skinned_triangles(&data)
                        .ok_or_else(|| Error(format!("{path}: not a mesh this reads")))?,
                ),
            }
        }
        let [low, high] = [low.array(), high.array()];
        let bounds = [low[0], low[1], low[2], high[0], high[1], high[2]];
        Ok(Some(Movable {
            bounds,
            counts,
            bones,
            triangles,
        }))
    }

    /// Each model's surfaces (every level's), by the model's folder.
    pub fn surfaces(&self) -> HashMap<String, Vec<String>> {
        let mut surfaces: HashMap<String, Vec<String>> = HashMap::new();
        for path in self.paths.keys() {
            if let Some((folder, surface)) = path
                .strip_suffix("/export_properties")
                .and_then(|path| path.rsplit_once("/render/"))
            {
                surfaces
                    .entry(folder.to_owned())
                    .or_default()
                    .push(surface.to_owned());
            }
        }
        surfaces
    }
}

/// How many triangles a mesh's index chunk has.
fn triangle_count(data: &[u8]) -> Option<u32> {
    let word = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let indices = 8 + word(4)? as usize;
    (word(0)? == 3 && word(indices)? == 4)
        .then(|| word(indices + 8))?
        .map(|count| count / 3)
}

/// A skinned mesh's triangles: a vertex is its position, four bone indices, 0 to 3 weights by the stride (36 to 48
/// bytes; the last weight is the rest of 1), then its normal, tangent and texture coordinate.
fn skinned_triangles(data: &[u8]) -> Option<Vec<([Vec3; 3], u8)>> {
    let word = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let (kind, size, count) = (word(0)?, word(4)? as usize, word(8)? as usize);
    let stride = size.checked_sub(4)?.checked_div(count)?;
    if kind != 3 || !matches!(stride, 36 | 40 | 44 | 48) {
        return None;
    }
    let vertices: Vec<(Vec3, u8)> = data
        .get(12..12 + count * stride)?
        .chunks_exact(stride)
        .map(|vertex| {
            let float = |at: usize| f32::from_le_bytes(vertex[at..at + 4].try_into().unwrap());
            let given = (stride - 36) / 4;
            let mut weights = [0.0f32; 4];
            for (at, weight) in weights.iter_mut().enumerate().take(given) {
                *weight = float(16 + 4 * at);
            }
            weights[given] = 1.0 - weights[..given].iter().sum::<f32>();
            let most = (0..4)
                .max_by(|&a, &b| weights[a].total_cmp(&weights[b]))
                .unwrap_or(0);
            (Vec3::new(float(0), float(4), float(8)), vertex[12 + most])
        })
        .collect();
    if word(8 + size)? != 4 {
        return None;
    }
    let indices = word(16 + size)? as usize;
    data.get(20 + size..20 + size + 2 * indices)?
        .chunks_exact(6)
        .map(|t| {
            let corner = |at: usize| {
                vertices
                    .get(usize::from(u16::from_le_bytes([t[at], t[at + 1]])))
                    .copied()
            };
            let [a, b, c] = [corner(0)?, corner(2)?, corner(4)?];
            Some(([a.0, b.0, c.0], a.1))
        })
        .collect()
}

/// A placed model's surface whose material is solid: one the game draws whole, which gets texels of its own.
#[derive(Clone, Debug)]
pub struct Placed {
    /// The render visual's index in the project.
    pub visual: u32,
    /// The model as its placement asks for it, and the surface's name in it.
    pub model: String,
    pub surface: String,
    /// Its material (`material_instances/<this>.material`).
    pub material: String,
    pub lod: u8,
    /// Its place in the model's list of that level's surfaces (the game's own order).
    pub place: u16,
    /// Its triangles in the mesh's order (the order the game draws them in): a run of [`Scene::faces`] for level
    /// 0, of [`Scene::lesser`] for the others.
    pub first: usize,
    pub count: usize,
    /// Whether light comes through it: leaves, whose texels are coarser (`charts::THIN`).
    pub thin: bool,
    /// Whether its model is among the occluders: not a breakable fixture's, whole or broken.
    pub occludes: bool,
}

impl Placed {
    /// Its part of what is held by [`Scene::faces`]' or [`Scene::lesser`]'s index.
    pub fn of<'a, T>(&self, detailed: &'a [T], lesser: &'a [T]) -> &'a [T] {
        let list = if self.lod == 0 && self.occludes {
            detailed
        } else {
            lesser
        };
        &list[self.first..self.first + self.count]
    }
}

/// A project's static occluders in the map frame.
pub struct Scene {
    /// Every level 0 triangle that occludes.
    pub faces: Vec<Face>,
    /// The faces' corner normals in the map frame, unit.
    pub normals: Vec<[Vec3; 3]>,
    /// What each gives back of the light on it.
    pub gives: Vec<Gives>,
    /// The triangles of the solid surfaces' less detailed levels, which occlude nothing, and their normals.
    pub lesser: Vec<Face>,
    pub lesser_normals: Vec<[Vec3; 3]>,
    pub lesser_gives: Vec<Gives>,
    /// The solid surfaces, every level, a render visual's after another's.
    pub placed: Vec<Placed>,
    /// Every render visual's position, in the project's order.
    pub visuals: Vec<Vec3>,
    /// Whether each render visual is among the occluders (not one a fixture shows, hides or moves).
    pub occludes: Vec<bool>,
    /// The alpha maps the faces' [`Skin::Cutout`] name.
    pub maps: Vec<AlphaMap>,
    /// Where each placed model with a face stands: what the grid's box is taken from.
    pub positions: Vec<Vec3>,
    /// Where players enter (`server_objects.respawn_points`).
    pub spawns: Vec<Vec3>,
    /// SHA-256's first half over all of the project a bake is made from: two with the same have the same bake, and a bake
    /// names what it was made from by it.
    pub digest: [u8; 16],
    /// What was counted while loading, by name.
    pub counts: BTreeMap<&'static str, usize>,
    /// The alpha-tested materials' textures that were not read (their faces count as solid), and why.
    pub unread: BTreeMap<String, String>,
}

/// What of a project's config a scene is made of: nothing else of it is read. And its path.
fn made_of(resources: &mut Resources, project: &str) -> Result<(String, ConfigValue), Error> {
    let path = format!("projects/{project}/client_project");
    let config = resources
        .config(&path)?
        .ok_or_else(|| Error(format!("no {path}")))?;
    let part =
        |of: &ConfigValue, key: &str| (of.get(key)).map(|value| (key.to_owned(), value.clone()));
    let spawns = (config.get("server_objects")).and_then(|all| part(all, "respawn_points"));
    let mut parts = vec![(
        "server_objects".to_owned(),
        ConfigValue::Named(spawns.into_iter().collect()),
    )];
    parts.extend(
        ["render_visuals", "srp_lamps"]
            .iter()
            .filter_map(|key| part(&config, key)),
    );
    Ok((path, ConfigValue::Named(parts)))
}

impl Scene {
    /// Projects with the same source have the same scene, without loading it.
    pub fn source(resources: &mut Resources, project: &str) -> Result<[u8; 32], Error> {
        let (path, config) = made_of(resources, project)?;
        let bytes = config
            .to_bytes()
            .map_err(|error| Error(format!("{path}: {error}")))?;
        Ok(Sha256::digest(bytes).into())
    }

    pub fn load(resources: &mut Resources, project: &str) -> Result<Self, Error> {
        let (path, config) = made_of(resources, project)?;
        let visuals = config
            .get("render_visuals")
            .map(ConfigValue::children)
            .unwrap_or_default();
        let mut textures = Textures::default();
        let mut models: HashMap<String, Model> = HashMap::new();
        let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
        // The render visuals the breakable fixtures' patch shows, hides or moves (`srp_lamps`, lamps.rs: a fixture's
        // intact and broken models, its loose pieces): they are not static and occlude nothing. The two models stand still
        // while they are shown and have texels.
        let (mut changing, mut loose) = (HashSet::new(), HashSet::new());
        for row in config
            .get("srp_lamps")
            .and_then(|lamps| lamps.get("lamps"))
            .map(ConfigValue::children)
            .unwrap_or_default()
        {
            for list in ["visuals", "loose"] {
                for visual in row.get(list).map(ConfigValue::children).unwrap_or_default() {
                    let index = visual
                        .get("index")
                        .and_then(ConfigValue::as_i32)
                        .ok_or_else(|| {
                            Error(format!("{path}: a fixture's visual with no index"))
                        })?;
                    changing.insert(index as usize);
                    if list == "loose" {
                        loose.insert(index as usize);
                    }
                }
            }
        }
        let (mut faces, mut normals) = (Vec::new(), Vec::new());
        let (mut lesser, mut lesser_normals) = (Vec::new(), Vec::new());
        let (mut gives, mut lesser_gives) = (Vec::new(), Vec::new());
        let mut all_placed = Vec::new();
        let mut positions = Vec::new();
        let mut visual_positions = Vec::new();
        for (visual_index, visual) in visuals.iter().enumerate() {
            let lib = asked(visual)
                .ok_or_else(|| Error(format!("{path}: a render visual with no model")))?;
            let position = float3(visual, "position")
                .ok_or_else(|| Error(format!("{path}: {lib} has no position")))?;
            let angles = float3(visual, "rotation").unwrap_or_default();
            let scale = float3(visual, "scale").unwrap_or(Vec3::new(1.0, 1.0, 1.0));
            if !models.contains_key(lib) {
                let model = load_model(resources, &mut textures, lib)?;
                for (name, count) in &model.once {
                    *counts.entry(name).or_default() += count;
                }
                models.insert(lib.to_owned(), model);
            }
            let model = &models[lib];
            for (name, count) in &model.each {
                *counts.entry(name).or_default() += count;
            }
            visual_positions.push(position);
            if loose.contains(&visual_index) {
                continue;
            }
            let occludes = !changing.contains(&visual_index);
            let placement = Placement::new(position, angles, scale);
            for Surface {
                mesh,
                material,
                lod,
                place,
                name,
                material_name,
            } in &model.meshes
            {
                let placed: Vec<Vec3> = mesh
                    .vertices
                    .iter()
                    .map(|&vertex| placement.apply(vertex))
                    .collect();
                let turned: Vec<Vec3> = mesh
                    .normals
                    .iter()
                    .map(|&normal| placement.apply_normal(normal))
                    .collect();
                let (into, into_normals, into_gives) = if *lod == 0 && occludes {
                    (&mut faces, &mut normals, &mut gives)
                } else {
                    (&mut lesser, &mut lesser_normals, &mut lesser_gives)
                };
                all_placed.push(Placed {
                    visual: visual_index as u32,
                    model: lib.to_owned(),
                    surface: name.clone(),
                    material: material_name.clone(),
                    lod: *lod,
                    place: *place,
                    first: into.len(),
                    count: mesh.triangles.len(),
                    thin: material.thin,
                    occludes,
                });
                for triangle in &mesh.triangles {
                    // A mirroring placement turns the winding: the stored order then faces the other way.
                    let [a, b, c] = if placement.mirrors {
                        [triangle[0], triangle[2], triangle[1]]
                    } else {
                        *triangle
                    }
                    .map(usize::from);
                    let skin = match material.drawn {
                        Drawn::Cutout { map, reference } => Skin::Cutout {
                            uv: [mesh.uvs[a], mesh.uvs[b], mesh.uvs[c]],
                            map,
                            reference,
                        },
                        Drawn::Blended(blend) => Skin::Blended {
                            uv: [mesh.uvs[a], mesh.uvs[b], mesh.uvs[c]],
                            weights: [mesh.weights[a], mesh.weights[b], mesh.weights[c]],
                            blend,
                        },
                        Drawn::Solid | Drawn::Clear => Skin::Solid,
                    };
                    into.push(Face {
                        corners: [placed[a], placed[b], placed[c]],
                        skin,
                        sides: material.sides,
                    });
                    into_normals.push([turned[a], turned[b], turned[c]]);
                    into_gives.push(material.paint.map_or_else(Gives::default, |paint| {
                        paint.gives(
                            &textures.pictures,
                            &textures.maps,
                            [a, b, c].map(|corner| mesh.uvs[corner]),
                            [a, b, c].map(|corner| mesh.weights[corner]),
                            &skin,
                        )
                    }));
                }
            }
            if occludes && model.meshes.iter().any(|surface| surface.lod == 0) {
                positions.push(position);
            }
        }
        // What the game marks a masked card's pixels with is a window as long as its mesh.
        if let Some((lib, mesh)) = models.iter().find_map(|(lib, model)| {
            let most = ao_grid::surface::MOST_TRIANGLES as usize;
            let long = |surface: &&Surface| surface.mesh.triangles.len() > most;
            model.meshes.iter().find(long).map(|surface| (lib, surface))
        }) {
            return Err(Error(format!(
                "{lib}: {} has {} triangles, more than the game's window holds",
                mesh.name,
                mesh.mesh.triangles.len()
            )));
        }
        counts.insert("placed models", visuals.len());
        counts.insert(
            "placed models a fixture shows, hides or moves (left out)",
            changing.len(),
        );
        counts.insert("distinct models", models.len());
        counts.insert("alpha maps", textures.maps.len());
        if let Some(broken) = faces
            .iter()
            .flat_map(|face| face.corners)
            .find(|corner| !corner.is_finite())
        {
            return Err(Error(format!(
                "{path}: a placed vertex is not a number ({broken:?})"
            )));
        }
        // A closed mesh has a positive volume by its triangles when their normals `(b - a) × (c - a)` face out. The
        // models come from one exporter with one winding: the most meshes say which. The bake wants them facing out.
        let count = |name: &str| counts.get(name).copied().unwrap_or(0);
        if count("meshes whose stored normals face in")
            > count("meshes whose stored normals face out")
        {
            for face in faces.iter_mut().chain(&mut lesser) {
                face.corners.swap(1, 2);
                match &mut face.skin {
                    Skin::Solid => {}
                    Skin::Cutout { uv, .. } => uv.swap(1, 2),
                    Skin::Blended { uv, weights, .. } => {
                        uv.swap(1, 2);
                        weights.swap(1, 2);
                    }
                }
            }
            for corners in normals.iter_mut().chain(&mut lesser_normals) {
                corners.swap(1, 2);
            }
        }
        let spawns = config
            .get("server_objects")
            .and_then(|objects| objects.get("respawn_points"))
            .map(ConfigValue::children)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|point| float3(point, "position"))
            .collect();
        let mut scene = Self {
            faces,
            normals,
            gives,
            lesser,
            lesser_normals,
            lesser_gives,
            placed: all_placed,
            occludes: (0..visuals.len())
                .map(|visual| !changing.contains(&visual))
                .collect(),
            visuals: visual_positions,
            maps: textures.maps,
            positions,
            spawns,
            digest: [0; 16],
            counts,
            unread: textures.unread,
        };
        scene.digest = scene.digested();
        Ok(scene)
    }

    /// The lowest and the highest corner of a box about its occluders.
    pub fn bounds(&self) -> [Vec3; 2] {
        let corners = self.faces.iter().flat_map(|face| face.corners);
        let none = [f32::INFINITY, f32::NEG_INFINITY].map(|all| Vec3::from_array([all; 3]));
        corners.fold(none, |[low, high], corner| {
            [low.min(corner), high.max(corner)]
        })
    }

    /// Each placed model's name and the digest of what it is, by its render visual.
    pub fn models(&self) -> BTreeMap<u32, (&str, [u8; 8])> {
        let mut models: BTreeMap<u32, (&str, Sha256)> = BTreeMap::new();
        for one in &self.placed {
            let (_, hasher) = (models.entry(one.visual)).or_insert((&one.model, Sha256::new()));
            hasher.update([one.lod, u8::from(one.thin), u8::from(one.occludes)]);
            hasher.update(one.place.to_le_bytes());
            hasher.update((one.count as u64).to_le_bytes());
            for face in one.of(&self.faces, &self.lesser) {
                hasher.update(bytemuck::cast_slice(&face.corners));
                hasher.update([u8::from(face.sides == Sides::Both)]);
            }
            hasher.update(bytemuck::cast_slice(
                one.of(&self.normals, &self.lesser_normals),
            ));
            hasher.update(bytemuck::cast_slice(
                one.of(&self.gives, &self.lesser_gives),
            ));
        }
        let digest = |hasher: Sha256| {
            let whole = hasher.finalize();
            core::array::from_fn(|at| whole[at])
        };
        (models.into_iter())
            .map(|(visual, (name, hasher))| (visual, (name, digest(hasher))))
            .collect()
    }

    fn digested(&self) -> [u8; 16] {
        let mut hasher = Sha256::new();
        for face in self.faces.iter().chain(&self.lesser) {
            write_face(face, &mut hasher).expect("a hasher takes all");
        }
        for normals in [&self.normals, &self.lesser_normals] {
            hasher.update(bytemuck::cast_slice(normals));
        }
        for gives in [&self.gives, &self.lesser_gives] {
            hasher.update(bytemuck::cast_slice(gives));
        }
        for map in &self.maps {
            hasher.update(map.width().to_le_bytes());
            hasher.update(map.texels());
        }
        for one in &self.placed {
            let kinds = [one.lod, u8::from(one.thin), u8::from(one.occludes)];
            hasher.update(kinds);
            hasher.update(one.place.to_le_bytes());
            hasher.update(one.visual.to_le_bytes());
            hasher.update((one.first as u64).to_le_bytes());
            hasher.update((one.count as u64).to_le_bytes());
        }
        for &occludes in &self.occludes {
            hasher.update([u8::from(occludes)]);
        }
        for places in [&self.visuals, &self.spawns] {
            hasher.update((places.len() as u64).to_le_bytes());
            hasher.update(bytemuck::cast_slice(places));
        }
        let mut digest = [0; 16];
        digest.copy_from_slice(&hasher.finalize()[..16]);
        digest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_decode() {
        assert_eq!(half(0x3C00), 1.0);
        assert_eq!(half(0xC000), -2.0);
        assert_eq!(half(0x3800), 0.5);
        assert_eq!(half(0), 0.0);
        assert_eq!(half(0x0001), 2f32.powi(-24));
    }

    fn table<T>(rows: &[(&str, T)], value: impl Fn(&T) -> ConfigValue) -> ConfigValue {
        let rows = rows.iter().map(|(name, of)| ((*name).into(), value(of)));
        ConfigValue::Named(rows.collect())
    }

    #[test]
    fn a_placement_is_the_model_and_the_materials_its_visual_name_says() {
        let text = |text: &&str| ConfigValue::String((*text).into());
        let plain = table(&[("lib_name", "house")], text);
        assert_eq!(asked(&plain), Some("house"));
        let other = table(&[("lib_name", "house"), ("visual_name", "shed[2]")], text);
        assert_eq!(asked(&other), Some("shed[2]"));
        let of = |name| folder_and_materials(name);
        let named = |folder: &str, key: &str| (folder.to_owned(), key.to_owned());
        assert_eq!(
            of("house"),
            named("models/house.model", "material_settings")
        );
        assert_eq!(
            of("shed[2]"),
            named("models/shed.model", "material_settings_2")
        );
    }

    #[test]
    fn a_levels_surfaces_are_a_list_or_a_tables_keys() {
        let list = ConfigValue::Indexed(vec![ConfigValue::String("wall".into())]);
        let keys = table(&[("far", 0)], |&number| ConfigValue::Integer(number));
        let level = |surfaces: &ConfigValue| table(&[("surfaces", surfaces.clone())], Clone::clone);
        let levels = table(
            &[("LOD0", level(&list)), ("LOD1", level(&keys))],
            Clone::clone,
        );
        let settings = table(&[("lod_hierrarchy", levels)], Clone::clone);
        assert_eq!(surfaces_of(&settings, "LOD0"), ["wall"]);
        assert_eq!(surfaces_of(&settings, "LOD1"), ["far"]);
        assert!(surfaces_of(&settings, "LOD2").is_empty());
    }
}

/// What a per-texel carrier would have to unwrap: a project's distinct models by level of detail and vertex layout.
#[derive(Default, Debug)]
pub struct Census {
    pub placed: usize,
    pub models: usize,
    /// Distinct models with any surface at LOD1, LOD2.
    pub with_lod: [usize; 2],
    /// Surfaces, vertices and triangles of the distinct models at LOD0, LOD1, LOD2.
    pub surfaces: [usize; 3],
    pub vertices: [usize; 3],
    pub triangles: [usize; 3],
    /// Surfaces by vertex stride: 28, 32 (a colour), 48 (skinned), other.
    pub strides: [usize; 4],
    /// Surfaces with over 65,535 / 3 triangles' worth of indices cannot grow: the most vertices a surface has.
    pub most_vertices: usize,
    /// Each placement: its model and its position, rotation and scale's bits.
    pub placements: HashSet<(String, [u32; 9])>,
}

pub fn census(resources: &mut Resources, project: &str) -> Result<Census, Error> {
    let path = format!("projects/{project}/client_project");
    let config = resources
        .config(&path)?
        .ok_or_else(|| Error(format!("no {path}")))?;
    let visuals = config
        .get("render_visuals")
        .map(ConfigValue::children)
        .unwrap_or_default();
    let mut census = Census {
        placed: visuals.len(),
        ..Census::default()
    };
    let mut seen = HashSet::new();
    for visual in &visuals {
        let Some(lib) = asked(visual) else {
            continue;
        };
        let mut placement = [0; 9];
        for (key, at) in [("position", 0), ("rotation", 3), ("scale", 6)] {
            if let Some(value) = float3(visual, key) {
                placement[at..at + 3].copy_from_slice(&value.array().map(f32::to_bits));
            }
        }
        census.placements.insert((lib.to_owned(), placement));
        if !seen.insert(lib.to_owned()) {
            continue;
        }
        census.models += 1;
        let (folder, _) = folder_and_materials(lib);
        let Some(settings) = resources.config(&format!("{folder}/settings"))? else {
            continue;
        };
        for (level, name) in ["LOD0", "LOD1", "LOD2"].into_iter().enumerate() {
            let surfaces = surfaces_of(&settings, name);
            if level > 0 && !surfaces.is_empty() {
                census.with_lod[level - 1] += 1;
            }
            for surface in surfaces {
                let Some(data) =
                    resources.read(&format!("{folder}/render/{surface}/converted_model"))?
                else {
                    continue;
                };
                census.surfaces[level] += 1;
                let mut at = 0;
                while at + 12 <= data.len() {
                    let word = |at: usize| {
                        u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize
                    };
                    let (kind, size, count) = (word(at), word(at + 4), word(at + 8));
                    match kind {
                        3 => {
                            census.vertices[level] += count;
                            census.most_vertices = census.most_vertices.max(count);
                            let stride = (size.saturating_sub(4)).checked_div(count).unwrap_or(0);
                            census.strides[match stride {
                                28 => 0,
                                32 => 1,
                                48 => 2,
                                _ => 3,
                            }] += 1;
                        }
                        4 => census.triangles[level] += count / 3,
                        _ => {}
                    }
                    at += 8 + size;
                }
            }
        }
    }
    Ok(census)
}
