//! The files of one mission, read together: its own, those of its map and the shared ones.

mod filing;
mod layer;
#[cfg(test)]
pub(crate) mod tests;

pub use filing::FileFault;
pub(crate) use filing::Filing;
pub(crate) use layer::{Layer, Part};

use std::collections::BTreeMap;

use mission::{Head, Name, TextHash};

use crate::check::check;
use crate::definitions::Definitions;
use crate::fault::What;
use crate::forms::Format;
use crate::game::GameData;
use crate::kdl::{self, Node};
use crate::lists::{Holds, lists};
use crate::names::{Names, Seen};
use crate::read::{Checked, Given};
use crate::{Fault, format, head};

/// The texts of files by their paths from the missions' folder: `first/mission.kdl`.
pub type Texts = BTreeMap<String, String>;

/// A file whose lines are as the lists say.
pub(crate) struct File {
    pub layer: Layer,
    pub path: String,
    pub checked: Checked,
}

/// A table of the mission or of the shared files. Its rows are not read yet.
pub(crate) struct Table {
    pub path: String,
    /// What the lists call it.
    pub name: &'static str,
}

/// The files of a mission, with everything in them as the language allows and every name given.
pub struct Sources {
    files: Vec<File>,
    tables: Vec<Table>,
    names: Names,
    head: Head,
    hash: TextHash,
}

impl Sources {
    pub(crate) fn head(&self) -> &Head {
        &self.head
    }

    /// One hash of all its files.
    pub(crate) fn hash(&self) -> &TextHash {
        &self.hash
    }

    /// All of them: the shared ones, the map's and the mission's own.
    pub(crate) fn files(&self) -> &[File] {
        &self.files
    }

    pub(crate) fn tables(&self) -> &[Table] {
        &self.tables
    }

    /// The files of the mission's map.
    pub(crate) fn map_files(&self) -> impl Iterator<Item = &File> {
        let of_a_map = |file: &&File| matches!(file.layer, Layer::Map(_));
        self.files.iter().filter(of_a_map)
    }

    /// The mission's own files.
    pub(crate) fn own_files(&self) -> impl Iterator<Item = &File> {
        let own = |file: &&File| matches!(file.layer, Layer::Mission(_));
        self.files.iter().filter(own)
    }

    /// The groups of the mission's cast, each with its file.
    pub(crate) fn groups(&self) -> impl Iterator<Item = (&File, Given<'_>)> {
        self.lines_of("cast", "group")
    }

    /// Whether the people of this side are the players' mates.
    pub(crate) fn is_players_side(&self, name: &Name) -> bool {
        let mut sides = self.lines_of("cast", "side").map(|(_, side)| side);
        sides.any(|side| side.flag("with-players") && side.one::<Name>("id") == *name)
    }

    /// The things of the mission, each with its file.
    pub(crate) fn things(&self) -> impl Iterator<Item = (&File, Given<'_>)> {
        self.lines_of("things", "thing")
    }

    /// The lines of this `word` in the mission's own files that hold this `block`.
    pub(crate) fn lines_of<'a>(
        &'a self,
        block: &'static str,
        word: &'static str,
    ) -> impl Iterator<Item = (&'a File, Given<'a>)> {
        let files = self.own_files();
        let files = files.filter(move |file| file.checked.block() == block);
        files.flat_map(move |file| {
            let lines = file.checked.lines().all(word);
            lines.map(move |line| (file, line))
        })
    }

    /// The line of the thing that somebody names.
    pub(crate) fn thing(&self, name: &Name) -> Given<'_> {
        let mut things = self.things().map(|(_, thing)| thing);
        let thing = things.find(|thing| thing.one::<Name>("id") == *name);
        thing.unwrap_or_else(|| panic!("the thing '{name}' was looked up"))
    }

    pub(crate) fn head_file(&self) -> &File {
        let is_head = |file: &&File| matches!(file.layer, Layer::Mission(Part::Head(_)));
        let head = self.files.iter().find(is_head);
        head.unwrap_or_else(|| panic!("a mission was read without its head"))
    }

    /// The names as the `file` sees them.
    pub(crate) fn seen_from<'a>(&'a self, file: &'a File) -> Seen<'a> {
        Seen::new(&self.names, &file.layer)
    }

    pub(crate) fn definitions(&self) -> Definitions<'_> {
        Definitions::new(&self.files, &self.names)
    }
}

/// A file whose lines are read and not held against the lists yet.
struct Lines {
    layer: Layer,
    path: String,
    block: &'static str,
    format: Format,
    format_line: u32,
    nodes: Vec<Node>,
}

/// Whether the lists have a kind of file at this path. [`read`] tells a file without a place by its path alone,
/// whatever is in it.
pub fn has_place(path: &str) -> bool {
    lists().file(path).is_some()
}

/// Reads the mission in the folder `name`. All files go through a stop before any goes through the next one;
/// the map's files come after the head of the mission, which names the map.
pub fn read(texts: &Texts, name: &str, game: &dyn GameData) -> Result<Sources, Vec<FileFault>> {
    let path = format!("{name}/mission.kdl");
    let mut lines = read_lines(texts, "shared")?;
    lines.extend(read_lines(texts, name)?);
    let Some(format) = lines
        .iter()
        .find(|file| file.path == path)
        .map(|head| head.format)
    else {
        return Err(vec![FileFault {
            file: path,
            fault: Fault::new(1, Filing::NoHead),
        }]);
    };
    one_format(&lines, format)?;
    let mut files = check_lines(lines)?;

    let own = files.iter().find(|file| file.path == path);
    let own = own.unwrap_or_else(|| panic!("the head '{path}' was read and is gone"));
    let head = head::read(own.checked.lines()).map_err(|faults| {
        let faults = faults.into_iter().map(|fault| own.with(fault));
        faults.collect::<Vec<_>>()
    })?;
    let map = map_files(texts, own, &head.map)?;
    files.extend(map);
    // What is wrong between two files is told in the mission's own.
    files.sort_by_key(|file| matches!(file.layer, Layer::Mission(_)));

    let names = Names::of(&files)?;
    let faults = names.faults(&files, game);
    if !faults.is_empty() {
        return Err(faults);
    }
    let hash = hash(texts, &files);
    Ok(Sources {
        files,
        tables: tables(texts, name),
        names,
        head,
        hash,
    })
}

/// The hash of the list that `sha256sum` writes of these `files`, in the order of their paths.
fn hash(texts: &Texts, files: &[File]) -> TextHash {
    let read = texts
        .iter()
        .filter(|(path, _)| files.iter().any(|file| file.path == **path));
    let list: String = read
        .map(|(path, text)| format!("{}  {path}\n", TextHash::of(text)))
        .collect();
    TextHash::of(&list)
}

/// The tables of the mission in the folder `name`: its own and the shared ones.
fn tables(texts: &Texts, name: &str) -> Vec<Table> {
    let paths = texts.keys();
    let paths = paths.filter(|path| stands_in(path, "shared") || stands_in(path, name));
    let table = |path: &String| match lists().file(path)?.holds {
        Holds::Table(name) => Some(Table {
            path: path.clone(),
            name,
        }),
        Holds::Lines(_) => None,
    };
    paths.filter_map(table).collect()
}

/// Whether the file at `path` stands in this `folder`, however deep.
fn stands_in(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The files of the `map` that the `head` of a mission names.
fn map_files(texts: &Texts, head: &File, map: &str) -> Result<Vec<File>, Vec<FileFault>> {
    let lines = read_lines(texts, &format!("maps/{map}"))?;
    if lines.is_empty() {
        let mission = head.checked.lines().once("mission").block();
        let line = mission.once("map").node.line;
        return Err(vec![head.fault(line, Filing::NoMap(map.to_owned()))]);
    }
    check_lines(lines)
}

/// The first stop: the files of lines in a `folder`, each of a kind the lists know and with a format it may have.
fn read_lines(texts: &Texts, folder: &str) -> Result<Vec<Lines>, Vec<FileFault>> {
    let mut files = Vec::new();
    let mut faults = Vec::new();
    for (path, text) in texts.iter().filter(|(path, _)| stands_in(path, folder)) {
        let block = match lists().file(path).map(|file| file.holds) {
            Some(Holds::Lines(block)) => block,
            Some(Holds::Table(_)) => continue,
            None => {
                faults.push(FileFault {
                    file: path.clone(),
                    fault: Fault::new(1, Filing::NoKind),
                });
                continue;
            }
        };
        let read = kdl::read(text).and_then(|nodes| {
            let (format_line, format) = format::read(&nodes).map_err(|fault| vec![fault])?;
            let layer = Layer::of(path);
            if !matches!(layer, Layer::Mission(_)) && format != Format::One {
                return Err(vec![Fault::new(format_line, Filing::NotForAll)]);
            }
            Ok(Lines {
                layer,
                path: path.clone(),
                block,
                format,
                format_line,
                nodes,
            })
        });
        match read {
            Ok(lines) => files.push(lines),
            Err(found) => faults.extend(found.into_iter().map(|fault| FileFault {
                file: path.clone(),
                fault,
            })),
        }
    }
    if faults.is_empty() {
        Ok(files)
    } else {
        Err(faults)
    }
}

/// The files of a mission say the format of its head, `own`.
fn one_format(files: &[Lines], own: Format) -> Result<(), Vec<FileFault>> {
    let other = files
        .iter()
        .filter(|file| matches!(file.layer, Layer::Mission(_)) && file.format != own);
    let faults: Vec<FileFault> = other
        .map(|file| FileFault {
            file: file.path.clone(),
            fault: Fault::new(file.format_line, Filing::OtherFormat),
        })
        .collect();
    if faults.is_empty() {
        Ok(())
    } else {
        Err(faults)
    }
}

/// The second stop: every line of the files against the lists, and what a file is named against its path.
fn check_lines(files: Vec<Lines>) -> Result<Vec<File>, Vec<FileFault>> {
    let mut good = Vec::new();
    let mut faults = Vec::new();
    for Lines {
        layer,
        path,
        block,
        format,
        nodes,
        ..
    } in files
    {
        match check(nodes, block, format) {
            Ok(checked) => {
                let file = File {
                    layer,
                    path,
                    checked,
                };
                faults.extend(file.named_otherwise());
                good.push(file);
            }
            Err(found) => faults.extend(found.into_iter().map(|fault| FileFault {
                file: path.clone(),
                fault,
            })),
        }
    }
    if faults.is_empty() {
        Ok(good)
    } else {
        Err(faults)
    }
}

impl File {
    /// The fault of a file whose path gives another name than its lines do.
    fn named_otherwise(&self) -> Option<FileFault> {
        let (word, by_path) = match &self.layer {
            Layer::Map(name) => ("map", name),
            Layer::Mission(Part::Head(name)) => ("mission", name),
            Layer::Mission(Part::Stage { name, .. }) => ("stage", name),
            Layer::Mission(Part::Chapter(name)) => ("chapter", name),
            Layer::Shared | Layer::Mission(Part::Other) => return None,
        };
        let line = self.checked.lines().once(word);
        let name = match &self.layer {
            Layer::Map(_) => line.one::<String>("id"),
            _ => line.one::<Name>("id").to_string(),
        };
        (name != *by_path).then(|| {
            let named = Filing::NamedOtherwise {
                word,
                name,
                by_path: by_path.clone(),
            };
            self.fault(line.node.line, named)
        })
    }

    pub fn fault(&self, line: u32, what: impl Into<What>) -> FileFault {
        self.with(Fault::new(line, what))
    }

    pub fn with(&self, fault: Fault) -> FileFault {
        FileFault {
            file: self.path.clone(),
            fault,
        }
    }
}
