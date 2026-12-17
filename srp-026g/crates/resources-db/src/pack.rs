// SPDX-License-Identifier: GPL-3.0-or-later
//! A patch from a folder: `srp-game-data pack`. Every file under the folder
//! goes into an archive ([`crate::write`]) at its path relative to the
//! folder, `/` between names, so `<folder>/gameplay/items/x.options` is
//! `gameplay/items/x.options` of the archive, the path the game looks it up
//! by. The archive is then read back and every file compared with the
//! folder's.
//!
//! Refused, rather than guessed at: a symbolic link or anything else that is
//! not a plain file or folder, a name that is not UTF-8 or has a `\`, a
//! hidden file or folder (a name that starts with `.`: an editor's or a
//! tool's, `.git`, `.DS_Store`, never the game's), a path longer than the
//! game takes ([`crate::MAX_PATH`]), an empty folder (the writer makes
//! none), and a folder with no file at all.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use crate::{Archive, Error, MAX_PATH, write::write};

/// Files by their archive path, with their bytes.
pub type Files = BTreeMap<String, Vec<u8>>;

fn content(what: impl Into<String>) -> Error {
    Error::Content(what.into())
}

/// Every file under `dir`, by its archive path, with its bytes.
pub fn files_of(dir: &Path) -> Result<Files, Error> {
    paths_of(dir)?
        .into_iter()
        .map(|(archive_path, path)| Ok((archive_path, read(&path)?)))
        .collect()
}

/// A file of the folder, whole.
pub fn read(path: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|cause| content(format!("{}: {cause}", path.display())))
}

/// Where every file under `dir` is, by its archive path: for a folder read
/// one file at a time (a content build's is larger than memory).
pub fn paths_of(dir: &Path) -> Result<BTreeMap<String, PathBuf>, Error> {
    let mut files = BTreeMap::new();
    if !std::fs::metadata(dir)
        .map_err(|cause| content(format!("{}: {cause}", dir.display())))?
        .is_dir()
    {
        return Err(content(format!("{}: not a folder", dir.display())));
    }
    add(dir, "", &mut files)?;
    if files.is_empty() {
        return Err(content(format!("{}: no file in it", dir.display())));
    }
    Ok(files)
}

fn add(dir: &Path, prefix: &str, files: &mut BTreeMap<String, PathBuf>) -> Result<(), Error> {
    let at = |path: &Path, cause: std::io::Error| content(format!("{}: {cause}", path.display()));
    let mut empty = true;
    for entry in std::fs::read_dir(dir).map_err(|cause| at(dir, cause))? {
        let entry = entry.map_err(|cause| at(dir, cause))?;
        let path = entry.path();
        empty = false;
        let name = entry
            .file_name()
            .into_string()
            .ok()
            .filter(|name| !name.contains('\\'))
            .ok_or_else(|| {
                content(format!(
                    "{}: a name of UTF-8 without `\\` is needed",
                    path.display()
                ))
            })?;
        if name.starts_with('.') {
            return Err(content(format!(
                "{}: a hidden file or folder (a name that starts with `.`); move it out",
                path.display()
            )));
        }
        let archive_path = format!("{prefix}{name}");
        if archive_path.len() > MAX_PATH {
            return Err(content(format!(
                "{}: its path in the archive, {archive_path}, is {} bytes, longer than the \
                 game takes ({MAX_PATH})",
                path.display(),
                archive_path.len()
            )));
        }
        let kind = entry.file_type().map_err(|cause| at(&path, cause))?;
        if kind.is_dir() {
            add(&path, &format!("{archive_path}/"), files)?;
        } else if kind.is_file() {
            files.insert(archive_path, path);
        } else {
            return Err(content(format!(
                "{}: not a plain file or folder (a link?)",
                path.display()
            )));
        }
    }
    if empty && !prefix.is_empty() {
        return Err(content(format!(
            "{}: an empty folder (an archive written here has none; remove it)",
            dir.display()
        )));
    }
    Ok(())
}

/// The archive of the folder `dir`, read back and checked against it: its
/// bytes and the files' paths.
pub fn pack(dir: &Path) -> Result<(Vec<u8>, Files), Error> {
    let files = files_of(dir)?;
    let bytes = write(&files)?;
    check(&bytes, &files)?;
    Ok((bytes, files))
}

/// Whether `bytes`, read as an archive, has exactly `files`.
pub fn check(bytes: &[u8], files: &Files) -> Result<(), Error> {
    let archive = Archive::new(Cursor::new(bytes))?;
    if archive.len() != files.len() || archive.empty_folders().next().is_some() {
        return Err(content(format!(
            "the archive read back has {} files, not {}",
            archive.len(),
            files.len()
        )));
    }
    for (path, expected) in files {
        let Some(entry) = archive.entry(path) else {
            return Err(content(format!("{path}: not in the archive read back")));
        };
        let found = usize::try_from(entry.offset)
            .ok()
            .and_then(|start| bytes.get(start..))
            .and_then(|rest| rest.get(..entry.size as usize))
            .ok_or_else(|| {
                crate::format(format!("{path}: its bytes end past the end of the file"))
            })?;
        if found != expected {
            return Err(content(format!("{path}: other bytes read back")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
