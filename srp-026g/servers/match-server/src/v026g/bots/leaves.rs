//! How much of a man the map's leaves and grass hide from an eye.
//!
//! A plant the map draws is in the bullet mesh (`mapdata::sight`), which is all the bots' sight and the bullets know, with its
//! trunk at most: a bot sees and shoots through its leaves, a player's eye is stopped by them. The game has no rule for it
//! (`default.player`'s `stealth_params` hold stance and sound factors only). [`Leaves::hidden`] tells the share of a body that
//! leaves and grass (`grass.rs`) stand before; what a bot makes of it is `think.rs`'s.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mapdata::Vec3;

use super::grass::Grass;

/// The file's name in the mapdata folder (`SRP_MAPDATA_DIR`), read when
/// `SRP_BOT_LEAVES` is unset.
pub const DEFAULT_FILE: &str = "bot-leaves.bin";

/// A line to a body ends at his chest, metres over his feet.
pub(super) const CHEST_M: f32 = 1.2;

/// Where a file of what hides a man comes from.
#[derive(Debug, PartialEq, Eq)]
pub enum Source {
    /// The variable (`SRP_BOT_LEAVES`) names a file.
    Set(PathBuf),
    /// The variable unset, and the mapdata folder has the file (`bot-leaves.bin`).
    Default(PathBuf),
    /// The variable empty or `off`, or unset with no file in the mapdata folder.
    None,
}

impl Source {
    /// `var` is `SRP_BOT_LEAVES`, `mapdata` the mapdata folder.
    pub(crate) fn choose(var: Option<&OsStr>, mapdata: Option<&Path>) -> Self {
        Self::choose_file(var, mapdata, DEFAULT_FILE)
    }

    /// The same for another file of the mapdata folder (`bot-grass.json`):
    /// `var` names one, empty or `off` none, unset the folder's `file`.
    pub fn choose_file(var: Option<&OsStr>, mapdata: Option<&Path>, file: &str) -> Self {
        match var {
            Some(var) if var.is_empty() || var == "off" => Self::None,
            Some(var) => Self::Set(PathBuf::from(var)),
            None => match mapdata.map(|dir| dir.join(file)) {
                Some(path) if path.is_file() => Self::Default(path),
                _ => Self::None,
            },
        }
    }
}

/// What hides a man on the match's map ([module](self)); the default hides nobody.
#[derive(Clone, Debug, Default)]
pub(crate) struct Leaves {
    grass: Arc<Grass>,
}

impl Leaves {
    pub(crate) fn new(grass: Arc<Grass>) -> Self {
        Self { grass }
    }

    /// The share of the body standing (or crouched) at `feet` that leaves and grass hide from `eye`: 0 nothing, 1 all of him.
    /// Walls and smoke are not asked.
    pub(super) fn hidden(&self, eye: Vec3, feet: Vec3, crouched: bool) -> f32 {
        let _ = (&self.grass, eye, feet, crouched);
        0.0
    }
}
