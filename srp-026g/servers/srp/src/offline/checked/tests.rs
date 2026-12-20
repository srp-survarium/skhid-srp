use super::*;

/// The updater's own samples: its tests read and write the same files.
const BASE: &str = include_str!("../../../../../../client/updater/logic/tests/data/updater_skhid.base.checked");
const PATCHES: &str = include_str!("../../../../../../client/updater/logic/tests/data/updater_skhid.patches.checked");

const PATCH_97: Identity = Identity {
    size: 623_090_127,
    written: 134_417_540_899_979_494,
    volume: 2_520_205_553,
    index: 1_688_849_865_810_949,
};
const HASHED_97: u64 = 134_417_540_920_052_695;
const NAME_97: &str = "resources.db.patch_97";

fn samples() -> Checked {
    Checked::parse(BASE, PATCHES)
}

fn sha(text: &str) -> [u8; 32] {
    sha256_of(text).expect("64 hex digits")
}

#[test]
fn a_new_patch_does_not_read_an_unchanged_archive_or_extend_its_expiry() {
    let checked = samples();
    let old = checked.0[NAME_97];
    let db = checked.0[RESOURCES_DB];
    let text = host_text(&BTreeMap::from([(RESOURCES_DB.to_owned(), db), (NAME_97.to_owned(), old)]));
    let local = Checked(file_rows(&text, HOST_HEADER).unwrap());
    assert_eq!(local.0[RESOURCES_DB], db);
    let at = HASHED_97 + WEEK - 1;
    let kept = local.read_or_hash(NAME_97, PATCH_97, at, || panic!("read unchanged patch")).unwrap();
    assert_eq!(kept, old);
    let read = || Ok([42; 32]);
    let changed = Identity { index: PATCH_97.index + 1, ..PATCH_97 };
    for (name, identity, now) in [
        ("resources.db.patch_98", PATCH_97, at),
        (NAME_97, changed, at),
        (NAME_97, PATCH_97, at + 1),
        (NAME_97, PATCH_97, HASHED_97 - 1),
    ] {
        let fresh = local.read_or_hash(name, identity, now, read).unwrap();
        assert_eq!(fresh, Row { sha256: [42; 32], identity, hashed: now });
    }
    assert!(local.read_or_hash(NAME_97, changed, at, || Err("read failed".to_owned())).is_err());
    assert!(file_rows(text.trim_end_matches("end\n"), HOST_HEADER).is_none());
    assert!(file_rows(&text.replace(NAME_97, RESOURCES_DB), HOST_HEADER).is_none());
    assert!(file_rows(&text.replace(NAME_97, "unrelated"), HOST_HEADER).is_none());
    assert!(file_rows(&format!("{text}extra"), HOST_HEADER).is_none());
    assert!(patch_rows(&text).is_none());
}

#[test]
fn the_updaters_records_are_read() {
    let checked = samples();
    assert_eq!(checked.0.len(), 3);
    let base = &checked.0[RESOURCES_DB];
    assert_eq!(base.sha256, sha("cae662172fd450bb0cd710a769079c05bfc5d8e35efa6576edc7d0377afdd4a2"));
    assert_eq!(
        (base.identity, base.hashed),
        (
            Identity {
                size: 17_686_051_888,
                written: 134_416_664_248_532_046,
                volume: 2_520_205_553,
                index: 1_407_374_889_100_294
            },
            134_416_665_184_827_906
        )
    );
    assert_eq!(
        checked.sum(NAME_97, &PATCH_97, HASHED_97 + SECOND),
        Some(KnownSum {
            size: 623_090_127,
            sha256: sha("d6d824abba4afde81129c71dea75b8100e96338da5f416d2f69088f1960cb091")
        })
    );
    let last = &checked.0["resources.db.patch_108"];
    assert_eq!((last.identity.volume, last.identity.index), (u32::MAX, u64::MAX));
    // As Windows' line ends have it, which is how the updater writes them.
    let crlf = |text: &str| text.replace("\r\n", "\n").replace('\n', "\r\n");
    assert_eq!(Checked::parse(&crlf(BASE), &crlf(PATCHES)), checked);
}

/// The rule is the updater's: size, time, volume and index as they were, hashed less than a week ago, not after now.
#[test]
fn a_file_that_is_not_as_it_was_hashed_has_no_sum() {
    let checked = samples();
    let now = HASHED_97 + SECOND;
    for changed in [
        Identity { size: PATCH_97.size + 1, ..PATCH_97 },
        Identity { written: PATCH_97.written + 1, ..PATCH_97 },
        Identity { volume: PATCH_97.volume + 1, ..PATCH_97 },
        Identity { index: PATCH_97.index + 1, ..PATCH_97 },
    ] {
        assert_eq!(checked.sum(NAME_97, &changed, now), None, "{changed:?}");
    }
    assert_eq!(checked.sum("resources.db.patch_98", &PATCH_97, now), None, "no row");
    assert_eq!(checked.sum(RESOURCES_DB, &PATCH_97, now), None, "another file's row");
    assert!(checked.sum(NAME_97, &PATCH_97, HASHED_97).is_some());
    assert!(checked.sum(NAME_97, &PATCH_97, HASHED_97 + WEEK - 1).is_some());
    assert_eq!(checked.sum(NAME_97, &PATCH_97, HASHED_97 + WEEK), None, "a week old");
    assert_eq!(checked.sum(NAME_97, &PATCH_97, HASHED_97 - 1), None, "a clock set back");
    assert_eq!(checked.sum(NAME_97, &PATCH_97, 0), None, "no clock");
}

/// A file system that gives no index or no time cannot tell a file: never a sum, even for a row that says the same.
#[test]
fn a_file_windows_cannot_tell_has_no_sum() {
    for (index, written) in [("0", "5"), ("5", "0")] {
        let text = format!("{BASE_HEADER}{} 9 {written} 1 {index} 100\n", "ab".repeat(32));
        let checked = Checked::parse(&text, "");
        let row = checked.0[RESOURCES_DB];
        assert_eq!(checked.sum(RESOURCES_DB, &row.identity, 101), None, "{text}");
    }
}

#[test]
fn a_record_that_cannot_be_read_whole_has_no_row() {
    let base = BASE.trim_end();
    for bad in [
        String::new(),
        base.replace("checked 1", "checked 2"),
        format!("{base} 5"),
        base.rsplit_once(' ').unwrap().0.to_owned(),
        base.replace(" 17686051888 ", " -1 "),
        base.replace(" 17686051888 ", "  17686051888 "),
        base.replace(" 17686051888 ", " 99999999999999999999 "),
        base.replace(" 2520205553 ", " 4294967296 "),
        format!("{base}\n{base}"),
        base.replacen("checked 1 ", "checked 1 0", 1),
    ] {
        assert_eq!(Checked::parse(&bad, ""), Checked::default(), "{bad:?}");
    }
    let good = PATCHES.replace("\r\n", "\n");
    let line = good.lines().nth(1).unwrap();
    for bad in [
        String::new(),
        good.replace("checked 1", "checked 2"),
        good.replace("end\n", ""),
        good.replace("end\n", &format!("{line}\nend\n")),
        good.replace(line, &format!("{line} 5")),
        good.replace(line, &line.replacen("file ", "region ", 1)),
        good.replace("patch_97", "patch_097"),
        good.replace("patch_97", "patch_256"),
        good.replace("resources.db.patch_97", "resources.db"),
        good.replace(" 623090127 ", " 62309012x "),
        good.replace(line, &line.replacen("patch_97 ", "patch_97 g", 1)),
    ] {
        assert_eq!(Checked::parse("", &bad), Checked::default(), "{bad:?}");
    }
    // One record that cannot be read says nothing of the other.
    assert_eq!(Checked::parse(BASE, "").0.len(), 1);
    assert_eq!(Checked::parse("", PATCHES).0.len(), 2);
    assert_eq!(Checked::read(Path::new("no/such/folder")), Checked::default());
}

/// Its clock is the one the rows are in: past the samples' hashes, and not by thousands of years.
#[test]
fn now_is_windows_time() {
    let now = now();
    assert!((HASHED_97..HASHED_97 + 1000 * 365 * 24 * 3600 * SECOND).contains(&now), "{now}");
}

/// The same bytes with the updater's sums as by hashing, on a real game folder (`SRP_TEST_GAME`: its archives and, in
/// `binaries/x86`, the updater's records), with the seconds and the bytes read of each. Away from Windows a file has no
/// volume and no index: here the row's own stand in for them, and the file must have the row's size and time.
#[test]
#[ignore = "needs a game folder with the updater's records (SRP_TEST_GAME)"]
fn the_updaters_sums_give_the_same_game_data_as_hashing() {
    use super::super::{Folders, game_data_of};
    let read_so_far = || {
        let io = fs::read_to_string("/proc/self/io").unwrap_or_default();
        let value = |name: &str| io.lines().find_map(|line| line.strip_prefix(name)?.trim().parse::<u64>().ok());
        (value("rchar:").unwrap_or(0), value("syscr:").unwrap_or(0))
    };
    let folders = Folders::of_game(std::env::var_os("SRP_TEST_GAME").expect("SRP_TEST_GAME").into());
    let (db, patches) = resources_db::server::archives_in(&folders.game).unwrap();
    let checked = Checked::read(&folders.updater());
    let known = |path: &Path| {
        let name = path.file_name()?.to_str()?;
        let row = checked.0.get(name).unwrap_or_else(|| panic!("{name}: no row"));
        let file = fs::metadata(path).unwrap();
        let written = file.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_nanos() / 100;
        let identity = Identity {
            size: file.len(),
            written: UNIX_EPOCH_IN_WINDOWS_TIME + u64::try_from(written).unwrap(),
            ..row.identity
        };
        let sum = checked.sum(name, &identity, now());
        assert!(sum.is_some(), "{name}: not as it was hashed: {identity:?}, {row:?}");
        sum
    };
    let timed = |what: &str, known: &resources_db::server::KnownSums<'_>| {
        let (before, started) = (read_so_far(), std::time::Instant::now());
        let bytes = game_data_of(&db, &patches, known).unwrap();
        let after = read_so_far();
        println!(
            "{what}: {} bytes made in {:?}; {} bytes read in {} reads",
            bytes.len(),
            started.elapsed(),
            after.0 - before.0,
            after.1 - before.1
        );
        bytes
    };
    let quick = timed("the updater's sums", &known);
    let hashed = timed("by hashing", &|_| None);
    assert!(quick == hashed, "the two differ");
}
