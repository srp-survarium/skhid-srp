// SPDX-License-Identifier: GPL-3.0-or-later
//! Files with bytes changed or their end cut off. A parser gives a value or an error with file and field; a panic ends
//! the program.

use std::collections::BTreeMap;
use std::io::Write;

use game_files::Path;
use game_files::mesh::Layout;

use crate::Seen;
use crate::kinds::Kind;

#[derive(Default)]
pub struct Broken {
    kinds: BTreeMap<Kind, Tally>,
    nameless: Seen,
}

#[derive(Default)]
struct Tally {
    files: usize,
    taken: usize,
    refused: usize,
    /// By the fault, what it says left out.
    faults: BTreeMap<String, usize>,
}

/// Of each kind, one file in so many, and so many changes to each.
fn share(kind: Kind) -> (usize, usize) {
    match kind {
        Kind::Project => (12, 200),
        Kind::Skeleton => (1, 200),
        Kind::Model | Kind::Material | Kind::BindPose | Kind::SkeletonName => (10, 100),
        Kind::ModelProperties | Kind::MeshProperties | Kind::Mesh | Kind::Texture => (50, 100),
    }
}

impl Broken {
    pub fn of(&mut self, kind: Kind, path: &Path, layout: Layout, bytes: &[u8]) {
        let tally = self.kinds.entry(kind).or_default();
        tally.files += 1;
        let (one_in, changes) = share(kind);
        if !tally.files.is_multiple_of(one_in) {
            return;
        }
        let mut chance = Chance(tally.files as u64);
        let mut file = bytes.to_vec();
        for change in 0..changes {
            let result = if change % 4 == 0 {
                kind.parse(path, layout, &bytes[..chance.below(bytes.len())])
            } else {
                file.copy_from_slice(bytes);
                // One byte or a few; every second time near the front, where a header is.
                let within = if change % 2 == 0 {
                    bytes.len().min(256)
                } else {
                    bytes.len()
                };
                for _ in 0..=chance.below(4) {
                    let at = chance.below(within);
                    file[at] = chance.next() as u8;
                }
                kind.parse(path, layout, &file)
            };
            match result {
                Ok(_) => tally.taken += 1,
                Err(error) => {
                    tally.refused += 1;
                    let fault = format!("{:?}", error.fault);
                    let fault = fault.split(['(', ' ']).next().unwrap_or_default();
                    *tally.faults.entry(fault.to_owned()).or_default() += 1;
                    if error.file != *path || error.at.is_empty() {
                        self.nameless.add(error.to_string(), path.as_str());
                    }
                }
            }
        }
    }

    pub fn found_bad(&self) -> bool {
        !self.nameless.0.is_empty()
    }

    pub fn print(&self, out: &mut impl Write) -> std::io::Result<()> {
        writeln!(out, "\nbroken files: taken, refused, and why")?;
        for (kind, tally) in &self.kinds {
            let Tally {
                taken,
                refused,
                faults,
                ..
            } = tally;
            writeln!(out, "  {taken:>6} {refused:>6}  {kind:?} {faults:?}")?;
        }
        self.nameless.print(out, "errors without file or field")
    }
}

/// The same numbers in every run (splitmix64).
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ mixed >> 31
    }

    /// Less than `end`, which is not 0.
    fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }
}
