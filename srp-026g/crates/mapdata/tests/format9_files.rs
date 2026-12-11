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
    for name in &names {
        let before = MapData::from_bytes(&std::fs::read(old.join(name)).unwrap()).unwrap();
        let after = MapData::from_bytes(&std::fs::read(new.join(name)).unwrap()).unwrap_or_else(|e| panic!("{name:?}: {e}"));
        assert!(after.stations.iter().all(|s| s.draw.is_some()), "{name:?}: a station without its draw");
        assert_eq!(after.grid_inputs_digest(), before.grid_inputs_digest(), "{name:?}: the grid inputs");
        let mut stripped = after.clone();
        stripped.stations.iter_mut().for_each(|s| s.draw = None);
        assert!(stripped == before, "{name:?}: the map is not the old one but for the stations' draw");
        let draws: Vec<_> = after.stations.iter().filter_map(|s| s.draw.as_ref()).map(|d| (d.weight, d.spawners.len())).collect();
        eprintln!("{name:?}: same map; stations (weight, spawners) {draws:?}");
    }
}
