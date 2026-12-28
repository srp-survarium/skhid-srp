use std::path::{Path, PathBuf};

use clap::Args;
use mission_content::files::{self, Sources, Texts};

use crate::folder::texts;
use crate::game::Listed;
use crate::refusal::Refusal;

/// What every command is given: a mission, and what its files may use of the game's.
#[derive(Args)]
pub struct Given {
    /// The folder of the mission. The folders `shared` and `maps` stand beside it.
    mission: PathBuf,
    /// The names of the game's own data that a mission may use: one a line, its kind, a tab and the name.
    #[arg(long, value_name = "FILE")]
    game_names: PathBuf,
    /// The letters of the match screen: one a line, its number (hexadecimal, as in 0041), a tab and its
    /// width in 1/2048 of the letters' size.
    #[arg(long, value_name = "FILE")]
    letters: PathBuf,
}

/// A mission's files as they were read.
pub struct Files<'a> {
    pub root: &'a Path,
    pub texts: Texts,
    pub sources: Sources,
    pub game: Listed,
}

impl Given {
    pub fn read(&self) -> Result<(Sources, Listed), Refusal> {
        let files = self.read_with_texts()?;
        Ok((files.sources, files.game))
    }

    /// The same, with the folder that the paths of the files start from and their texts.
    pub fn read_with_texts(&self) -> Result<Files<'_>, Refusal> {
        let no_name = || Refusal::NoName(self.mission.clone());
        let name = self.mission.file_name().and_then(|name| name.to_str());
        let name = name.ok_or_else(no_name)?;
        let root = self.mission.parent().ok_or_else(no_name)?;

        let game = Listed::read(&self.game_names, &self.letters)?;
        let texts = texts(root, ["shared", "maps", name])?;
        let sources = files::read(&texts, name, &game)?;
        Ok(Files { root, texts, sources, game })
    }
}
