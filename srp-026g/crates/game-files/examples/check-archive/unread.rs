// SPDX-License-Identifier: GPL-3.0-or-later
//! Which keys a parser reads, found from outside: a value's type is made one that does not exist, and the parser is
//! asked again. One that does not mind did not read the value.

use std::collections::BTreeMap;
use std::io::Write;

use game_files::Path;
use game_files::mesh::Layout;

use crate::kinds::Kind;

#[derive(Default)]
pub struct Unread(BTreeMap<(Kind, String), Tally>);

#[derive(Default)]
struct Tally {
    seen: usize,
    read: usize,
    unread: usize,
}

/// A key that was read this often is known to be read.
const ENOUGH_READ: usize = 3;
/// A project is megabytes long; no key of one is asked for more often than this.
const ENOUGH_IN_PROJECTS: usize = 300;

const VALUE: usize = 24;
const TYPE: usize = 20;
/// No value has it.
const NO_TYPE: [u8; 2] = 99_u16.to_le_bytes();

impl Unread {
    /// `bytes` are of a file that its parser takes.
    pub fn look(&mut self, kind: Kind, path: &Path, bytes: &[u8]) {
        let mut file = bytes.to_vec();
        self.table(kind, path, &mut file, 0, "");
    }

    fn table(&mut self, kind: Kind, path: &Path, file: &mut Vec<u8>, at: usize, name: &str) {
        let named = kind_of(file, at) == 3;
        for entry in entries(file, at) {
            let key = if named {
                // Names that are the data's own.
                if name.starts_with("material_settings")
                    || name.ends_with("hit_curve")
                    || of_a_lamp(name)
                    || kind == Kind::Skeleton && text_at(file, entry + 8) != "mask"
                {
                    "*".to_owned()
                } else {
                    let key = text_at(file, entry + 8);
                    match key.strip_prefix("material_settings_") {
                        Some(_) => "material_settings_<n>".to_owned(),
                        None => key,
                    }
                }
            } else {
                "[]".to_owned()
            };
            let name = if kind == Kind::Skeleton {
                // Its tables are in one another without an end.
                key
            } else {
                format!("{name}{}{key}", if name.is_empty() { "" } else { "." })
            };
            let tally = self.0.entry((kind, name.clone())).or_default();
            tally.seen += 1;
            let known = tally.read >= ENOUGH_READ
                || kind == Kind::Project && tally.read + tally.unread >= ENOUGH_IN_PROJECTS;
            if !known {
                let kept = [file[entry + TYPE], file[entry + TYPE + 1]];
                file[entry + TYPE..][..2].copy_from_slice(&NO_TYPE);
                if kind.parse(path, Layout::Still, file).is_err() {
                    tally.read += 1;
                } else {
                    tally.unread += 1;
                }
                file[entry + TYPE..][..2].copy_from_slice(&kept);
            }
            if tally.read > 0 && matches!(kind_of(file, entry), 3 | 4) {
                let label = label(file, entry);
                self.table(kind, path, file, entry, &format!("{name}{label}"));
            }
        }
    }

    pub fn print(&self, out: &mut impl Write) -> std::io::Result<()> {
        writeln!(
            out,
            "\nkeys that no field reads, and in how many places they are"
        )?;
        for ((kind, name), tally) in self.0.iter().filter(|(_, tally)| tally.read == 0) {
            writeln!(out, "  {:>6}  {kind:?} {name}", tally.seen)?;
        }
        let read = self.0.values().filter(|tally| tally.read > 0).count();
        writeln!(out, "keys that are read: {read}")
    }
}

/// Whether `srp_lamps` has names of its own in the table `name`: the lamps, and the things of one lamp.
fn of_a_lamp(name: &str) -> bool {
    name.strip_prefix("srp_lamps.lamps").is_some_and(|inside| {
        inside.is_empty() || (inside.strip_prefix(".*.")).is_some_and(|one| !one.contains('.'))
    })
}

/// What a table is one of, where one of its values says so.
fn label(file: &[u8], at: usize) -> String {
    if kind_of(file, at) != 3 {
        // The offsets of a list's names lead anywhere.
        return String::new();
    }
    (entries(file, at).filter(|&entry| kind_of(file, entry) == 5))
        .find(|&entry| {
            matches!(
                text_at(file, entry + 8).as_str(),
                "effect_id" | "game_object_type"
            )
        })
        .map(|entry| format!("<{}>", text_at(file, entry)))
        .unwrap_or_default()
}

fn long(file: &[u8], at: usize) -> usize {
    let bytes = std::array::from_fn(|i| file[at + i]);
    usize::try_from(u64::from_le_bytes(bytes)).expect("the parser took the file")
}

fn short(file: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([file[at], file[at + 1]])
}

fn kind_of(file: &[u8], at: usize) -> u16 {
    short(file, at + TYPE)
}

/// Where the values of the table at `at` are.
fn entries(file: &[u8], at: usize) -> impl Iterator<Item = usize> + use<> {
    let (start, count) = (long(file, at), usize::from(short(file, at + 22)));
    (0..count).map(move |index| start + index * VALUE)
}

/// The text whose offset is at `at`.
fn text_at(file: &[u8], at: usize) -> String {
    let bytes = file[long(file, at)..].split(|&byte| byte == 0).next();
    String::from_utf8_lossy(bytes.unwrap_or_default()).into_owned()
}
