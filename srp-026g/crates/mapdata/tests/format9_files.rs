//! The map files dumped by this build (format 9) against the ones dumped before (format 8): the same map but for the
//! stations' part in the draw, which every station of a format 9 file has, and the same grid inputs. Needs both folders:
//! `F9_OLD=<dir> F9_NEW=<dir> cargo test -p mapdata --test format9_files -- --ignored --nocapture` (the files of the old
//! folder that the new one has too are compared).

use mapdata::MapData;

#[test]
#[ignore = "needs the private map files (F9_OLD, F9_NEW)"]
fn the_new_files_are_the_old_ones_and_the_stations_draw() {
    let old = std::path::PathBuf::from(std::env::var_os("F9_OLD").expect("set F9_OLD"));
    let new = std::path::PathBuf::from(std::env::var_os("F9_NEW").expect("set F9_NEW"));
    let mut names: Vec<_> = std::fs::read_dir(&new)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name())
        .filter(|n| n.to_string_lossy().ends_with(".mapdata") && old.join(n).exists())
        .collect();
    names.sort();
    assert!(!names.is_empty(), "no .mapdata file in both {} and {}", old.display(), new.display());
    let mut failed = Vec::new();
    for name in &names {
        let before = MapData::from_bytes(&std::fs::read(old.join(name)).unwrap()).unwrap();
        let after = MapData::from_bytes(&std::fs::read(new.join(name)).unwrap()).unwrap_or_else(|e| panic!("{name:?}: {e}"));
        let mut stripped = after.clone();
        stripped.stations.iter_mut().for_each(|s| s.draw = None);
        let differ: Vec<&str> = [
            ("levelmap", (before.levelmap_min, before.levelmap_max) == (after.levelmap_min, after.levelmap_max)),
            ("spawns", before.spawns == after.spawns),
            ("containers", before.containers == after.containers),
            ("battery_spawners", before.battery_spawners == after.battery_spawners),
            ("stations", before.stations == stripped.stations),
            ("zones", before.zones == after.zones),
            ("anomalies", before.anomalies == after.anomalies),
            ("artefact_cores", before.artefact_cores == after.artefact_cores),
            ("libraries", before.libraries == after.libraries),
            ("placements", before.placements == after.placements),
            ("bullet", before.bullet == after.bullet),
            ("every station has its draw", after.stations.iter().all(|s| s.draw.is_some())),
            ("grid inputs", after.grid_inputs_digest() == before.grid_inputs_digest()),
        ]
        .into_iter()
        .filter(|&(_, same)| !same)
        .map(|(what, _)| what)
        .collect();
        let draws: Vec<_> = after.stations.iter().filter_map(|s| s.draw.as_ref()).map(|d| (d.weight, d.spawners.len())).collect();
        if differ.is_empty() {
            eprintln!("{name:?}: same map; stations (weight, spawners) {draws:?}");
        } else {
            eprintln!("{name:?}: DIFFERS in {differ:?}");
            failed.push(name.clone());
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
