//! Folders for the files a test writes.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of its own under the temp folder, removed with all in it when this goes.
pub(in crate::v026g) struct ScratchDir(PathBuf);

impl ScratchDir {
    /// A new folder, its name beginning with `name`. No two calls share one: tests run in parallel threads.
    pub(in crate::v026g) fn new(name: &str) -> Self {
        static CALLS: AtomicU32 = AtomicU32::new(0);
        let call = CALLS.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{name}-{}-{call}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        Self(dir)
    }

    pub(in crate::v026g) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        // Not a panic: a drop may run while a failed test unwinds.
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            eprintln!("left behind {}: {e}", self.0.display());
        }
    }
}

#[test]
fn a_scratch_folder_goes_with_its_owner() {
    let scratch = ScratchDir::new("srp-scratch");
    let dir = scratch.path().to_path_buf();
    std::fs::create_dir_all(dir.join("deeper")).unwrap();
    std::fs::write(dir.join("deeper").join("file"), b"x").unwrap();
    drop(scratch);
    assert!(!dir.exists());
}

#[test]
fn the_floor_that_the_tests_share_keeps_its_map_and_no_folder() {
    use crate::v026g::bots::maps::MapState;

    let floor = super::mission::open_floor();
    let dir = floor.dir().expect("it was loaded from a folder");
    assert!(!dir.exists(), "{} is left", dir.display());
    let project = survarium::v026g::maps::map_mode(super::mission::missions_map()).expect("a map").project;
    assert!(matches!(floor.get(project), MapState::Ready(_)));
}
