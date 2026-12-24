use std::path::{Path, PathBuf};
use std::{fmt, fs};

use mission::Mission;
use mission_content::{FileFault, compile, files};

use crate::folder::{Unusable, texts};
use crate::game::{Listed, NoLetter};

/// Why a mission is not compiled.
#[derive(Debug)]
pub enum Refusal {
    /// This path does not end with the name of a folder, and a mission is named like its own.
    NoName(PathBuf),
    Unusable(Unusable),
    NoLetter(NoLetter),
    Faults(Vec<FileFault>),
    /// What is saved of it does not load as it was compiled.
    LoadsOtherwise,
}

/// Compiles the mission in the folder `mission`, and writes it to the file `out`.
pub fn check(
    mission: &Path,
    game_names: &Path,
    letters: &Path,
    out: Option<&Path>,
) -> Result<Mission, Refusal> {
    let no_name = || Refusal::NoName(mission.to_owned());
    let name = mission.file_name().and_then(|name| name.to_str());
    let name = name.ok_or_else(no_name)?;
    let root = mission.parent().ok_or_else(no_name)?;

    let game = Listed::read(game_names, letters)?;
    let texts = texts(root, ["shared", "maps", name])?;
    let sources = files::read(&texts, name, &game)?;
    let mission = compile(&sources, &game)?;

    let saved = mission.save();
    if Mission::load(&saved).as_ref() != Ok(&mission) {
        return Err(Refusal::LoadsOtherwise);
    }
    if let Some(out) = out {
        fs::write(out, saved).map_err(Unusable::new(out))?;
    }
    Ok(mission)
}

impl From<Unusable> for Refusal {
    fn from(unusable: Unusable) -> Refusal {
        Refusal::Unusable(unusable)
    }
}

impl From<NoLetter> for Refusal {
    fn from(no_letter: NoLetter) -> Refusal {
        Refusal::NoLetter(no_letter)
    }
}

impl From<Vec<FileFault>> for Refusal {
    fn from(faults: Vec<FileFault>) -> Refusal {
        Refusal::Faults(faults)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoName(path) => write!(
                f,
                "'{}' does not end with the name of a mission's folder",
                path.display()
            ),
            Refusal::Unusable(unusable) => unusable.fmt(f),
            Refusal::NoLetter(no_letter) => no_letter.fmt(f),
            Refusal::Faults(faults) => {
                let faults: Vec<String> = faults.iter().map(ToString::to_string).collect();
                f.write_str(&faults.join("\n"))
            }
            Refusal::LoadsOtherwise => f.write_str(
                "the mission would not load as it was compiled: a number in it has more digits than are kept, so write fewer",
            ),
        }
    }
}
