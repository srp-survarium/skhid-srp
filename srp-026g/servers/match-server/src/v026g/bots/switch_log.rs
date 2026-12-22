//! What the bots of a match run on, for the logs: the data files they read (with a SHA-256 prefix, so a file that was
//! swapped or is missing shows at once), and the environment switches that are read once (`SRP_BOT_KIT`,
//! `SRP_BOT_UPGRADES`). The tuning's switches are [`super::tuning::SwitchReport`]. Logging only: nothing here is read by a
//! decision, and it is called once per match (the server) or once per run (the bench), never per tick.

use sha2::Digest as _;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use super::{grass, leaves, routes};

/// `sha256:` and the first 12 hex digits of the SHA-256 of `bytes`.
pub(super) fn bytes_sha(bytes: &[u8]) -> String {
    let digest = sha2::Sha256::digest(bytes);
    let mut hex = String::with_capacity(12);
    for byte in &digest[..6] {
        let _ = write!(hex, "{byte:02x}");
    }
    format!("sha256:{hex}")
}

/// A file's size and time: while both stay, so do its bytes.
type Stamp = (u64, SystemTime);

/// [`bytes_sha`] of a file, or why it could not be read. Kept while the file's size and time stay: every match asks, on the
/// thread other matches run on, and the leaves alone are 11 MB.
fn sha_prefix(path: &Path) -> String {
    static KEPT: Mutex<BTreeMap<PathBuf, (Stamp, String)>> = Mutex::new(BTreeMap::new());
    let stamp = std::fs::metadata(path).and_then(|meta| Ok((meta.len(), meta.modified()?))).ok();
    if let Some(stamp) = stamp
        && let Ok(kept) = KEPT.lock()
        && let Some((of, sha)) = kept.get(path)
        && *of == stamp
    {
        return sha.clone();
    }
    match std::fs::read(path) {
        Ok(bytes) => {
            let sha = bytes_sha(&bytes);
            if let (Some(stamp), Ok(mut kept)) = (stamp, KEPT.lock()) {
                kept.insert(path.to_owned(), (stamp, sha.clone()));
            }
            sha
        }
        Err(why) => format!("unreadable ({why})"),
    }
}

/// `name=path sha256:...`, `name=none` or `name=off`.
fn file(name: &str, path: Option<&Path>, off: bool) -> String {
    match path {
        Some(path) => format!("{name}={} {}", path.display(), sha_prefix(path)),
        None if off => format!("{name}=off"),
        None => format!("{name}=none"),
    }
}

/// The mapdata folder: its path, how many `.mapdata` files, and a digest of their names and sizes.
fn mapdata(dir: Option<&Path>) -> String {
    let Some(dir) = dir else { return "mapdata=none".to_owned() };
    let mut files: Vec<(String, u64)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.ends_with(".mapdata").then(|| (name, entry.metadata().map_or(0, |m| m.len())))
        })
        .collect();
    files.sort();
    let mut listing = String::new();
    let mut formats = std::collections::BTreeMap::<String, usize>::new();
    for (name, size) in &files {
        let _ = writeln!(listing, "{name} {size}");
        let version = mapdata::format::file_version(&dir.join(name)).map_or_else(|_| "unreadable".to_owned(), |v| v.to_string());
        *formats.entry(version).or_default() += 1;
    }
    let formats: Vec<String> = formats.iter().map(|(version, n)| format!("{version}x{n}")).collect();
    format!(
        "mapdata={} ({} files, format {}, names+sizes {})",
        dir.display(),
        files.len(),
        if formats.is_empty() { "none".to_owned() } else { formats.join(",") },
        bytes_sha(listing.as_bytes())
    )
}

/// The line `data files: ...` of a match: the tuning part ([`super::tuning::LoadedTuning::data_line`] for a server), the routes table, the leaves and
/// the grass files, and the mapdata folder. The arguments are the variables and the folder the bots read them from
/// (`SRP_BOT_ROUTES`, `SRP_BOT_LEAVES`, `SRP_BOT_GRASS`).
pub(crate) fn data_files(
    tuning: &str,
    routes_var: Option<&OsStr>,
    leaves_var: Option<&OsStr>,
    grass_var: Option<&OsStr>,
    mapdata_dir: Option<&Path>,
) -> String {
    let routes = match routes::Source::choose(routes_var, mapdata_dir) {
        routes::Source::Set(path) | routes::Source::Default(path) => file("routes", Some(&path), false),
        routes::Source::Off => file("routes", None, true),
        routes::Source::Missing => file("routes", None, false),
    };
    let leaves = match leaves::Source::choose(leaves_var, mapdata_dir) {
        leaves::Source::Set(path) | leaves::Source::Default(path) => file("leaves", Some(&path), false),
        leaves::Source::None => file("leaves", None, false),
    };
    let grass = match grass::Source::choose_file(grass_var, mapdata_dir, grass::DEFAULT_FILE) {
        grass::Source::Set(path) | grass::Source::Default(path) => file("grass", Some(&path), false),
        grass::Source::None => file("grass", None, false),
    };
    format!("data files: {tuning}; {routes}; {leaves}; {grass}; {}", mapdata(mapdata_dir))
}

/// The line `env switches: ...`: the switches the lobby and the loadouts read once from the environment. Their reading
/// (`loadouts::new_kit`, `upgrades_on`) is the one the bots use, so this is what they run on.
pub(crate) fn env_switches() -> String {
    let onoff = |on: bool| if on { "on" } else { "off" };
    format!(
        "env switches: SRP_BOT_KIT={} SRP_BOT_UPGRADES={}",
        onoff(survarium::v026g::loadouts::new_kit()),
        onoff(survarium::v026g::loadouts::upgrades_on())
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v026g::bots::tuning::LoadedTuning;

    /// The line names every file the bots read, with a hash for a file that is there and a word for one that is not.
    #[test]
    fn the_data_line_names_each_file_with_a_hash_or_a_word() {
        let dir = std::env::temp_dir().join(format!("srp-switch-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("level_01_day_2.mapdata"), b"map").unwrap();
        std::fs::write(dir.join("bot-routes.json"), b"{}").unwrap();
        let line = data_files(&LoadedTuning::default().data_line(), None, None, None, Some(&dir));
        assert!(line.starts_with("data files: tuning=defaults; routes="), "{line}");
        assert!(line.contains("bot-routes.json sha256:"), "{line}");
        assert!(line.contains("leaves=none; grass=none;"), "{line}");
        assert!(line.contains("(1 files, format unreadablex1, names+sizes sha256:"), "{line}");
        let off = data_files("tuning=defaults", Some(OsStr::new("off")), Some(OsStr::new("off")), None, Some(&dir));
        assert!(off.contains("routes=off; leaves=none"), "{off}");
        let tuning = dir.join("tuning.json");
        std::fs::write(&tuning, b"{}").unwrap();
        let with = data_files(&LoadedTuning::from_file(&tuning).unwrap().data_line(), None, None, None, None);
        assert!(with.contains("tuning=") && with.contains("tuning.json sha256:") && with.contains("mapdata=none"), "{with}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file's hash is kept from match to match, but not past a change of the file.
    #[test]
    fn a_changed_file_is_hashed_again() {
        let path = std::env::temp_dir().join(format!("srp-switch-log-sha-{}", std::process::id()));
        std::fs::write(&path, b"one").unwrap();
        assert_eq!((sha_prefix(&path), sha_prefix(&path)), (bytes_sha(b"one"), bytes_sha(b"one")));
        std::fs::write(&path, b"three").unwrap();
        assert_eq!(sha_prefix(&path), bytes_sha(b"three"));
        std::fs::remove_file(&path).unwrap();
        assert!(sha_prefix(&path).starts_with("unreadable"));
    }

    /// The mapdata part names the format of the files, so a run on an old dump shows in the header.
    #[test]
    fn the_mapdata_part_names_the_format_of_the_files() {
        let dir = std::env::temp_dir().join(format!("srp-switch-log-formats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(mapdata(Some(&dir)).contains("(0 files, format none,"), "{}", mapdata(Some(&dir)));
        let bytes = mapdata::MapData::default().to_bytes();
        std::fs::write(dir.join("level_01_day_2.mapdata"), &bytes).unwrap();
        std::fs::write(dir.join("level_01_day_3.mapdata"), &bytes).unwrap();
        let mut old = bytes.clone();
        old[8..12].copy_from_slice(&4u32.to_le_bytes());
        std::fs::write(dir.join("level_01_day_4.mapdata"), &old).unwrap();
        let line = mapdata(Some(&dir));
        // A map without the game's shapes is written in the version before them.
        let current = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        assert!(line.contains(&format!("(3 files, format 4x1,{current}x2, names+sizes")), "{line}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_file_says_why() {
        assert!(sha_prefix(Path::new("/no/such/file")).starts_with("unreadable ("));
    }
}
