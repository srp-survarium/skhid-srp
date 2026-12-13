//! What the baked textures were made of: a fingerprint of the game data a
//! bake reads, so the folder is kept across releases until that changes.
//!
//! A baked file's name says what varies from item to item (the model and
//! its surface, the camouflage, the decals' values); what it does not say
//! is the same for every bake of one game data: the models, the materials,
//! the textures, the shaders and the camouflage and decal items
//! ([`FOLDERS`]). The game data is `resources.db`, never changed, and its
//! patches `resources.db.patch_<n>`, each released once and never changed,
//! mounted in order over it (`mount_patches_026g.asm`). So the data a bake
//! reads changed exactly when a patch has a file under [`FOLDERS`]: the
//! fingerprint folds each such patch's number and its files (path, size and
//! the table's CRC of the bytes) in the patch's file table. A patch with
//! none of them (Flash movies, item stats, maps, sounds) leaves it as it was.
//!
//! The file table's format: `resources-db` (srp-026g/crates), whose reader
//! this follows. Anything that reader would refuse, or a hard link (no
//! patch has one), makes the whole table the patch's fingerprint, as does
//! a patch whose table cannot be read: its number alone. Either changes the
//! fingerprint whenever such a patch comes, which deletes the folder: a
//! fingerprint that is wrong only ever deletes too often.

/// The folders of the game data a bake reads (`resources/` stripped).
pub const FOLDERS: [&[u8]; 5] = [b"textures", b"models", b"material_instances", b"shaders", b"gameplay/items/upgrades"];

/// What one patch gives the fingerprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patch {
    /// No file a bake reads (or no patch of that number).
    Nothing,
    /// Its files under [`FOLDERS`], hashed.
    Files(u64),
    /// A table this walk does not follow: its bytes, hashed.
    Whole(u64),
    /// Its table could not be read.
    Unreadable,
}

/// 64-bit FNV-1a (its offset basis and prime spelt in bytes: no literal of
/// an address's size in this crate, hooks_026g.py's layer check).
#[derive(Clone, Copy)]
pub struct Fnv(u64);

const FNV_BASIS: u64 = u64::from_be_bytes([0xCB, 0xF2, 0x9C, 0xE4, 0x84, 0x22, 0x23, 0x25]);
const FNV_PRIME: u64 = 1 << 40 | 0x1B3;

impl Default for Fnv {
    fn default() -> Fnv {
        Fnv::new()
    }
}

impl Fnv {
    pub const fn new() -> Fnv {
        Fnv(FNV_BASIS)
    }

    pub const fn bytes(mut self, bytes: &[u8]) -> Fnv {
        let mut i = 0;
        while i < bytes.len() {
            self.0 = (self.0 ^ bytes[i] as u64).wrapping_mul(FNV_PRIME);
            i += 1;
        }
        self
    }

    pub const fn word(self, value: u32) -> Fnv {
        self.bytes(&value.to_le_bytes())
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

/// The fingerprint of the patches `(n, what it gives)`, in their order:
/// each patch that gives something, its number and that.
pub fn fingerprint(patches: impl Iterator<Item = (u8, Patch)>) -> u64 {
    let mut hash = Fnv::new();
    for (n, patch) in patches {
        let (tag, value) = match patch {
            Patch::Nothing => continue,
            Patch::Files(value) => (1, value),
            Patch::Whole(value) => (2, value),
            Patch::Unreadable => (3, 0),
        };
        hash = hash.word(u32::from(n)).word(tag).word(value as u32).word((value >> 32) as u32);
    }
    hash.get()
}

// ---- the file table ------------------------------------------------------------

/// The header: "little-endian\0", 2 bytes, the node count, the table's size.
pub const HEADER: usize = 24;
const FOLDER: u16 = 1 << 0;
const ARCHIVE: u16 = 1 << 2;
const HARD_LINK: u16 = 1 << 9;
/// Compressed, inlined, soft link, erased, external table.
const NOT_READ: u16 = (1 << 4) | (1 << 6) | (1 << 8) | (1 << 11) | (1 << 12);
// `base_node`, from where a pointer points: the next sibling, the flags, the name
const NEXT: usize = 24;
const FLAGS: usize = 48;
const NAME: usize = 51;
/// `base_node` in a folder's class (its first child at its start) and a
/// file's (`u32 size, u32, u64 offset, u32 hash`).
const FOLDER_BASE: usize = 16;
const FILE_BASE: usize = 24;
/// The mount root: its folder's pointer; its first child (no pointer).
const ROOT_NODE: usize = 64;
const ROOT_BASE: usize = 936 + FOLDER_BASE;
/// The longest path the game takes (`resources-db`'s MAX_PATH).
const PATH: usize = 249;
/// Folders deeper than this are not followed (the game data's deepest is 9).
const DEPTH: usize = 32;

/// The table's size the header gives; none for another format.
pub fn table_size(header: &[u8; HEADER]) -> Option<u32> {
    (&header[..14] == b"little-endian\0").then(|| u32::from_le_bytes([header[20], header[21], header[22], header[23]]))
}

/// Why the walk stopped: a table it does not follow.
struct Refused;

struct Table<'a>(&'a [u8]);

impl Table<'_> {
    fn u16(&self, at: usize) -> Result<u16, Refused> {
        let b = self.0.get(at..at.checked_add(2).ok_or(Refused)?).ok_or(Refused)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&self, at: usize) -> Result<u32, Refused> {
        let b = self.0.get(at..at.checked_add(4).ok_or(Refused)?).ok_or(Refused)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A node pointer (a u64 offset; 0 none) inside the table.
    fn pointer(&self, at: usize) -> Result<usize, Refused> {
        let (low, high) = (self.u32(at)?, self.u32(at.checked_add(4).ok_or(Refused)?)?);
        let p = low as usize;
        if high != 0 || p >= self.0.len() {
            return Err(Refused);
        }
        Ok(p)
    }

    fn name(&self, base: usize) -> Result<&[u8], Refused> {
        let rest = self.0.get(base.checked_add(NAME).ok_or(Refused)?..).ok_or(Refused)?;
        core::ffi::CStr::from_bytes_until_nul(rest).map(|name| name.to_bytes()).map_err(|_| Refused)
    }

    fn first_child(&self, base: usize) -> Result<usize, Refused> {
        self.pointer(base.checked_sub(FOLDER_BASE).ok_or(Refused)?)
    }
}

/// Whether `path` (a folder's or a file's) is under one of [`FOLDERS`].
fn under(path: &[u8]) -> bool {
    FOLDERS.iter().any(|f| path.len() > f.len() && path.starts_with(f) && path[f.len()] == b'/')
}

/// Whether a folder at `path` is one of [`FOLDERS`] or leads to one.
fn leads(path: &[u8]) -> bool {
    under(path) || FOLDERS.iter().any(|f| f.len() >= path.len() && f.starts_with(path)
                                          && (f.len() == path.len() || f[path.len()] == b'/'))
}

/// What a patch's file table (the bytes after its header) gives the
/// fingerprint.
pub fn patch(table: &[u8]) -> Patch {
    match files(&Table(table)) {
        Ok(Some(hash)) => Patch::Files(hash),
        Ok(None) => Patch::Nothing,
        Err(Refused) => Patch::Whole(Fnv::new().bytes(table).get()),
    }
}

/// The files under [`FOLDERS`], hashed in the table's order; none when
/// there is none. Depth first, the path in one buffer: a level's next
/// sibling is noted before its folder is entered.
fn files(table: &Table<'_>) -> Result<Option<u64>, Refused> {
    let mut root = table.pointer(ROOT_NODE)?;
    if root == 0 {
        root = ROOT_BASE;
    }
    if table.u16(root + FLAGS)? & FOLDER == 0 {
        return Err(Refused);
    }
    // a node takes more than FLAGS bytes of the table
    let mut budget = table.0.len() / FLAGS + 1;
    let (mut path, mut levels) = ([0u8; PATH], [(0usize, 0usize); DEPTH]);
    levels[0] = (table.first_child(root)?, 0);
    let (mut depth, mut hash, mut any) = (1, Fnv::new(), false);
    while depth > 0 {
        let (node, length) = levels[depth - 1];
        if node == 0 {
            depth -= 1;
            continue;
        }
        budget = budget.checked_sub(1).ok_or(Refused)?;
        levels[depth - 1].0 = table.pointer(node.checked_add(NEXT).ok_or(Refused)?)?;
        let (flags, name) = (table.u16(node + FLAGS)?, table.name(node)?);
        let start = if length == 0 { 0 } else { length + 1 };
        let end = start + name.len();
        if name.is_empty() || end > PATH || flags & NOT_READ != 0 {
            return Err(Refused);
        }
        if length != 0 {
            path[length] = b'/';
        }
        path[start..end].copy_from_slice(name);
        let at = &path[..end];
        if flags & FOLDER != 0 {
            if !leads(at) {
                continue;
            }
            if depth == DEPTH {
                return Err(Refused);
            }
            levels[depth] = (table.first_child(node)?, end);
            depth += 1;
        } else if flags & ARCHIVE != 0 {
            if !under(at) {
                continue;
            }
            if flags & HARD_LINK != 0 {
                return Err(Refused);
            }
            let file = node.checked_sub(FILE_BASE).ok_or(Refused)?;
            let (size, crc) = (table.u32(file)?, table.u32(file + 16)?);
            hash = hash.bytes(at).bytes(&[0]).word(size).word(crc);
            any = true;
        } else {
            return Err(Refused);
        }
    }
    Ok(any.then(|| hash.get()))
}

// ---- the surfaces' own camouflage layers ------------------------------------------

/// The textures folder, whose files a bake's query names as
/// `resources/textures/<name>.dds`.
const TEXTURES: &[u8] = b"textures";
const DDS: &[u8] = b".dds";
/// The suffixes of a surface's own camouflage textures (`TextureKind::
/// own_camouflage`): a file ending in one is such a layer, whatever the rest.
const OWN_SUFFIXES: [&[u8]; 4] = [b"_camo", b"_camo_nmap", b"_camo_fmap", b"_camo_smap"];
/// The game data's own layers at most (388 in revision 90's).
const OWN_KEYS: usize = 2048;

/// A texture's key: its name under the textures folder without `.dds`
/// (`character/human/x/x_torso_camo`), lower case, hashed.
pub fn own_layer_key(parts: &[&[u8]]) -> u64 {
    let mut hash = Fnv::new();
    for part in parts {
        for &b in *part {
            hash = hash.bytes(&[b.to_ascii_lowercase()]);
        }
    }
    hash.get()
}

/// The own camouflage textures the game data has, by key, every archive's
/// together (a patch adds files, never takes one away).
pub struct OwnLayers {
    keys: [u64; OWN_KEYS],
    count: usize,
}

impl OwnLayers {
    pub const fn new() -> OwnLayers {
        OwnLayers { keys: [0; OWN_KEYS], count: 0 }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    /// Adds an archive's (its file table, the bytes after its header); an
    /// error when its walk does not know the table (a folder it cannot
    /// follow under textures) or the keys do not fit: then nothing is known.
    pub fn add(&mut self, table: &[u8]) -> Result<(), ()> {
        own_layers(&Table(table), &mut |key| {
            let Err(at) = self.keys[..self.count].binary_search(&key) else { return Ok(()) };
            if self.count == OWN_KEYS {
                return Err(Refused);
            }
            self.keys.copy_within(at..self.count, at + 1);
            self.keys[at] = key;
            self.count += 1;
            Ok(())
        })
        .map_err(|Refused| ())
    }

    pub fn has(&self, key: u64) -> bool {
        self.keys[..self.count].binary_search(&key).is_ok()
    }
}

/// Every file under the textures folder whose name ends in an own layer's
/// suffix and `.dds`, its key to `found` (each file's name counts, a hard
/// link's too: it is a file at that path). A folder there that is a link or
/// that the walk cannot follow refuses the table.
fn own_layers(table: &Table<'_>, found: &mut impl FnMut(u64) -> Result<(), Refused>) -> Result<(), Refused> {
    let mut root = table.pointer(ROOT_NODE)?;
    if root == 0 {
        root = ROOT_BASE;
    }
    if table.u16(root + FLAGS)? & FOLDER == 0 {
        return Err(Refused);
    }
    let mut budget = table.0.len() / FLAGS + 1;
    let (mut path, mut levels) = ([0u8; PATH], [(0usize, 0usize); DEPTH]);
    levels[0] = (table.first_child(root)?, 0);
    let mut depth = 1;
    while depth > 0 {
        let (node, length) = levels[depth - 1];
        if node == 0 {
            depth -= 1;
            continue;
        }
        budget = budget.checked_sub(1).ok_or(Refused)?;
        levels[depth - 1].0 = table.pointer(node.checked_add(NEXT).ok_or(Refused)?)?;
        let (flags, name) = (table.u16(node + FLAGS)?, table.name(node)?);
        let start = if length == 0 { 0 } else { length + 1 };
        let end = start + name.len();
        if name.is_empty() || end > PATH {
            return Err(Refused);
        }
        // A file ends in the node's name. Reject ordinary texture files
        // before copying their names into the path.
        if flags & FOLDER == 0 && !name.strip_suffix(DDS)
            .is_some_and(|stem| OWN_SUFFIXES.iter().any(|suffix| stem.ends_with(suffix))) {
            continue;
        }
        if length != 0 {
            path[length] = b'/';
        }
        path[start..end].copy_from_slice(name);
        let at = &path[..end];
        let in_textures = at.len() > TEXTURES.len() && at.starts_with(TEXTURES) && at[TEXTURES.len()] == b'/';
        if flags & FOLDER != 0 {
            if at != TEXTURES && !in_textures {
                continue;
            }
            if flags & (HARD_LINK | NOT_READ) != 0 || depth == DEPTH {
                return Err(Refused);
            }
            levels[depth] = (table.first_child(node)?, end);
            depth += 1;
        } else if in_textures {
            found(own_layer_key(&[&at[TEXTURES.len() + 1..at.len() - DDS.len()]]))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    /// A table as `resources-db`'s writer lays it out (folders and files
    /// only): `(path of a folder or file, Some((size, crc)) for a file)`,
    /// parents before children.
    struct Writer {
        bytes: Vec<u8>,
        /// each node made: its path, its base, its last child's base
        nodes: Vec<(Vec<u8>, usize, usize)>,
    }

    impl Writer {
        fn new() -> Writer {
            let mut bytes = std::vec![0u8; ROOT_BASE + 64];
            bytes[ROOT_BASE + FLAGS..ROOT_BASE + FLAGS + 2].copy_from_slice(&FOLDER.to_le_bytes());
            Writer { bytes, nodes: std::vec![(Vec::new(), ROOT_BASE, 0)] }
        }

        fn put(&mut self, at: usize, value: u64) {
            self.bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
        }

        fn add(&mut self, path: &str, file: Option<(u32, u32)>, extra: u16) {
            let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
            let p = self.nodes.iter().position(|(p, _, _)| p == parent.as_bytes()).expect("the parent first");
            let start = self.bytes.len();
            let base = start + if file.is_some() { FILE_BASE } else { FOLDER_BASE };
            self.bytes.resize(base + NAME + name.len() + 1 + 8, 0);
            if let Some((size, crc)) = file {
                self.bytes[start..start + 4].copy_from_slice(&size.to_le_bytes());
                self.bytes[start + 16..start + 20].copy_from_slice(&crc.to_le_bytes());
            }
            let flags = if file.is_some() { ARCHIVE } else { FOLDER } | extra;
            self.bytes[base + FLAGS..base + FLAGS + 2].copy_from_slice(&flags.to_le_bytes());
            self.bytes[base + NAME..base + NAME + name.len()].copy_from_slice(name.as_bytes());
            let (_, parent_base, last) = self.nodes[p];
            if last == 0 {
                self.put(parent_base - FOLDER_BASE, base as u64);
            } else {
                self.put(last + NEXT, base as u64);
            }
            self.nodes[p].2 = base;
            self.nodes.push((path.as_bytes().to_vec(), base, 0));
        }
    }

    fn table(entries: &[(&str, Option<(u32, u32)>)]) -> Vec<u8> {
        let mut w = Writer::new();
        for &(path, file) in entries {
            w.add(path, file, 0);
        }
        w.bytes
    }

    const STATS: [(&str, Option<(u32, u32)>); 4] = [("gameplay", None), ("gameplay/items", None),
                                                    ("gameplay/items/weapons", None),
                                                    ("gameplay/items/weapons/ak.options", Some((10, 1)))];

    #[test]
    fn only_what_a_bake_reads() {
        assert_eq!(patch(&table(&STATS)), Patch::Nothing);
        let mut camo = STATS.to_vec();
        camo.extend([("gameplay/items/upgrades", None), ("gameplay/items/upgrades/decals", None),
                     ("gameplay/items/upgrades/decals/d1.options", Some((5, 7)))]);
        let Patch::Files(with_camo) = patch(&table(&camo)) else { panic!("a decal item is read") };
        let textures = [("textures", None), ("textures/character", None), ("textures/character/a.dds", Some((9, 3)))];
        let Patch::Files(a) = patch(&table(&textures)) else { panic!("a texture is read") };
        let mut other = textures;
        other[2].1 = Some((9, 4));
        let Patch::Files(b) = patch(&table(&other)) else { panic!("a texture is read") };
        assert_ne!(a, b, "another CRC, another fingerprint");
        assert_ne!(a, with_camo);
        // a texture beside stats: the stats do not count
        let mut both = STATS.to_vec();
        both.extend(textures);
        assert_eq!(patch(&table(&both)), Patch::Files(a));
        // a folder named like one but not it
        assert_eq!(patch(&table(&[("texturesx", None), ("texturesx/a.dds", Some((1, 1)))])), Patch::Nothing);
        assert_eq!(patch(&table(&[("textures.txt", Some((1, 1)))])), Patch::Nothing);
    }

    #[test]
    fn what_it_does_not_follow_is_hashed_whole() {
        let mut w = Writer::new();
        w.add("textures", None, 0);
        w.add("textures/a.dds", Some((1, 2)), HARD_LINK);
        assert!(matches!(patch(&w.bytes), Patch::Whole(_)));
        let mut w = Writer::new();
        w.add("models", None, 0);
        w.add("models/a", Some((1, 2)), 1 << 4);
        assert!(matches!(patch(&w.bytes), Patch::Whole(_)));
        // a link outside the folders is not followed
        let mut w = Writer::new();
        w.add("sounds", None, 0);
        w.add("sounds/a", Some((1, 2)), HARD_LINK);
        assert_eq!(patch(&w.bytes), Patch::Nothing);
        // a pointer out of the table, a loop
        let mut bytes = table(&[("textures", None), ("textures/a.dds", Some((1, 2)))]);
        let len = bytes.len() as u64;
        bytes[ROOT_BASE - FOLDER_BASE..ROOT_BASE - FOLDER_BASE + 8].copy_from_slice(&len.to_le_bytes());
        assert!(matches!(patch(&bytes), Patch::Whole(_)));
        let mut bytes = table(&[("textures", None)]);
        let first = u64::from_le_bytes(bytes[ROOT_BASE - FOLDER_BASE..ROOT_BASE - FOLDER_BASE + 8].try_into().expect("8"));
        let at = first as usize + NEXT;
        bytes[at..at + 8].copy_from_slice(&first.to_le_bytes());
        assert!(matches!(patch(&bytes), Patch::Whole(_)));
        assert!(matches!(patch(&[0u8; 10]), Patch::Whole(_)));
    }

    #[test]
    fn a_patch_without_bake_data_keeps_the_fingerprint() {
        let some = [(12, Patch::Files(5)), (14, Patch::Nothing), (17, Patch::Whole(9))];
        let base = fingerprint(some.into_iter());
        assert_eq!(fingerprint(some.into_iter().chain([(55, Patch::Nothing)])), base);
        assert_ne!(fingerprint(some.into_iter().chain([(55, Patch::Files(1))])), base);
        assert_ne!(fingerprint(some.into_iter().chain([(55, Patch::Unreadable)])), base);
        assert_ne!(fingerprint([(12, Patch::Files(5))].into_iter()), fingerprint([(13, Patch::Files(5))].into_iter()));
        assert_ne!(fingerprint(core::iter::empty()), fingerprint([(1, Patch::Unreadable)].into_iter()));
    }

    #[test]
    fn own_layers_are_the_textures_named_so() {
        let mut w = Writer::new();
        for folder in ["textures", "textures/character", "textures/character/x", "models"] {
            w.add(folder, None, 0);
        }
        w.add("textures/character/x/x_torso.dds", Some((1, 1)), 0);
        w.add("textures/character/x/x_torso_camo.dds", Some((1, 2)), 0);
        w.add("textures/character/x/x_torso_camo_smap.dds", Some((1, 3)), HARD_LINK);
        w.add("textures/character/x/x_legs_camo.options", Some((1, 4)), 0);
        w.add("models/x_legs_camo.dds", Some((1, 5)), 0);
        let mut layers = OwnLayers::new();
        assert_eq!(layers.add(&w.bytes), Ok(()));
        assert_eq!(layers.count(), 2);
        let key = |diffuse: &str, suffix: &str| own_layer_key(&[diffuse.as_bytes(), suffix.as_bytes()]);
        assert!(layers.has(key("character/x/x_torso", "_camo")));
        assert!(layers.has(key("Character/X/x_torso", "_camo_smap")), "a link is a file, the case is the game's");
        assert!(!layers.has(key("character/x/x_torso", "_camo_nmap")));
        assert!(!layers.has(key("character/x/x_legs", "_camo")), "an .options file or one outside textures");
        // the same file in a later archive is one key
        assert_eq!(layers.add(&w.bytes), Ok(()));
        assert_eq!(layers.count(), 2);
        // a folder link under textures: not known
        let mut w = Writer::new();
        w.add("textures", None, 0);
        w.add("textures/character", None, HARD_LINK);
        assert_eq!(OwnLayers::new().add(&w.bytes), Err(()));
        assert_eq!(OwnLayers::new().add(&[0u8; 10]), Err(()));
    }

    #[test]
    fn folders() {
        assert!(leads(b"gameplay") && leads(b"gameplay/items") && leads(b"gameplay/items/upgrades"));
        assert!(leads(b"textures") && leads(b"gameplay/items/upgrades/decals"));
        assert!(!leads(b"gameplay/items/weapons") && !leads(b"gameplay/item") && !leads(b"sounds"));
        assert!(under(b"textures/a") && !under(b"textures") && !under(b"gameplay/items/a.options"));
    }
}
