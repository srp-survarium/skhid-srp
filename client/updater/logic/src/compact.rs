//! One `resources.db` of the game's archives: what the game sees when it
//! mounts `resources.db` and then each `resources.db.patch_<n>` over it, as
//! a single archive (`client/updater/README.md`, "The base").
//!
//! This is the one writer of that archive. The release runs it over the
//! archives it has (`skhid-compact`, `release/build-base`), checks the
//! result file by file with its own reader (`srp-game-data same`) and
//! records its SHA-256; a player's updater runs it over the same archives
//! in the player's folder and takes the result only when it has that
//! SHA-256. So the bytes depend on nothing but the archives' tables and
//! the files' bytes: no time, no order of a folder listing, no setting.
//!
//! **What is kept.** For each path the file of the last archive that has
//! one (a later patch's file replaces an earlier one's, new files are
//! added, folders merge), and every empty folder. A file reached through
//! a hard link (0.26g's archive has 19 512) is a file at the link's path.
//! A file no path leads to any more (replaced by a later patch) is left
//! out: that is what makes the result smaller than its sources. So is
//! what the release says no game loads any more ([`LeaveOut`]: the
//! `drop` rows of `release/content.tsv`, recorded with the base).
//!
//! **Bytes stored once.** Files of one size and one checksum (the table's
//! CRC-32) are written once, and each of their nodes names that place.
//! The game's own archive does the same (2 099 places shared by 11 513 of
//! its plain file nodes: its shaders), and its reader takes a node's
//! offset and size as they are. Two different files of one size and
//! CRC-32 would be merged wrongly: the release's check reads every path
//! back and refuses that archive, so no player is ever given its SHA-256.
//!
//! **The layout.** The header, the table (the mount root, then each
//! folder's children in name order, depth first, as `resources-db`'s
//! writer: a node's `m_parent` is the start of its folder's class, which
//! the engine follows), 256 zero bytes where 0.26g's mounter reads a
//! signature, zeros to the next 2048 bytes, then the files' bytes in the
//! order they are read: archive after archive, each from its start to its
//! end. So a disk reads each source once, forwards, and writes the result
//! forwards. An empty file names the start of the bytes.

use alloc::collections::{BTreeMap, BTreeSet};
use core::ops::Bound;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

/// The header: `"little-endian"`, the node count, the table's size.
const HEADER_SIZE: usize = 24;
const ENDIAN: &[u8; 14] = b"little-endian\0";
/// The longest path the game looks up: its 260-char path string with its
/// NUL, less `resources/` before it.
pub const MAX_PATH: usize = 249;

const FOLDER: u16 = 1 << 0;
const ARCHIVE: u16 = 1 << 2;
const MOUNT_ROOT: u16 = 1 << 3;
const HARD_LINK: u16 = 1 << 9;
/// Compressed, inlined, soft link, erased, external table: 0.26g's
/// archives have none, and none is written.
const NOT_READ: u16 = (1 << 4) | (1 << 6) | (1 << 8) | (1 << 11) | (1 << 12);

// `base_node`, from where a node pointer points.
const NEXT: usize = 24;
const PARENT: usize = 32;
const FLAGS: usize = 48;
const NAME: usize = 51;
const BASE_NODE: usize = 56;
/// Where `base_node` is in a folder's class, a file's and a hard link's.
const FOLDER_BASE: usize = 16;
const FILE_BASE: usize = 24;
const LINK_BASE: usize = 8;
/// The mount root: its folder's pointer, its mount type (2: an archive),
/// its first child, its `base_node`, its name field.
const ROOT_NODE: usize = 64;
const MOUNT_TYPE: usize = 92;
const MOUNT_TYPE_ARCHIVE: u32 = 2;
const ROOT_FIRST_CHILD: usize = 936;
const ROOT_BASE: usize = ROOT_FIRST_CHILD + FOLDER_BASE;
const ROOT_NAME: usize = 260;
const NODE_ALIGN: usize = 8;
const SIGNATURE_SIZE: usize = 256;
const DATA_ALIGN: usize = 2048;
/// The bytes read and written at a time.
const CHUNK: usize = 1 << 20;

/// An archive to read: a file.
pub trait Read<E> {
    fn size(&mut self) -> Result<u64, E>;
    /// Fills `into` with the bytes from `at` on.
    fn read_at(&mut self, at: u64, into: &mut [u8]) -> Result<(), E>;
}

/// Where the archive is written, from its first byte to its last.
pub trait Write<E> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), E>;
}

/// Why there is no archive.
#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// The source of this index cannot be read.
    Read(usize, E),
    Write(E),
    /// The source of this index is not an archive this writer reads, or
    /// its bytes are not what its table says.
    Source(usize, String),
    /// The sources cannot be one archive.
    Whole(String),
    /// `go_on` said to stop.
    Stopped,
}

/// The engine's CRC-32 of each file in the table: polynomial 0x04C11DB7,
/// reflected input, the result bit-reversed, no final xor.
#[derive(Clone, Copy, Default)]
struct Crc(u32);

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut value = 0;
    while value < 256 {
        let mut crc = value as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            bit += 1;
        }
        table[value] = crc;
        value += 1;
    }
    table
};

impl Crc {
    fn update(&mut self, data: &[u8]) {
        for &byte in data {
            self.0 = (self.0 >> 8) ^ CRC_TABLE[((self.0 ^ u32::from(byte)) & 0xFF) as usize];
        }
    }

    fn finish(self) -> u32 {
        self.0.reverse_bits()
    }
}

/// A file as a source's table has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Blob {
    offset: u64,
    size: u32,
    crc: u32,
}

/// The files and the empty folders of one source, by path.
#[derive(Debug, Default)]
pub struct Listing {
    files: Vec<(String, Blob)>,
    empty_folders: Vec<String>,
}

/// A table, read with bounds checks.
struct Table<'a>(&'a [u8]);

impl Table<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Result<[u8; N], String> {
        at.checked_add(N)
            .and_then(|end| self.0.get(at..end))
            .map(|bytes| bytes.try_into().expect("N bytes"))
            .ok_or_else(|| format!("a field at {at} is outside the table"))
    }

    fn u16(&self, at: usize) -> Result<u16, String> {
        self.bytes(at).map(u16::from_le_bytes)
    }

    fn u32(&self, at: usize) -> Result<u32, String> {
        self.bytes(at).map(u32::from_le_bytes)
    }

    fn u64(&self, at: usize) -> Result<u64, String> {
        self.bytes(at).map(u64::from_le_bytes)
    }

    /// A node pointer: a `base_node` in the table, or 0 for none.
    fn pointer(&self, at: usize) -> Result<usize, String> {
        let value = self.u64(at)?;
        usize::try_from(value)
            .ok()
            .filter(|&pointer| pointer < self.0.len())
            .ok_or_else(|| format!("the node pointer at {at} ({value}) leaves the table"))
    }

    fn name(&self, base: usize) -> Result<&str, String> {
        let rest = self
            .0
            .get(base + NAME..)
            .ok_or_else(|| format!("the name of the node at {base} is outside the table"))?;
        let end = rest
            .iter()
            .position(|&byte| byte == 0)
            .ok_or_else(|| format!("the name of the node at {base} has no end"))?;
        core::str::from_utf8(&rest[..end]).map_err(|_| format!("the name of the node at {base} is not UTF-8"))
    }

    /// A folder's first child (0: none), at the start of its class.
    fn first_child(&self, base: usize) -> Result<usize, String> {
        let at = base
            .checked_sub(FOLDER_BASE)
            .ok_or_else(|| format!("the folder at {base} starts before the table"))?;
        self.pointer(at)
    }
}

/// A folder to walk: its first child, its path, where it is among the
/// folders entered, and whether a hard link led to it.
struct Walk {
    first: usize,
    path: String,
    at: usize,
    linked: bool,
}

/// Every file and empty folder of a table of an archive of `len` bytes.
/// The walk is bounded whatever the table says: the nodes walked are
/// counted (the table's own, and as many again through links), a folder
/// that is in itself is refused, and so is a path longer than the game
/// takes.
fn list_table(table: &[u8], len: u64) -> Result<Listing, String> {
    let table = Table(table);
    let mut root = table.pointer(ROOT_NODE)?;
    if root == 0 {
        root = ROOT_BASE;
    }
    if table.u16(root + FLAGS)? & FOLDER == 0 {
        return Err("the root is not a folder".into());
    }
    let most = table.0.len() / FLAGS + 1;
    let (mut own, mut through_links) = (most, most);
    let mut listing = Listing::default();
    // Each folder entered: its `base_node` and the folder it is in.
    let mut entered: Vec<(usize, Option<usize>)> = vec![(root, None)];
    let mut folders = vec![Walk {
        first: table.first_child(root)?,
        path: String::new(),
        at: 0,
        linked: false,
    }];
    while let Some(folder) = folders.pop() {
        let mut node = folder.first;
        while node != 0 {
            let budget = if folder.linked { &mut through_links } else { &mut own };
            *budget = budget
                .checked_sub(1)
                .ok_or_else(|| String::from("the table's pointers loop"))?;
            let flags = table.u16(node + FLAGS)?;
            let name = table.name(node)?;
            let mut path = String::with_capacity(folder.path.len() + 1 + name.len());
            path.push_str(&folder.path);
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(name);
            if name.is_empty() || name.contains('/') || path.len() > MAX_PATH {
                return Err(format!("{path}: not a path the game takes"));
            }
            if flags & NOT_READ != 0 {
                return Err(format!("{path}: a node of flags {flags:#06x}, which is not read"));
            }
            let (base, flags, link) = if flags & FOLDER == 0 && flags & ARCHIVE != 0 && flags & HARD_LINK != 0 {
                let start = node
                    .checked_sub(LINK_BASE)
                    .ok_or_else(|| format!("{path}: its node starts before the table"))?;
                let target = table.pointer(start)?;
                let target_flags = table.u16(target + FLAGS)?;
                if target_flags & (HARD_LINK | NOT_READ) != 0 || target_flags & ARCHIVE == 0 {
                    return Err(format!("{path} links to a node of flags {target_flags:#06x}"));
                }
                (target, target_flags, true)
            } else {
                (node, flags, false)
            };
            if flags & FOLDER != 0 {
                let mut above = Some(folder.at);
                while let Some(index) = above {
                    if entered[index].0 == base {
                        return Err(format!("{path} is a folder it is in"));
                    }
                    above = entered[index].1;
                }
                match table.first_child(base)? {
                    0 => listing.empty_folders.push(path),
                    first => {
                        entered.push((base, Some(folder.at)));
                        folders.push(Walk {
                            first,
                            path,
                            at: entered.len() - 1,
                            linked: folder.linked || link,
                        });
                    }
                }
            } else if flags & ARCHIVE != 0 {
                let start = base
                    .checked_sub(FILE_BASE)
                    .ok_or_else(|| format!("{path}: its node starts before the table"))?;
                let blob = Blob {
                    size: table.u32(start)?,
                    offset: table.u64(start + 8)?,
                    crc: table.u32(start + 16)?,
                };
                if blob.offset.checked_add(u64::from(blob.size)).is_none_or(|end| end > len) {
                    return Err(format!("{path}: its bytes end past the end of the archive"));
                }
                listing.files.push((path, blob));
            } else {
                return Err(format!("{path}: a node of flags {flags:#06x}"));
            }
            node = table.pointer(node + NEXT)?;
        }
    }
    Ok(listing)
}

/// The files and empty folders of `source`, the archive of this `index`:
/// its header and table are read, no file's bytes.
pub fn list<E>(index: usize, source: &mut impl Read<E>) -> Result<Listing, Error<E>> {
    let bad = |why: String| Error::Source(index, why);
    let len = source.size().map_err(|error| Error::Read(index, error))?;
    if len < HEADER_SIZE as u64 {
        return Err(bad(format!("{len} bytes, shorter than an archive's header")));
    }
    let mut header = [0; HEADER_SIZE];
    source.read_at(0, &mut header).map_err(|error| Error::Read(index, error))?;
    if &header[..ENDIAN.len()] != ENDIAN {
        return Err(bad("its header does not start \"little-endian\"".into()));
    }
    let size = u32::from_le_bytes(header[20..24].try_into().expect("4 bytes"));
    if HEADER_SIZE as u64 + u64::from(size) > len {
        return Err(bad("the file ends inside its table".into()));
    }
    let mut table = Vec::new();
    table
        .try_reserve_exact(size as usize)
        .map_err(|_| bad(format!("no memory for its table of {size} bytes")))?;
    table.resize(size as usize, 0);
    source
        .read_at(HEADER_SIZE as u64, &mut table)
        .map_err(|error| Error::Read(index, error))?;
    list_table(&table, len).map_err(bad)
}

/// The bytes to copy for one stored file: from which source, where, and
/// the checksum they must have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Copy {
    source: usize,
    blob: Blob,
}

/// A file seen: the last source that has its path, and where its bytes go.
#[derive(Clone, Copy)]
struct Seen {
    source: usize,
    blob: Blob,
    at: u64,
}

enum Kind {
    Folder(BTreeMap<String, usize>),
    /// An index into the files seen.
    File(usize),
}

/// The bytes a node takes in the table: its class's prefix, `base_node` or
/// its name field if that ends later, to the next 8 bytes.
fn node_size(prefix: usize, name_field: usize) -> usize {
    (prefix + BASE_NODE.max(NAME + name_field)).div_ceil(NODE_ALIGN) * NODE_ALIGN
}

struct Tree {
    /// The root is the first.
    nodes: Vec<Kind>,
}

impl Tree {
    /// The folder at `path` (its names), made with every folder above it.
    fn folder(&mut self, path: &str) -> Result<usize, String> {
        let mut at = 0;
        if path.is_empty() {
            return Ok(at);
        }
        for name in path.split('/') {
            let next = self.nodes.len();
            let Kind::Folder(children) = &mut self.nodes[at] else {
                return Err(format!("{path}: a file is in its way"));
            };
            at = match children.get(name) {
                Some(&child) => child,
                None => {
                    children.insert(name.into(), next);
                    self.nodes.push(Kind::Folder(BTreeMap::new()));
                    next
                }
            };
        }
        match self.nodes[at] {
            Kind::Folder(_) => Ok(at),
            Kind::File(_) => Err(format!("{path}: a file and a folder at one path")),
        }
    }

    fn file(&mut self, path: &str, seen: usize) -> Result<(), String> {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let folder = self.folder(folder)?;
        let node = self.nodes.len();
        let Kind::Folder(children) = &mut self.nodes[folder] else {
            unreachable!("folder() gives a folder");
        };
        if children.insert(name.into(), node).is_some() {
            return Err(format!("{path}: a file and a folder at one path"));
        }
        self.nodes.push(Kind::File(seen));
        Ok(())
    }

    fn table_size(&self, folder: usize) -> usize {
        let Kind::Folder(children) = &self.nodes[folder] else {
            return 0;
        };
        children
            .iter()
            .map(|(name, &child)| match &self.nodes[child] {
                Kind::Folder(_) => node_size(FOLDER_BASE, name.len() + 1) + self.table_size(child),
                Kind::File(_) => node_size(FILE_BASE, name.len() + 1),
            })
            .sum()
    }
}

struct TableWriter<'a> {
    tree: &'a Tree,
    seen: &'a [Seen],
    table: Vec<u8>,
    nodes: u32,
}

impl TableWriter<'_> {
    fn put(&mut self, at: usize, bytes: &[u8]) {
        self.table[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// A node at the table's end, in the folder whose class starts at
    /// `parent`: where its `base_node` is.
    fn node(&mut self, prefix: usize, name: &[u8], name_field: usize, flags: u16, parent: usize) -> usize {
        let start = self.table.len();
        self.table.resize(start + node_size(prefix, name_field), 0);
        let base = start + prefix;
        self.put(base + PARENT, &(parent as u64).to_le_bytes());
        self.put(base + FLAGS, &flags.to_le_bytes());
        self.put(base + NAME, name);
        self.nodes += 1;
        base
    }

    /// The children of `folder`, whose class starts at `parent`, in name
    /// order and depth first: the first one's `base_node` (0: none).
    fn children(&mut self, folder: usize, parent: usize) -> usize {
        let tree = self.tree;
        let Kind::Folder(children) = &tree.nodes[folder] else {
            return 0;
        };
        let mut first = 0;
        let mut previous: Option<usize> = None;
        for (name, &child) in children {
            let base = match &tree.nodes[child] {
                Kind::Folder(_) => {
                    let base = self.node(FOLDER_BASE, name.as_bytes(), name.len() + 1, FOLDER | ARCHIVE, parent);
                    let first_child = self.children(child, base - FOLDER_BASE);
                    self.put(base - FOLDER_BASE, &(first_child as u64).to_le_bytes());
                    base
                }
                Kind::File(seen) => {
                    let seen = self.seen[*seen];
                    let base = self.node(FILE_BASE, name.as_bytes(), name.len() + 1, ARCHIVE, parent);
                    let start = base - FILE_BASE;
                    self.put(start, &seen.blob.size.to_le_bytes());
                    self.put(start + 8, &seen.at.to_le_bytes());
                    self.put(start + 16, &seen.blob.crc.to_le_bytes());
                    base
                }
            };
            match previous {
                Some(previous) => self.put(previous + NEXT, &(base as u64).to_le_bytes()),
                None => first = base,
            }
            previous = Some(base);
        }
        first
    }
}

/// What the archive leaves out although a source has it: the `drop` rows
/// of `release/content.tsv` (files no offered map, mode, item or movie
/// loads), which the release records with the base and the updater's file
/// names (`base::Base::leave_out`). A rule that ends in `/` covers every
/// path under that folder, another one that one path. Every rule must
/// cover a path of the sources ([`plan`]), so a rule that no longer means
/// anything is found when the base is made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeaveOut {
    /// The rules as given, in their order.
    rules: Vec<String>,
    /// The folder rules without their `/`, and the path rules.
    folders: BTreeSet<String>,
    paths: BTreeSet<String>,
}

impl LeaveOut {
    /// The most rules taken.
    pub const MOST: usize = 4096;

    /// The rules, checked: each a path the game takes (or a folder's, with
    /// its `/`), none twice.
    pub fn new(rules: Vec<String>) -> Result<Self, String> {
        if rules.len() > Self::MOST {
            return Err(format!("{} leave-out rules, more than {}", rules.len(), Self::MOST));
        }
        let mut leave = Self::default();
        for rule in &rules {
            let (path, folder) = match rule.strip_suffix('/') {
                Some(path) => (path, true),
                None => (rule.as_str(), false),
            };
            if path.is_empty()
                || rule.len() > MAX_PATH
                || path.split('/').any(|part| part.is_empty() || part == "." || part == "..")
                || rule.chars().any(|c| c.is_control() || c == '\\')
            {
                return Err(format!("{rule:?}: not a path or folder/ the game takes"));
            }
            let set = if folder { &mut leave.folders } else { &mut leave.paths };
            if !set.insert(path.into()) {
                return Err(format!("{rule}: a leave-out rule twice"));
            }
        }
        leave.rules = rules;
        Ok(leave)
    }

    pub fn rules(&self) -> &[String] {
        &self.rules
    }

    /// Whether `path` (a file's, or a folder's) is left out: a path rule
    /// names it, or a folder rule names it or one of its folders.
    pub fn covers(&self, path: &str) -> bool {
        self.paths.contains(path)
            || self.folders.contains(path)
            || path.match_indices('/').any(|(at, _)| self.folders.contains(&path[..at]))
    }

    /// The first rule that covers no key of `files` or `empty` (by path).
    fn idle<V>(&self, files: &BTreeMap<String, V>, empty: &BTreeMap<String, ()>) -> Option<&str> {
        fn has_under<V>(map: &BTreeMap<String, V>, inside: &str) -> bool {
            map.range::<str, _>((Bound::Included(inside), Bound::Unbounded)).next().is_some_and(|(key, _)| key.starts_with(inside))
        }
        let has = |path: &str| files.contains_key(path) || empty.contains_key(path);
        self.rules.iter().map(String::as_str).find(|rule| match rule.strip_suffix('/') {
            Some(folder) => !(empty.contains_key(folder) || has_under(files, rule) || has_under(empty, rule)),
            None => !has(rule),
        })
    }
}

/// The archive to write, decided from the sources' tables alone.
#[derive(Debug)]
pub struct Plan {
    /// The header, the table, the signature's room and the zeros up to
    /// the files' bytes.
    head: Vec<u8>,
    copies: Vec<Copy>,
    /// The whole archive's size.
    pub size: u64,
    /// How many files it has, and how many of them have bytes of their own.
    pub files: usize,
    pub stored: usize,
}

/// The archive of `listings`, each source's in the order the game mounts
/// them: `resources.db`, then its patches by their number, without what
/// `leave_out` covers.
pub fn plan(listings: Vec<Listing>, leave_out: &LeaveOut) -> Result<Plan, String> {
    let mut paths: BTreeMap<String, (usize, Blob)> = BTreeMap::new();
    let mut empty_folders: BTreeMap<String, ()> = BTreeMap::new();
    for (source, listing) in listings.into_iter().enumerate() {
        for (path, blob) in listing.files {
            paths.insert(path, (source, blob));
        }
        for path in listing.empty_folders {
            empty_folders.insert(path, ());
        }
    }
    if let Some(rule) = leave_out.idle(&paths, &empty_folders) {
        return Err(format!("the leave-out rule {rule} covers no path of the archives"));
    }
    paths.retain(|path, _| !leave_out.covers(path));
    empty_folders.retain(|path, ()| !leave_out.covers(path));
    let mut seen: Vec<Seen> = paths
        .values()
        .map(|&(source, blob)| Seen { source, blob, at: 0 })
        .collect();
    let mut tree = Tree {
        nodes: vec![Kind::Folder(BTreeMap::new())],
    };
    for (index, path) in paths.keys().enumerate() {
        tree.file(path, index)?;
    }
    for path in empty_folders.keys() {
        tree.folder(path)?;
    }
    drop(paths);

    let table_size = node_size(ROOT_BASE, ROOT_NAME) + tree.table_size(0);
    let table_size_field = u32::try_from(table_size).map_err(|_| String::from("the table is over 4 GB"))?;
    let origin = (HEADER_SIZE + table_size + SIGNATURE_SIZE).div_ceil(DATA_ALIGN) * DATA_ALIGN;

    // The bytes in the order they are read: source after source, each from
    // its start. Files of one size and checksum are stored where the first
    // of them is.
    let mut order: Vec<usize> = (0..seen.len()).collect();
    order.sort_by_key(|&index| (seen[index].source, seen[index].blob.offset, index));
    let mut stored: BTreeMap<(u32, u32), u64> = BTreeMap::new();
    let mut copies = Vec::new();
    let mut at = origin as u64;
    for index in order {
        let Seen { source, blob, .. } = seen[index];
        seen[index].at = if blob.size == 0 {
            origin as u64
        } else {
            *stored.entry((blob.size, blob.crc)).or_insert_with(|| {
                let here = at;
                at += u64::from(blob.size);
                copies.push(Copy { source, blob });
                here
            })
        };
    }

    let mut writer = TableWriter {
        tree: &tree,
        seen: &seen,
        table: Vec::with_capacity(origin - HEADER_SIZE),
        nodes: 0,
    };
    let root = writer.node(ROOT_BASE, b"", ROOT_NAME, FOLDER | ARCHIVE | MOUNT_ROOT, 0);
    writer.put(ROOT_NODE, &(root as u64).to_le_bytes());
    writer.put(MOUNT_TYPE, &MOUNT_TYPE_ARCHIVE.to_le_bytes());
    let first = writer.children(0, ROOT_FIRST_CHILD);
    writer.put(ROOT_FIRST_CHILD, &(first as u64).to_le_bytes());
    debug_assert_eq!(writer.table.len(), table_size);

    let mut head = Vec::with_capacity(origin);
    head.extend_from_slice(ENDIAN);
    head.extend_from_slice(&[0, 0]);
    head.extend_from_slice(&writer.nodes.to_le_bytes());
    head.extend_from_slice(&table_size_field.to_le_bytes());
    head.extend_from_slice(&writer.table);
    head.resize(origin, 0);
    Ok(Plan {
        head,
        stored: copies.len(),
        copies,
        size: at,
        files: seen.len(),
    })
}

impl Plan {
    /// Writes the archive to `out` from `sources` (the archives the
    /// listings were of, in their order). `go_on` is told how many bytes
    /// are written so far, about every megabyte; false stops. Each stored
    /// file's bytes must have the checksum its table gave.
    pub fn write<E>(
        &self,
        sources: &mut [&mut dyn Read<E>],
        out: &mut impl Write<E>,
        mut go_on: impl FnMut(u64) -> bool,
    ) -> Result<(), Error<E>> {
        let mut done = self.head.len() as u64;
        for chunk in self.head.chunks(CHUNK) {
            out.write(chunk).map_err(Error::Write)?;
        }
        let mut buffer = vec![0; CHUNK];
        for copy in &self.copies {
            let source = sources
                .get_mut(copy.source)
                .ok_or_else(|| Error::Whole(format!("no source {}", copy.source)))?;
            let mut crc = Crc::default();
            let mut left = copy.blob.size as usize;
            let mut at = copy.blob.offset;
            while left > 0 {
                if !go_on(done) {
                    return Err(Error::Stopped);
                }
                let chunk = &mut buffer[..left.min(CHUNK)];
                source.read_at(at, chunk).map_err(|error| Error::Read(copy.source, error))?;
                crc.update(chunk);
                out.write(chunk).map_err(Error::Write)?;
                left -= chunk.len();
                at += chunk.len() as u64;
                done += chunk.len() as u64;
            }
            if crc.finish() != copy.blob.crc {
                return Err(Error::Source(
                    copy.source,
                    format!(
                        "the {} bytes at {} are not the file its table names (another checksum)",
                        copy.blob.size, copy.blob.offset
                    ),
                ));
            }
        }
        if go_on(done) { Ok(()) } else { Err(Error::Stopped) }
    }
}

#[cfg(test)]
mod tests;
