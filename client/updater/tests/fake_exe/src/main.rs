//! A stand-in for the game and for the launcher in the updater's tests.
//! It writes `<its own path>.started.txt` with its command line and its
//! working folder (UTF-16, a line each) and ends. It carries the mark the
//! launcher finds the game's version by.
//!
//! Two more ways to start it, for the tests under Wine, where Python cannot
//! hold a Windows file or make a Windows pipe:
//!
//! - `fake-exe.exe hold <file> <held> <release>`: as the game holds
//!   resources.db, or an antivirus a file it scans: opens `<file>` (as soon
//!   as it can) for reading, others may read and write it but not delete or
//!   rename it, makes the file `<held>`, and lets go once the file
//!   `<release>` is there.
//! - `fake-exe.exe lock <file> <held> <release>`: the same, but nobody else
//!   may even read the file (share mode 0), as some antivirus scans do.
//! - `fake-exe.exe window <held> <release>`: the game with its window, as
//!   the launcher's PLAY finds one left running: makes `<held>` once it is
//!   shown, ends when it is closed (WM_CLOSE) or once `<release>` is there.
//! - `fake-exe.exe launcher <name> <updater> <out> <stop> [<ok> [<extra> <say>]]`: the launcher's
//!   end of its pipe: makes `\\.\pipe\vostok_updater_pipe-<name>`, starts
//!   `<updater> update <pipe>`, writes every byte the updater sends into
//!   `<out>`, says stop (the launcher's abort) once the file `<stop>` is
//!   there, and ends with the updater's exit code once it is gone. With
//!   `<ok>` it also holds the launcher's instance mutex until the pipe
//!   closes, and takes the updater's words as a modal box: nothing more is
//!   read until the file `<ok>` is there. `<extra>`: more arguments of the
//!   updater's (as the launcher's 3rd to 13th: its "Allow torrent" and
//!   port); `<say>`: whenever that file is there, its bytes are written to
//!   the pipe (frames of the launcher's) and it is deleted.
//! - `fake-exe.exe game <updater> <out> <stop> <say>`: the patched game's
//!   end of its seeding pipe: makes `\\.\pipe\skhid_seed-<its pid>` (byte
//!   mode, one instance), starts `<updater> seed <pipe>` in the updater's
//!   folder, writes every byte the updater sends into `<out>`, writes the
//!   file `<say>`'s bytes to the pipe whenever it is there, and once the
//!   file `<stop>` is there closes the pipe (as entering a match does) and
//!   ends with the updater's exit code once it is gone.
//! - `fake-exe.exe serve ...`: `srp_offline.exe serve` (OFFLINE, `offline.rs`):
//!   appends its command line to `<its own path>.serve.txt`; with
//!   `<its own path>.fail` beside it ends at once with 2 (could not start),
//!   else listens on 127.0.0.1:47234, says `ready` on its standard output,
//!   until its standard input closes, then
//!   writes `<its own path>.stopped.txt` and ends with 0. (`sync` is the
//!   plain start: `<its own path>.started.txt`.)
#![windows_subsystem = "windows"]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use core::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_PIPE_CONNECTED, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_FIRST_PIPE_INSTANCE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileAttributesW, INVALID_FILE_ATTRIBUTES, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows_sys::Win32::System::Environment::{GetCommandLineW, GetCurrentDirectoryW};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PeekNamedPipe};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, CreateProcessW, ExitProcess, GetExitCodeProcess, INFINITE, PROCESS_INFORMATION,
    STARTUPINFOW, GetCurrentProcessId, Sleep, WaitForSingleObject,
};

/// What `get_local_version` of the launcher looks for in the game exe: the
/// 32 bytes of the mark, then the version.
#[used]
#[unsafe(no_mangle)]
static VERSION_MARK: [u8; 48] = *b"survarium_version_header_mark!!\x000.26g0-fake\0\0\0\0\0";

// A panic ends the program with 3, as the updater's does.
fn fatal_panic(_: &std::panic::PanicHookInfo) {
    unsafe { ExitProcess(3) }
}

unsafe fn length(text: *const u16) -> usize {
    let mut length = 0;
    while unsafe { *text.add(length) } != 0 {
        length += 1;
    }
    length
}

unsafe fn write(file: HANDLE, bytes: *const u8, size: usize) {
    let mut written = 0;
    unsafe { WriteFile(file, bytes, size as u32, &mut written, null_mut()) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(core::iter::once(0)).collect()
}

fn exists(path: &str) -> bool {
    unsafe { GetFileAttributesW(wide(path).as_ptr()) != INVALID_FILE_ATTRIBUTES }
}

fn create(path: &str, share: u32) -> HANDLE {
    unsafe {
        CreateFileW(
            wide(path).as_ptr(),
            GENERIC_WRITE,
            share,
            null(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        )
    }
}

/// The game's resources.db, or an antivirus's scan, until told to let go;
/// `share`: what others may do with the file meanwhile.
fn hold(path: &str, held: &str, release: &str, share: u32) -> u32 {
    let name = wide(path);
    let mut file = INVALID_HANDLE_VALUE;
    for _ in 0..60_000 {
        file = unsafe {
            CreateFileW(
                name.as_ptr(),
                GENERIC_READ,
                share,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if file != INVALID_HANDLE_VALUE {
            break;
        }
        unsafe { Sleep(1) };
    }
    if file == INVALID_HANDLE_VALUE {
        return 4;
    }
    unsafe { CloseHandle(create(held, 0)) };
    for _ in 0..12_000 {
        if exists(release) {
            break;
        }
        unsafe { Sleep(10) };
    }
    unsafe { CloseHandle(file) };
    0
}

/// The game with its window: makes the file `<held>` once the window is
/// shown, and ends (0) when the window is closed (WM_CLOSE), or (5) once the
/// file `<release>` is there.
fn window(held: &str, release: &str) -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, IsWindow, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
        WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };
    let window = unsafe {
        CreateWindowExW(0, wide("STATIC").as_ptr(), wide("fake game").as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                        0, 0, 200, 100, null_mut(), null_mut(), null_mut(), null())
    };
    if window.is_null() {
        return 4;
    }
    unsafe { CloseHandle(create(held, 0)) };
    let mut message: MSG = unsafe { core::mem::zeroed() };
    while unsafe { IsWindow(window) } != 0 {
        while unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        if exists(release) {
            return 5;
        }
        unsafe { Sleep(10) };
    }
    0
}

/// The launcher's end of the pipe, and the updater it starts. With `clicked`
/// (a path), as the real launcher: it holds its instance mutex
/// (`<name>_or_its_installer_is_already_running`) until the pipe closes, and
/// an updater's words (message 05) are a modal box: nothing more is read
/// from the pipe until the file `clicked` is there (the player's click).
fn launcher(
    name: &str,
    updater: &str,
    out: &str,
    stop: &str,
    clicked: &str,
    extra: &str,
    say: &str,
) -> u32 {
    let mutex = if clicked.is_empty() {
        null_mut()
    } else {
        let mutex_name = alloc::format!("{name}_or_its_installer_is_already_running");
        unsafe { CreateMutexW(null(), 1, wide(&mutex_name).as_ptr()) }
    };
    let pipe_name = alloc::format!("\\\\.\\pipe\\vostok_updater_pipe-{name}");
    let pipe = unsafe {
        CreateNamedPipeW(
            wide(&pipe_name).as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            0,
            1,
            0x10000,
            0x10000,
            0,
            null(),
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        return 5;
    }
    let folder = match updater.rfind('\\') {
        Some(at) => &updater[..at],
        None => ".",
    };
    let mut command = wide(&if extra.starts_with("offline ") {
        alloc::format!("\"{updater}\" {extra} \"{pipe_name}\"")
    } else {
        alloc::format!("\"{updater}\" \"update\" \"{pipe_name}\" {extra}")
    });
    let folder = wide(folder);
    let mut startup: STARTUPINFOW = unsafe { core::mem::zeroed() };
    startup.cb = core::mem::size_of::<STARTUPINFOW>() as u32;
    let mut process: PROCESS_INFORMATION = unsafe { core::mem::zeroed() };
    let started = unsafe {
        CreateProcessW(
            null(),
            command.as_mut_ptr(),
            null(),
            null(),
            0,
            0,
            null(),
            folder.as_ptr(),
            &startup,
            &mut process,
        )
    };
    if started == 0 {
        return 6;
    }
    if unsafe { ConnectNamedPipe(pipe, null_mut()) } == 0
        && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED
    {
        return 7;
    }
    let output = create(out, FILE_SHARE_READ);
    let mut stopped = false;
    let mut buffer = [0_u8; 4096];
    let mut frames: Vec<u8> = Vec::new();
    loop {
        let mut waiting = 0_u32;
        let ok =
            unsafe { PeekNamedPipe(pipe, null_mut(), 0, null_mut(), &mut waiting, null_mut()) };
        if ok == 0 {
            break;
        }
        if waiting > 0 {
            let mut read = 0_u32;
            let want = waiting.min(buffer.len() as u32);
            let ok = unsafe { ReadFile(pipe, buffer.as_mut_ptr(), want, &mut read, null_mut()) };
            if ok == 0 {
                break;
            }
            unsafe { write(output, buffer.as_ptr(), read as usize) };
            if !clicked.is_empty() {
                // The frames read so far: a box for each 05, until OK.
                frames.extend_from_slice(&buffer[..read as usize]);
                while frames.len() >= 2 {
                    let length = usize::from(u16::from_le_bytes([frames[0], frames[1]]));
                    if frames.len() < 2 + length {
                        break;
                    }
                    let boxed = length > 0 && frames[2] == 0x05;
                    frames.drain(..2 + length);
                    while boxed && !exists(clicked) {
                        unsafe { Sleep(10) };
                    }
                }
            }
            continue;
        }
        if !say.is_empty() && exists(say) {
            // What the tests have the launcher say: the file's bytes, as
            // they are (whole frames).
            let bytes = std::fs::read(say).unwrap_or_default();
            let _ = std::fs::remove_file(say);
            unsafe { write(pipe, bytes.as_ptr(), bytes.len()) };
        }
        if !stopped && exists(stop) {
            // The launcher's abort: a frame of one byte, 0x1B.
            let abort = [1_u8, 0, 0x1b];
            unsafe { write(pipe, abort.as_ptr(), abort.len()) };
            stopped = true;
        }
        unsafe { Sleep(5) };
    }
    unsafe {
        CloseHandle(output);
        CloseHandle(pipe);
        // The launcher quits on the closed pipe: its mutex goes with it.
        if !mutex.is_null() {
            CloseHandle(mutex);
        }
    }
    let mut code = 8;
    unsafe {
        if WaitForSingleObject(process.hProcess, INFINITE) == WAIT_OBJECT_0 {
            GetExitCodeProcess(process.hProcess, &mut code);
        }
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    code
}

/// The patched game's seeding pipe (see the top).
fn game(updater: &str, out: &str, stop: &str, say: &str) -> u32 {
    let pipe_name = alloc::format!("\\\\.\\pipe\\skhid_seed-{}", unsafe { GetCurrentProcessId() });
    let pipe = unsafe {
        CreateNamedPipeW(
            wide(&pipe_name).as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            0,
            1,
            0x10000,
            0x10000,
            0,
            null(),
        )
    };
    if pipe == INVALID_HANDLE_VALUE {
        return 5;
    }
    let folder = match updater.rfind('\\') {
        Some(at) => &updater[..at],
        None => ".",
    };
    let mut command = wide(&alloc::format!("\"{updater}\" seed {pipe_name}"));
    let folder = wide(folder);
    let mut startup: STARTUPINFOW = unsafe { core::mem::zeroed() };
    startup.cb = core::mem::size_of::<STARTUPINFOW>() as u32;
    let mut process: PROCESS_INFORMATION = unsafe { core::mem::zeroed() };
    let started = unsafe {
        CreateProcessW(null(), command.as_mut_ptr(), null(), null(), 0, 0x0800_0000, null(), folder.as_ptr(), &startup, &mut process)
    };
    if started == 0 {
        return 6;
    }
    if unsafe { ConnectNamedPipe(pipe, null_mut()) } == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
        return 7;
    }
    let output = create(out, FILE_SHARE_READ);
    let mut buffer = [0_u8; 4096];
    while !exists(stop) {
        let mut waiting = 0_u32;
        if unsafe { PeekNamedPipe(pipe, null_mut(), 0, null_mut(), &mut waiting, null_mut()) } == 0 {
            break;
        }
        if waiting > 0 {
            let mut read = 0_u32;
            let want = waiting.min(buffer.len() as u32);
            if unsafe { ReadFile(pipe, buffer.as_mut_ptr(), want, &mut read, null_mut()) } == 0 {
                break;
            }
            unsafe { write(output, buffer.as_ptr(), read as usize) };
            continue;
        }
        if exists(say) {
            let bytes = std::fs::read(say).unwrap_or_default();
            let _ = std::fs::remove_file(say);
            unsafe { write(pipe, bytes.as_ptr(), bytes.len()) };
        }
        unsafe { Sleep(5) };
    }
    unsafe {
        CloseHandle(output);
        CloseHandle(pipe);
    }
    let mut code = 8;
    unsafe {
        if WaitForSingleObject(process.hProcess, INFINITE) == WAIT_OBJECT_0 {
            GetExitCodeProcess(process.hProcess, &mut code);
        }
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
    }
    code
}

fn beside(suffix: &str) -> std::path::PathBuf {
    let mut path = std::env::current_exe().expect("its own path").into_os_string();
    path.push(suffix);
    std::path::PathBuf::from(path)
}

/// `srp_offline.exe serve`'s stand-in.
fn serve(line: &str) -> u32 {
    use std::io::{Read, Write};
    let mut said = std::fs::OpenOptions::new().create(true).append(true).open(beside(".serve.txt")).expect("serve.txt");
    writeln!(said, "{line}").expect("serve.txt written");
    if beside(".fail").exists() {
        return 2;
    }
    if beside(".delay").exists() {
        std::thread::sleep(std::time::Duration::from_millis(1500));
    }
    let Ok(listener) = std::net::TcpListener::bind("127.0.0.1:47234") else {
        return 2;
    };
    std::thread::spawn(move || for _ in listener.incoming() {});
    let mut said = std::io::stdout();
    writeln!(said, "ready").expect("ready said");
    said.flush().expect("ready said");
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    std::fs::write(beside(".stopped.txt"), b"stopped").expect("stopped.txt");
    0
}

fn main() {
    std::panic::set_hook(Box::new(fatal_panic));
    unsafe {
        let command = GetCommandLineW();
        let line = String::from_utf16_lossy(core::slice::from_raw_parts(command, length(command)));
        let arguments = updater_logic::args::split(&line);
        let argument = |at: usize| arguments.get(at).map_or("", String::as_str);
        match argument(1) {
            "prepare-range" => {
                std::fs::write(beside(".prepare.txt"), line.as_bytes()).expect("prepare.txt");
                ExitProcess(0);
            }
            // `srp_offline.exe check`: a line a call; 1 (files it cannot play) with `.unusable` beside it.
            "check" => {
                use std::io::Write;
                let mut said =
                    std::fs::OpenOptions::new().create(true).append(true).open(beside(".check.txt")).expect("check.txt");
                writeln!(said, "{line}").expect("check.txt written");
                ExitProcess(u32::from(beside(".unusable").exists()));
            }
            "open-replay-file" => {
                // Exercise Explorer's association without cmd/start quoting.
                let result = windows_sys::Win32::UI::Shell::ShellExecuteW(
                    null_mut(), wide("open").as_ptr(), wide(argument(2)).as_ptr(),
                    null(), null(), 1,
                ) as usize;
                ExitProcess(if result > 32 { 0 } else { result as u32 });
            }
            "hold" => ExitProcess(hold(
                argument(2),
                argument(3),
                argument(4),
                FILE_SHARE_READ | FILE_SHARE_WRITE,
            )),
            "game" => ExitProcess(game(argument(2), argument(3), argument(4), argument(5))),
            "lock" => ExitProcess(hold(argument(2), argument(3), argument(4), 0)),
            "window" => ExitProcess(window(argument(2), argument(3))),
            "serve" => ExitProcess(serve(&line)),
            "launcher" => ExitProcess(launcher(
                argument(2),
                argument(3),
                argument(4),
                argument(5),
                argument(6),
                argument(7),
                argument(8),
            )),
            _ => {}
        }
        if let Ok(value) = std::env::var("SKHID_OFFLINE") {
            std::fs::write(std::env::current_exe().unwrap().with_extension("marker"), value).unwrap();
        }
        let mut path = [0_u16; 1024];
        let used = GetModuleFileNameW(null_mut(), path.as_mut_ptr(), 1000) as usize;
        for (index, unit) in ".started.txt\0".encode_utf16().enumerate() {
            path[used + index] = unit;
        }
        let file = CreateFileW(
            path.as_ptr(),
            GENERIC_WRITE,
            0,
            null(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            null_mut(),
        );
        if file == INVALID_HANDLE_VALUE {
            ExitProcess(2);
        }
        let line_end = [0x0D_u16, 0x0A];
        let mark = [0xFEFF_u16];
        write(file, mark.as_ptr().cast(), 2);
        write(file, command.cast(), length(command) * 2);
        write(file, line_end.as_ptr().cast(), 4);
        let mut folder = [0_u16; 1024];
        let used = GetCurrentDirectoryW(1024, folder.as_mut_ptr()) as usize;
        write(file, folder.as_ptr().cast(), used * 2);
        write(file, line_end.as_ptr().cast(), 4);
        CloseHandle(file);
        // The mark must stay in the file.
        ExitProcess(u32::from(VERSION_MARK[0] != b's'));
    }
}
