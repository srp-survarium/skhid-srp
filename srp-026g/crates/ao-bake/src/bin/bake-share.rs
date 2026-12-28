//! `bake-share <out> [--keep <folder>] <in>...`: finished bakes with what they have in common stored once and their bundles packed, without
//! baking.
//!
//! Each `<in>` is a folder `ao-bake --out` or this tool wrote, of this index format or the two before it (7, whose bundles were
//! not packed, and 6, which had no changes either). So one scene baked again goes in with a pack that has the map's others.
//! `<out>` gets the same projects: of the blocks a model has at one place in all of them the one is stored from which the
//! others differ least, and those are that one with the bytes that differ in their projects' indexes (`ao_grid::surface`,
//! the changes). A bundle of the `--keep` folder, what players have of the map, goes out byte for byte while every block in it is
//! still wanted, and the other blocks into bundles of their own: a player then downloads what changed, not every bundle filled
//! after it. All that was written is read back as the game reads it and held to the bytes that went in, block by block.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use ao_bake::blocks::{Block, Store, blocks_of};
use ao_bake::packing;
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

/// Format 7: this one's words, of bundles that were not packed.
const UNPACKED: u32 = 7;
/// Format 6: the header without the changes' length, a block's entry without its two words of them.
const BEFORE: (u32, usize, usize) = (6, 88, 56);

/// An index of a format before in the words of this one.
fn of_before(bytes: &[u8]) -> Option<Vec<u8>> {
    let (version, header, entry) = BEFORE;
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if word(8)? == UNPACKED {
        let mut out = bytes.to_vec();
        out[8..12].copy_from_slice(&VERSION.to_le_bytes());
        return Some(out);
    }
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

/// The bundles of the folders that go in, unpacked as they are asked for and kept: a map's at most.
#[derive(Default)]
struct Bundles(HashMap<(PathBuf, Id), Vec<u8>>);

/// Where a block lies in a folder that goes in, and what is laid over it there.
#[derive(Clone)]
struct Place<'a> {
    bundle: (PathBuf, Id),
    index: Index<'a>,
    entry: BlockEntry,
}

impl Bundles {
    /// A block's bytes, its header with them, its changes laid.
    fn block(&mut self, place: &Place<'_>) -> Result<Vec<u8>, Error> {
        if !self.0.contains_key(&place.bundle) {
            let (folder, id) = &place.bundle;
            let bundle = packing::read(folder, id)?;
            self.0.insert(place.bundle.clone(), bundle);
        }
        let from = (self.0[&place.bundle].get(place.entry.offset as usize..)).unwrap_or(&[]);
        let header = from
            .get(..BLOCK_HEADER_LEN)
            .ok_or("a block past its bundle's end")?;
        let len = u32::from_le_bytes(header[16..20].try_into()?) as usize;
        let block = from.get(..len.max(BLOCK_HEADER_LEN));
        let mut block = block.ok_or("a block past its bundle's end")?.to_vec();
        let alone = BlockEntry {
            offset: 0,
            ..place.entry
        };
        place.index.change(&alone, &mut block).map_err(unread)?;
        Ok(block)
    }
}

fn id_of(block: &[u8]) -> Id {
    block[..16].try_into().expect("a block has a header")
}

/// What each of some blocks of one length is made of: the number of the one that is stored for it, and the changes that
/// make it of that one; itself and none, for those that are stored.
///
/// Stored are the `kept`, and of those that differ from each of them by over half of their bytes the one from which the
/// others differ least, all together; then the same of those left.
fn made_of(blocks: &[Vec<u8>], kept: &[bool]) -> Vec<(usize, Vec<u8>)> {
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
    let mut stored: Vec<usize> = (0..count).filter(|&one| kept[one]).collect();
    let mut left: Vec<usize> = (0..count)
        .filter(|&one| stored.iter().all(|&of| apart[of][one].is_none()))
        .collect();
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
            // A stored one is itself, though another be as near.
            let of = *(near.min_by_key(|&&of| (apart[of][one], of != one)))
                .expect("each is near a stored one");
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

/// A bundle's file and the ids of its blocks.
struct Whole {
    file: Vec<u8>,
    blocks: Vec<Id>,
}

fn bundles_of(folder: &Path) -> Result<Vec<Whole>, Error> {
    let store = std::fs::read_dir(folder.join("baked_ao/store"))?;
    let mut paths = store
        .map(|file| file.map(|file| file.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    let read = |path: PathBuf| -> Result<_, Error> {
        let file = std::fs::read(&path)?;
        let blocks = packing::unpack(&file).and_then(|bundle| blocks_of(&bundle));
        let blocks = blocks.map_err(|error| format!("{}: {error}", path.display()))?;
        let blocks = blocks.into_iter().map(|(id, ..)| id).collect();
        Ok(Whole { file, blocks })
    };
    paths.into_iter().map(read).collect()
}

fn main() -> Result<(), Error> {
    let mut arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let keep = match arguments.get(1) {
        Some(option) if option.as_os_str() == "--keep" && arguments.len() > 2 => Some(
            arguments
                .drain(1..3)
                .nth(1)
                .expect("the option has a folder"),
        ),
        _ => None,
    };
    match arguments.as_slice() {
        [out, folders @ ..] if !folders.is_empty() => share(out, keep.as_deref(), folders),
        _ => Err("bake-share <out> [--keep <folder>] <in>...".into()),
    }
}

fn share(out: &Path, keep: Option<&Path>, folders: &[PathBuf]) -> Result<(), Error> {
    if out.join("baked_ao").exists() {
        return Err(format!("{}: there is a bake already", out.display()).into());
    }
    let mut all = Vec::new();
    for folder in folders {
        all.extend(projects(folder)?);
    }
    // Whichever folder a project comes in: the same projects make the same bundles.
    all.sort_by(|a, b| a.name.cmp(&b.name));
    let mut store = Store::open(&out.join("baked_ao/store"))?;
    let mut bundles = Bundles::default();
    fn place_of<'a>(project: &'a Project, index: Index<'a>, entry: &BlockEntry) -> Place<'a> {
        let bundle =
            (index.bundles().nth(entry.bundle as usize)).expect("an index names its bundles");
        Place {
            bundle: (project.folder.clone(), bundle.id),
            index,
            entry: *entry,
        }
    }
    // The different blocks by what may be alike: one model at one place, of one length.
    type Alike = ([u32; 3], [u8; 8], usize);
    let mut alike: BTreeMap<Alike, Vec<(Id, Place<'_>)>> = BTreeMap::new();
    let mut known: HashMap<Id, Place<'_>> = HashMap::new();
    let mut blocks_in: Vec<Vec<Id>> = Vec::new();
    for project in &all {
        let index =
            Index::parse(&project.index).map_err(|error| format!("{}: {error}", project.name))?;
        let mut own = Vec::new();
        for entry in index.blocks() {
            let place = place_of(project, index, &entry);
            let block = bundles.block(&place)?;
            let (id, len) = (id_of(&block), block.len());
            own.push(id);
            if known.insert(id, place.clone()).is_none() {
                let key = (entry.position.map(f32::to_bits), entry.model, len);
                alike.entry(key).or_default().push((id, place));
            }
        }
        blocks_in.push(own);
    }
    // The bundles that stay: one with a block nobody has any more would carry it on for ever.
    let mut kept: HashSet<Id> = HashSet::new();
    let mut stay = (0, 0);
    for Whole { file, blocks } in keep.map(bundles_of).transpose()?.unwrap_or_default() {
        if blocks.iter().all(|id| known.contains_key(id)) {
            store.keep(&file)?;
            kept.extend(blocks);
            stay = (stay.0 + 1, stay.1 + file.len());
        }
    }
    // For each block the stored one's id and the changes.
    let mut made: HashMap<Id, (Id, Vec<u8>)> = HashMap::new();
    for group in alike.into_values() {
        let blocks = (group.iter())
            .map(|(_, place)| bundles.block(place))
            .collect::<Result<Vec<_>, _>>()?;
        let stored: Vec<bool> = group.iter().map(|(id, _)| kept.contains(id)).collect();
        for ((id, _), (of, changes)) in group.iter().zip(made_of(&blocks, &stored)) {
            made.insert(*id, (group[of].0, changes));
        }
    }
    // Stored in the order the projects ask for them, so that a project's lie together.
    for (project, own) in all.iter().zip(&blocks_in) {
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
    for (project, own) in all.iter().zip(&blocks_in) {
        let index = Index::parse(&project.index).map_err(unread)?;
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
            let mut bytes = packing::read(out, &bundle.id)?;
            let as_stored = bytes.clone();
            for (entry, first) in read.blocks().zip(index.blocks()) {
                if entry.bundle as usize != at {
                    continue;
                }
                read.change(&entry, &mut bytes).map_err(unread)?;
                let block = block_at(&bytes, entry.offset).map_err(unread)?;
                let len = block.sizes.len().ok_or("a block that reads has a length")?;
                let went_in = bundles.block(&place_of(project, index, &first))?;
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
        "{} bundles stay as they are, {} bytes; {} projects: {} blocks stored, {} bytes; indexes {indexes} bytes, grids {grids}; read back: every block as it went in",
        stay.0,
        stay.1,
        all.len(),
        store.added.0,
        store.added.1
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ao_grid::surface::{self, BlockSizes, Surface};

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
        let made = made_of(&blocks, &[false; 4]);
        assert_eq!(
            made.iter().map(|(of, _)| *of).collect::<Vec<_>>(),
            [1, 1, 2, 1]
        );
        for (block, (of, changes)) in blocks.iter().zip(&made) {
            assert_eq!(changes.is_empty(), &blocks[*of] == block);
            assert!(changes.len() <= RUN_HEADER_LEN + 1);
        }
    }

    #[test]
    fn a_block_players_have_is_stored_before_one_nearer_to_the_others() {
        let second = vec![7u8; 4000];
        let with = |at: usize| {
            let mut block = second.clone();
            block[at] = 1;
            block
        };
        let blocks = [with(100), second.clone(), with(3000)];
        let of = |kept: [bool; 3]| made_of(&blocks, &kept).into_iter().map(|(of, _)| of);
        assert!(of([false; 3]).eq([1, 1, 1]));
        assert!(of([false, false, true]).eq([2, 2, 2]));
        assert!(of([true, false, true]).eq([0, 0, 2]), "both are stored");
    }

    /// A map version of blocks of 1 MiB, one a render visual: `(visual, what its texels are, a texel that is another)`.
    fn version(folder: &Path, name: &str, blocks: &[(u32, u8, Option<usize>)]) {
        let sizes = BlockSizes {
            surfaces: 1,
            triangles: 1,
            charts: 0,
            tiles: 0,
            fine: [2048, 1024],
            coarse: [4, 4],
        };
        let mut store = Store::open(&folder.join("baked_ao/store")).unwrap();
        let mut made = Vec::new();
        for &(visual, texels, other) in blocks {
            let mut body = Surface {
                lod: 0,
                place: 0,
                triangles: 1,
            }
            .bytes()
            .to_vec();
            body.extend(surface::BAKED.to_le_bytes());
            body.resize(sizes.len().unwrap() - BLOCK_HEADER_LEN, texels);
            if let Some(at) = other {
                body[at] ^= 1;
            }
            let id: Id = std::array::from_fn(|at| match at {
                0 => visual as u8,
                1 => texels,
                2..6 => other.unwrap_or(0).to_le_bytes()[at - 2],
                _ => 0,
            });
            let bytes = [&sizes.header(id).unwrap()[..], &body].concat();
            let block = Block {
                visual,
                id,
                bytes,
                fine: [0; 2],
                coarse: [0; 2],
                counts: sizes.counts(),
            };
            store.put(&block).unwrap();
            made.push(block);
        }
        store.finish().unwrap();
        let mut named: Vec<BundleEntry> = Vec::new();
        let corner = ao_grid::surface::Place {
            page: 0,
            at: [0, 0],
        };
        let mut entries = Vec::new();
        for block in &made {
            let ((id, len), offset) = store.find(&block.id).unwrap();
            if named.iter().all(|one| one.id != id) {
                named.push(BundleEntry { id, len });
            }
            let bundle = named.iter().position(|one| one.id == id).unwrap() as u32;
            entries.push(BlockEntry {
                visual: block.visual,
                position: [block.visual as f32, 0.0, 0.0],
                bundle,
                offset,
                fine: corner,
                coarse: corner,
                counts: block.counts,
                model: [0; 8],
                changes: [0, 0],
            });
        }
        let header = IndexHeader {
            geometry: [0; 16],
            spacing: 0.05,
            step: 8.0,
            near: [[-1.0; 3], [1.0; 3]],
            fine_pages: 1,
            coarse_pages: 1,
            visuals: 16,
            bundles: named.len() as u32,
            blocks: entries.len() as u32,
            full: 0.25,
            reach: 1.0,
            changes: 0,
        };
        let mut file = header.bytes().to_vec();
        named.iter().for_each(|one| file.extend(one.bytes()));
        entries.iter().for_each(|one| file.extend(one.bytes()));
        file.extend(occluder_bits(&[true; 16]));
        let to = folder.join("baked_ao").join(name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(to.with_extension("aosurf"), file).unwrap();
        std::fs::write(to.with_extension("aogrid"), name).unwrap();
    }

    fn files(folder: &Path) -> HashSet<PathBuf> {
        let store = std::fs::read_dir(folder.join("baked_ao/store")).unwrap();
        store.map(|file| file.unwrap().file_name().into()).collect()
    }

    #[test]
    fn a_later_bake_brings_new_bundles_only_for_what_changed() {
        let top = std::env::temp_dir().join(format!("bake-share-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let folder = |name: &str| top.join(name);
        // Seven blocks: a bundle of three (a fourth would pass 4 MiB with the headers), another of three, and one of one.
        let day: Vec<_> = (0..7)
            .map(|visual| (visual, visual as u8 + 1, None))
            .collect();
        version(&folder("day"), "fort/day_4", &day);
        share(&folder("one"), None, &[folder("day")]).unwrap();
        let players = files(&folder("one"));
        assert_eq!(players.len(), 3);
        // Another version: one block a texel apart, one model more.
        let mut evening = day.clone();
        evening[1].2 = Some(500);
        evening.push((7, 90, None));
        version(&folder("evening"), "fort/evening_4", &evening);
        share(
            &folder("two"),
            Some(&folder("one")),
            &[folder("evening"), folder("one")],
        )
        .unwrap();
        let two = files(&folder("two"));
        assert!(players.is_subset(&two));
        assert_eq!(two.len(), 4, "one bundle more, of the new model");
        // A model of the first bundle is another in every version: that bundle goes, the two others stay.
        let mut other_day = day.clone();
        (other_day[0].1, evening[0].1) = (200, 200);
        version(&folder("again"), "fort/day_4", &other_day);
        version(&folder("again-evening"), "fort/evening_4", &evening);
        share(
            &folder("three"),
            Some(&folder("two")),
            &[folder("again"), folder("again-evening")],
        )
        .unwrap();
        let three = files(&folder("three"));
        assert_eq!(three.intersection(&two).count(), 3);
        assert_eq!(three.len(), 4);
        std::fs::remove_dir_all(&top).unwrap();
    }
}
