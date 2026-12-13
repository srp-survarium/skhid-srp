//! Files, through kernel32 as the exe imports it (its IAT slots, `raw`):
//! open, read, write and close a file, delete one, make a folder, and walk
//! a folder's names (FindFirstFileA / FindNextFileA). A path is a C string
//! the patch built ([`Path`]: its bytes up to a NUL); what Windows returns
//! is typed here. The tick count (GetTickCount) is here too: kernel32's.
//!
//! The calls are made in the order a patch makes them: a [`File`] or a
//! [`Find`] is closed when it is dropped, so a patch drops it where the
//! close belongs.

use core::ffi::c_void;
use core::ptr::null_mut;

use crate::raw;

/// A C string a patch built: bytes up to (and with) a NUL.
#[derive(Clone, Copy, Debug)]
pub struct Path<'a>(&'a [u8]);

impl<'a> Path<'a> {
    /// The empty path.
    pub const EMPTY: Path<'static> = Path(b"\0");

    /// The path of `bytes` up to its first NUL; none without one.
    pub fn new(bytes: &'a [u8]) -> Option<Path<'a>> {
        bytes.contains(&0).then_some(Path(bytes))
    }

    fn ptr(self) -> *const u8 {
        self.0.as_ptr()
    }
}

/// Why [`read_whole`] gave nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadRefusal {
    NotRead,
    /// Longer than it may be.
    TooBig,
    /// The game's allocator gave no room.
    NoRoom,
}

/// The whole file at `path`, `most` bytes at most, in room of the game's allocator for `with`
/// alone, given back when it returns.
pub fn read_whole<R>(path: Path, most: usize, with: impl FnOnce(&[u8]) -> R) -> Result<R, ReadRefusal> {
    let mut file = File::open(path).ok_or(ReadRefusal::NotRead)?;
    let allocator = super::gun_cook::allocator().ok_or(ReadRefusal::NoRoom)?;
    let room = most.checked_add(1).ok_or(ReadRefusal::TooBig)?;
    // SAFETY: the game's allocator, a size, a C string for its log.
    let at = unsafe { raw::engine_malloc(allocator, room as u32, c"srp read_whole".as_ptr().cast()) };
    if at.is_null() {
        return Err(ReadRefusal::NoRoom);
    }
    // SAFETY: the room just allocated, `room` bytes, ours alone until freed below.
    let buffer = unsafe { core::slice::from_raw_parts_mut(at.cast::<u8>(), room) };
    let result = match file.read_at(0, buffer) {
        None => Err(ReadRefusal::NotRead),
        Some(len) if len > most => Err(ReadRefusal::TooBig),
        Some(len) => Ok(with(buffer.get(..len).unwrap_or_default())),
    };
    super::gun_cook::free(at as usize as u32);
    result
}

/// CreateFileA's INVALID_HANDLE_VALUE, FindFirstFileA's none.
const INVALID: usize = usize::MAX;
const GENERIC_READ: u32 = 1 << 31;
const GENERIC_WRITE: u32 = 1 << 30;
const FILE_SHARE_READ: u32 = 1;
const CREATE_NEW: u32 = 1;
const CREATE_ALWAYS: u32 = 2;
const OPEN_EXISTING: u32 = 3;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

/// An open file (CreateFileA's handle), closed (CloseHandle) when dropped.
pub struct File(*mut c_void);

// SAFETY: a kernel handle any thread of the process may use; the File owns
// it alone, so it moves whole to the thread that has it.
unsafe impl Send for File {}

impl File {
    /// An existing file, for reading (others may read it too).
    pub fn open(path: Path) -> Option<File> {
        File::create(path, GENERIC_READ, OPEN_EXISTING)
    }

    /// The file made anew (emptied when it was there), for writing.
    pub fn create_always(path: Path) -> Option<File> {
        File::create(path, GENERIC_WRITE, CREATE_ALWAYS)
    }

    /// A new, empty file, for writing; none when a file has the name (or it
    /// cannot be made).
    pub fn create_new(path: Path) -> Option<File> {
        File::create(path, GENERIC_WRITE, CREATE_NEW)
    }

    fn create(path: Path, access: u32, disposition: u32) -> Option<File> {
        // SAFETY: the exe's import (its IAT slot, which the loader filled), a
        // NUL-ended path (Path), no security attributes and no template.
        let handle = unsafe {
            (raw::engine_create_file_a)(path.ptr(), access, FILE_SHARE_READ, null_mut(), disposition,
                                        FILE_ATTRIBUTE_NORMAL, null_mut())
        };
        (handle as usize != INVALID).then(|| File(handle))
    }

    /// Reads up to `into.len()` bytes: how many it read, none when ReadFile
    /// failed.
    pub fn read(&mut self, into: &mut [u8]) -> Option<u32> {
        let mut got = 0;
        // SAFETY: an open handle, `into` writable for its length, `got` ours.
        let done = unsafe {
            (raw::engine_read_file)(self.0, into.as_mut_ptr().cast(), into.len() as u32, &mut got, null_mut())
        };
        (done != 0).then_some(got)
    }

    /// Up to `into.len()` bytes at `offset` from the file's start (64 bits:
    /// `resources.db` is 6 GB): how many, fewer only at its end; none when
    /// the seek or a read failed.
    pub fn read_at(&mut self, offset: u64, into: &mut [u8]) -> Option<usize> {
        let seek = set_file_pointer()?;
        let (low, mut high) = (offset as u32, (offset >> 32) as u32);
        // SAFETY: kernel32's own export, an open handle, `high` ours;
        // FILE_BEGIN. It answers the new position's low half, the high
        // half into `high`.
        let at = unsafe { raw::engine_set_file_pointer(seek, self.0, low, (&raw mut high).cast(), 0) };
        // SetFilePointer can return all ones for either a valid position or an error.
        // SAFETY: GetLastError reads this thread's status immediately after the seek.
        if at == u32::MAX && unsafe { (raw::engine_get_last_error)() } != 0 {
            return None;
        }
        if at != low || u64::from(high) != offset >> 32 {
            return None;
        }
        let mut done = 0;
        while done < into.len() {
            match self.read(into.get_mut(done..)?)? {
                0 => break,
                n => done += n as usize,
            }
        }
        Some(done)
    }

    /// Writes `bytes` (what WriteFile says is not asked).
    pub fn write(&mut self, bytes: &[u8]) {
        let mut wrote = 0;
        // SAFETY: an open handle, `bytes` readable for its length.
        unsafe {
            (raw::engine_write_file)(self.0, bytes.as_ptr().cast(), bytes.len() as u32, &mut wrote, null_mut());
        }
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: the handle CreateFileA gave, closed once.
        unsafe {
            (raw::engine_close_handle)(self.0);
        }
    }
}

/// kernel32's SetFilePointer, which the exe does not import.
fn set_file_pointer() -> Option<core::ptr::NonNull<c_void>> {
    // SAFETY: a module every process has, NUL-ended export names.
    unsafe {
        let kernel = (raw::engine_get_module_handle_a)(c"kernel32.dll".as_ptr().cast());
        if kernel.is_null() {
            return None;
        }
        core::ptr::NonNull::new((raw::engine_get_proc_address)(kernel, c"SetFilePointer".as_ptr().cast()))
    }
}

/// Deletes a file: whether it went.
pub fn delete(path: Path) -> bool {
    // SAFETY: the exe's import, a NUL-ended path.
    unsafe { (raw::engine_delete_file_a)(path.ptr()) != 0 }
}

/// Makes a folder (none of its parents; what CreateDirectoryA says is not
/// asked).
pub fn create_folder(path: Path) {
    // SAFETY: the exe's import, a NUL-ended path, no security attributes.
    unsafe {
        (raw::engine_create_directory_a)(path.ptr(), null_mut());
    }
}

/// The bytes free for the user on the drive of `path` (a path that starts
/// with a drive letter, "c:\..."); none for any other path, or when Windows
/// does not say. Asked of the drive's root: the exe imports only
/// GetDiskFreeSpaceExW, and a root is the same letters in any code page.
pub fn disk_free(path: &[u8]) -> Option<u64> {
    let &[letter, b':', ..] = path else { return None };
    letter.is_ascii_alphabetic().then_some(())?;
    let (root, mut free) = ([u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0], 0u64);
    // SAFETY: the exe's import: a NUL-ended wide path, a ULARGE_INTEGER of
    // ours for the caller's free bytes, the two totals not asked.
    let told = unsafe {
        (raw::engine_get_disk_free_space_ex_w)(root.as_ptr().cast(), (&raw mut free).cast(), null_mut(), null_mut())
    };
    (told != 0).then_some(free)
}

/// The ms since Windows started (GetTickCount; wraps after 49 days).
pub fn tick_count() -> u32 {
    // SAFETY: the exe's import, no arguments.
    unsafe { (raw::engine_get_tick_count)() }
}

/// A WIN32_FIND_DATAA: what FindFirstFileA and FindNextFileA write of a
/// name a folder holds (320 bytes).
pub struct FindData([u8; 320]);

impl FindData {
    pub const fn new() -> FindData {
        FindData([0; 320])
    }

    fn word(&self, at: usize) -> u32 {
        u32::from_le_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]])
    }

    /// A folder, not a file (dwFileAttributes's FILE_ATTRIBUTE_DIRECTORY).
    pub fn is_folder(&self) -> bool {
        self.word(0) & FILE_ATTRIBUTE_DIRECTORY != 0
    }

    /// The file's size, none for one of 4 GiB or more (nFileSizeHigh not 0).
    pub fn size(&self) -> Option<u32> {
        (self.word(28) == 0).then(|| self.word(32))
    }

    /// ftLastWriteTime: when it was last written (FILETIME, 100 ns since 1601).
    pub fn last_written(&self) -> u64 {
        u64::from(self.word(20)) | u64::from(self.word(24)) << 32
    }

    /// cFileName: the name, up to its NUL.
    pub fn name(&self) -> &[u8] {
        let name = &self.0[44..];
        &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())]
    }
}

impl Default for FindData {
    fn default() -> FindData {
        FindData::new()
    }
}

/// A walk of the names a pattern matches (FindFirstFileA's handle), closed
/// (FindClose) when dropped.
pub struct Find(*mut c_void);

impl Find {
    /// The first name `pattern` matches, in `data`; none when none does.
    pub fn first(pattern: Path, data: &mut FindData) -> Option<Find> {
        // SAFETY: the exe's import, a NUL-ended pattern, `data` the 320
        // bytes of a WIN32_FIND_DATAA.
        let handle = unsafe { (raw::engine_find_first_file_a)(pattern.ptr(), data.0.as_mut_ptr().cast()) };
        (handle as usize != INVALID).then(|| Find(handle))
    }

    /// The next name, in `data`: whether there was one.
    pub fn next(&mut self, data: &mut FindData) -> bool {
        // SAFETY: the handle FindFirstFileA gave, `data` as first's.
        unsafe { (raw::engine_find_next_file_a)(self.0, data.0.as_mut_ptr().cast()) != 0 }
    }
}

impl Drop for Find {
    fn drop(&mut self) {
        // SAFETY: the handle FindFirstFileA gave, closed once.
        unsafe {
            (raw::engine_find_close)(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_data_fields() {
        let mut data = FindData::new();
        data.0[0] = 0x10;
        data.0[32..36].copy_from_slice(&1234u32.to_le_bytes());
        data.0[44..49].copy_from_slice(b"a.dds");
        data.0[20..28].copy_from_slice(&0x0123_4567_89AB_CDEFu64.to_le_bytes());
        assert_eq!(data.last_written(), 0x0123_4567_89AB_CDEF);
        assert!(data.is_folder());
        assert_eq!(data.size(), Some(1234));
        assert_eq!(data.name(), b"a.dds");
        data.0[28] = 1;
        assert_eq!(data.size(), None);
        assert!(Path::new(b"x").is_none());
        assert!(Path::new(b"x\0").is_some());
    }
}
