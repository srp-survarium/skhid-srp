//! `surface-maker --game <folder> --out <folder> [--threads n] <level>...`: writes `<level>.surfaces` (`surface-data`),
//! what the game draws of every surface of every model that the level's projects place, by the game's own programs run on
//! the processor. A surface whose program asks for something this does not know ends it with the material's name: nothing is
//! put in the place of what is not understood.

mod cut;
mod files;
mod leaves;
mod program;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::{Context, Result, bail, ensure};
use binary_config_parser::ConfigValue;
use game_files::material::{Casts, Look, Sides};
use surface_data::{Cut, Drawn, Picture, Surface, SurfaceData, There};

use crate::cut::{Channel, Crew, Holes, Weights, parallel};
use crate::files::Files;
use crate::leaves::{Corners, Given, grey};
use crate::program::{Library, Tex};

struct Arguments {
    game: PathBuf,
    out: PathBuf,
    threads: usize,
    levels: Vec<String>,
}

fn arguments() -> Result<Arguments> {
    let (mut game, mut out, mut threads, mut levels) = (None, None, 8, Vec::new());
    let mut given = std::env::args().skip(1);
    while let Some(one) = given.next() {
        let mut value = || given.next().with_context(|| format!("{one} of what?"));
        match one.as_str() {
            "--game" => game = Some(value()?.into()),
            "--out" => out = Some(value()?.into()),
            "--threads" => threads = value()?.parse()?,
            _ if one.starts_with('-') => bail!("no {one} is known"),
            _ => levels.push(one),
        }
    }
    const USE: &str = "surface-maker --game <folder> --out <folder> [--threads n] <level>...";
    ensure!(!levels.is_empty(), "{USE}");
    Ok(Arguments {
        game: game.context(USE)?,
        out: out.context(USE)?,
        threads,
        levels,
    })
}

/// A surface of a model as its files name it.
struct Named {
    model: String,
    surface: String,
    material: String,
    corners: Corners,
    coloured: bool,
    /// Why the game draws it in one grey: its model's settings do not name its surfaces, or no such material is there.
    grey: bool,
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

/// The names of a level of detail's surfaces: a list, or a table's keys.
fn surfaces_of(settings: &ConfigValue, level: &str) -> Vec<String> {
    let surfaces = settings
        .get("lod_hierrarchy")
        .and_then(|levels| levels.get(level))
        .and_then(|level| level.get("surfaces"));
    match surfaces {
        Some(ConfigValue::Indexed(names)) => (names.iter().filter_map(ConfigValue::as_str))
            .map(str::to_owned)
            .collect(),
        Some(table) => (table.entries().iter())
            .map(|(name, _)| name.clone())
            .collect(),
        None => Vec::new(),
    }
}

/// A still mesh's corners, and whether its vertices have colours; `None` for one that moves with bones.
fn corners(path: &str, data: &[u8]) -> Result<Option<(Corners, bool)>> {
    use game_files::mesh::{Extra, Layout, Mesh};
    let word = |at: usize| {
        let bytes = data.get(at..at + 4);
        bytes.map(|bytes| u32::from_le_bytes(bytes.try_into().expect("four")) as usize)
    };
    let (Some(3), Some(size), Some(count)) = (word(0), word(4), word(8)) else {
        bail!("{path}: a mesh that does not begin with its vertices");
    };
    let layout = match (size - 4).checked_div(count) {
        None | Some(28) => Layout::Still,
        Some(32) => Layout::StillColoured,
        _ => return Ok(None),
    };
    let mesh = Mesh::parse(
        &game_files::Path::new(path.to_ascii_lowercase())?,
        layout,
        data,
    )?;
    let vertices: Vec<_> = mesh.vertices().iter().collect();
    let weight = |vertex: &game_files::mesh::Vertex| match vertex.extra {
        Extra::Colour([.., alpha]) => f32::from(alpha) / 255.0,
        _ => vertex.uv[0],
    };
    let corners = Corners {
        uvs: vertices.iter().map(|vertex| vertex.uv).collect(),
        weights: vertices.iter().map(weight).collect(),
        triangles: mesh.triangles().collect(),
    };
    Ok(Some((corners, layout == Layout::StillColoured)))
}

/// Every surface of every model the level's projects place.
fn named(files: &mut Files, projects: &BTreeSet<String>) -> Result<Vec<Named>> {
    let mut models = BTreeSet::new();
    for project in projects {
        let path = format!("projects/{project}/client_project");
        let config = files.config(&path)?.with_context(|| path.clone())?;
        for visual in (config.get("render_visuals").map(ConfigValue::children)).unwrap_or_default()
        {
            let model = asked(visual);
            models.insert(
                model
                    .with_context(|| format!("{path}: a visual with no model"))?
                    .to_owned(),
            );
        }
    }
    let mut all = Vec::new();
    for model in models {
        let (folder, key) = folder_and_materials(&model);
        let Some(settings) = files.config(&format!("{folder}/settings"))? else {
            continue;
        };
        // Every surface the model has, of every level (0x123A74..0x123ACC): settings that do not name them all are not its.
        let own: BTreeSet<String> = (files.files(&format!("{folder}/render")).iter())
            .filter_map(|path| path.strip_suffix("/converted_model")?.rsplit('/').next())
            .map(str::to_owned)
            .collect();
        let given = settings.get(&key);
        let names: BTreeSet<String> = (given.iter())
            .flat_map(|given| given.entries())
            .map(|(name, _)| name.to_ascii_lowercase())
            .collect();
        let others = names != own;
        for level in ["LOD0", "LOD1", "LOD2"] {
            for surface in surfaces_of(&settings, level) {
                let path = format!("{folder}/render/{surface}/converted_model");
                let Some(data) = files.read(&path)? else {
                    continue;
                };
                let Some((corners, coloured)) = corners(&path, &data)? else {
                    continue;
                };
                let material = (given.and_then(|given| given.get(&surface)))
                    .and_then(|entry| entry.get("material_name"))
                    .and_then(ConfigValue::as_str)
                    .unwrap_or("")
                    .to_owned();
                let there = files.has(&format!("material_instances/{material}.material"));
                all.push(Named {
                    model: model.clone(),
                    surface,
                    corners,
                    coloured,
                    grey: others || material.is_empty() || !there,
                    material,
                });
            }
        }
    }
    Ok(all)
}

/// A level's data as it grows; its materials are gone over side by side.
#[derive(Default)]
struct Growing {
    data: SurfaceData,
    pictures: HashMap<Channel, u32>,
}

impl Growing {
    /// The number of a texture's channel among the pictures.
    fn picture(&mut self, name: &str, channel: usize, texture: &Tex) -> u32 {
        let key = (name.to_owned(), channel);
        *self.pictures.entry(key).or_insert_with(|| {
            let (width, height, texels) = texture.channel(channel);
            let picture = Picture::new(width, height, texels).expect("a texture has texels");
            self.data.pictures.push(picture);
            self.data.pictures.len() as u32 - 1
        })
    }
}

/// Whether a cut has no hole at any value its pictures hold: a test that every texel passes.
fn is_whole(pictures: &[Picture], cut: &Cut) -> bool {
    let held = cut.layers.iter().map(|layer| -> Vec<usize> {
        let mut there = [false; 256];
        for &texel in pictures[layer.picture as usize].texels() {
            there[usize::from(texel)] = true;
        }
        (0..256).filter(|&value| there[value]).collect()
    });
    let entries = held.fold(vec![0], |entries, held| {
        let with = |entry: usize| held.iter().map(move |value| entry * 256 + value);
        entries.into_iter().flat_map(with).collect()
    });
    entries
        .into_iter()
        .all(|entry| cut.there[entry] == There::always(1.0))
}

/// Numbers the cuts and the pictures by the surfaces' order, not by which thread came first: the same game gives the same
/// file.
fn in_order(data: &mut SurfaceData) {
    /// `old`'s new number: the next one when it has none yet.
    fn number(new: &mut Vec<u32>, old: u32) -> u32 {
        let known = new.iter().position(|&known| known == old);
        known.unwrap_or_else(|| {
            new.push(old);
            new.len() - 1
        }) as u32
    }
    let (mut cuts, mut pictures) = (Vec::new(), Vec::new());
    for surface in &mut data.surfaces {
        if let Drawn::Cut(cut) = &mut surface.drawn {
            *cut = number(&mut cuts, *cut);
        }
    }
    data.cuts = (cuts.iter())
        .map(|&old| data.cuts[old as usize].clone())
        .collect();
    for layer in data.cuts.iter_mut().flat_map(|cut| &mut cut.layers) {
        layer.picture = number(&mut pictures, layer.picture);
    }
    data.pictures = (pictures.iter())
        .map(|&old| data.pictures[old as usize].clone())
        .collect();
}

struct Maker {
    files: Mutex<Files>,
    library: Library,
    textures: Mutex<HashMap<String, Arc<Tex>>>,
    growing: Mutex<Growing>,
    threads: usize,
    crew: Crew,
}

impl Maker {
    fn texture(&self, name: &str) -> Result<Arc<Tex>> {
        if let Some(known) = self.textures.lock().expect("held by no one").get(name) {
            return Ok(known.clone());
        }
        let path = format!("textures/{name}.dds");
        let file = self.files.lock().expect("held by no one").read(&path)?;
        let texture = Arc::new(Tex::read(
            name,
            file.with_context(|| format!("no {path}"))?,
        )?);
        let mut known = self.textures.lock().expect("held by no one");
        known.insert(name.to_owned(), texture.clone());
        Ok(texture)
    }

    /// The surfaces of one material, those with vertex colours or those without.
    fn material(&self, material: &str, coloured: bool, own: &[&Named]) -> Result<Vec<Surface>> {
        let turn = self.crew.turn();
        let surface =
            |named: &Named, drawn, [both_sides, casts, thin]: [bool; 3], leaves| Surface {
                model: named.model.clone(),
                surface: named.surface.clone(),
                material: material.to_owned(),
                drawn,
                both_sides,
                casts,
                thin,
                leaves,
            };
        let in_grey = |named: &Named| {
            let leaves = vec![grey(); named.corners.triangles.len()];
            surface(named, Drawn::Whole, [false, true, false], leaves)
        };
        let (greys, own): (Vec<&Named>, Vec<&Named>) = own.iter().partition(|named| named.grey);
        let mut out: Vec<Surface> = greys.into_iter().map(in_grey).collect();
        if own.is_empty() {
            return Ok(out);
        }
        let path = format!("material_instances/{material}.material").to_ascii_lowercase();
        let file = self.files.lock().expect("held by no one").read(&path)?;
        let file = file.context("its file is gone")?;
        let parsed = game_files::Material::parse(&game_files::Path::new(path)?, &file)?;
        let Some(solid) = &parsed.solid else {
            let after = |named: &&Named| surface(named, Drawn::After, [false; 3], Vec::new());
            out.extend(own.iter().map(after));
            return Ok(out);
        };
        let coloured = coloured && solid.also_for.coloured;
        let (colour, glow) = match &solid.look {
            Look::Surface(surface) => (
                self.library.solid(&self.files, surface, coloured, false)?,
                match surface.emission {
                    Some(_) => Some(self.library.solid(&self.files, surface, coloured, true)?),
                    None => None,
                },
            ),
            Look::Terrain(ground) => (self.library.ground(&self.files, ground, coloured)?, None),
        };
        let constants = program::constants(colour.program.program(), &solid.look)?;
        let glow_constants = match &glow {
            Some(glow) => Some(program::constants(glow.program.program(), &solid.look)?),
            None => None,
        };
        let mut textures = BTreeMap::new();
        for (slot, name) in program::textures(&solid.look) {
            textures.insert(slot, self.texture(&name)?);
        }
        let weights = if coloured {
            Weights::Painted
        } else {
            let own = own.iter().flat_map(|named| &named.corners.weights);
            Weights::UpTo(own.fold(1.0, |most, weight| f32::max(most, weight.abs())))
        };
        let holes = cut::holes(&colour, &constants, weights, self.threads)?;
        let drawn = match holes {
            Holes::None => Drawn::Whole,
            Holes::Some { by, mut cut } => {
                let names = program::textures(&solid.look);
                let mut growing = self.growing.lock().expect("held by no one");
                for (layer, (slot, channel)) in cut.layers.iter_mut().zip(&by) {
                    let name = (names.get(slot.as_str())).with_context(|| {
                        format!("its holes hang on {slot}, which it names no texture for")
                    })?;
                    layer.picture = growing.picture(name, *channel, &textures[slot.as_str()]);
                }
                if is_whole(&growing.data.pictures, &cut) {
                    Drawn::Whole
                } else {
                    let known = growing.data.cuts.iter().position(|known| *known == cut);
                    let at = known.unwrap_or_else(|| {
                        growing.data.cuts.push(cut);
                        growing.data.cuts.len() - 1
                    });
                    Drawn::Cut(at as u32)
                }
            }
        };
        let (both_sides, thin) = match &solid.look {
            Look::Surface(surface) => (surface.sides == Sides::Two, surface.translucency.is_some()),
            Look::Terrain(_) => (false, false),
        };
        let casts = solid.casts == Casts::Shadow;
        // The triangles are shared out anew.
        drop(turn);
        for named in own {
            let leaves = leaves::leaves(
                &Given {
                    prog: &colour,
                    constants: &constants,
                },
                (glow.as_ref().zip(glow_constants.as_ref()))
                    .map(|(prog, constants)| Given { prog, constants })
                    .as_ref(),
                &textures,
                &named.corners,
                drawn != Drawn::Whole,
                (&self.crew, self.threads),
            )?;
            out.push(surface(named, drawn, [both_sides, casts, thin], leaves));
        }
        Ok(out)
    }
}

fn main() -> Result<()> {
    let arguments = arguments()?;
    let files = Files::of_game(&arguments.game)?;
    let projects = files.projects();
    let library = Library::open(&files)?;
    let mut maker = Maker {
        files: Mutex::new(files),
        library,
        textures: Mutex::default(),
        growing: Mutex::default(),
        threads: arguments.threads,
        crew: Crew::new(arguments.threads),
    };
    std::fs::create_dir_all(&arguments.out)?;
    for level in &arguments.levels {
        let started = Instant::now();
        let of = projects
            .get(level)
            .with_context(|| format!("no level {level}"))?;
        maker.textures = Mutex::default();
        maker.growing = Mutex::default();
        let named = named(maker.files.get_mut().expect("held by no one"), of)?;
        let mut by_material: BTreeMap<(&str, bool), Vec<&Named>> = BTreeMap::new();
        for one in &named {
            (by_material
                .entry((&one.material, one.coloured))
                .or_default())
            .push(one);
        }
        let mut jobs: Vec<_> = by_material.into_iter().collect();
        // The longest first, that none is left over at the end.
        let long =
            |own: &[&Named]| -> usize { own.iter().map(|one| one.corners.triangles.len()).sum() };
        jobs.sort_by_key(|(_, own)| std::cmp::Reverse(long(own)));
        let done = parallel(arguments.threads, jobs.len(), |at| {
            let ((material, coloured), own) = &jobs[at];
            maker
                .material(material, *coloured, own)
                .with_context(|| format!("the material {material} ({})", own[0].model))
        });
        let mut faults = Vec::new();
        let mut surfaces = Vec::new();
        for one in done {
            match one {
                Ok(some) => surfaces.extend(some),
                Err(fault) => faults.push(format!("{fault:#}")),
            }
        }
        for fault in &faults {
            eprintln!("{level}: {fault}");
        }
        ensure!(
            faults.is_empty(),
            "{level}: {} materials are not understood",
            faults.len()
        );
        surfaces.sort_by(|a, b| (&a.model, &a.surface).cmp(&(&b.model, &b.surface)));
        let mut data = std::mem::take(&mut maker.growing.get_mut().expect("held by no one").data);
        data.surfaces = surfaces;
        in_order(&mut data);
        data.sources = maker.files.get_mut().expect("held by no one").sources();
        let bytes = data.bytes();
        ensure!(
            SurfaceData::parse(&bytes)? == data,
            "{level}: what was written does not read back the same"
        );
        let path = arguments.out.join(format!("{level}.surfaces"));
        std::fs::write(&path, &bytes)?;
        println!(
            "{level}: {} surfaces of {} materials, {} triangles, {} cuts, {} pictures, {} files read; {} MB in {:.0} s",
            data.surfaces.len(),
            jobs.len(),
            data.surfaces
                .iter()
                .map(|surface| surface.leaves.len())
                .sum::<usize>(),
            data.cuts.len(),
            data.pictures.len(),
            data.sources.len(),
            bytes.len() >> 20,
            started.elapsed().as_secs_f32()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use surface_data::Layer;

    #[test]
    fn a_test_that_every_texel_passes_cuts_nothing() {
        let picture = |texels: Vec<u8>| Picture::new(texels.len() as u32, 1, texels).unwrap();
        let from = |least: usize| Cut {
            layers: vec![Layer::plain(0)],
            there: (0..256)
                .map(|value| match value {
                    _ if value >= least => There::always(1.0),
                    _ => There::NOWHERE,
                })
                .collect(),
        };
        assert!(is_whole(&[picture(vec![90, 200, 255])], &from(90)));
        assert!(!is_whole(&[picture(vec![90, 200, 255])], &from(91)));
        // Torn by the painted weight alone, it has holes whatever its pictures hold.
        let torn = Cut {
            layers: Vec::new(),
            there: vec![There {
                from: 0.4,
                ..There::always(1.0)
            }],
        };
        assert!(!is_whole(&[], &torn));
    }

    #[test]
    fn cuts_and_pictures_are_numbered_by_the_surfaces() {
        let picture = |texel: u8| Picture::new(1, 1, vec![texel]).unwrap();
        let cut = |picture: u32| Cut {
            layers: vec![Layer::plain(picture)],
            there: vec![There::always(1.0); 256],
        };
        let surface = |name: &str, drawn: Drawn| Surface {
            model: String::new(),
            surface: name.into(),
            material: String::new(),
            drawn,
            both_sides: false,
            casts: true,
            thin: false,
            leaves: Vec::new(),
        };
        let mut data = SurfaceData {
            sources: Vec::new(),
            // The first is a cut's that came out whole.
            pictures: vec![picture(7), picture(8), picture(9)],
            cuts: vec![cut(1), cut(2)],
            surfaces: vec![
                surface("a", Drawn::Cut(1)),
                surface("b", Drawn::Whole),
                surface("c", Drawn::Cut(0)),
                surface("d", Drawn::Cut(1)),
            ],
        };
        in_order(&mut data);
        let drawn: Vec<Drawn> = data.surfaces.iter().map(|surface| surface.drawn).collect();
        assert_eq!(
            drawn,
            [Drawn::Cut(0), Drawn::Whole, Drawn::Cut(1), Drawn::Cut(0)]
        );
        assert_eq!(data.cuts, [cut(0), cut(1)]);
        assert_eq!(data.pictures, [picture(9), picture(8)]);
    }

    #[test]
    fn a_model_with_a_number_has_the_materials_of_that_number() {
        let named = |folder: &str, key: &str| (folder.to_owned(), key.to_owned());
        assert_eq!(
            folder_and_materials("shed[2]"),
            named("models/shed.model", "material_settings_2")
        );
        assert_eq!(
            folder_and_materials("shed"),
            named("models/shed.model", "material_settings")
        );
    }
}
