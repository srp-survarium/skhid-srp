// SPDX-License-Identifier: GPL-3.0-or-later
//! Archives laid over one another in order, as the game mounts
//! `resources.db` and then each `resources.db.patch_<n>` at the same virtual
//! path (`docs/notes/client_patch.md`, "resources.db's patches"): a later
//! archive's file replaces an earlier one's of the same path, its new files
//! are added, folders merge, and nothing is taken away.
//!
//! Only the archives' tables are read to lay them over one another; a file's
//! bytes are read from the one archive whose file is seen, when asked for.
//!
//! A path that is a file in one archive and a folder in another, an empty
//! one too, is refused: what the game would show there is not known.

use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Seek};
use std::ops::Bound;

use crate::{Archive, ArchiveData, Entry, Error};

/// Archives over one another: for each path the file of the last archive
/// that has one.
pub struct Overlay<R> {
    archives: Vec<ArchiveData<R>>,
    /// Each file seen, by path: the archive it is from (its index) and its
    /// entry there.
    files: BTreeMap<String, (usize, Entry)>,
    /// The folders that hold nothing, of every archive, and the folders
    /// above them, are folders: the empty ones seen.
    empty_folders: Vec<String>,
}

impl<R> std::fmt::Debug for Overlay<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay")
            .field("archives", &self.archives.len())
            .field("files", &self.files.len())
            .finish()
    }
}

fn content(what: String) -> Error {
    Error::Content(what)
}

/// The first path of `paths` under `path` (`path/...`).
fn under<'a, V>(paths: &'a BTreeMap<String, V>, path: &str) -> Option<(&'a String, &'a V)> {
    let folder = format!("{path}/");
    paths
        .range::<str, _>((Bound::Included(folder.as_str()), Bound::Unbounded))
        .next()
        .filter(|(seen, _)| seen.starts_with(&folder))
}

/// `path` in `paths`, or the first path under it.
fn at_or_under<'a, V>(paths: &'a BTreeMap<String, V>, path: &str) -> Option<(&'a String, &'a V)> {
    paths.get_key_value(path).or_else(|| under(paths, path))
}

/// Folders only accumulate. When a path first needs a folder, check that
/// it isn't a file and remember all its parents. A known folder already
/// has its entire chain checked. Only one file can be on that chain.
fn parents<'a, V>(
    folders: &mut HashSet<String>,
    files: &'a BTreeMap<String, V>,
    mut path: &str,
) -> Option<(&'a String, &'a V)> {
    while let Some((folder, _)) = path.rsplit_once('/') {
        if folders.contains(folder) {
            break;
        }
        if let Some(found) = files.get_key_value(folder) {
            return Some(found);
        }
        folders.insert(folder.to_owned());
        path = folder;
    }
    None
}

impl<R> Overlay<R> {
    /// `archives`, the first at the bottom; `names` names them in errors.
    pub fn new(archives: Vec<Archive<R>>, names: &[String]) -> Result<Self, Error> {
        let name = |index: usize| names.get(index).map_or("?", String::as_str);
        let mut files: BTreeMap<String, (usize, Entry)> = BTreeMap::new();
        // Every empty folder of an archive below, and that archive.
        let mut empty: BTreeMap<String, usize> = BTreeMap::new();
        let clash =
            |index: usize, what: &str, path: &str, below: usize, seen: &str, there: &str| {
                content(format!(
                    "{} has the {what} {path}, {} has the {there} {seen} there: a file and a \
                 folder at one path",
                    name(index),
                    name(below),
                ))
            };
        let mut data = Vec::with_capacity(archives.len());
        let mut folders = HashSet::new();
        for (index, archive) in archives.into_iter().enumerate() {
            data.push(archive.data);
            if index == 0 {
                // In sorted order every file ancestor precedes its child.
                // All direct children of a folder have the same ancestors.
                let mut previous_folder = None;
                for path in archive.files.keys() {
                    let folder = path.rsplit_once('/').map(|(folder, _)| folder);
                    if folder != previous_folder {
                        if let Some((seen, _)) = parents(&mut folders, &archive.files, path) {
                            return Err(clash(index, "file", path, index, seen, "file"));
                        }
                        previous_folder = folder;
                    }
                }
                files = archive
                    .files
                    .into_iter()
                    .map(|(path, entry)| (path, (index, entry)))
                    .collect();
            } else {
                for (path, entry) in archive.files {
                    if let Some((seen, &(below, _))) = parents(&mut folders, &files, &path) {
                        return Err(clash(index, "file", &path, below, seen, "file"));
                    }
                    // Only a collision needs a tree search for the first witness.
                    if folders.contains(&path) {
                        if let Some((seen, &(below, _))) = under(&files, &path) {
                            return Err(clash(index, "file", &path, below, seen, "file"));
                        }
                        if let Some((seen, &below)) = at_or_under(&empty, &path) {
                            return Err(clash(index, "file", &path, below, seen, "empty folder"));
                        }
                    }
                    files.insert(path, (index, entry));
                }
            }
            for path in archive.empty_folders {
                if let Some((seen, &(below, _))) = files
                    .get_key_value(path.as_str())
                    .or_else(|| parents(&mut folders, &files, &path))
                {
                    return Err(clash(index, "empty folder", &path, below, seen, "file"));
                }
                folders.insert(path.clone());
                empty.insert(path, index);
            }
        }
        // An empty folder of one archive may hold files, or another empty
        // folder, of another.
        let empty_folders = empty
            .keys()
            .filter(|path| under(&files, path).is_none() && under(&empty, path).is_none())
            .cloned()
            .collect();
        Ok(Self {
            archives: data,
            files,
            empty_folders,
        })
    }

    /// How many files are seen.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The file seen at `path`: the index of its archive and its entry there.
    pub fn entry(&self, path: &str) -> Option<(usize, &Entry)> {
        self.files.get(path).map(|(index, entry)| (*index, entry))
    }

    /// Every file seen whose path starts with `prefix`, in path order, with
    /// the index of its archive.
    pub fn files_under<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = (&'a str, usize, &'a Entry)> + 'a {
        self.files
            .range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
            .take_while(move |(path, _)| path.starts_with(prefix))
            .map(|(path, (index, entry))| (path.as_str(), *index, entry))
    }

    /// The folders seen that hold nothing, in path order: an empty folder of
    /// an archive that no archive puts a file or a folder in.
    pub fn empty_folders(&self) -> impl Iterator<Item = &str> {
        self.empty_folders.iter().map(String::as_str)
    }
}

impl<R: Read + Seek> Overlay<R> {
    /// The bytes of the file seen at `path`; `None` if no archive has one.
    pub fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(&(index, entry)) = self.files.get(path) else {
            return Ok(None);
        };
        self.archives[index].read(path, entry).map(Some)
    }
}

#[cfg(test)]
pub(crate) mod tests;
