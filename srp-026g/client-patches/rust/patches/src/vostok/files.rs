//! Files, through kernel32 as the exe imports it (its IAT slots, `raw`):
//! open, read, write and close a file, delete one, make a folder, and walk
//! a folder's names (FindFirstFileA / FindNextFileA). A path is a C string
//! the patch built ([`Path`]: its bytes up to a NUL); what Windows returns
//! is typed here. The tick count (GetTickCount) is here too: kernel32's.
//!
//! The calls are made in the order a patch makes them: a [`File`] or a
//! [`Find`] is closed when it is dropped, so a patch drops it where the
//! close belongs.

use core::ffi::{CStr, c_void};
use core::ptr::null_mut;

use crate::raw;

/// A C string a patch built: bytes up to (and with) a NUL.
#[derive(Clone, Copy, Debug)]
pub struct Path<'a>(&'a [u8]);

impl<'a> From<&'a CStr> for Path<'a> {
    fn from(path: &'a CStr) -> Path<'a> {
        Path(path.to_bytes_with_nul())
    }
}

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

/// CreateFileA's INVALID_HANDLE_VALUE, FindFirstFileA's none.
const INVALID: usize = usize::MAX;
const GENERIC_READ: u32 = 1 << 31;
const GENERIC_WRITE: u32 = 1 << 30;
const FILE_SHARE_READ: u32 = 1;
const FILE_SHARE_WRITE: u32 = 2;
const CREATE_NEW: u32 = 1;
const CREATE_ALWAYS: u32 = 2;
const OPEN_EXISTING: u32 = 3;
const FILE_BEGIN: u32 = 0;
const FILE_END: u32 = 2;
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
        File::create(path, GENERIC_READ, FILE_SHARE_READ, OPEN_EXISTING)
    }

    /// The file made anew (emptied when it was there), for writing.
    pub fn create_always(path: Path) -> Option<File> {
        File::create(path, GENERIC_WRITE, FILE_SHARE_READ, CREATE_ALWAYS)
    }

    /// The file made anew, for reading and writing, which others may do too meanwhile.
    pub fn create_shared(path: Path) -> Option<File> {
        File::create(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, CREATE_ALWAYS)
    }

    /// A new, empty file, for writing; none when a file has the name (or it
    /// cannot be made).
    pub fn create_new(path: Path) -> Option<File> {
        File::create(path, GENERIC_WRITE, FILE_SHARE_READ, CREATE_NEW)
    }

    fn create(path: Path, access: u32, share: u32, disposition: u32) -> Option<File> {
        // SAFETY: the exe's import (its IAT slot, which the loader filled), a
        // NUL-ended path (Path), no security attributes and no template.
        let handle = unsafe {
            (raw::engine_create_file_a)(path.ptr(), access, share, null_mut(), disposition,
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

    /// Goes to its end: where that is.
    pub fn to_end(&mut self) -> u64 {
        self.go(0, FILE_END)
    }

    /// Goes to `offset` from its start.
    pub fn go_to(&mut self, offset: u64) {
        self.go(offset, FILE_BEGIN);
    }

    fn go(&mut self, offset: u64, from: u32) -> u64 {
        let mut at = [0; 2];
        // SAFETY: an open handle, the offset's two halves, `at` ours for the new place's.
        unsafe { (raw::engine_set_file_pointer_ex)(self.0, offset as u32, (offset >> 32) as u32, at.as_mut_ptr(), from) };
        u64::from(at[0]) | u64::from(at[1]) << 32
    }

    /// What was written is on the disk when this returns.
    pub fn flush(&mut self) {
        // SAFETY: an open handle.
        unsafe { (raw::engine_flush_file_buffers)(self.0) };
    }

    /// Writes `bytes`: how many WriteFile says it wrote.
    pub fn write(&mut self, bytes: &[u8]) -> u32 {
        let mut wrote = 0;
        // SAFETY: an open handle, `bytes` readable for its length.
        unsafe {
            (raw::engine_write_file)(self.0, bytes.as_ptr().cast(), bytes.len() as u32, &mut wrote, null_mut());
        }
        wrote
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

/// Makes a folder (none of its parents): whether this call made it.
pub fn create_folder(path: Path) -> bool {
    // SAFETY: the exe's import, a NUL-ended path, no security attributes.
    unsafe { (raw::engine_create_directory_a)(path.ptr(), null_mut()) != 0 }
}

/// Makes the folders a file is to be in, those there are not yet. A file with the name of one goes first, as the game's
/// own files have it.
pub fn create_folders_of(file: &CStr) {
    let mut path = file.to_bytes_with_nul().to_vec();
    for at in 1..path.len() {
        let separator = path[at];
        if matches!(separator, b'\\' | b'/') && path[at - 1] != b':' {
            path[at] = 0;
            delete(Path(&path));
            create_folder(Path(&path));
            path[at] = separator;
        }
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
