// SPDX-License-Identifier: GPL-3.0-or-later
//! A game folder's archives, as the game lays them over one another, and loose files over them.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path as OsPath, PathBuf};

use anyhow::Context;
use game_files::{Files, Path, ReadError, Stamp};
use resources_db::overlay::Overlay;
use resources_db::{Archive, crc32, server};

pub struct GameFiles {
    archives: Overlay<BufReader<File>>,
    loose: BTreeMap<String, (Stamp, PathBuf)>,
}

impl GameFiles {
    /// `over`: a folder whose files take the place of the archives'.
    pub fn open(game: &OsPath, over: Option<&OsPath>) -> anyhow::Result<Self> {
        let (base, patches) = server::archives_in(game)?;
        let (mut archives, mut names) = (Vec::new(), Vec::new());
        for path in std::iter::once(base).chain(patches) {
            let file = File::open(&path).with_context(|| path.display().to_string())?;
            archives.push(Archive::new(BufReader::new(file))?);
            names.push(path.display().to_string());
        }
        let mut loose = BTreeMap::new();
        if let Some(over) = over {
            gather(over, over, &mut loose)?;
        }
        Ok(Self {
            archives: Overlay::new(archives, &names)?,
            loose,
        })
    }

    /// The path of every map's project.
    pub fn projects(&self) -> Vec<String> {
        self.paths("projects/", "/client_project")
    }

    /// The paths of all files that begin and end so, sorted.
    pub fn paths(&self, begin: &str, end: &str) -> Vec<String> {
        let archived = self.archives.files_under(begin);
        let archived = archived.map(|(path, ..)| path.to_owned());
        let mut paths: Vec<_> = (archived.chain(self.loose.keys().cloned()))
            .filter(|path| path.starts_with(begin) && path.ends_with(end))
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }
}

fn gather(
    top: &OsPath,
    folder: &OsPath,
    into: &mut BTreeMap<String, (Stamp, PathBuf)>,
) -> anyhow::Result<()> {
    for entry in fs::read_dir(folder).with_context(|| folder.display().to_string())? {
        let path = entry?.path();
        if path.is_dir() {
            gather(top, &path, into)?;
            continue;
        }
        let bytes = fs::read(&path)?;
        let stamp = Stamp {
            size: u32::try_from(bytes.len())?,
            checksum: crc32(&bytes),
        };
        let inside = path
            .strip_prefix(top)?
            .to_str()
            .context("a path that is no text")?;
        into.insert(inside.to_lowercase(), (stamp, path));
    }
    Ok(())
}

impl Files for GameFiles {
    fn stamp(&self, path: &Path) -> Option<Stamp> {
        if let Some((stamp, _)) = self.loose.get(path.as_str()) {
            return Some(*stamp);
        }
        self.archives.entry(path.as_str()).map(|(_, entry)| Stamp {
            size: entry.size,
            checksum: entry.hash,
        })
    }

    fn read<'buffer>(
        &mut self,
        path: &Path,
        into: &'buffer mut Vec<u8>,
    ) -> Result<&'buffer [u8], ReadError> {
        let read = match self.loose.get(path.as_str()) {
            Some((_, file)) => fs::read(file).map(Some).map_err(Into::into),
            None => self.archives.read(path.as_str()).map_err(Into::into),
        };
        match read {
            Ok(Some(bytes)) => {
                *into = bytes;
                Ok(into)
            }
            Ok(None) => Err(ReadError::NoSuchFile(path.clone())),
            Err(why) => Err(ReadError::Failed {
                path: path.clone(),
                why,
            }),
        }
    }
}
