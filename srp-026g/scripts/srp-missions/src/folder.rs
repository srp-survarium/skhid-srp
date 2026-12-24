//! What the tool reads from the disk.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

use mission_content::GameNames;
use mission_content::files::Texts;

/// A file or folder that cannot be read or written.
#[derive(Debug)]
pub struct Unusable {
    path: PathBuf,
    why: io::Error,
}

impl Unusable {
    pub fn new(path: &Path) -> impl FnOnce(io::Error) -> Unusable {
        let path = path.to_owned();
        |why| Unusable { path, why }
    }
}

impl fmt::Display for Unusable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.why)
    }
}

/// The text of every file in these `folders` of `root`.
pub fn texts(root: &Path, folders: [&str; 3]) -> Result<Texts, Unusable> {
    let mut texts = Texts::new();
    for folder in folders {
        read_folder(&root.join(folder), folder, &mut texts)?;
    }
    Ok(texts)
}

/// Adds the files in a `folder`, whose path from the missions' folder is `path`.
fn read_folder(folder: &Path, path: &str, texts: &mut Texts) -> Result<(), Unusable> {
    for entry in fs::read_dir(folder).map_err(Unusable::new(folder))? {
        let entry = entry.map_err(Unusable::new(folder))?;
        let inner = entry.path();
        let path = format!("{path}/{}", entry.file_name().to_string_lossy());
        if inner.is_dir() {
            read_folder(&inner, &path, texts)?;
        } else {
            texts.insert(path, read(&inner)?);
        }
    }
    Ok(())
}

fn read(file: &Path) -> Result<String, Unusable> {
    fs::read_to_string(file).map_err(Unusable::new(file))
}

/// The names of the game's own data, each a line of its kind, a tab and the name.
pub struct Listed(BTreeSet<String>);

impl Listed {
    pub fn read(file: &Path) -> Result<Listed, Unusable> {
        Ok(Listed(read(file)?.lines().map(str::to_owned).collect()))
    }
}

impl GameNames for Listed {
    fn has(&self, kind: &str, name: &str) -> bool {
        self.0.contains(&format!("{kind}\t{name}"))
    }
}
