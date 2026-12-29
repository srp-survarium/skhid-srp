//! The game's files: `resources.db` and its patches as the game mounts them, and which of them were read.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use binary_config_parser::ConfigValue;
use resources_db::Archive;
use resources_db::overlay::Overlay;
use surface_data::Source;

pub struct Files {
    overlay: Overlay<BufReader<File>>,
    /// By their names in lower case, as the game finds them.
    paths: HashMap<String, String>,
    read: BTreeSet<String>,
}

impl Files {
    /// A game folder's `resources.db` and every `resources.db.patch_<n>` beside it, by `n`.
    pub fn of_game(folder: &Path) -> Result<Self> {
        let mut patches = Vec::new();
        for entry in std::fs::read_dir(folder).with_context(|| folder.display().to_string())? {
            let path = entry?.path();
            let number = (path.file_name().and_then(|name| name.to_str()))
                .and_then(|name| name.strip_prefix("resources.db.patch_"))
                .and_then(|number| number.parse::<u32>().ok());
            patches.extend(number.map(|number| (number, path)));
        }
        patches.sort();
        let layers: Vec<PathBuf> = [folder.join("resources.db")]
            .into_iter()
            .chain(patches.into_iter().map(|(_, path)| path))
            .collect();
        let mut archives = Vec::new();
        let mut names = Vec::new();
        for path in &layers {
            let file = File::open(path).with_context(|| path.display().to_string())?;
            let archive = Archive::new(BufReader::new(file));
            archives.push(archive.with_context(|| path.display().to_string())?);
            names.push(path.display().to_string());
        }
        let overlay = Overlay::new(archives, &names)?;
        let paths = (overlay.files_under(""))
            .map(|(path, _, _)| (path.to_ascii_lowercase(), path.to_owned()))
            .collect();
        Ok(Self {
            overlay,
            paths,
            read: BTreeSet::new(),
        })
    }

    pub fn read(&mut self, path: &str) -> Result<Option<Vec<u8>>> {
        let name = path.to_ascii_lowercase();
        let Some(stored) = self.paths.get(&name) else {
            return Ok(None);
        };
        let bytes = self.overlay.read(stored).with_context(|| path.to_owned())?;
        self.read.insert(name);
        Ok(bytes)
    }

    pub fn has(&self, path: &str) -> bool {
        self.paths.contains_key(&path.to_ascii_lowercase())
    }

    /// Marks a file that was read before as one of these sources too.
    pub fn used(&mut self, path: &str) {
        self.read.insert(path.to_ascii_lowercase());
    }

    pub fn config(&mut self, path: &str) -> Result<Option<ConfigValue>> {
        let Some(bytes) = self.read(path)? else {
            return Ok(None);
        };
        let value = ConfigValue::parse(&bytes);
        value.map(Some).with_context(|| path.to_owned())
    }

    /// The names of those in a folder and its folders, in lower case.
    pub fn files(&self, folder: &str) -> Vec<String> {
        let folder = format!("{}/", folder.to_ascii_lowercase());
        let within = |path: &&String| path.starts_with(&folder);
        self.paths.keys().filter(within).cloned().collect()
    }

    /// Every project (`<level>/<weather>_<mode>`), by its level.
    pub fn projects(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut levels: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for path in self.paths.keys() {
            let project = (path.strip_prefix("projects/"))
                .and_then(|path| path.strip_suffix("/client_project"));
            if let Some((level, _)) = project.and_then(|project| project.split_once('/')) {
                let of = levels.entry(level.to_owned()).or_default();
                of.extend(project.map(str::to_owned));
            }
        }
        levels
    }

    /// The files read since the last time this was asked, but for the projects, which say where a model stands and not
    /// what it is.
    pub fn sources(&mut self) -> Vec<Source> {
        std::mem::take(&mut self.read)
            .into_iter()
            .filter(|path| !path.starts_with("projects/"))
            .map(|path| {
                let stored = &self.paths[&path];
                let (_, entry) = self.overlay.entry(stored).expect("a file that was read");
                Source {
                    size: entry.size,
                    checksum: entry.hash,
                    path,
                }
            })
            .collect()
    }
}
