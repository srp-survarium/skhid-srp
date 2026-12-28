use std::fmt;
use std::path::PathBuf;

use mission_content::FileFault;

use crate::folder::Unusable;
use crate::game::NoLists;
use crate::walked::NoGrid;

/// Why a command does not do what it was told.
#[derive(Debug)]
pub enum Refusal {
    /// This path does not end with the name of a folder, and a mission is named like its own.
    NoName(PathBuf),
    Unusable(Unusable),
    NoLists(NoLists),
    Faults(Vec<FileFault>),
    /// Some order of play does not do for the mission what every order has to.
    Unproven(Vec<String>),
    NoGrid(NoGrid),
    /// No match could show the short scenes.
    Unstageable(mission_shots::Unstageable),
    NoScene(String),
    /// The program that draws the pictures ended so.
    NotDrawn(std::process::ExitStatus),
}

impl From<Unusable> for Refusal {
    fn from(unusable: Unusable) -> Refusal {
        Refusal::Unusable(unusable)
    }
}

impl From<NoLists> for Refusal {
    fn from(no_lists: NoLists) -> Refusal {
        Refusal::NoLists(no_lists)
    }
}

impl From<Vec<FileFault>> for Refusal {
    fn from(faults: Vec<FileFault>) -> Refusal {
        Refusal::Faults(faults)
    }
}

impl From<NoGrid> for Refusal {
    fn from(no_grid: NoGrid) -> Refusal {
        Refusal::NoGrid(no_grid)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::Unstageable(why) => why.fmt(f),
            Refusal::NoScene(scene) => write!(f, "the mission has no short scene '{scene}'"),
            Refusal::NotDrawn(status) => write!(f, "the pictures were not drawn: {status}"),
            Refusal::NoName(path) => write!(
                f,
                "'{}' does not end with the name of a mission's folder",
                path.display()
            ),
            Refusal::Unusable(unusable) => unusable.fmt(f),
            Refusal::NoLists(no_lists) => no_lists.fmt(f),
            Refusal::Faults(faults) => {
                let faults: Vec<String> = faults.iter().map(ToString::to_string).collect();
                f.write_str(&faults.join("\n"))
            }
            Refusal::Unproven(found) => f.write_str(&found.join("\n")),
            Refusal::NoGrid(no_grid) => no_grid.fmt(f),
        }
    }
}
