//! The missions a match server makes its matches of. A server that tries missions out (`SRP_MISSIONS_TRIAL`) reads its
//! folder again for each new match, so that a mended mission is seen without a restart. Every other server keeps what it
//! read at its start.

use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use mission::{Mission, Proof};
use survarium::v026g::maps::MapId;

use super::{Folder, Missions};

type Also = Box<dyn FnMut(MapId, &Mission) -> Result<(), String> + Send>;

#[derive(Default)]
pub struct Shelf {
    /// The last good mission of each map.
    held: Mutex<Missions>,
    again: Option<Again>,
}

/// What a trial's server reads again.
struct Again {
    folder: PathBuf,
    /// What the server's parts outside its matches ask of a mission ([`Folder::read`]).
    also: Mutex<Also>,
}

impl Shelf {
    /// What was read at the start. `also` judges what is read later, as [`Folder::read`]'s judged this.
    pub fn of(start: Folder, also: impl FnMut(MapId, &Mission) -> Result<(), String> + Send + 'static) -> Shelf {
        let again = start.trial.map(|folder| Again {
            folder,
            also: Mutex::new(Box::new(also)),
        });
        Shelf {
            held: Mutex::new(start.missions),
            again,
        }
    }

    /// The mission for a new match on this map. A new file that is refused leaves the last good one, and says why in the log.
    pub fn on_map(&self, map: MapId) -> Option<Arc<Mission>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(again) = &self.again {
            let mut also = again.also.lock().unwrap_or_else(PoisonError::into_inner);
            let read = Folder::read_as(&again.folder, Proof::ForTrial, &mut *also);
            for fault in &read.faults {
                log::error!("A mission's new file is not taken, the last good one stays: {fault}");
            }
            if let Some(mission) = read.missions.on_map(map) {
                held.put(map, mission.clone());
            }
        }
        held.on_map(map).cloned()
    }
}

/// Missions that are never read again.
impl From<Missions> for Shelf {
    fn from(missions: Missions) -> Shelf {
        Shelf {
            held: Mutex::new(missions),
            again: None,
        }
    }
}

impl fmt::Debug for Shelf {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let again = self.again.as_ref().map(|again| &again.folder);
        to.debug_struct("Shelf").field("held", &self.held).field("again", &again).finish()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use survarium::v026g::maps;

    use super::super::folder::tests::{folder_of, mission};
    use super::*;

    /// A folder with one good mission, what a server makes of it at its start, and the file then written anew.
    fn mended(test: &str, trial: bool, anew: impl FnOnce(&str) -> String) -> Option<String> {
        let map = maps::missions().next().expect("a map of the missions");
        let folder = folder_of(test, &[("m.json", &mission("first", map.project).save())]);
        let start = Folder {
            trial: trial.then(|| folder.clone()),
            ..Folder::read_as(&folder, Proof::ForTrial, |_, _| Ok(()))
        };
        let shelf = Shelf::of(start, |_, _| Ok(()));
        fs::write(folder.join("m.json"), anew(map.project)).expect("the new file");
        let taken = shelf.on_map(map.id);
        fs::remove_dir_all(&folder).expect("the folder goes");
        taken.map(|mission| mission.head.name.as_str().to_owned())
    }

    #[test]
    fn a_trials_server_takes_the_new_file_at_its_next_match() {
        let taken = mended("anew", true, |project| mission("second", project).save());
        assert_eq!(taken.as_deref(), Some("second"));
    }

    #[test]
    fn a_new_file_that_is_refused_leaves_the_last_good_mission() {
        let taken = mended("half", true, |_| "{".to_owned());
        assert_eq!(taken.as_deref(), Some("first"));
    }

    #[test]
    fn a_server_that_is_no_trials_keeps_what_it_read_at_its_start() {
        let taken = mended("kept", false, |project| mission("second", project).save());
        assert_eq!(taken.as_deref(), Some("first"));
    }
}
