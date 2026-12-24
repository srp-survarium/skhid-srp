//! The files of the missions on the disk.

use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

use mission_content::files::{Texts, has_place};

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
            // What an editor or the system leaves here is told by its path, and it may be no text at all.
            let text = if has_place(&path) {
                read(&inner)?
            } else {
                String::new()
            };
            texts.insert(path, text);
        }
    }
    Ok(())
}

pub fn read(file: &Path) -> Result<String, Unusable> {
    fs::read_to_string(file).map_err(Unusable::new(file))
}
