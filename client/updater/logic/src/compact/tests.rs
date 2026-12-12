use super::*;

impl Read<()> for Vec<u8> {
    fn size(&mut self) -> Result<u64, ()> {
        Ok(self.len() as u64)
    }

    fn read_at(&mut self, at: u64, into: &mut [u8]) -> Result<(), ()> {
        let at = at as usize;
        into.copy_from_slice(self.get(at..at + into.len()).ok_or(())?);
        Ok(())
    }
}

impl Write<()> for Vec<u8> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), ()> {
        self.extend_from_slice(bytes);
        Ok(())
    }
}

fn crc(bytes: &[u8]) -> u32 {
    let mut crc = Crc::default();
    crc.update(bytes);
    crc.finish()
}

/// An archive of `files` and `empty` folders: this writer's, of bytes laid
/// end to end.
fn archive(files: &[(&str, &[u8])], empty: &[&str]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut listing = Listing::default();
    for (path, content) in files {
        listing.files.push((
            (*path).into(),
            Blob {
                offset: bytes.len() as u64,
                size: content.len() as u32,
                crc: crc(content),
            },
        ));
        bytes.extend_from_slice(content);
    }
    listing.empty_folders = empty.iter().map(|path| (*path).into()).collect();
    written(&plan(vec![listing], &LeaveOut::default()).unwrap(), vec![bytes]).unwrap()
}

fn written(plan: &Plan, mut sources: Vec<Vec<u8>>) -> Result<Vec<u8>, Error<()>> {
    let mut sources: Vec<&mut dyn Read<()>> = sources.iter_mut().map(|source| source as &mut dyn Read<()>).collect();
    let mut out = Vec::new();
    plan.write(&mut sources, &mut out, |_| true)?;
    assert_eq!(out.len() as u64, plan.size);
    Ok(out)
}

fn compact(sources: Vec<Vec<u8>>) -> Result<Vec<u8>, Error<()>> {
    let mut listings = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        listings.push(list(index, &mut source.clone())?);
    }
    written(&plan(listings, &LeaveOut::default()).map_err(Error::Whole)?, sources)
}

/// Every file of `bytes` with its content, and its empty folders.
fn read(bytes: &[u8]) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
    let mut listing = list::<()>(0, &mut bytes.to_vec()).unwrap();
    listing.files.sort_by(|a, b| a.0.cmp(&b.0));
    listing.empty_folders.sort();
    let files = listing
        .files
        .into_iter()
        .map(|(path, blob)| {
            let content = bytes[blob.offset as usize..][..blob.size as usize].to_vec();
            assert_eq!(crc(&content), blob.crc, "{path}");
            (path, content)
        })
        .collect();
    (files, listing.empty_folders)
}

fn offset_of(bytes: &[u8], path: &str) -> u64 {
    let listing = list::<()>(0, &mut bytes.to_vec()).unwrap();
    listing.files.iter().find(|(seen, _)| seen == path).unwrap().1.offset
}

fn owned(files: &[(&str, &[u8])]) -> Vec<(String, Vec<u8>)> {
    files.iter().map(|(path, content)| ((*path).into(), content.to_vec())).collect()
}

/// `resources-db`'s fixture: five files packed by resource-porter's packer,
/// with the engine's checksums in its table.
const FIXTURE: &[u8] = include_bytes!("../../../../../srp-026g/crates/resources-db/tests/fixture.db");

#[test]
fn another_packers_archive_reads_and_its_checksums_are_the_engines() {
    // `read` checks each file's bytes against the table's CRC-32.
    let (files, empty) = read(FIXTURE);
    assert_eq!(
        files,
        owned(&[
            ("gameplay/first.txt", b"first file\n"),
            ("gameplay/items/big.bin", &[b'x'; 5000]),
            ("gameplay/items/item.options", b"an item\n"),
            ("gameplay/items/same_bytes.options", b"an item\n"),
            ("projects/level_01/day/client_project", b""),
        ])
    );
    assert!(empty.is_empty());
    assert_eq!(crc(b""), 0);
    // Written again: the same files, the two equal ones stored once.
    let one = compact(vec![FIXTURE.to_vec()]).unwrap();
    assert_eq!(read(&one).0, files);
    assert_eq!(
        offset_of(&one, "gameplay/items/item.options"),
        offset_of(&one, "gameplay/items/same_bytes.options")
    );
}

#[test]
fn an_archive_reads_back_with_its_empty_folders() {
    let files: &[(&str, &[u8])] = &[
        ("gameplay/items/a.options", b"an item"),
        ("gameplay/first.txt", b"first"),
        ("startup.cfg", b""),
        ("ab/x", b"in ab"),
        ("ab.c", b"beside ab"),
    ];
    let bytes = archive(files, &["projects/empty", "gameplay/items/none"]);
    let (seen, empty) = read(&bytes);
    let mut want = owned(files);
    want.sort();
    assert_eq!(seen, want);
    assert_eq!(empty, ["gameplay/items/none", "projects/empty"]);
    assert_eq!(&bytes[..14], b"little-endian\0");
    // The files' bytes start on a 2048-byte boundary, after the table and
    // 256 bytes of signature room.
    let table = u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize;
    let origin = (24 + table + 256).div_ceil(2048) * 2048;
    assert_eq!(offset_of(&bytes, "startup.cfg"), origin as u64);
    assert!(bytes[24 + table..origin].iter().all(|&byte| byte == 0));
}

#[test]
fn a_later_archive_wins_and_what_no_path_leads_to_is_left_out() {
    let db = archive(&[("a", b"stock a"), ("b", &[7; 5000]), ("c", b"stock c")], &[]);
    let first = archive(&[("b", b"first b"), ("d/e", b"new")], &[]);
    let second = archive(&[("b", b"second b"), ("c", b"second c")], &[]);
    let one = compact(vec![db.clone(), first.clone(), second.clone()]).unwrap();
    let (seen, _) = read(&one);
    assert_eq!(
        seen,
        owned(&[("a", b"stock a"), ("b", b"second b"), ("c", b"second c"), ("d/e", b"new")])
    );
    // The 5000 bytes of the stock `b` are gone.
    assert!(one.len() < db.len());
    // The same sources give the same bytes.
    assert_eq!(one, compact(vec![db, first, second]).unwrap());
}

#[test]
fn what_the_release_drops_is_left_out_and_a_rule_must_cover_a_path() {
    let db = archive(
        &[("maps/old/a", &[1; 3000]), ("maps/old x", b"kept too"), ("maps/older", b"kept"), ("x", b"x")],
        &["maps/old/empty"],
    );
    let patch = archive(&[("maps/old/b", b"b"), ("y", b"y")], &[]);
    let listings = || vec![list::<()>(0, &mut db.clone()).unwrap(), list(1, &mut patch.clone()).unwrap()];
    let rules = |rules: &[&str]| LeaveOut::new(rules.iter().map(|rule| String::from(*rule)).collect()).unwrap();
    let plan = plan(listings(), &rules(&["maps/old/", "y"])).unwrap();
    let one = written(&plan, vec![db.clone(), patch.clone()]).unwrap();
    let (seen, empty) = read(&one);
    assert_eq!(seen, owned(&[("maps/old x", b"kept too"), ("maps/older", b"kept"), ("x", b"x")]));
    assert!(empty.is_empty());
    assert!(one.len() < db.len());
    // A rule that covers nothing; a folder rule that names a file; a path
    // rule that names a folder: no archive.
    for idle in ["maps/gone/", "x/", "maps/ol/", "maps/old"] {
        assert!(super::plan(listings(), &rules(&[idle])).is_err(), "{idle}");
    }
    // An empty folder alone is covered.
    assert!(super::plan(listings(), &rules(&["maps/old/empty/"])).is_ok());
    for bad in ["", "/", "a//b", "a/../b", "../a", "a\\b", "a/\n"] {
        assert!(LeaveOut::new(vec![bad.into()]).is_err(), "{bad:?}");
    }
    assert!(LeaveOut::new(vec!["a/".into(), "a/".into()]).is_err());
    let leave = rules(&["a/b/", "c"]);
    assert!(leave.covers("a/b") && leave.covers("a/b/c/d") && leave.covers("c"));
    assert!(!leave.covers("a/bc") && !leave.covers("a/b c") && !leave.covers("c/d") && !leave.covers("a"));
}

/// The bytes this writer gives are a base's: a player's updater must make
/// the file a release recorded, of the same archives, for as long as
/// folders on those archives exist. A change that moves this checksum
/// makes every such folder download its base instead (17 GB): it goes
/// only with a new base (`release/build-base`), never alone.
#[test]
fn the_bytes_written_are_pinned() {
    let db = archive(
        &[("gameplay/a.options", b"stock a"), ("models/gun/mesh", &[7; 5000]), ("startup.cfg", b"")],
        &["projects/empty"],
    );
    let first = archive(&[("gameplay/a.options", b"first a"), ("models/gun_camo/mesh", &[7; 5000])], &[]);
    let second = archive(&[("gameplay/a.options", b"second a"), ("textures/new.dds", b"added")], &[]);
    let one = compact(vec![db, first, second]).unwrap();
    let hex = crate::sha256::to_hex(&crate::sha256::digest(&one));
    assert_eq!(
        (one.len(), core::str::from_utf8(&hex).unwrap()),
        (9109, "65e3a5197109b086064e962ef6b0fe58faf69c9ca4a7a7b68bbcba2d6c6458ed")
    );
}

#[test]
fn equal_files_are_stored_once_and_bytes_are_in_the_order_read() {
    let db = archive(&[("z/late", b"shared bytes"), ("a/early", b"only here")], &[]);
    let patch = archive(&[("copy", b"shared bytes"), ("m", b"patch file")], &[]);
    let listings = vec![list::<()>(0, &mut db.clone()).unwrap(), list(1, &mut patch.clone()).unwrap()];
    let plan = plan(listings, &LeaveOut::default()).unwrap();
    assert_eq!((plan.files, plan.stored), (4, 3));
    let one = written(&plan, vec![db.clone(), patch]).unwrap();
    assert_eq!(offset_of(&one, "copy"), offset_of(&one, "z/late"));
    // The db's bytes first, in the db's order (`z/late` was written first
    // there), then the patch's.
    assert!(offset_of(&one, "z/late") < offset_of(&one, "a/early"));
    assert!(offset_of(&one, "a/early") < offset_of(&one, "m"));
    let (seen, _) = read(&one);
    assert_eq!(
        seen,
        owned(&[("a/early", b"only here"), ("copy", b"shared bytes"), ("m", b"patch file"), ("z/late", b"shared bytes")])
    );
}

/// `bytes` with the file node `name` made a hard link to the node `target`.
fn link(mut bytes: Vec<u8>, name: &str, target: &str) -> Vec<u8> {
    let node = |bytes: &[u8], name: &str| {
        let mut needle = name.as_bytes().to_vec();
        needle.push(0);
        bytes.windows(needle.len()).position(|window| window == needle).unwrap() - NAME - HEADER_SIZE
    };
    let (from, to) = (node(&bytes, name), node(&bytes, target));
    let at = HEADER_SIZE + from;
    bytes[at - LINK_BASE..at].copy_from_slice(&(to as u64).to_le_bytes());
    let flags = u16::from_le_bytes(bytes[at + FLAGS..at + FLAGS + 2].try_into().unwrap()) | HARD_LINK;
    bytes[at + FLAGS..at + FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
    bytes
}

#[test]
fn a_hard_link_is_a_file_or_a_folder_at_its_path() {
    let db = archive(
        &[("real/one", b"one"), ("real/two", b"two"), ("file_link", b"?"), ("folder_link", b"?")],
        &[],
    );
    let db = link(link(db, "file_link", "two"), "folder_link", "real");
    let one = compact(vec![db]).unwrap();
    let (seen, _) = read(&one);
    assert_eq!(
        seen,
        owned(&[
            ("file_link", b"two"),
            ("folder_link/one", b"one"),
            ("folder_link/two", b"two"),
            ("real/one", b"one"),
            ("real/two", b"two"),
        ])
    );
    assert_eq!(offset_of(&one, "file_link"), offset_of(&one, "real/two"));
}

#[test]
fn what_cannot_be_one_archive_is_refused() {
    let db = archive(&[("a/b", b"file")], &[]);
    let file_over_folder = archive(&[("a", b"file")], &[]);
    assert!(matches!(compact(vec![db.clone(), file_over_folder]), Err(Error::Whole(_))));
    let folder_over_file = archive(&[("a/b/c", b"file")], &[]);
    assert!(matches!(compact(vec![db.clone(), folder_over_file]), Err(Error::Whole(_))));
    let empty_over_file = archive(&[("x", b"file")], &["a/b"]);
    assert!(matches!(compact(vec![db.clone(), empty_over_file]), Err(Error::Whole(_))));
    // An empty folder that another archive fills is a folder.
    let filled = archive(&[("x", b"file")], &["a"]);
    assert_eq!(read(&compact(vec![db, filled]).unwrap()).1, Vec::<String>::new());
}

#[test]
fn a_damaged_source_is_an_error_never_a_panic() {
    let db = archive(&[("a/b", b"file one"), ("c", b"file two")], &["d"]);
    assert!(matches!(compact(vec![db[..10].to_vec()]), Err(Error::Source(0, _))));
    assert!(matches!(compact(vec![b"big-endian\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec()]), Err(Error::Source(0, _))));
    // Any one byte of the header and table changed: an error or an
    // archive, and bytes that are not their checksum are an error.
    let table = u32::from_le_bytes(db[20..24].try_into().unwrap()) as usize;
    for at in 0..HEADER_SIZE + table {
        for value in [0, 1, 0x7F, 0xFF] {
            let mut damaged = db.clone();
            damaged[at] = value;
            let _ = compact(vec![db.clone(), damaged]);
        }
    }
    let mut damaged = db.clone();
    *damaged.last_mut().unwrap() ^= 1;
    assert!(matches!(compact(vec![damaged]), Err(Error::Source(0, _))));
    // A file that ends past its archive.
    assert!(matches!(compact(vec![db[..db.len() - 1].to_vec()]), Err(Error::Source(0, _))));
}

#[test]
fn a_stop_stops() {
    let db = archive(&[("a", &[1; 3 << 20])], &[]);
    let plan = plan(vec![list::<()>(0, &mut db.clone()).unwrap()], &LeaveOut::default()).unwrap();
    let mut source = db;
    let mut out = Vec::new();
    let mut calls = 0;
    let result = plan.write(&mut [&mut source as &mut dyn Read<()>], &mut out, |_| {
        calls += 1;
        calls < 3
    });
    assert_eq!(result, Err(Error::Stopped));
    assert!((out.len() as u64) < plan.size);
}
