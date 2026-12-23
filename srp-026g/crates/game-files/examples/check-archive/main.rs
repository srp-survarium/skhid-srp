// SPDX-License-Identifier: GPL-3.0-or-later
//! Parses every file of a game folder that this crate has a parser for, and says what it found: how many of each kind,
//! every error, every name that leads nowhere, every key that no field reads. Then it breaks files and parses them again.
//!
//! `cargo run --release -p game-files --example check-archive -- <folder with resources.db>`
//!
//! Ends with 1 where a file is not what its format says or a broken one gives an error without file or field.

mod archives;
mod broken;
mod kinds;
mod links;
mod unread;

use std::collections::BTreeMap;
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, Write};
use std::process::ExitCode;

use game_files::{Files, ParseError, Path, ReadError, Stamp};
use resources_db::overlay::Overlay;

use kinds::Kind;

struct Archives(Overlay<BufReader<File>>);

impl Files for Archives {
    fn stamp(&self, path: &Path) -> Option<Stamp> {
        self.0.entry(path.as_str()).map(|(_, entry)| Stamp {
            size: entry.size,
            checksum: entry.hash,
        })
    }

    fn read<'buffer>(
        &mut self,
        path: &Path,
        into: &'buffer mut Vec<u8>,
    ) -> Result<&'buffer [u8], ReadError> {
        match self.0.read(path.as_str()) {
            Ok(Some(bytes)) => {
                *into = bytes;
                Ok(into)
            }
            Ok(None) => Err(ReadError::NoSuchFile(path.clone())),
            Err(why) => Err(ReadError::Failed {
                path: path.clone(),
                why: Box::new(why),
            }),
        }
    }
}

/// How often something was seen, and where first.
#[derive(Default)]
struct Seen(BTreeMap<String, (usize, String)>);

impl Seen {
    fn add(&mut self, what: String, place: &str) {
        let (times, _) = (self.0.entry(what)).or_insert_with(|| (0, place.to_owned()));
        *times += 1;
    }

    fn print(&self, out: &mut impl Write, title: &str) -> std::io::Result<()> {
        writeln!(out, "\n{title}: {}", self.0.len())?;
        for (what, (times, place)) in &self.0 {
            writeln!(out, "  {times:>6}  {what}  ({place})")?;
        }
        Ok(())
    }
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let game = std::env::args_os().nth(1).ok_or("which game folder?")?;
    let mut files = Archives(archives::open(game.as_ref())?);
    let mut out = std::io::stdout().lock();

    let mut paths = Vec::new();
    let mut strays = Seen::default();
    for (path, ..) in files.0.files_under("") {
        match Path::new(path) {
            Ok(path) => paths.extend(Kind::of(&path).map(|kind| (kind, path))),
            Err(error) => strays.add("not a path of ours".to_owned(), &error.to_string()),
        }
    }

    let mut counts = BTreeMap::<Kind, (usize, usize)>::new();
    let mut errors = Seen::default();
    let mut links = links::Links::default();
    let mut unread = unread::Unread::default();
    let mut broken = broken::Broken::default();
    let mut buffer = Vec::new();
    for (kind, path) in &paths {
        let bytes = files.read(path, &mut buffer)?.to_vec();
        let (seen, wrong) = counts.entry(*kind).or_default();
        *seen += 1;
        let layout = match kinds::layout(*kind, path, &mut files) {
            Ok(layout) => layout,
            Err(why) => {
                errors.add(format!("{kind:?}: no layout: {why}"), path.as_str());
                *wrong += 1;
                continue;
            }
        };
        match kind.parse(path, layout, &bytes) {
            Ok(parsed) => links.follow(&parsed, path, &mut files)?,
            Err(ParseError { at, fault, .. }) => {
                errors.add(format!("{kind:?}: {at}: {fault}"), path.as_str());
                *wrong += 1;
                continue;
            }
        }
        if kind.is_config() {
            unread.look(*kind, path, &bytes);
        }
        broken.of(*kind, path, layout, &bytes);
    }

    writeln!(out, "files, and those with an error")?;
    for (kind, (seen, wrong)) in &counts {
        writeln!(out, "  {seen:>6} {wrong:>4}  {kind:?}")?;
    }
    strays.print(&mut out, "paths")?;
    errors.print(&mut out, "errors")?;
    links.print(&mut out)?;
    unread.print(&mut out)?;
    broken.print(&mut out)?;
    Ok(if broken.found_bad() || !errors.0.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
