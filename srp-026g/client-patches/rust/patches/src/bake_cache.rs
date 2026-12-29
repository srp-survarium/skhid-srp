//! Patch 70: the camouflage/decal baker keeps its textures, and bakes or
//! loads a texture once while it is asked for again (client_patch.md
//! section 3.57; the rules: docs/notes/baked-textures.md).
//!
//! The baker (vostok::baker) bakes an item's camouflage and decals into a
//! texture of each type and saves it as user_data/streamed_textures/
//! <name>.dds; its list of saved textures lets a later query load the file
//! instead. Stock, the game deletes the whole folder when it starts and when
//! it exits, so every game bakes again every item it sees; and a texture is
//! listed only when its bake is done, so the player objects of one player
//! that ask for the same texture together bake it once each. Here:
//! - the game's start: the folder is kept while its stamp file says this
//!   bake format (BAKE_FORMAT) and the fingerprint of the game data a bake
//!   reads (`inputs`: the patches of resources.db that have models,
//!   materials, textures, shaders or camouflage and decal items), so across
//!   releases until one of them changes; its files of a whole DDS go back
//!   into the list (CRC 0: the first load takes the CRC of what it reads,
//!   `on_check_crc`), at most SEED_BYTES of them, the rest deleted.
//!   Another format, other game data, or no stamp: the stock delete, then
//!   the stamp (game::exit's delete is a byte write: patch_026g.py
//!   BAKE_CACHE_KEEP);
//! - a texture whose bake or load is under way (its owner, the first query
//!   of its path) is not baked or loaded again: a later query of the path
//!   waits, and gets the owner's texture when it is made (`on_baked`,
//!   `on_loaded`); if the owner ends otherwise, the waiting queries are made
//!   again (`on_finish`);
//! - a bake is listed (the tail's push_back) before its file is written
//!   (the resources manager saves it later, then mounts it): from its
//!   listing until its save is destroyed (`save.freed`, after the write) the
//!   texture the bake made is held, a query of its path gets it at once and
//!   the texture streamer leaves it alone (`Unsaved`); a bake with no save,
//!   or none of these held, is not listed and its texture never streamed
//!   (`on_listed`): the list names only files that are written or textures
//!   held, and the streamer reads only files that are there;
//! - a texture loaded from the folder is held for the game (KEPT,
//!   KEPT_BYTES, the least used let go), and a later query of its path (a
//!   respawn builds the player's model again) gets it at once;
//! - the CRC-32 step, which a bake and a load run over the whole file (and
//!   the texture streamer over each archive mip it checks): folded 64 bytes
//!   a step with carry-less multiplies, or eight bytes a step through tables
//!   (`vostok::crc32::update`, the same value);
//! - remove_unwanted_files, which keeps the folder's bytes down after each
//!   bake, is `on_trim`: the oldest records and their files go while the
//!   folder holds more than FOLDER_BYTES (stock: 1 GiB, about one 20-player
//!   match's bakes); the list's records are not limited: a full list moves
//!   into pages of our own twice its room (`room_for_one`; stock, the
//!   baker's 1024 records, and its push_back's assertion past them).
//!
//! Textures only: nothing a match computes. finish_query runs on any
//! thread: the tables are behind a [`Lock`]. The baker's list is the
//! baker's translate thread's (baker+14h): the look-up in translate_query,
//! the loads (check_loaded, `keep`'s size_of: their callbacks, on the main
//! thread, baked-textures.md), the bake's push_back and the trim
//! (`room_for_one`); the 2026-11-14 dump: +14h the main thread, whose bake
//! crashed in push_back.

#![forbid(unsafe_code)]

mod inputs;
pub use inputs::Fnv;
use inputs::{OwnLayers, Patch};

use core::sync::atomic::{AtomicU32, Ordering};

use crate::vostok::bake_gpu::SAVES;
use crate::vostok::baker::{self, CheckCrc, Finish, Folder, Held, List, Listed, Lookup, Made, Query, SaveId, Streamed,
                           Surface, Texture, TextureKind, Waiter, RECORD_BYTES, RECORD_TEXT};
use crate::vostok::crc32::{self as crc_step, CrcCall};
use crate::vostok::files::{self, File, Find, FindData, Path};
use crate::vostok::log::{self, Piece::Dec, Piece::Text};
use crate::vostok::memory_profile;
use crate::vostok::{BakeCacheOnCrcStepExit, BakeCacheOnFinishExit, BakeCacheOnGameStartExit, BakeCacheOnLookupExit,
                    BakeCacheOnTrimExit, Context, Flow, Lock, NoExit, Thread};

const PREFIX: &[u8] = b"user_data/streamed_textures/";
const STAMP_NAME: &[u8] = b"srp_baked_textures.txt";
const STAMP_FORMAT: &[u8] = b"Skhid baked textures, format ";
const STAMP_INPUTS: &[u8] = b", inputs ";
/// A stamp's bytes at most.
const STAMP: usize = 80;
const DDS_FILES: &[u8] = b"*.dds";
/// Where the game mounts its data from (its working folder binaries\x86,
/// mount_patches_026g.asm), and its patches' names there.
const GAME_DATA: &[u8] = b"..\\..\\";
const PATCHES: &[u8] = b"resources.db.patch_*";
const PATCH_NAME: &[u8] = b"resources.db.patch_";

/// What a bake makes of the same game data, as the bake code makes it. A
/// change of that code that makes other bytes bumps it, which deletes every
/// player's folder once; the test `the_bake_code_is_this_format` fails at
/// any change of the code it names until its hash is set again, so that
/// change is weighed. Format 1: revision 54's bakes (patch 121's are the
/// same bytes). Format 2: a weapon's bake without the camouflage's `_nmap`
/// (its `n` texture not baked, or of its decals alone) and without the
/// surface's own `_camo` textures (weapon_camo). A character's bake that no
/// longer asks for an own texture the game data does not have (weapon_camo,
/// 2026-12-10) makes the same bytes: the request failed and its result was
/// skipped (0x12E632).
const BAKE_FORMAT: u32 = 2;

/// The bytes of baked files the folder holds at most; past them the oldest
/// go. Stock 1 GiB: a 20-player match's folder is 0.9-1 GB (~500 files), so
/// a game let go of one match's bakes to keep the next one's (the owner's
/// game of 2026-11-12: 415 bakes and 295 files let go in 28 minutes). Under
/// 4 GiB: the baker counts them in 32 bits.
const FOLDER_BYTES: u32 = 3 << 30;
/// With less than DISK_LOW free on the folder's drive the folder holds
/// FOLDER_BYTES_DISK_LOW at most (the game's own rule).
const DISK_LOW: u64 = 50 << 20;
const FOLDER_BYTES_DISK_LOW: u32 = 50 << 20;
/// A kept folder's files back in the list at the start: FOLDER_BYTES less
/// 128 MiB, for this game's bakes before the trim lets any go.
const SEED_BYTES: u32 = FOLDER_BYTES - (128 << 20);
const OWNERS: usize = 64;
const WAITERS: usize = 192;
const PER_OWNER: usize = 16;
/// An owner this old is taken over by the next query of its path.
const STALE_MS: u32 = 10_000;
/// Textures held for the game, the least used let go first ...
const KEPT: usize = 256;
/// ... and at most this many bytes of their files.
const KEPT_BYTES: u32 = 256 << 20;

/// Bakes listed whose files are not written yet, at most: patch 121's
/// saves pending (SAVES) and room for the stock bakes' (another thread's,
/// or after game::exit), whose saves the game copies. Past it a bake is not
/// listed (`on_listed`).
const UNSAVED: usize = SAVES + 32;

/// A path buffer: the folder's path, a separator, a name.
const PATH: usize = 300;
/// The folder's path takes at most this much of it (with its separator).
const FOLDER: usize = PATH - 32;

// ---- strings ----------------------------------------------------------------

/// A C string's bytes in a buffer: up to its NUL.
fn text(buffer: &[u8]) -> &[u8] {
    &buffer[..buffer.iter().position(|&b| b == 0).unwrap_or(buffer.len())]
}

/// `out` = a then b, NUL-ended; false (what fitted written, no NUL) when
/// that and its NUL do not fit in `out`.
fn join(out: &mut [u8], a: &[u8], b: &[u8]) -> bool {
    let mut n = 0;
    for &byte in a.iter().chain(b) {
        if n + 1 >= out.len() {
            return false;
        }
        out[n] = byte;
        n += 1;
    }
    out[n] = 0;
    true
}

/// The folder's path with a separator after it, NUL-ended, in `out`: its
/// length, 0 when it has none or does not fit.
fn folder(out: &mut [u8], path: Option<&[u8]>) -> usize {
    let Some(path) = path else { return 0 };
    let mut n = path.len();
    if n + 2 > out.len() {
        return 0;
    }
    out[..n].copy_from_slice(path);
    if n != 0 && out[n - 1] != b'\\' && out[n - 1] != b'/' {
        out[n] = b'\\';
        n += 1;
    }
    out[n] = 0;
    n
}

/// `value` in decimal at `out`'s start: how many digits.
fn decimal(out: &mut [u8], mut value: u32) -> usize {
    let (mut digits, mut count) = ([0u8; 10], 0);
    loop {
        digits[count] = b'0' + (value % 10) as u8;
        count += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for (slot, &digit) in out.iter_mut().zip(digits[..count].iter().rev()) {
        *slot = digit;
    }
    count
}

/// The decimal number `text` is (digits only, at most nine).
fn read_decimal(text: &[u8]) -> Option<u32> {
    (!text.is_empty() && text.len() <= 9 && text.iter().all(u8::is_ascii_digit))
        .then(|| text.iter().fold(0, |n, &d| n * 10 + u32::from(d - b'0')))
}

/// The number `text` is in 16 lower-case hex digits.
fn read_hex(text: &[u8]) -> Option<u64> {
    (text.len() == 16).then_some(())?;
    text.iter().try_fold(0u64, |n, &d| {
        let digit = match d {
            b'0'..=b'9' => d - b'0',
            b'a'..=b'f' => d - b'a' + 10,
            _ => return None,
        };
        Some(n << 4 | u64::from(digit))
    })
}

/// What a folder's stamp file says its bakes were made with: "Skhid baked
/// textures, format F, inputs H\r\n", the bake format and the fingerprint of
/// the game data a bake reads (`inputs`), 16 hex digits. Any other text is
/// no stamp (revision 54's "Skhid baked textures, revision 54", before
/// formats, was format 1's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    format: u32,
    inputs: u64,
}

impl Stamp {
    fn parse(text: &[u8]) -> Option<Stamp> {
        let text = text.strip_suffix(b"\r\n")?;
        let rest = text.strip_prefix(STAMP_FORMAT)?;
        let comma = rest.iter().position(|&b| b == b',')?;
        let (format, inputs) = (read_decimal(&rest[..comma])?, read_hex(rest[comma..].strip_prefix(STAMP_INPUTS)?)?);
        Some(Stamp { format, inputs })
    }
}

/// A format stamp's text in `out`: its length.
fn made_text(out: &mut [u8; STAMP], format: u32, inputs: u64) -> usize {
    let mut n = STAMP_FORMAT.len();
    out[..n].copy_from_slice(STAMP_FORMAT);
    n += decimal(&mut out[n..], format);
    out[n..n + STAMP_INPUTS.len()].copy_from_slice(STAMP_INPUTS);
    n += STAMP_INPUTS.len();
    for shift in (0..16).rev() {
        out[n] = b"0123456789abcdef"[(inputs >> (4 * shift) & 0xF) as usize];
        n += 1;
    }
    out[n..n + 2].copy_from_slice(b"\r\n");
    n + 2
}

/// The path in a buffer this module NUL-ended.
fn path(buffer: &[u8]) -> Path<'_> {
    Path::new(buffer).unwrap_or(Path::EMPTY)
}

// ---- the folder ---------------------------------------------------------------

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// A whole DDS the baker writes: "DDS ", a header of 124, DXT1 or DXT5, and
/// the file 128 bytes of header and the data the header's linear size says
/// (a file cut short by a game that stopped while it wrote is not).
fn whole(path: Path, size: u32) -> bool {
    let Some(mut file) = File::open(path) else { return false };
    let mut header = [0u8; 128];
    let got = file.read(&mut header);
    drop(file);
    if got != Some(128) {
        return false;
    }
    let (width, height, linear, fourcc) = (word(&header, 16), word(&header, 12), word(&header, 20), word(&header, 84));
    word(&header, 0) == u32::from_le_bytes(*b"DDS ") && word(&header, 4) == 124
        && (fourcc == u32::from_le_bytes(*b"DXT1") || fourcc == u32::from_le_bytes(*b"DXT5"))
        && (4..=4096).contains(&width) && (4..=4096).contains(&height) && linear != 0
        && size == linear.wrapping_add(128)
}

/// A record of a file kept from an earlier game, at the list's end.
fn seed(thread: &Thread, name: &[u8], size: u32) -> bool {
    if !room_for_one(thread) {
        return false;
    }
    let Some(mut record) = List::free() else { return false };
    if !join(record.text(), PREFIX, name) {
        return false;
    }
    record.push(size);
    true
}

// ---- the game data a bake reads ----------------------------------------------------

/// What each patch of the game data gives the fingerprint, by its number
/// (`inputs`); a number with no patch gives nothing.
struct GameData([Patch; 256]);

impl GameData {
    /// The fingerprint of the patches.
    fn inputs(&self) -> u64 {
        inputs::fingerprint((1..=255u8).map(|n| (n, self.0[usize::from(n)])))
    }
}

/// The patch's number of a name `resources.db.patch_<n>` (n 1 to 255, as
/// the mount writes it).
fn patch_number(name: &[u8]) -> Option<u8> {
    let digits = name.strip_prefix(PATCH_NAME)?;
    let n = read_decimal(digits).filter(|_| digits[0] != b'0')?;
    u8::try_from(n).ok().filter(|&n| n != 0)
}

/// Scratch pages for the archive tables read during one scan of the game data.
#[derive(Default)]
struct TableBuffer(Option<memory_profile::Room<u8>>);

impl TableBuffer {
    /// Read exactly the current archive's table. A shorter table can use the
    /// previous allocation, and its parser only sees the bytes this read filled.
    fn read(&mut self, thread: &Thread, name: &[u8]) -> Option<&[u8]> {
        let mut file = File::open(path(name))?;
        let mut header = [0u8; inputs::HEADER];
        if file.read(&mut header) != Some(inputs::HEADER as u32) {
            return None;
        }
        let size = inputs::table_size(&header)? as usize;
        if size == 0 {
            return None;
        }
        if self.0.as_mut().is_none_or(|room| room.items().len() < size) {
            // Release the smaller allocation before asking for a larger range
            // in the client's 32-bit address space.
            self.0 = None;
            self.0 = memory_profile::reserve(thread, size);
        }
        let bytes = self.0.as_mut()?.items().get_mut(..size)?;
        let mut got = 0;
        while got < bytes.len() {
            match file.read(&mut bytes[got..]) {
                Some(more) if more > 0 => got += more as usize,
                _ => return None,
            }
        }
        Some(bytes)
    }
}

/// What the patch `n` gives the fingerprint; its own camouflage layers go
/// into `own` (an error kept there when it could not be read or walked).
fn read_patch(buffer: &mut TableBuffer, thread: &Thread, n: u8, own: &mut Result<OwnLayers, ()>) -> Patch {
    let mut name = [0u8; 48];
    let at = GAME_DATA.len() + PATCH_NAME.len();
    name[..GAME_DATA.len()].copy_from_slice(GAME_DATA);
    name[GAME_DATA.len()..at].copy_from_slice(PATCH_NAME);
    decimal(&mut name[at..], u32::from(n));
    let read = buffer.read(thread, &name).map(|table| {
        add_own_layers(own, table);
        inputs::patch(table)
    });
    if read.is_none() {
        *own = Err(());
    }
    read.unwrap_or(Patch::Unreadable)
}

fn add_own_layers(own: &mut Result<OwnLayers, ()>, table: &[u8]) {
    if let Ok(layers) = own
        && layers.add(table).is_err()
    {
        *own = Err(());
    }
}

/// The game data's patches, each read, and the own camouflage layers of
/// every archive (resources.db's too) into `own`; none when resources.db is
/// not where the game mounts it from (the walk would see no patch: nothing
/// is known).
fn game_data(thread: &Thread, own: &mut Result<OwnLayers, ()>) -> Option<GameData> {
    let (mut at, mut found) = ([0u8; 64], FindData::new());
    join(&mut at, GAME_DATA, b"resources.db");
    let Some(stock) = Find::first(path(&at), &mut found) else {
        *own = Err(());
        return None;
    };
    drop(stock);
    let mut buffer = TableBuffer::default();
    if let Some(table) = buffer.read(thread, &at) {
        add_own_layers(own, table);
    } else {
        *own = Err(());
    }
    let mut data = GameData([Patch::Nothing; 256]);
    join(&mut at, GAME_DATA, PATCHES);
    let Some(mut find) = Find::first(path(&at), &mut found) else { return Some(data) };
    loop {
        if !found.is_folder()
            && let Some(n) = patch_number(found.name())
        {
            data.0[usize::from(n)] = read_patch(&mut buffer, thread, n, own);
        }
        if !find.next(&mut found) {
            break;
        }
    }
    Some(data)
}

// ---- the surfaces' own camouflage layers -----------------------------------------

/// The own camouflage layers the game data has, read at the game's start
/// (before any bake); none while not read or when an archive could not be.
static OWN_LAYERS: Lock<Option<OwnLayers>> = Lock::new(None);

/// Whether the game data has a surface's own camouflage texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnLayer {
    InGameData,
    NotInGameData,
    /// The game data's own layers were not read (as the game: ask for it).
    NotKnown,
}

/// The own camouflage texture of `kind` of the surface whose diffuse is
/// `diffuse` (`<diffuse>_camo`, `_camo_nmap`, `_camo_smap`: the default the
/// baker asks for when the camouflage layer has no name): whether the game
/// data has it.
pub fn own_layer(thread: &Thread, diffuse: &[u8], kind: TextureKind) -> OwnLayer {
    let key = inputs::own_layer_key(&[diffuse, kind.own_camouflage()]);
    OWN_LAYERS.with(thread, |layers| match layers {
        Some(layers) if layers.has(key) => OwnLayer::InGameData,
        Some(_) => OwnLayer::NotInGameData,
        None => OwnLayer::NotKnown,
    })
}

/// What the folder may hold: FOLDER_BYTES, or FOLDER_BYTES_DISK_LOW when
/// its drive has less than DISK_LOW free (not known: as if it had room).
fn folder_limit(disk_free: Option<u64>) -> u32 {
    match disk_free {
        Some(free) if free < DISK_LOW => FOLDER_BYTES_DISK_LOW,
        _ => FOLDER_BYTES,
    }
}

/// Whether the list holds too much: its files' bytes past `limit`, or no
/// room for the next bake's record (the game's push_back writes it without
/// asking; only when the list could not grow, `room_for_one`).
fn over(held: Held, limit: u32) -> bool {
    held.bytes > limit || held.records >= held.room
}

/// The records a full list of `room` moves into: twice as many.
fn grown(room: u32) -> usize {
    (room as usize).max(1) * 2
}

/// Room in the list for one record more: a full list moves into pages of
/// our own of `grown` records, kept for good, as is the storage it leaves
/// (a record the game was given stays readable; what all the moves leave
/// is less than the list's room). False when the list is full and no pages
/// can be had, or there is no list. Called where the game changes the list
/// itself (its trim after its push_back, and the game's start): the list is
/// the baker's translate thread's (baker+14h, its static constructor's; the
/// look-up runs in translate_query and the loads' checks in callbacks of
/// its queries; the 2026-11-14 dump: +14h 952Ch, the main thread, the one
/// whose bake crashed in push_back), so no other thread reads it meanwhile.
fn room_for_one(thread: &Thread) -> bool {
    let Some(held) = List::held() else { return false };
    if held.records < held.room {
        return true;
    }
    memory_profile::reserve::<u8>(thread, grown(held.room) * RECORD_BYTES)
        .is_some_and(|room| List::move_to(room.keep()))
}

/// The trim's lines, one a second.
static TRIMMED: log::Limited = log::Limited::new("trims");

/// What the start does with the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keep {
    /// Its stamp is this game's: its textures go back into the list.
    Kept,
    /// Another format, other game data, or no stamp: the stock delete, then
    /// stamped of `inputs`; not stamped when the game data is not known.
    Deleted { inputs: Option<u64> },
}

/// Whether the bakes the stamp says are what this game bakes: the same
/// format, of the same game data.
fn decide(found: Option<Stamp>, data: Option<&GameData>) -> Keep {
    let Some(data) = data else { return Keep::Deleted { inputs: None } };
    let now = data.inputs();
    match found {
        Some(Stamp { format, inputs }) if format == BAKE_FORMAT && inputs == now => Keep::Kept,
        _ => Keep::Deleted { inputs: Some(now) },
    }
}

/// The folder's stamp, none without one this module reads.
fn read_stamp(folder_path: Option<&[u8]>) -> Option<Stamp> {
    let (mut at, mut found) = ([0u8; PATH], [0u8; STAMP]);
    let base = folder(&mut at[..FOLDER], folder_path);
    if base == 0 || !join(&mut at[base..], STAMP_NAME, b"") {
        return None;
    }
    let mut file = File::open(path(&at))?;
    let got = file.read(&mut found)?;
    Stamp::parse(&found[..got as usize])
}

/// A kept folder's textures back into the list: each whole DDS, at most
/// SEED_BYTES of them; the rest deleted.
fn seed_folder(thread: &Thread, folder_path: Option<&[u8]>) {
    let (mut at, mut data) = ([0u8; PATH], FindData::new());
    let base = folder(&mut at[..FOLDER], folder_path);
    if base == 0 {
        return;
    }
    let mut bytes = 0u32;
    join(&mut at[base..], DDS_FILES, b"");
    let Some(mut find) = Find::first(path(&at), &mut data) else { return };
    loop {
        if !data.is_folder() && join(&mut at[base..], data.name(), b"") {
            let file = path(&at);
            let kept = data.size().filter(|&size| {
                whole(file, size) && size <= SEED_BYTES.wrapping_sub(bytes) && seed(thread, data.name(), size)
            });
            match kept {
                Some(size) => bytes = bytes.wrapping_add(size),
                None => {
                    files::delete(file);
                }
            }
        }
        if !find.next(&mut data) {
            break;
        }
    }
}

/// The folder's stamp written: this format's, of `inputs`.
fn write_stamp(at: &mut [u8; PATH], base: usize, inputs: u64) {
    let mut stamp = [0u8; STAMP];
    if !join(&mut at[base..], STAMP_NAME, b"") {
        return;
    }
    let n = made_text(&mut stamp, BAKE_FORMAT, inputs);
    let Some(mut file) = File::create_always(path(at)) else { return };
    file.write(&stamp[..n]);
}

/// After the stock delete: the folder made again and its stamp written (of
/// `inputs`; none when the game data is not known), but only when no .dds
/// is left in it (the delete can fail, a file held open by another game:
/// each left is deleted, and if one stays the folder is not stamped, so the
/// next start deletes it again).
fn stamp(folder_path: Option<&[u8]>, inputs: Option<u64>) {
    let (mut at, mut data) = ([0u8; PATH], FindData::new());
    let base = folder(&mut at[..FOLDER], folder_path);
    if base == 0 {
        return;
    }
    let mut left = false;
    at[base - 1] = 0;
    files::create_folder(path(&at));
    at[base - 1] = b'\\';
    join(&mut at[base..], DDS_FILES, b"");
    if let Some(mut find) = Find::first(path(&at), &mut data) {
        loop {
            if !data.is_folder() && (!join(&mut at[base..], data.name(), b"") || !files::delete(path(&at))) {
                left = true;
            }
            if !find.next(&mut data) {
                break;
            }
        }
    }
    if let Some(inputs) = inputs.filter(|_| !left) {
        write_stamp(&mut at, base, inputs);
    }
}

// ---- the queries' tables ---------------------------------------------------------

/// The first query of a path, whose bake or load is under way.
struct Owner {
    query: Query,
    surface: Option<Surface>,
    /// Its texture's type (none for a value past the four: it has no
    /// waiters).
    kind: Option<TextureKind>,
    /// GetTickCount at its look-up.
    since: u32,
    path: [u8; RECORD_TEXT],
}

/// A loaded texture held for the game: a respawn's query gets it.
struct Kept {
    texture: Texture,
    bytes: u32,
    used: u32,
    path: [u8; RECORD_TEXT],
}

/// A bake listed whose file was not on disk when it was listed (the tail
/// lists it, the resources manager writes the file and mounts it later).
/// Its texture is off the texture streamer meanwhile (`Streamed`, what the
/// flag was): the streamer reads mips from the file only.
enum Unsaved {
    /// Its save not destroyed yet: the texture the bake made, one reference
    /// held, is what a query of its path gets.
    Writing { path: PathKey, texture: Texture, streamed: Streamed, save: SaveId },
    /// Its save destroyed (`save.freed`: the file written and mounted, the
    /// path's queries load it again); the streamer's flag given back and the
    /// reference let go on the list's thread, at its next look-up or listing
    /// (`sweep`), not on the thread that destroyed the save.
    Written(Texture, Streamed),
}

/// A path as the unsaved bakes keep it: its 64-bit FNV-1a, not its 260
/// bytes (288 entries of the text were 78 KB of the arena's last 82 KB).
/// Two paths of one hash would share a texture: with at most 288 paths at
/// once, about 2^-47.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PathKey(u64);

impl PathKey {
    fn of(path: &[u8]) -> PathKey {
        PathKey(Fnv::new().bytes(path).get())
    }
}

/// What happens to the unsaved bakes.
#[derive(Clone, Copy)]
enum UnsavedEvent<'p> {
    /// The tail listed `path`, its texture (off the streamer, what its flag
    /// was) and its save.
    Listed { path: &'p [u8], texture: Texture, streamed: Streamed, save: SaveId },
    /// A save destroyed.
    SaveFreed(SaveId),
}

/// What a listing came to (`on_listed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listing {
    /// Held until written: the record stays.
    Held,
    /// No room: the record goes.
    Unlisted,
}

/// The unsaved bakes' one transition: a listing takes a free entry
/// (Writing; the caller holds its texture, under the same lock), a save
/// destroyed turns its entry Written.
/// Nothing else changes them; `sweep` empties the Written ones.
fn unsaved(table: &mut [Option<Unsaved>], event: UnsavedEvent) -> Option<Listing> {
    match event {
        UnsavedEvent::Listed { path, texture, streamed, save } => {
            let Some(free) = table.iter().position(Option::is_none) else { return Some(Listing::Unlisted) };
            table[free] = Some(Unsaved::Writing { path: PathKey::of(path), texture, streamed, save });
            Some(Listing::Held)
        }
        UnsavedEvent::SaveFreed(freed) => {
            for slot in table.iter_mut() {
                if let Some(Unsaved::Writing { texture, streamed, save, .. }) = *slot
                    && save == freed
                {
                    *slot = Some(Unsaved::Written(texture, streamed));
                }
            }
            None
        }
    }
}

/// The Written entries emptied, their textures into `gone` (given back to
/// the streamer and released by the caller with the lock let go, [`written`]):
/// how many.
fn sweep(table: &mut [Option<Unsaved>], gone: &mut [Option<(Texture, Streamed)>]) -> usize {
    let mut count = 0;
    for slot in table.iter_mut() {
        if let Some(Unsaved::Written(texture, streamed)) = *slot
            && count < gone.len()
        {
            gone[count] = Some((texture, streamed));
            count += 1;
            *slot = None;
        }
    }
    count
}

/// Swept textures whose files are written: back on the streamer as they
/// were, and their references let go.
fn written(gone: &[Option<(Texture, Streamed)>]) {
    for (texture, streamed) in gone.iter().flatten() {
        texture.restream(*streamed);
        texture.release();
    }
}

/// The texture of an unsaved bake of `path` (one Writing).
fn writing(table: &[Option<Unsaved>], path: &[u8]) -> Option<Texture> {
    let key = PathKey::of(path);
    table.iter().flatten().find_map(|entry| match entry {
        Unsaved::Writing { path: of, texture, .. } if *of == key => Some(*texture),
        _ => None,
    })
}

struct Tables {
    owners: [Option<Owner>; OWNERS],
    kept: [Option<Kept>; KEPT],
    kept_bytes: u32,
    kept_clock: u32,
    /// A waiting query and its owner's index.
    waiters: [Option<(Waiter, u8)>; WAITERS],
    unsaved: [Option<Unsaved>; UNSAVED],
    /// The folder's physical path with its separator, NUL-ended, as the
    /// game's start had it (the trim's files are under it); empty before
    /// that, or when it did not fit.
    folder: [u8; FOLDER],
}

static TABLES: Lock<Tables> = Lock::new(Tables {
    owners: [const { None }; OWNERS],
    kept: [const { None }; KEPT],
    kept_bytes: 0,
    kept_clock: 0,
    waiters: [const { None }; WAITERS],
    unsaved: [const { None }; UNSAVED],
    folder: [0; FOLDER],
});
/// The owners in the table: finish_query's quick test, read without the lock.
static OWNED: AtomicU32 = AtomicU32::new(0);

/// What translate_query does with a query (`lookup`).
enum Looked {
    /// It bakes or loads (the path's owner when the table has room).
    Go,
    /// A query of the same path is under way: it waits (a reference to its
    /// model instance kept).
    Waits,
    /// A texture of the path is held (loaded, or baked and not written
    /// yet): the query gets it at once.
    Held(Texture),
}

/// translate_query's look-up. An owner listed for STALE_MS (one that never
/// ended: none is known) is taken over by this query, its waiters with it.
fn lookup(thread: &Thread, at: &Lookup) -> Looked {
    let (Some(path), Some(query), Some(parameters)) = (at.path, at.query, at.parameters) else { return Looked::Go };
    let (kind, now) = (parameters.kind(), files::tick_count());
    let (mut gone, mut went) = ([None; UNSAVED], 0);
    let looked = TABLES.with(thread, |t| {
        went = sweep(&mut t.unsaved, &mut gone);
        if kind.is_some() {
            if let Some(texture) = writing(&t.unsaved, path) {
                return Looked::Held(texture);
            }
            for kept in t.kept.iter_mut().flatten() {
                if text(&kept.path) == path {
                    t.kept_clock = t.kept_clock.wrapping_add(1);
                    kept.used = t.kept_clock;
                    return Looked::Held(kept.texture);
                }
            }
        }
        let owner = t.owners.iter().position(|o| o.as_ref().is_some_and(|o| text(&o.path) == path));
        match owner {
            Some(i) => {
                let owner = t.owners[i].as_mut().expect("the owner just found");
                if now.wrapping_sub(owner.since) > STALE_MS {
                    owner.query = query;
                    owner.surface = at.surface;
                    owner.kind = kind;
                    owner.since = now;
                    return Looked::Go;
                }
                let waiting = t.waiters.iter().flatten().filter(|(_, of)| usize::from(*of) == i).count();
                let free = t.waiters.iter().position(Option::is_none);
                match (free, kind, at.surface, at.cook) {
                    (Some(free), Some(kind), Some(surface), Some(cook))
                        if owner.kind == Some(kind) && waiting < PER_OWNER =>
                    {
                        let model = parameters.model();
                        if let Some(model) = model {
                            model.hold();
                        }
                        t.waiters[free] = Some((Waiter { query, surface, model, kind, cook }, i as u8));
                        Looked::Waits
                    }
                    _ => Looked::Go,
                }
            }
            None => {
                if let Some(slot) = t.owners.iter_mut().find(|o| o.is_none()) {
                    let mut text = [0u8; RECORD_TEXT];
                    if join(&mut text, path, b"") {
                        *slot = Some(Owner { query, surface: at.surface, kind, since: now, path: text });
                        OWNED.fetch_add(1, Ordering::Relaxed);
                    }
                }
                Looked::Go
            }
        }
    });
    written(&gone[..went]);
    looked
}

/// How a texture was made: a bake (its texture not held), or a load (held
/// for the game besides).
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Baked,
    Loaded,
}

/// The end of an owner's query: its waiting queries into `out` and their
/// count, the owner out of the table; none when the query owns nothing. A
/// texture made (`made`): none also, the owner kept, unless the texture is
/// in the owner's surface's slot of its type, as the bake and the load put
/// it. A loaded texture is held for the game (`keep`).
fn take(thread: &Thread, query: Option<Query>, made: Option<(How, &Made)>,
        out: &mut [Option<Waiter>; PER_OWNER]) -> Option<usize> {
    let (mut gone, mut went) = ([None; KEPT], 0);
    let count = TABLES.with(thread, |t| {
        let i = query.and_then(|query| t.owners.iter().rposition(|o| o.as_ref().is_some_and(|o| o.query == query)))?;
        let owner = t.owners[i].as_ref().expect("the owner just found");
        if let Some((_, made)) = made {
            let (Some(texture), Some(surface), Some(kind)) = (made.texture, made.surface, made.kind) else {
                return None;
            };
            if owner.surface != Some(surface) || owner.kind != Some(kind) || !surface.holds(kind, texture) {
                return None;
            }
        }
        let mut count = 0;
        for slot in t.waiters.iter_mut() {
            if let Some((waiter, of)) = *slot
                && usize::from(of) == i
                && count < PER_OWNER
            {
                out[count] = Some(waiter);
                count += 1;
                *slot = None;
            }
        }
        if let Some((How::Loaded, made)) = made
            && let Some(texture) = made.texture
        {
            went = keep(t, i, texture, &mut gone);
        }
        t.owners[i] = None;
        OWNED.fetch_sub(1, Ordering::Relaxed);
        Some(count)
    });
    for texture in gone[..went].iter().flatten() {
        texture.release();
    }
    count
}

/// A loaded texture (the owner `i`'s) held for the game: one reference
/// more, the least used let go past KEPT or KEPT_BYTES (into `gone`,
/// released by the caller with the lock let go). How many went.
fn keep(t: &mut Tables, i: usize, texture: Texture, gone: &mut [Option<Texture>; KEPT]) -> usize {
    let Some(owner) = t.owners[i].as_ref() else { return 0 };
    let path = text(&owner.path);
    let bytes = List::size_of(path);
    if bytes == 0 || bytes > KEPT_BYTES || t.kept.iter().flatten().any(|kept| text(&kept.path) == path) {
        return 0;
    }
    let mut count = 0;
    loop {
        let free = t.kept.iter().position(Option::is_none);
        // the first of the least used
        let mut oldest: Option<(usize, u32)> = None;
        for (at, kept) in t.kept.iter().enumerate() {
            if let Some(kept) = kept
                && oldest.is_none_or(|(_, used)| kept.used < used)
            {
                oldest = Some((at, kept.used));
            }
        }
        if let Some(free) = free
            && t.kept_bytes.wrapping_add(bytes) <= KEPT_BYTES
        {
            let mut held = [0u8; RECORD_TEXT];
            if !join(&mut held, path, b"") {
                return count;
            }
            texture.hold();
            t.kept_clock = t.kept_clock.wrapping_add(1);
            t.kept[free] = Some(Kept { texture, bytes, used: t.kept_clock, path: held });
            t.kept_bytes = t.kept_bytes.wrapping_add(bytes);
            return count;
        }
        let Some((oldest, _)) = oldest else { return count };
        let Some(let_go) = t.kept[oldest].take() else { return count };
        gone[count] = Some(let_go.texture);
        count += 1;
        t.kept_bytes = t.kept_bytes.wrapping_sub(let_go.bytes);
    }
}

/// The texture made: the waiting queries of the path the query owns get it,
/// when it is in the owner's surface's slot.
fn share(thread: &Thread, made: &Made, how: How) {
    let mut out = [None; PER_OWNER];
    let (Some(count), Some(texture)) = (take(thread, made.query, Some((how, made)), &mut out), made.texture) else {
        return;
    };
    for waiter in out[..count].iter().flatten() {
        waiter.give(texture);
    }
}

// ---- the hooks -------------------------------------------------------------------

/// `bake.game_start`: game::game's delete of the folder, only when its
/// bakes are not what this game bakes (then stamped); else kept. Either way
/// the code goes on past the delete's call.
pub fn on_game_start(ctx: &mut Context<'_>) -> Flow<BakeCacheOnGameStartExit> {
    let Some(folder) = Folder::at(ctx) else { return Flow::Continue };
    TABLES.with(ctx.thread(), |t| {
        self::folder(&mut t.folder, folder.path());
    });
    let mut own = Ok(OwnLayers::new());
    let data = game_data(ctx.thread(), &mut own);
    let own = own.ok();
    let layers = own.as_ref().map(OwnLayers::count);
    OWN_LAYERS.with(ctx.thread(), |known| *known = own);
    let keep = decide(read_stamp(folder.path()), data.as_ref());
    match keep {
        Keep::Kept => seed_folder(ctx.thread(), folder.path()),
        Keep::Deleted { inputs } => {
            folder.delete();
            stamp(folder.path(), inputs);
        }
    }
    // the kept files can fill the list exactly, and the first bake's
    // push_back comes before any trim
    room_for_one(ctx.thread());
    let what = match keep {
        Keep::Kept => "kept: ",
        Keep::Deleted { .. } => "deleted (another format, other game data or no stamp): ",
    };
    let (mut text, inputs) = ([0u8; STAMP], data.map(|data| data.inputs()));
    let n = inputs.map_or(0, |inputs| made_text(&mut text, BAKE_FORMAT, inputs) - 2);
    let made = core::str::from_utf8(&text[..n]).unwrap_or("");
    log::line(&[Text("bake_cache: the baked textures "), Text(what),
                Text(if inputs.is_some() { made } else { "the game data not found, not stamped" })]);
    match layers {
        Some(count) => log::line(&[Text("bake_cache: the game data's own camouflage textures: "), Dec(count as u32)]),
        None => log::line(&[Text("bake_cache: the game data's own camouflage textures not read: each asked for")]),
    }
    Flow::Exit(BakeCacheOnGameStartExit::Kept)
}

/// `bake.trim`: remove_unwanted_files, whole (after each bake's record is
/// pushed, by the list's one push_back 0x12F3F2): a full list grows
/// (`room_for_one`), so the next bake's record has its room; then while the
/// list holds too much (`over`), its oldest record with no load under way
/// goes, and its file. The game's own walk let go of every other record
/// from the oldest on and went on past the list's new end to its old one,
/// so a trim of more than half the list (a full disk's) read records no
/// longer there.
pub fn on_trim(ctx: &mut Context<'_>) -> Flow<BakeCacheOnTrimExit> {
    let mut at = [0u8; PATH];
    let base = TABLES.with(ctx.thread(), |t| {
        let base = text(&t.folder).len();
        at[..base].copy_from_slice(&t.folder[..base]);
        base
    });
    let limit = folder_limit(files::disk_free(&at[..base]));
    let mut gone = 0u32;
    // a full list grows; a list that cannot leaves its oldest instead (`over`)
    room_for_one(ctx.thread());
    while List::held().is_some_and(|held| over(held, limit)) {
        // every record loading: nothing to let go
        let Some(record) = List::oldest() else { break };
        let mut of = [0u8; RECORD_TEXT];
        let named = record.path().is_some_and(|path| join(&mut of, path, b""));
        record.remove();
        gone += 1;
        // its file, unless another record of its path is left (two queries
        // baked it before either was listed: the same bytes)
        if base != 0
            && named
            && List::size_of(text(&of)) == 0
            && let Some(name) = text(&of).strip_prefix(PREFIX)
            && join(&mut at[base..], name, b"")
        {
            files::delete(path(&at));
        }
    }
    if gone != 0
        && let Some(held) = List::held()
    {
        TRIMMED.line(ctx.thread(), &[Text("bake_cache: the oldest baked textures let go: "), Dec(gone),
                                     Text("; the folder holds "), Dec(held.bytes >> 20), Text(" MB in "),
                                     Dec(held.records), Text(" files, at most "), Dec(limit >> 20), Text(" MB")]);
    }
    Flow::Exit(BakeCacheOnTrimExit::Returned)
}

/// `bake.free` (after patch 121's, order 1): the tail has listed its bake
/// (push_back 0x12F3F2, the list's last record) and goes on to count its
/// bytes, trim the list and finish its query, whose save the resources
/// manager writes and mounts later. Its file is not there until then, and
/// two readers ask for it by its path: a query of the path that finds the
/// record (on_baked_texture_loaded 0x12DB66 fails it: its surface keeps the
/// item's own texture for as long as its model lives), and the texture
/// streamer, which drops a texture's mips when it is far or the pools are
/// full and loads them again from its file (process_streaming 0x154875;
/// a failed load is dropped, 0x154C30: the texture stays at the mips it
/// has, blurred). So the bake's texture comes off the streamer (it keeps
/// the mips it was made with) and, with a save, is held and given to every
/// query of its path until the save is destroyed (`on_written`), then
/// goes back on the streamer. A bake with no save (patch 121's saves at
/// their bound, no memory for a descriptor), none of its texture, or no
/// entry free, is not listed: its record goes (with its bytes, which the
/// tail then counts back), its texture stays off the streamer for good (no
/// file will be there), and the next query of its path bakes it again.
pub fn on_listed(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let Some(listed) = Listed::at(ctx) else { return Flow::Continue };
    let Some(record) = List::newest() else { return Flow::Continue };
    let mut path = [0u8; RECORD_TEXT];
    let named = record.path().is_some_and(|p| join(&mut path, p, b""));
    // the tail's frame holds a reference to it until its epilogue
    let streamed = listed.texture.map(Texture::unstream);
    let (mut gone, mut went) = ([None; UNSAVED], 0);
    let listing = match (listed.texture, streamed, listed.save) {
        (Some(texture), Some(streamed), Some(save)) if named => TABLES.with(ctx.thread(), |t| {
            went = sweep(&mut t.unsaved, &mut gone);
            let listing = unsaved(&mut t.unsaved, UnsavedEvent::Listed { path: text(&path), texture, streamed, save });
            if listing == Some(Listing::Held) {
                texture.hold();
            }
            listing
        }),
        _ => Some(Listing::Unlisted),
    };
    if listing == Some(Listing::Unlisted) {
        record.remove();
    }
    written(&gone[..went]);
    Flow::Continue
}

/// `save.freed` (after patch 121's, order 1): a save destroyed, its file
/// written and mounted; its unsaved bake's texture goes back on the
/// streamer and is let go at the list's next look-up or listing, and the
/// path's queries load the file again.
pub fn on_written(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(save) = baker::save_freed(ctx) {
        TABLES.with(ctx.thread(), |t| unsaved(&mut t.unsaved, UnsavedEvent::SaveFreed(save)));
    }
    Flow::Continue
}

/// `bake.check_crc`: a record of CRC 0 (one the start made of a kept file)
/// takes the CRC loaded; then the game's compare.
pub fn on_check_crc(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(check) = CheckCrc::at(ctx)
        && check.crc() == 0
    {
        check.set_crc(check.loaded);
    }
    Flow::Continue
}

/// `bake.lookup`: a path under way leaves translate_query by its end with
/// the query not finished (it waits); a held texture is given to the query
/// at once, and it leaves the same way; else the game's look-up.
pub fn on_lookup(ctx: &mut Context<'_>) -> Flow<BakeCacheOnLookupExit> {
    let at = Lookup::at(ctx);
    match lookup(ctx.thread(), &at) {
        Looked::Go => Flow::Continue,
        Looked::Waits => Flow::Exit(BakeCacheOnLookupExit::NotBaked),
        Looked::Held(texture) => {
            // the waiter a query given a held texture at once is: no model
            // reference taken
            if let (Some(query), Some(surface), Some(kind), Some(cook)) =
                (at.query, at.surface, at.parameters.and_then(|p| p.kind()), at.cook)
            {
                Waiter { query, surface, model: None, kind, cook }.give(texture);
            }
            Flow::Exit(BakeCacheOnLookupExit::NotBaked)
        }
    }
}

/// `bake.baked`: a bake's texture made; the waiting queries get it.
pub fn on_baked(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(made) = Made::baked(ctx) {
        share(ctx.thread(), &made, How::Baked);
    }
    Flow::Continue
}

/// `bake.loaded`: a load's texture made; the waiting queries get it, the
/// texture is held for the game.
pub fn on_loaded(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(made) = Made::loaded(ctx) {
        share(ctx.thread(), &made, How::Loaded);
    }
    Flow::Continue
}

/// `bake.finish`: an owner that ends with nothing shared (an error, a query
/// made again, a texture not where it was looked for): the function, then
/// each waiting query made again. Every other query: the function, at once.
pub fn on_finish(ctx: &mut Context<'_>) -> Flow<BakeCacheOnFinishExit> {
    if OWNED.load(Ordering::Relaxed) == 0 {
        return Flow::Continue;
    }
    let Some(finish) = Finish::at(ctx) else { return Flow::Continue };
    let mut out = [None; PER_OWNER];
    let Some(count) = take(ctx.thread(), finish.query, None, &mut out).filter(|&count| count > 0) else {
        return Flow::Continue;
    };
    finish.call();
    for waiter in out[..count].iter().flatten() {
        waiter.retranslate();
    }
    Flow::Exit(BakeCacheOnFinishExit::Done)
}

// ---- the CRC-32 step --------------------------------------------------------------

/// `crc32.step`: the game's CRC-32 step, folded or sliced (`vostok::crc32::update`).
pub fn on_crc_step(ctx: &mut Context<'_>) -> Flow<BakeCacheOnCrcStepExit> {
    match CrcCall::at(ctx) {
        // no CRC or no bytes to read: the game's own step
        None => return Flow::Continue,
        // a count of 0 reads nothing, not even the CRC (EAX may be anything)
        Some(CrcCall::Empty) => crc_step::done_empty(ctx),
        Some(CrcCall::Bytes(step)) => {
            let crc = crc_step::update(step.crc(), step.bytes());
            step.done(ctx, crc);
        }
    }
    Flow::Exit(BakeCacheOnCrcStepExit::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings() {
        let mut out = [0xAAu8; 8];
        assert!(join(&mut out, b"abc", b"de"));
        assert_eq!(text(&out), b"abcde");
        assert!(!join(&mut out, b"abcd", b"efgh"));
        assert_eq!(&out[..7], b"abcdefg");
        let mut at = [0u8; 10];
        assert_eq!(folder(&mut at, Some(b"c:\\x")), 5);
        assert_eq!(text(&at), b"c:\\x\\");
        assert_eq!(folder(&mut at, Some(b"c:/x/")), 5);
        assert_eq!(folder(&mut at, Some(b"")), 0);
        assert_eq!(folder(&mut at, Some(b"123456789")), 0);
        assert_eq!(folder(&mut at, None), 0);
    }

    #[test]
    fn stamps() {
        let mut out = [0u8; STAMP];
        let n = made_text(&mut out, 1, 0x7A07_992F_99F5_AA9C);
        assert_eq!(&out[..n], b"Skhid baked textures, format 1, inputs 7a07992f99f5aa9c\r\n");
        assert_eq!(Stamp::parse(&out[..n]), Some(Stamp { format: 1, inputs: 0x7A07_992F_99F5_AA9C }));
        let n = made_text(&mut out, u32::MAX, u64::MAX);
        assert_eq!(n, 66);
        for other in [&b"Skhid baked textures, revision 54\r\n"[..], b"Skhid baked textures, format 1, inputs 7a07992f99f5aa9c",
                      b"Skhid baked textures, format 1, inputs 7a07992f99f5aa9\r\n",
                      b"Skhid baked textures, format 1, inputs 7A07992F99F5AA9C\r\n",
                      b"Skhid baked textures, format x, inputs 7a07992f99f5aa9c\r\n", b""] {
            assert_eq!(Stamp::parse(other), None, "{:?}", core::str::from_utf8(other));
        }
        assert_eq!(patch_number(b"resources.db.patch_54"), Some(54));
        for other in [&b"resources.db.patch_054"[..], b"resources.db.patch_0", b"resources.db.patch_256",
                      b"resources.db.patch_", b"resources.db.patch_5.tmp", b"resources.db"] {
            assert_eq!(patch_number(other), None);
        }
    }

    #[test]
    fn kept_while_the_format_and_the_game_data_are_this_game_s() {
        let mut data = GameData([Patch::Nothing; 256]);
        data.0[40] = Patch::Files(1);
        data.0[54] = Patch::Files(2);
        data.0[55] = Patch::Nothing;
        let now = data.inputs();
        let made = |format, inputs| Some(Stamp { format, inputs });
        let deleted = Keep::Deleted { inputs: Some(now) };
        assert_eq!(decide(made(BAKE_FORMAT, now), Some(&data)), Keep::Kept);
        assert_eq!(decide(made(BAKE_FORMAT + 1, now), Some(&data)), deleted);
        assert_eq!(decide(made(BAKE_FORMAT, now ^ 1), Some(&data)), deleted);
        assert_eq!(decide(None, Some(&data)), deleted);
        assert_eq!(decide(made(BAKE_FORMAT, now), None), Keep::Deleted { inputs: None }, "the game data not known");
    }

    /// The code that decides the bytes a bake makes: patch 121's bake, the
    /// baker's API, the weapons' camouflage and decals (patches 44 and 47,
    /// and 44's part in the baker).
    /// An exe patch of the baker's own code (0x11F000..0x120000,
    /// 0x12C000..0x133000) is such a change too.
    const BAKE_CODE: [&[u8]; 9] = [include_bytes!("bake_async.rs"), include_bytes!("bake_async.toml"),
                                   include_bytes!("vostok/bake_gpu.rs"), include_bytes!("vostok/bake_hold.rs"),
                                   include_bytes!("vostok/baker.rs"),
                                   include_bytes!("../../../weapon_camo_026g.asm"),
                                   include_bytes!("../../../weapon_decals_026g.asm"),
                                   include_bytes!("weapon_camo.rs"), include_bytes!("weapon_camo.toml")];
    #[test]
    fn the_folder_holds_three_gib_or_what_a_full_disk_leaves() {
        assert_eq!(folder_limit(None), FOLDER_BYTES);
        assert_eq!(folder_limit(Some(DISK_LOW)), FOLDER_BYTES);
        assert_eq!(folder_limit(Some(u64::MAX)), FOLDER_BYTES);
        assert_eq!(folder_limit(Some(DISK_LOW - 1)), FOLDER_BYTES_DISK_LOW);
        assert_eq!(folder_limit(Some(0)), FOLDER_BYTES_DISK_LOW);
        // a kept folder and one bake's file (5.6 MB at most) more stay in 32 bits
        assert!(u64::from(FOLDER_BYTES) + (8 << 20) < 1 << 32);
        const { assert!(SEED_BYTES < FOLDER_BYTES) };
    }

    #[test]
    fn the_list_is_trimmed_past_its_bytes_or_with_no_room_left() {
        // a full list grows twice its room: the baker's 1024, then 2048 ...
        assert_eq!((grown(1024), grown(2048), grown(0)), (2048, 4096, 2));
        let held = |records, bytes| Held { records, room: 4096, bytes };
        assert!(!over(held(0, 0), FOLDER_BYTES));
        assert!(!over(held(4095, FOLDER_BYTES), FOLDER_BYTES));
        assert!(over(held(1, FOLDER_BYTES + 1), FOLDER_BYTES));
        // the next push_back needs a free record
        assert!(over(held(4096, 0), FOLDER_BYTES));
        assert!(over(held(1, 1), 0));
        // a list with no room at all (never made) is over: the walk ends at its first look
        assert!(over(Held { records: 0, room: 0, bytes: 0 }, FOLDER_BYTES));
    }

    /// BAKE_CODE's hash (its bytes but '\r') as BAKE_FORMAT was set.
    // The weapon_camo.toml filter only affects drawing existing bakes. The files remain format 2.
    // Patch 121's starts in turn (#3601) change when a bake starts and its Flushes, not its bytes.
    // The table grew into the old decal press slot. Only the PRESS address in
    // the assembly command moved. The decal instructions and bake format are unchanged.
    // weapon_camo.toml gives its gbuffer.bake_host handler an order among the site's others: no bake reads it.
    // Patch 497: a character's bake with no camouflage layer asks for no mask, which only a camouflage reads.
    const BAKE_CODE_HASH: u64 = 0xae3f_27e5_a356_6354;

    #[test]
    fn the_bake_code_is_this_format() {
        let hash = BAKE_CODE.iter().fold(inputs::Fnv::new(), |hash, code| {
            code.iter().filter(|&&b| b != b'\r').fold(hash, |hash, &b| hash.bytes(&[b])).bytes(&[0])
        });
        assert_eq!(hash.get(), BAKE_CODE_HASH,
                   "the bake code changed (BAKE_CODE): if a bake makes other bytes of the same game data now, bump \
                    BAKE_FORMAT (every player's folder is deleted once); either way \
                    set BAKE_CODE_HASH to {:#018x}", hash.get());
    }
}
