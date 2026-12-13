//! The game's user folder (patch 390): `<game>\user`, the folder two above
//! the exe's `binaries\x86`, for everything the engine kept in
//! `<Documents>\survarium` (user.cfg, its log, the bake cache, the crash and
//! replay folders, our own files). The engine's one function that names it,
//! engine_world::get_user_data_directory (0x18BD0), answers this one.
//!
//! Decided once, at the process's start, from the exe's path. The process
//! that makes the folder moves into it the settings an earlier game kept in
//! Documents and deletes the bake cache it left there (the launcher does the
//! same when it comes first); after that nothing reads Documents.

use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr::{NonNull, null, null_mut};

use super::context::{Context, Reg};
use super::files::{self, Path};
use super::hook::Thread;
use crate::raw;

/// MAX_PATH: what the engine's own folder had room for.
const ROOM: usize = 260;

/// The settings of `<Documents>\survarium` the user folder takes over: the
/// game's, and the launcher's and the updater's beside them.
const SETTINGS: [&[u8]; 4] =
    [b"user.cfg", b"launcher_skhid.route", b"launcher_skhid.route_played", b"launcher_skhid.torrent_reset"];

struct Folder(UnsafeCell<[u8; ROOM]>);
// SAFETY: written once by `decide`, at the process's first hook, before the
// engine has a thread of its own or has asked for the folder; only read
// after.
unsafe impl Sync for Folder {}
static FOLDER: Folder = Folder(UnsafeCell::new([0; ROOM]));

/// A path built in place, NUL-ended.
struct Built {
    bytes: [u8; ROOM],
    len: usize,
}

impl Built {
    fn of(text: &[u8]) -> Built {
        let mut built = Built { bytes: [0; ROOM], len: 0 };
        built.push(text);
        built
    }

    fn push(&mut self, part: &[u8]) {
        let end = self.len + part.len();
        assert!(end < ROOM, "user_folder: a path longer than MAX_PATH");
        self.bytes[self.len..end].copy_from_slice(part);
        self.bytes[end] = 0;
        self.len = end;
    }

    fn joined(&self, name: &[u8]) -> Built {
        let mut path = Built::of(&self.bytes[..self.len]);
        path.push(b"\\");
        path.push(name);
        path
    }

    fn path(&self) -> Path<'_> {
        Path::new(&self.bytes[..=self.len]).expect("NUL-ended")
    }
}

/// What deciding the folder did, for the log.
pub enum Decided {
    /// The folder was there.
    Kept,
    /// Made now; `moved` settings came from Documents, whose bake cache went.
    Made { moved: u32 },
}

/// Decides the folder: the process's first hook, once.
pub fn decide(_: &Thread) -> Decided {
    let mut folder = Built { bytes: [0; ROOM], len: 0 };
    // SAFETY: GetModuleFileNameA (the exe's import) writes at most ROOM bytes, its NUL included.
    let len =
        unsafe { (raw::engine_get_module_file_name_a)(null_mut(), folder.bytes.as_mut_ptr(), ROOM as u32) } as usize;
    assert!(len > 0 && len < ROOM, "user_folder: GetModuleFileNameA failed");
    // `<game>\binaries\x86\<exe>`: three names off
    folder.len = (0..3).fold(len, |end, _| {
        folder.bytes[..end].iter().rposition(|&b| b == b'\\').expect("the exe in <game>\\binaries\\x86")
    });
    folder.push(b"\\user");
    // SAFETY: Folder's rule: before any reader.
    unsafe { *FOLDER.0.get() = folder.bytes };
    if !files::create_folder(folder.path()) {
        return Decided::Kept;
    }
    Decided::Made { moved: take_over(&folder) }
}

/// The folder as decided, no NUL.
pub fn path(_: &Thread) -> &'static [u8] {
    // SAFETY: Folder's rule: no write after `decide`.
    let bytes: &'static [u8; ROOM] = unsafe { &*FOLDER.0.get() };
    let len = bytes.iter().position(|&b| b == 0).expect("NUL-ended");
    assert!(len > 0, "user_folder: asked before it was decided");
    &bytes[..len]
}

/// get_user_data_directory's answer: EAX the folder's C string, kept as long as the game runs.
pub fn answer(ctx: &mut Context<'_>) {
    let folder = path(ctx.thread());
    ctx.set_reg(Reg::Eax, folder.as_ptr() as u32);
}

/// `<Documents>\survarium`'s settings moved into `folder` (each that is there)
/// and its `streamed_textures` deleted: how many moved. No Documents folder: none.
fn take_over(folder: &Built) -> u32 {
    const CSIDL_PERSONAL: u32 = 5;
    let mut documents = Built { bytes: [0; ROOM], len: 0 };
    // SAFETY: SHGetFolderPathA (the delay-loaded slot) writes at most MAX_PATH bytes and its NUL.
    let found = unsafe {
        (raw::engine_sh_get_folder_path_a)(null_mut(), CSIDL_PERSONAL, null_mut(), 0, documents.bytes.as_mut_ptr())
    };
    if found != 0 {
        return 0;
    }
    documents.len = documents.bytes.iter().position(|&b| b == 0).expect("NUL-ended");
    let old = documents.joined(b"survarium");
    let moved = SETTINGS.iter().filter(|name| move_file(&old.joined(name), &folder.joined(name))).count();
    delete_folder(&old.joined(b"streamed_textures"));
    moved as u32
}

/// MoveFileExA, to another drive too (kernel32's: the exe does not import it): whether it moved.
fn move_file(from: &Built, to: &Built) -> bool {
    const MOVEFILE_COPY_ALLOWED: u32 = 2;
    // SAFETY: GetModuleHandleA and GetProcAddress (the exe's imports) with NUL-ended names;
    // kernel32 is in every process and never unloaded.
    let function = unsafe {
        let kernel32 = (raw::engine_get_module_handle_a)(c"kernel32.dll".as_ptr().cast());
        NonNull::new((raw::engine_get_proc_address)(kernel32, c"MoveFileExA".as_ptr().cast()))
    }
    .expect("kernel32 has MoveFileExA");
    // SAFETY: kernel32's MoveFileExA with two NUL-ended paths of ours.
    unsafe { raw::engine_move_file_ex_a(function, from.bytes.as_ptr(), to.bytes.as_ptr(), MOVEFILE_COPY_ALLOWED) != 0 }
}

/// A folder and all in it deleted, as the engine deletes its bake cache
/// (survarium::delete_folder 0x1E8DA0: SHFileOperationA FO_DELETE, silent).
fn delete_folder(folder: &Built) {
    /// SHFILEOPSTRUCTA, packed to 1 in a 32-bit process.
    #[repr(C, packed)]
    struct FileOperation {
        window: *mut c_void,
        function: u32,
        from: *const u8,
        to: *const u8,
        flags: u16,
        aborted: u32,
        mappings: *mut c_void,
        title: *const u8,
    }
    const FO_DELETE: u32 = 3;
    /// FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI: the engine's 414h.
    const FLAGS: u16 = 0x414;
    // the list of names ends with a second NUL
    let mut from = Built::of(&folder.bytes[..folder.len]);
    from.push(b"\0");
    let operation = FileOperation {
        window: null_mut(),
        function: FO_DELETE,
        from: from.bytes.as_ptr(),
        to: null(),
        flags: FLAGS,
        aborted: 0,
        mappings: null_mut(),
        title: null(),
    };
    // SAFETY: SHFileOperationA (the delay-loaded slot) reads the struct and the
    // double-NUL-ended name, both ours for the call.
    unsafe { (raw::engine_sh_file_operation_a)((&raw const operation).cast_mut().cast()) };
}
