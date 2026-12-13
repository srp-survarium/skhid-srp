// A notice at the game's start when Windows does not let the game write to
// its folder (settings, logs: `<game>\user`). The game itself says nothing:
// before client patch revision 4 it stopped two seconds after its start, and
// since then it runs on with settings that are not saved.
//
// It is asked from here because this DLL runs inside the game: Windows'
// Controlled folder access judges each program by itself, so only the game's
// own try says whether the game is let through.
use crate::{
    notice_text::{is_game, language, notice},
    text::Wide,
};
use core::{
    fmt::Write,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    Globalization::GetUserDefaultUILanguage,
    Storage::FileSystem::*,
    System::{LibraryLoader::GetModuleFileNameW, Threading::GetCurrentProcessId},
    UI::WindowsAndMessaging::*,
};

static DONE: AtomicBool = AtomicBool::new(false);

/// 0 when a file can be made in `folder`, the game's (nothing else is made:
/// the game's own `<game>\user` is made by its first start), else the
/// Windows error.
unsafe fn refused(folder: &Wide<1024>) -> u32 {
    let mut file = Wide::<1100>::new();
    let _ = file.wide(&folder.buf[..folder.len]);
    if write!(file, "skhid-write-test-{}.tmp", GetCurrentProcessId()).is_err() {
        return 0;
    }
    // A new file of our own name, gone when the handle closes.
    let handle = CreateFileW(
        file.ptr(),
        GENERIC_WRITE,
        0,
        null(),
        CREATE_NEW,
        FILE_ATTRIBUTE_TEMPORARY | FILE_FLAG_DELETE_ON_CLOSE,
        null_mut(),
    );
    if handle == INVALID_HANDLE_VALUE {
        let error = GetLastError();
        return if error == ERROR_FILE_EXISTS {
            0
        } else {
            error.max(1)
        };
    }
    CloseHandle(handle);
    0
}

/// Once per process, from the game's own set-up call (never from DllMain:
/// a window cannot be shown under the loader's lock).
pub unsafe fn check_once() {
    if DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    let mut exe = Wide::<1024>::new();
    let n = GetModuleFileNameW(null_mut(), exe.buf.as_mut_ptr(), exe.buf.len() as u32) as usize;
    if n == 0 || n >= exe.buf.len() {
        return;
    }
    exe.len = n;
    if !is_game(&exe.buf[..n]) {
        return;
    }
    // The game's folder, `<game>\` of `<game>\binaries\x86\<exe>`.
    let Some(at) = exe.buf[..n].iter().rposition(|&c| c == b'\\' as u16) else {
        return;
    };
    let folder = crate::logs::game_folder(&exe.buf[..at + 1]);
    if folder.len == 0 {
        return;
    }
    let error = refused(&folder);
    if error == 0 {
        return;
    }
    let text = notice(language(GetUserDefaultUILanguage()));
    let mut message = Wide::<4096>::new();
    let _ = write!(message, "{}", text.before_folder);
    let _ = message.wide(&folder.buf[..folder.len]);
    let _ = write!(message, "{}", text.before_exe);
    let _ = message.wide(&exe.buf[..exe.len]);
    let _ = write!(
        message,
        "{}\r\n\r\n({} {})",
        text.after_exe, text.error, error
    );
    let mut title = Wide::<128>::new();
    let _ = write!(title, "{}", text.title);
    MessageBoxW(
        null_mut(),
        message.ptr(),
        title.ptr(),
        MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST,
    );
}
