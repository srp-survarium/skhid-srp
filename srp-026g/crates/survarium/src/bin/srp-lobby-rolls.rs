//! `srp-lobby-rolls --db <resources.db> [--patch <resources.db.patch_<n>>]... [--dir <folder>]
//! --out <folder>`: the lobby's tables of what each item can roll
//! (`survarium::v026g::modifications::lobby_rolls`: `ItemRolls.tsv`, `RollKinds.tsv`, written
//! into `--out`) of the game's files as the players' game mounts the archives given (the patches
//! in ascending n), with the files of `--dir` (`<dir>/gameplay/...`, what a content build makes)
//! over them. The lobby's build takes them (`flash/lobby_menu/movie.json`, `derived`;
//! `release/build-content`, `tools/test-patch`). Exit status 1 with the reason when the files do
//! not read.

use std::path::PathBuf;

use resources_db::server::patch_number;
use survarium::v026g::game_data::LaidFiles;
use survarium::v026g::modifications::lobby_rolls;

const USAGE: &str = "usage: srp-lobby-rolls --db <resources.db> [--patch <resources.db.patch_<n>>]... \
                     [--dir <folder>] --out <folder>";

fn main() {
    let mut db = None;
    let mut patches = Vec::new();
    let mut dir = None;
    let mut out = None;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let Some(value) = args.next().map(PathBuf::from) else {
            fail(2, USAGE);
        };
        match flag.as_str() {
            "--db" => db = Some(value),
            "--patch" => patches.push(value),
            "--dir" => dir = Some(value),
            "--out" => out = Some(value),
            _ => fail(2, USAGE),
        }
    }
    let (Some(db), Some(out)) = (db, out) else {
        fail(2, USAGE);
    };
    let mut numbered = Vec::new();
    for patch in patches {
        let n = patch
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(patch_number)
            .unwrap_or_else(|| fail(2, &format!("{}: not resources.db.patch_<n>", patch.display())));
        numbered.push((n, patch));
    }
    numbered.sort();
    let archives: Vec<PathBuf> = std::iter::once(db)
        .chain(numbered.into_iter().map(|(_, patch)| patch))
        .collect();
    let files = LaidFiles::read(&archives, dir.as_deref()).unwrap_or_else(|error| fail(1, &error.to_string()));
    let tables = lobby_rolls(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    std::fs::create_dir_all(&out).unwrap_or_else(|error| fail(1, &format!("{}: {error}", out.display())));
    for (name, text) in tables {
        let path = out.join(name);
        std::fs::write(&path, text).unwrap_or_else(|error| fail(1, &format!("{}: {error}", path.display())));
    }
}

fn fail(status: i32, message: &str) -> ! {
    eprintln!("srp-lobby-rolls: {message}");
    std::process::exit(status);
}
