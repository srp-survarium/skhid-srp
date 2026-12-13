//! The game's user folder (patch 390): `<game>\user`, the folder two above
//! the exe's `binaries\x86`, for everything the engine kept in
//! `<Documents>\survarium` (user.cfg, its log, the bake cache, the crash and
//! replay folders, our own files). The engine's one function that names it,
//! engine_world::get_user_data_directory (0x18BD0), answers this one.
//!
//! Decided once, at the process's start, from the exe's path. The process
//! that makes the folder copies into it the settings an earlier game kept in
//! Documents (the launcher does the same when it comes first); after that
//! nothing reads Documents. A copy, never a move: what is in Documents stays
//! as it is, for an earlier build that still reads it, another Survarium
//! build that shares the folder, and Wine, where user.cfg there is a link to
//! the player's own file and a move would take that file away.

use core::cell::UnsafeCell;
use core::ptr::{NonNull, null_mut};

use super::context::{Context, Reg};
use super::files::{self, Path};
use super::hook::Thread;
use crate::raw;

/// MAX_PATH: what the engine's own folder had room for.
const ROOM: usize = 260;

/// The settings of `<Documents>\survarium` the user folder starts with: the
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
    /// Made now; `copied` settings came from Documents.
    Made { copied: u32 },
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
    Decided::Made { copied: copy_settings(&folder) }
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

/// `<Documents>\survarium`'s settings copied into `folder` (each that is
/// there): how many. No Documents folder: none.
fn copy_settings(folder: &Built) -> u32 {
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
    SETTINGS.iter().filter(|name| copy_file(&old.joined(name), &folder.joined(name))).count() as u32
}

/// CopyFileA, never over a file that is there (kernel32's: the exe does not
/// import it): whether it copied. It reads through a link, and the file it
/// read stays.
fn copy_file(from: &Built, to: &Built) -> bool {
    const FAIL_IF_EXISTS: u32 = 1;
    // SAFETY: GetModuleHandleA and GetProcAddress (the exe's imports) with NUL-ended names;
    // kernel32 is in every process and never unloaded.
    let function = unsafe {
        let kernel32 = (raw::engine_get_module_handle_a)(c"kernel32.dll".as_ptr().cast());
        NonNull::new((raw::engine_get_proc_address)(kernel32, c"CopyFileA".as_ptr().cast()))
    }
    .expect("kernel32 has CopyFileA");
    // SAFETY: kernel32's CopyFileA with two NUL-ended paths of ours.
    unsafe { raw::engine_copy_file_a(function, from.bytes.as_ptr(), to.bytes.as_ptr(), FAIL_IF_EXISTS) != 0 }
}
