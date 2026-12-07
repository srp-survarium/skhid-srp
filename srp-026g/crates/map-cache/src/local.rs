//! A tier in a folder: this machine's cache, or a folder other machines see (a network share). An object is the file at its
//! path under the folder. A store writes a name of its own and hard-links it to the object's name, which fails when the name
//! is taken: two writers never mix, and nothing is overwritten. A fetch touches the file, so its time is its last use.

use std::path::{Path, PathBuf};

use crate::{Backend, Listed, Put, check_path};

pub struct Dir {
    root: PathBuf,
}

impl Dir {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn path(&self, path: &str) -> Result<PathBuf, String> {
        check_path(path)?;
        Ok(self.root.join(path))
    }
}

fn seconds(time: std::io::Result<std::time::SystemTime>) -> u64 {
    time.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

impl Backend for Dir {
    fn describe(&self) -> String {
        format!("dir:{}", self.root.display())
    }

    fn get(&self, path: &str, dest: &Path) -> Result<bool, String> {
        let file = self.path(path)?;
        match std::fs::copy(&file, dest) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !file.exists() => {
                let _ = std::fs::remove_file(dest);
                Ok(false)
            }
            Err(e) => {
                let _ = std::fs::remove_file(dest);
                Err(format!("{}: {e}", file.display()))
            }
        }
    }

    fn put_new(&self, path: &str, src: &Path) -> Result<Put, String> {
        let file = self.path(path)?;
        if file.exists() {
            return Ok(Put::Taken);
        }
        let dir = file.parent().expect("a path under the root");
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let part = crate::own_name(dir, "part", path);
        let result = std::fs::copy(src, &part)
            .and_then(|_| std::fs::File::open(&part)?.sync_all())
            .map_err(|e| format!("{}: {e}", part.display()))
            .and_then(|()| match std::fs::hard_link(&part, &file) {
                Ok(()) => Ok(Put::Stored),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(Put::Taken),
                Err(e) => Err(format!("{}: {e}", file.display())),
            });
        let _ = std::fs::remove_file(&part);
        result
    }

    fn list(&self, prefix: &str) -> Result<Vec<Listed>, String> {
        // The folder the prefix is in, and the files under it whose paths start with the prefix.
        let start = match prefix.rfind('/') {
            Some(cut) => &prefix[..cut],
            None => "",
        };
        let mut out = Vec::new();
        let mut todo = vec![(self.root.join(start), start.to_owned())];
        while let Some((dir, rel)) = todo.pop() {
            let entries = match std::fs::read_dir(&dir) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(format!("{}: {e}", dir.display())),
            };
            for entry in entries.filter_map(Result::ok) {
                let Ok(name) = entry.file_name().into_string() else { continue };
                if name.starts_with('.') {
                    continue;
                }
                let path = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
                let Ok(meta) = entry.metadata() else { continue };
                if meta.is_dir() {
                    if path.starts_with(prefix) || prefix.starts_with(&format!("{path}/")) {
                        todo.push((entry.path(), path));
                    }
                } else if path.starts_with(prefix) {
                    out.push(Listed { path, size: meta.len(), modified: seconds(meta.modified()) });
                }
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        let file = self.path(path)?;
        match std::fs::remove_file(&file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", file.display())),
        }
    }

    fn touch(&self, paths: &[String]) {
        for file in paths.iter().filter_map(|p| self.path(p).ok()) {
            let _ = std::fs::File::options().write(true).open(&file).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        }
    }
}
