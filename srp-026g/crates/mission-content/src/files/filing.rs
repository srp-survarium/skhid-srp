use std::fmt;

use crate::Fault;

/// A fault with the file it is in.
#[derive(Clone, Debug, PartialEq)]
pub struct FileFault {
    /// From the missions' folder.
    pub(crate) file: String,
    pub(crate) fault: Fault,
}

/// What is wrong with a file beside its lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Filing {
    /// The lists have no kind of file at this path.
    NoKind,
    /// The mission has no `mission.kdl`.
    NoHead,
    /// The head names a map that has no folder.
    NoMap(String),
    /// The path of a file gives another name than the line `word` in it.
    NamedOtherwise {
        word: &'static str,
        name: String,
        by_path: String,
    },
    /// Another format than that of the mission's head.
    OtherFormat,
    /// A shared file or a map's file that is not of the release's format.
    NotForAll,
}

impl fmt::Display for FileFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.fault.in_file(&self.file))
    }
}

impl fmt::Display for Filing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Filing::NoKind => f.write_str("no kind of file has this path"),
            Filing::NoHead => f.write_str("a mission has its head in this file"),
            Filing::NoMap(map) => write!(f, "no map named '{map}': there is no folder maps/{map}"),
            Filing::NamedOtherwise {
                word,
                name,
                by_path,
            } => write!(
                f,
                "the {word} is called '{name}' here and '{by_path}' by the path of this file"
            ),
            Filing::OtherFormat => {
                f.write_str("the files of a mission have one format, that of its mission.kdl")
            }
            Filing::NotForAll => {
                f.write_str("shared files and map files are read by the release: 'format 1'")
            }
        }
    }
}
