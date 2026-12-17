//! `srp-lobby-tables --db <resources.db> [--patch <resources.db.patch_<n>>]... [--dir <folder>]
//! --out <folder>`: the lobby's tables of the game data, written into `--out`: what each item can
//! roll (`survarium::v026g::modifications::lobby_rolls`: `ItemRolls.tsv`, `RollKinds.tsv`), the
//! weapons' second sights (`survarium::v026g::weapon_modules::lobby_second_sights`:
//! `SecondSights.tsv`), the weapons' part sets (`survarium::v026g::weapon_modules::lobby_part_sets`:
//! `PartSlots.tsv`, `PartForms.tsv`) and what keeps a part off
//! (`survarium::v026g::weapon_modules::lobby_part_excludes`: `PartExcludes.tsv`), the body's regeneration (`survarium::v026g::damage::lobby_regeneration`:
//! `Regeneration.tsv`), the walls a weapon's bullet gets through (`survarium::v026g::damage::lobby_pierce`:
//! `WallTiers.tsv`, `BulletPierce.tsv`) and the armour sets (`survarium::v026g::armour_sets::lobby_armour_sets`:
//! `ArmourSets.tsv`, `Sets.tsv`, `SetBonusLines.tsv`) and the maps the rooms name and draw
//! (`survarium::v026g::maps::lobby_maps`: `Maps.tsv`) and how far each weapon's shot is heard
//! (`survarium::v026g::sounds::lobby_shot_reach`: `ShotReach.tsv`), of the game's files as the players' game
//! mounts the archives given (the patches in ascending n), with the files of `--dir`
//! (`<dir>/gameplay/...`, `<dir>/localization/...`, `<dir>/sounds/...`: what a content build makes) over them. The lobby's build takes them
//! (`flash/lobby_menu/movie.json`, `derived`; `release/build-content`, `tools/test-patch`). Exit
//! status 1 with the reason when the files do not read.

use std::path::PathBuf;

use resources_db::server::patch_number;
use survarium::v026g::armour_sets::lobby_armour_sets;
use survarium::v026g::damage::{lobby_pierce, lobby_regeneration};
use survarium::v026g::game_data::LaidFiles;
use survarium::v026g::maps::lobby_maps;
use survarium::v026g::modifications::lobby_rolls;
use survarium::v026g::sounds::lobby_shot_reach;
use survarium::v026g::weapon_modules::{lobby_part_excludes, lobby_part_sets, lobby_second_sights};

const USAGE: &str = "usage: srp-lobby-tables --db <resources.db> [--patch <resources.db.patch_<n>>]... \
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
    let rolls = lobby_rolls(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let sights = lobby_second_sights(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let part_sets = lobby_part_sets(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let excludes = lobby_part_excludes(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let regeneration = lobby_regeneration(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let pierce = lobby_pierce(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let sets = lobby_armour_sets(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let maps = lobby_maps(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let shots = lobby_shot_reach(&files).unwrap_or_else(|error| fail(1, &error.to_string()));
    let tables = rolls.into_iter().chain([sights, excludes, regeneration, maps, shots]).chain(pierce).chain(sets).chain(part_sets);
    std::fs::create_dir_all(&out).unwrap_or_else(|error| fail(1, &format!("{}: {error}", out.display())));
    for (name, text) in tables {
        let path = out.join(name);
        std::fs::write(&path, text).unwrap_or_else(|error| fail(1, &format!("{}: {error}", path.display())));
    }
}

fn fail(status: i32, message: &str) -> ! {
    eprintln!("srp-lobby-tables: {message}");
    std::process::exit(status);
}
