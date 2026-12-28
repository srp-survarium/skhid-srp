//! Whether bakes are whole and of the game data they are drawn with (docs/notes/baked-ao.md, 6.4): what the game
//! would refuse a map's bake for, found before a player's game does.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use ao_grid::surface::{self, BlockSizes, BundleEntry, Counts, Id, Index, RECORDING};
use ao_grid::{Map, movers, packed};

use crate::blocks::{blocks_of, bundle_id, bundle_name};
use crate::packing::unpack;
use crate::scene::{Error, Resources, Scene};
use crate::threads::parallel;

/// Files by their paths in resources.db.
pub trait Files {
    fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error>;
}

impl Files for Resources {
    fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        Resources::read(self, path)
    }
}

/// A folder of bakes (`ao-bake --out`).
pub struct Folder(pub PathBuf);

impl Files for Folder {
    fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        let path = self.0.join(path);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error(format!("{}: {error}", path.display()))),
        }
    }
}

/// What is wrong with a bake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Neither its grids nor its index are there.
    NeverBaked,
    /// A file of it is not there.
    Missing(String),
    /// A file does not read, and the format this build's game reads.
    Unread(String, ao_grid::Error, u32),
    /// A bundle's bytes are not the ones it is named after.
    Damaged(String),
    /// The index is of another bundle than this: a block of its is not there, or the length is another.
    OtherBundle(String),
    /// The grids and the index are of two bakes.
    TwoBakes,
    /// It was made of other geometry than the game data has: the models that were others, none if they are the same
    /// ones but cut, placed or seen differently.
    OtherGeometry(BTreeSet<String>),
    /// The project's own scene does not load.
    NoScene(String),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeverBaked => f.write_str("never baked"),
            Self::Missing(path) => write!(f, "incomplete: no {path}"),
            Self::Unread(path, ao_grid::Error::Version(version), format) => write!(
                f,
                "wrong format: {path} is of format {version}, the game reads {format}"
            ),
            Self::Unread(path, error, _) => write!(f, "damaged: {path}: {error}"),
            Self::Damaged(path) => write!(
                f,
                "damaged: {path} is not the file that was baked (delete it before baking again)"
            ),
            Self::OtherBundle(path) => {
                write!(f, "incomplete: its index does not fit {path}")
            }
            Self::TwoBakes => f.write_str("its .aogrid and its .aosurf are of two bakes"),
            Self::OtherGeometry(models) if models.is_empty() => f.write_str(
                "other geometry: its models are the baked ones, but not how they are cut, placed or seen",
            ),
            Self::OtherGeometry(models) => {
                f.write_str("other geometry: not the models that were baked:")?;
                models.iter().try_for_each(|name| write!(f, " {name}"))
            }
            Self::NoScene(error) => write!(f, "its scene does not load: {error}"),
        }
    }
}

/// The distances a bake was made with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub texels: f32,
    pub full: f32,
    pub reach: f32,
}

/// What an index says it was made of.
struct Bake {
    geometry: [u8; 16],
    settings: Settings,
    /// Each block's render visual and the digest of its model.
    models: Vec<(u32, [u8; 8])>,
}

/// A bundle that unpacks and reads: its file's length, and the sizes of the block at each place.
struct Bundle {
    len: u32,
    blocks: HashMap<u32, BlockSizes>,
}

/// The bundles looked at, each once however many projects name it.
#[derive(Default)]
struct Bundles(HashMap<Id, Result<Bundle, Fault>>);

impl Bundles {
    fn look(files: &mut impl Files, id: &Id) -> Result<Result<Bundle, Fault>, Error> {
        let path = bundle_path(id);
        let Some(bytes) = files.read(&path)? else {
            return Ok(Err(Fault::Missing(path)));
        };
        if bundle_id(&bytes) != *id {
            return Ok(Err(Fault::Damaged(path)));
        }
        Ok(match unpack(&bytes).and_then(|bundle| blocks_of(&bundle)) {
            Ok(blocks) => Ok(Bundle {
                len: bytes.len() as u32,
                blocks: blocks
                    .into_iter()
                    .map(|(_, at, sizes)| (at, sizes))
                    .collect(),
            }),
            Err(error) => Err(Fault::Unread(path, error, packed::VERSION)),
        })
    }

    fn get(&mut self, files: &mut impl Files, id: &Id) -> Result<&Result<Bundle, Fault>, Error> {
        if !self.0.contains_key(id) {
            let looked = Self::look(files, id)?;
            self.0.insert(*id, looked);
        }
        Ok(&self.0[id])
    }
}

fn bundle_path(id: &Id) -> String {
    format!("baked_ao/store/{}", bundle_name(id))
}

/// One project's bake, looked at.
pub struct Checked {
    pub project: String,
    /// `None` without an index that reads.
    pub settings: Option<Settings>,
    pub faults: Vec<Fault>,
}

/// Reads a project's two files and every bundle its index names.
fn whole(
    files: &mut impl Files,
    bundles: &mut Bundles,
    project: &str,
) -> Result<(Option<Bake>, Vec<Fault>), Error> {
    let [index_path, grids_path] =
        ["aosurf", "aogrid"].map(|kind| format!("baked_ao/{project}.{kind}"));
    let (index, grids) = (files.read(&index_path)?, files.read(&grids_path)?);
    if index.is_none() && grids.is_none() {
        return Ok((None, vec![Fault::NeverBaked]));
    }
    let mut faults = Vec::new();
    let grids = match grids.as_deref().map(Map::parse) {
        Some(Ok(map)) => Some(map.geometry),
        Some(Err(error)) => {
            faults.push(Fault::Unread(grids_path, error, ao_grid::VERSION));
            None
        }
        None => {
            faults.push(Fault::Missing(grids_path));
            None
        }
    };
    let index = match index.as_deref().map(Index::parse) {
        Some(Ok(index)) => index,
        Some(Err(error)) => {
            faults.push(Fault::Unread(index_path, error, surface::VERSION));
            return Ok((None, faults));
        }
        None => {
            faults.push(Fault::Missing(index_path));
            return Ok((None, faults));
        }
    };
    if grids.is_some_and(|geometry| geometry != index.geometry) {
        faults.push(Fault::TwoBakes);
    }
    // Of each bundle's blocks: where, with how many records, and how far the project's changes reach into it.
    let mut own: Vec<Vec<(u32, Counts, usize)>> = vec![Vec::new(); index.bundles().len()];
    for block in index.blocks() {
        let changed = index.changes_end(&block);
        own[block.bundle as usize].push((block.offset, block.counts, changed));
    }
    for (BundleEntry { id, len }, own) in index.bundles().zip(own) {
        match bundles.get(files, &id)? {
            Ok(bundle) => {
                let there = |(at, counts, changed): &(u32, Counts, usize)| {
                    (bundle.blocks.get(at)).is_some_and(|sizes| {
                        sizes.counts() == *counts && sizes.len().is_some_and(|len| *changed <= len)
                    })
                };
                if bundle.len != len || !own.iter().all(there) {
                    faults.push(Fault::OtherBundle(bundle_path(&id)));
                }
            }
            Err(fault) => faults.push(fault.clone()),
        }
    }
    let bake = Bake {
        geometry: index.geometry,
        settings: Settings {
            texels: index.spacing,
            full: index.full,
            reach: index.reach,
        },
        models: index
            .blocks()
            .map(|block| (block.visual, block.model))
            .collect(),
    };
    Ok((Some(bake), faults))
}

/// Of the projects of one scene, those whose bake is of another.
fn other_geometry(
    game: &mut Resources,
    projects: &[String],
    group: &[(usize, Bake)],
) -> Vec<(usize, Fault)> {
    let Some((first, _)) = group.first() else {
        return Vec::new();
    };
    let scene = match Scene::load(game, &projects[*first]) {
        Ok(scene) => scene,
        Err(error) => {
            let fault = |(at, _): &(usize, Bake)| (*at, Fault::NoScene(error.0.clone()));
            return group.iter().map(fault).collect();
        }
    };
    let mut models = None;
    let mut faults = Vec::new();
    for (at, bake) in group {
        if bake.geometry == scene.digest {
            continue;
        }
        let models = models.get_or_insert_with(|| scene.models());
        let others = bake.models.iter().filter_map(|(visual, baked)| {
            let (name, digest) = models.get(visual)?;
            (digest != baked).then(|| (*name).to_owned())
        });
        faults.push((*at, Fault::OtherGeometry(others.collect())));
    }
    faults
}

/// Looks at the bake of each of `projects` in `files`, whole and of the game data that `open` opens (once a thread and
/// once more). A thread holds one map's geometry.
pub fn bakes(
    files: &mut impl Files,
    open: impl Fn() -> Result<Resources, Error> + Sync,
    projects: &[String],
    threads: usize,
) -> Result<Vec<Checked>, Error> {
    let (mut game, mut bundles) = (open()?, Bundles::default());
    let mut checked = Vec::new();
    // Weathers and modes with one source have one scene.
    let mut scenes: BTreeMap<[u8; 32], Vec<(usize, Bake)>> = BTreeMap::new();
    for (at, project) in projects.iter().enumerate() {
        let (bake, faults) = whole(files, &mut bundles, project)?;
        checked.push(Checked {
            project: project.clone(),
            settings: bake.as_ref().map(|bake| bake.settings),
            faults,
        });
        if let Some(bake) = bake {
            let source = Scene::source(&mut game, project)?;
            scenes.entry(source).or_default().push((at, bake));
        }
    }
    let groups: Vec<_> = scenes.into_values().collect();
    let next = AtomicUsize::new(0);
    let threads = threads.clamp(1, groups.len().max(1));
    let others = parallel(threads, threads, |_| {
        let mut game = open()?;
        let mut faults = Vec::new();
        while let Some(group) = groups.get(next.fetch_add(1, Ordering::Relaxed)) {
            faults.extend(other_geometry(&mut game, projects, group));
        }
        Ok::<_, Error>(faults)
    });
    for others in others {
        for (at, fault) in others? {
            checked[at].faults.push(fault);
        }
    }
    Ok(checked)
}

/// What every map's shade needs beside its own bake, and the pack that makes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shared {
    /// The boxes of what moves.
    Shapes(Fault),
    /// The program that draws the shade.
    Resolve(&'static str),
    /// G-buffer programs that do not write the triangle's record: how many, and one of them. None at all: 0.
    Record(&'static str, usize, String),
}

impl fmt::Display for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shapes(fault) => write!(
                f,
                "{fault}; to mend: mover-shapes --game <folder> --out <pack>/files, then the pack mover-shapes"
            ),
            Self::Resolve(family) => write!(
                f,
                "no program {family}; to mend: the pack baked-ao (srp-026g/shaders/baked_ao_pack.py)"
            ),
            Self::Record(family, 0, _) => write!(
                f,
                "no program {family}; to mend: the pack of release/content.tsv that makes it"
            ),
            Self::Record(family, count, one) => write!(
                f,
                "{count} programs {family} do not write the triangle's record ({one}); to mend: the pack surface-id over them (srp-026g/shaders/surface_id_pack.py)"
            ),
        }
    }
}

/// The program (DXBC) of a shader file: after the count of its include records and those, 264 bytes each.
pub fn program_of(file: &[u8]) -> &[u8] {
    file.first_chunk()
        .and_then(|&count| file.get(4 + 264 * u32::from_le_bytes(count) as usize..))
        .unwrap_or(&[])
}

/// The programs that draw the shade (patch 446's ao_contact.rs).
const RESOLVE: [&str; 2] = ["baked_ao_resolve", "baked_ao_resolve_bent"];

/// Looks at what the game data has for every map's shade.
pub fn shared(game: &mut Resources) -> Result<Vec<Shared>, Error> {
    let mut faults = Vec::new();
    let path = "baked_ao/movers.shapes".to_owned();
    match game.read(&path)?.as_deref().map(movers::Shapes::parse) {
        Some(Ok(_)) => {}
        Some(Err(error)) => {
            faults.push(Shared::Shapes(Fault::Unread(path, error, movers::VERSION)));
        }
        None => faults.push(Shared::Shapes(Fault::Missing(path))),
    }
    let folder = |family: &str| format!("shaders/sm_4_0/{family}.ps");
    for family in RESOLVE {
        if game.files(&folder(family)).is_empty() {
            faults.push(Shared::Resolve(family));
        }
    }
    for family in RECORDING {
        let paths = game.files(&folder(family));
        let mut without = Vec::new();
        for path in &paths {
            let file = game.read(path)?.unwrap_or_default();
            if !surface::writes_record(program_of(&file)) {
                without.push(path);
            }
        }
        if let Some(one) = without.first() {
            faults.push(Shared::Record(family, without.len(), (*one).clone()));
        } else if paths.is_empty() {
            faults.push(Shared::Record(family, 0, String::new()));
        }
    }
    Ok(faults)
}

#[cfg(test)]
mod tests;
