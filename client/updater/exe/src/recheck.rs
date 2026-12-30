//! The weekly read of `resources.db` and its patches
//! (`updater_logic::checked::due`), while the launcher stays open after the
//! update (`gate::watch`): PLAY is on, and ends it. A start takes an
//! unchanged file by its record, however old; bytes changed with the size
//! and the time kept are found here. A file not read to its end stays due.

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};

use updater_logic::checked::Identity;

use crate::install::Layout;
use crate::log::log;
use crate::win::{self, Code};
use crate::{base, patches};

enum Archive {
    Db,
    Patch(u8),
}

/// A file to read again, and the SHA-256 its record has.
struct Due {
    archive: Archive,
    path: String,
    sha256: [u8; 32],
}

type Read = Result<(u64, [u8; 32], Option<Identity>), Code>;

/// The files are read on a thread of its own, one after another; the log
/// and the records are the main thread's ([`Recheck::sound`]).
pub struct Recheck {
    reads: Receiver<(Due, Read)>,
    stop: Arc<AtomicBool>,
}

impl Recheck {
    pub fn start(layout: &Layout) -> Self {
        let now = win::now();
        // The patches first: each one read counts, should PLAY come soon.
        let mut due: Vec<Due> = patches::due(layout, now)
            .into_iter()
            .map(|(path, file)| Due { archive: Archive::Patch(file.number), path, sha256: file.sha256 })
            .collect();
        due.extend(
            base::due(layout, now).map(|(path, file)| Due { archive: Archive::Db, path, sha256: file.sha256 }),
        );
        let (sender, reads) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        if !due.is_empty() {
            log!("recheck: {} file(s) last read over a week ago are read again, PLAY on meanwhile", due.len());
            let stop = stop.clone();
            std::thread::spawn(move || {
                for file in due {
                    let read = win::hash_file_identity(&file.path, &mut |_| !stop.load(Ordering::Relaxed));
                    if stop.load(Ordering::Relaxed) || sender.send((file, read)).is_err() {
                        return;
                    }
                }
            });
        }
        Self { reads, stop }
    }

    /// Keeps the records of the files read since the last look. `false`: one
    /// is not what its record says; the update is to run again, which reads
    /// and repairs it.
    pub fn sound(&self, layout: &Layout) -> bool {
        self.reads.try_iter().all(|(file, read)| {
            let identity = match read {
                Ok((_, sha256, identity)) => identity.filter(|_| sha256 == file.sha256),
                Err(code) => {
                    log!("recheck: {} cannot be read ({})", file.path, win::error_text(code));
                    return true;
                }
            };
            match file.archive {
                Archive::Db => base::reread(layout, file.sha256, identity),
                Archive::Patch(number) => patches::reread(layout, number, file.sha256, identity),
            }
            let sound = identity.is_some();
            log!("recheck: {} is {}", file.path, if sound { "as recorded" } else { "not as recorded" });
            sound
        })
    }
}

impl Drop for Recheck {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
