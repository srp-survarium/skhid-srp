//! `bake-share <out> <in>...`: finished bakes with what they have in common stored once, without baking.
//!
//! Each `<in>` is a folder `ao-bake --out` wrote, of this index format or the one before it (6, which had no changes).
//! `<out>` gets the same projects: of the blocks a model has at one place in all of them the one is stored from which the
//! others differ least, and those are that one with the bytes that differ in their projects' indexes (`ao_grid::surface`,
//! the changes). All that was written is read back as the game reads it and held to the bytes that went in, block by block.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use ao_bake::blocks::{Block, Store, bundle_name};
use ao_grid::surface::{
    BLOCK_HEADER_LEN, BUNDLE_ENTRY_LEN, BlockEntry, BundleEntry, Id, Index, IndexHeader,
    RUN_HEADER_LEN, VERSION, block_at, occluder_bits,
};

type Error = Box<dyn std::error::Error>;

fn unread(error: ao_grid::Error) -> String {
    error.to_string()
}

/// Runs nearer each other than this are one: the bytes between cost no more than another run's head.
const GAP: usize = RUN_HEADER_LEN;

/// Format 6: the header without the changes' length, a block's entry without its two words of them.
const BEFORE: (u32, usize, usize) = (6, 88, 56);

/// An index of format 6 in the words of this one: with no changes.
fn of_before(bytes: &[u8]) -> Option<Vec<u8>> {
    let (version, header, entry) = BEFORE;
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if word(8)? != version {
        return None;
    }
    let (bundles, blocks) = (word(72)? as usize, word(76)? as usize);
    let entries = header + bundles * BUNDLE_ENTRY_LEN;
    let rest = entries + blocks * entry;
    let mut out = bytes.get(..entries)?.to_vec();
    out[8..12].copy_from_slice(&VERSION.to_le_bytes());
    out.splice(header..header, [0; 4]);
    for one in bytes.get(entries..rest)?.chunks_exact(entry) {
        out.extend_from_slice(one);
        out.extend_from_slice(&[0; 8]);
    }
    out.extend_from_slice(&bytes[rest..]);
    Some(out)
}

/// What has to be laid over `from` to make `to` of it, as an index has it; `None` when that is not under `most` bytes.
fn changes(from: &[u8], to: &[u8], most: usize) -> Option<Vec<u8>> {
    assert_eq!(from.len(), to.len());
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut len = 0;
    for (at, (a, b)) in from.chunks(64).zip(to.chunks(64)).enumerate() {
        if a == b {
            continue;
        }
        for byte in (0..a.len()).filter(|&byte| a[byte] != b[byte]) {
            let byte = 64 * at + byte;
            match runs.last_mut() {
                Some((_, end)) if byte - *end <= GAP => {
                    len += byte + 1 - *end;
                    *end = byte + 1;
                }
                _ => {
                    len += RUN_HEADER_LEN + 1;
                    runs.push((byte, byte + 1));
                }
            }
        }
        if len >= most {
            return None;
        }
    }
    let mut out = Vec::with_capacity(len);
    for (start, end) in runs {
        out.extend_from_slice(&(start as u32).to_le_bytes());
        out.extend_from_slice(&((end - start) as u32).to_le_bytes());
        out.extend((start..end).map(|at| from[at] ^ to[at]));
    }
    Some(out)
}

/// The bundles of the folders that go in, opened as they are asked for.
#[derive(Default)]
struct Bundles(HashMap<PathBuf, File>);

/// Where a block lies in a folder that goes in.
#[derive(Clone)]
struct Place {
    bundle: PathBuf,
    offset: u32,
}

impl Bundles {
    fn open(&mut self, place: &Place) -> Result<&File, Error> {
        if !self.0.contains_key(&place.bundle) {
            let file = File::open(&place.bundle)
                .map_err(|error| format!("{}: {error}", place.bundle.display()))?;
            self.0.insert(place.bundle.clone(), file);
        }
        Ok(&self.0[&place.bundle])
    }

    /// A block's id and length.
    fn head(&mut self, place: &Place) -> Result<(Id, usize), Error> {
        let mut header = [0; BLOCK_HEADER_LEN];
        let file = self.open(place)?;
        file.read_exact_at(&mut header, u64::from(place.offset))?;
        let len = u32::from_le_bytes(header[16..20].try_into()?) as usize;
        Ok((id_of(&header), len.max(BLOCK_HEADER_LEN)))
    }

    /// A block's bytes, its header with them.
    fn block(&mut self, place: &Place) -> Result<Vec<u8>, Error> {
        let mut bytes = vec![0; self.head(place)?.1];
        let file = self.open(place)?;
        file.read_exact_at(&mut bytes, u64::from(place.offset))?;
        Ok(bytes)
    }
}

fn id_of(block: &[u8]) -> Id {
    block[..16].try_into().expect("a block has a header")
}

/// What each of some blocks of one length is made of: the number of the one that is stored for it, and the changes that
/// make it of that one; itself and none, for those that are stored.
///
/// Stored is the one from which the others differ least, all together; then the same of those left that differ from it by
/// over half of their bytes.
fn made_of(blocks: &[Vec<u8>]) -> Vec<(usize, Vec<u8>)> {
    let count = blocks.len();
    let most = blocks.first().map_or(0, |block| block.len() / 2);
    // `apart[a][b]`: the bytes of the changes between two.
    let mut apart = vec![vec![Some(0); count]; count];
    for a in 0..count {
        for b in 0..a {
            let between = changes(&blocks[a], &blocks[b], most).map(|changes| changes.len());
            (apart[a][b], apart[b][a]) = (between, between);
        }
    }
    let mut left: Vec<usize> = (0..count).collect();
    let mut stored = Vec::new();
    while !left.is_empty() {
        let all = |&one: &usize| -> usize {
            let from = |&other: &usize| apart[one][other].unwrap_or(blocks[other].len());
            left.iter().map(from).sum()
        };
        let next = *left
            .iter()
            .min_by_key(|one| all(one))
            .expect("some are left");
        stored.push(next);
        left.retain(|&other| apart[next][other].is_none());
    }
    (0..count)
        .map(|one| {
            let near = stored.iter().filter(|&&of| apart[of][one].is_some());
            let of = *(near.min_by_key(|&&of| apart[of][one])).expect("each is near a stored one");
            let changes = changes(&blocks[of], &blocks[one], usize::MAX);
            (of, changes.expect("no bound"))
        })
        .collect()
}

/// A project's index and the folder it came from.
struct Project {
    name: String,
    folder: PathBuf,
    index: Vec<u8>,
}

fn projects(folder: &Path) -> Result<Vec<Project>, Error> {
    let mut out = Vec::new();
    for level in std::fs::read_dir(folder.join("baked_ao"))? {
        let level = level?.path();
        if !level.is_dir() || level.ends_with("store") {
            continue;
        }
        for file in std::fs::read_dir(&level)? {
            let path = file?.path();
            if path.extension().is_none_or(|kind| kind != "aosurf") {
                continue;
            }
            let name = path.with_extension("");
            let name = name.strip_prefix(folder.join("baked_ao"))?;
            let bytes = std::fs::read(&path)?;
            out.push(Project {
                name: name.to_str().ok_or("a project's name is text")?.to_owned(),
                folder: folder.to_owned(),
                index: of_before(&bytes).unwrap_or(bytes),
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn main() -> Result<(), Error> {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [out, folders @ ..] = arguments.as_slice() else {
        return Err("bake-share <out> <in>...".into());
    };
    if out.join("baked_ao").exists() {
        return Err(format!("{}: there is a bake already", out.display()).into());
    }
    let mut all = Vec::new();
    for folder in folders {
        all.extend(projects(folder)?);
    }
    let mut store = Store::open(&out.join("baked_ao/store"))?;
    let mut bundles = Bundles::default();
    let place_of = |project: &Project, ids: &[Id], entry: &BlockEntry| Place {
        bundle: (project.folder.join("baked_ao/store"))
            .join(bundle_name(&ids[entry.bundle as usize])),
        offset: entry.offset,
    };
    // The different blocks by what may be alike: one model at one place, of one length.
    type Alike = ([u32; 3], [u8; 8], usize);
    let mut alike: BTreeMap<Alike, Vec<(Id, Place)>> = BTreeMap::new();
    let mut known: HashMap<Id, Place> = HashMap::new();
    let mut blocks_of: Vec<Vec<Id>> = Vec::new();
    for project in &all {
        let index =
            Index::parse(&project.index).map_err(|error| format!("{}: {error}", project.name))?;
        let ids: Vec<Id> = index.bundles().map(|bundle| bundle.id).collect();
        let mut own = Vec::new();
        for entry in index.blocks() {
            if entry.changes[1] != 0 {
                return Err(format!("{}: its blocks have changes already", project.name).into());
            }
            let place = place_of(project, &ids, &entry);
            let (id, len) = bundles.head(&place)?;
            own.push(id);
            if known.insert(id, place.clone()).is_none() {
                let key = (entry.position.map(f32::to_bits), entry.model, len);
                alike.entry(key).or_default().push((id, place));
            }
        }
        blocks_of.push(own);
    }
    // For each block the stored one's id and the changes.
    let mut made: HashMap<Id, (Id, Vec<u8>)> = HashMap::new();
    for group in alike.into_values() {
        let blocks = (group.iter())
            .map(|(_, place)| bundles.block(place))
            .collect::<Result<Vec<_>, _>>()?;
        for ((id, _), (of, changes)) in group.iter().zip(made_of(&blocks)) {
            made.insert(*id, (group[of].0, changes));
        }
    }
    // Stored in the order the projects ask for them, so that a project's lie together.
    for (project, own) in all.iter().zip(&blocks_of) {
        let index = Index::parse(&project.index).map_err(unread)?;
        let before = store.added.1;
        for (entry, id) in index.blocks().zip(own) {
            let of = made[id].0;
            if !store.has(&of) {
                store.put(&Block {
                    visual: entry.visual,
                    id: of,
                    fine: [0; 2],
                    coarse: [0; 2],
                    counts: entry.counts,
                    bytes: bundles.block(&known[&of])?,
                })?;
            }
        }
        let changed = own.iter().filter(|id| !made[*id].1.is_empty());
        println!(
            "{}: {} blocks, {} bytes stored for it first; {} with changes, {} bytes",
            project.name,
            own.len(),
            store.added.1 - before,
            changed.clone().count(),
            changed.map(|id| made[id].1.len()).sum::<usize>()
        );
    }
    store.finish()?;
    let (mut indexes, mut grids) = (0, 0);
    for (project, own) in all.iter().zip(&blocks_of) {
        let index = Index::parse(&project.index).map_err(unread)?;
        let ids: Vec<Id> = index.bundles().map(|bundle| bundle.id).collect();
        let (mut named, mut entries, mut laid) =
            (Vec::<BundleEntry>::new(), Vec::new(), Vec::new());
        for (entry, (id, changes)) in index.blocks().zip(own.iter().map(|id| &made[id])) {
            let ((id, len), offset) = store
                .find(id)
                .ok_or("a block that was put is not in the store")?;
            let bundle = named
                .iter()
                .position(|one| one.id == id)
                .unwrap_or_else(|| {
                    named.push(BundleEntry { id, len });
                    named.len() - 1
                });
            let from = if changes.is_empty() {
                0
            } else {
                laid.len() as u32
            };
            entries.push(BlockEntry {
                bundle: bundle as u32,
                offset,
                changes: [from, changes.len() as u32],
                ..entry
            });
            laid.extend_from_slice(changes);
        }
        let header = IndexHeader {
            geometry: index.geometry,
            spacing: index.spacing,
            step: index.step,
            near: index.near,
            fine_pages: index.fine_pages,
            coarse_pages: index.coarse_pages,
            visuals: index.visuals,
            bundles: named.len() as u32,
            blocks: entries.len() as u32,
            full: index.full,
            reach: index.reach,
            changes: u32::try_from(laid.len())?,
        };
        let occludes: Vec<bool> = (0..index.visuals)
            .map(|visual| index.occludes(visual))
            .collect();
        let mut file = header.bytes().to_vec();
        named
            .iter()
            .for_each(|one| file.extend_from_slice(&one.bytes()));
        entries
            .iter()
            .for_each(|one| file.extend_from_slice(&one.bytes()));
        file.extend(occluder_bits(&occludes));
        file.extend_from_slice(&laid);
        let to = out.join("baked_ao").join(&project.name);
        std::fs::create_dir_all(to.parent().ok_or("a project is in a level's folder")?)?;
        std::fs::write(to.with_extension("aosurf"), &file)?;
        let from = project.folder.join("baked_ao").join(&project.name);
        grids += std::fs::copy(from.with_extension("aogrid"), to.with_extension("aogrid"))?;
        indexes += file.len();
        // Read back as the game does: each bundle once, its blocks in turn, the changes laid and taken away.
        let file = std::fs::read(to.with_extension("aosurf"))?;
        let read = Index::parse(&file).map_err(unread)?;
        for (at, bundle) in read.bundles().enumerate() {
            let mut bytes =
                std::fs::read(out.join("baked_ao/store").join(bundle_name(&bundle.id)))?;
            let as_stored = bytes.clone();
            for (entry, first) in read.blocks().zip(index.blocks()) {
                if entry.bundle as usize != at {
                    continue;
                }
                read.change(&entry, &mut bytes).map_err(unread)?;
                let block = block_at(&bytes, entry.offset).map_err(unread)?;
                let len = block.sizes.len().ok_or("a block that reads has a length")?;
                let went_in = bundles.block(&place_of(project, &ids, &first))?;
                if bytes[entry.offset as usize..][..len] != went_in {
                    return Err(format!(
                        "{}: visual {} is not what went in",
                        project.name, entry.visual
                    )
                    .into());
                }
                read.change(&entry, &mut bytes).map_err(unread)?;
            }
            if bytes != as_stored {
                return Err(format!("{}: a bundle is not as it was", project.name).into());
            }
        }
    }
    println!(
        "{} projects: {} blocks stored, {} bytes; indexes {indexes} bytes, grids {grids}; read back: every block as it went in",
        all.len(),
        store.added.0,
        store.added.1
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_the_bytes_that_differ_and_near_ones_are_one_run() {
        let from: Vec<u8> = (0..200).map(|at| at as u8).collect();
        let mut to = from.clone();
        for at in [3, 9, 70, 199] {
            to[at] ^= 0x81;
        }
        let runs = changes(&from, &to, 200).unwrap();
        let head = |at: u32, len: u32| [at.to_le_bytes(), len.to_le_bytes()].concat();
        let near = [head(3, 7), vec![0x81, 0, 0, 0, 0, 0, 0x81]].concat();
        let single = |at: u32| [head(at, 1), vec![0x81]].concat();
        assert_eq!(runs, [near, single(70), single(199)].concat());
        assert_eq!(changes(&from, &to, runs.len()), None);
        assert_eq!(changes(&from, &from, 200), Some(Vec::new()));
    }

    #[test]
    fn the_block_from_which_the_others_differ_least_is_stored() {
        // The first and the last differ from the second by one byte each and from each other by two; the third is another.
        let second = vec![7u8; 4000];
        let with = |at: usize| {
            let mut block = second.clone();
            block[at] = 1;
            block
        };
        let blocks = [with(100), second.clone(), vec![9; 4000], with(3000)];
        let made = made_of(&blocks);
        assert_eq!(
            made.iter().map(|(of, _)| *of).collect::<Vec<_>>(),
            [1, 1, 2, 1]
        );
        for (block, (of, changes)) in blocks.iter().zip(&made) {
            assert_eq!(changes.is_empty(), &blocks[*of] == block);
            assert!(changes.len() <= RUN_HEADER_LEN + 1);
        }
    }
}
