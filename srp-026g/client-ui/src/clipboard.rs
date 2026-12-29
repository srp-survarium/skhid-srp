//! Win32 text exchange. The game's foreground window must still own
//! focus when an explicit edit reaches the movie worker.
use std::ptr::NonNull;
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL},
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GMEM_ZEROINIT, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
    },
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
};

const CF_UNICODETEXT: u32 = 13;
const MAX_BYTES: usize = 1024 * 1024;

struct Open;

impl Open {
    fn foreground() -> Option<Self> {
        // SAFETY: this just queries the current foreground window.
        let window = unsafe { GetForegroundWindow() };
        let mut process = 0;
        // SAFETY: the OS validates the HWND and writes to our u32.
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        if process != std::process::id() {
            return None;
        }
        // SAFETY: an existing window in this process. Drop closes the
        // clipboard on this thread, even on a failed transfer.
        unsafe { OpenClipboard(Some(window)) }.ok()?;
        Some(Self)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened by this thread, never transferred.
        let _ = unsafe { CloseClipboard() };
    }
}

struct Lock(HGLOBAL);

impl Drop for Lock {
    fn drop(&mut self) {
        // SAFETY: one successful GlobalLock on this handle.
        let _ = unsafe { GlobalUnlock(self.0) };
    }
}

pub(crate) fn read_text() -> Option<String> {
    let _open = Open::foreground()?;
    // SAFETY: CF_UNICODETEXT returns a global block owned by Windows
    // and stable until CloseClipboard.
    let handle = HGLOBAL(unsafe { GetClipboardData(CF_UNICODETEXT) }.ok()?.0);
    // SAFETY: the system owns this live handle.
    let size = unsafe { GlobalSize(handle) };
    if !(2..=MAX_BYTES).contains(&size) {
        return None;
    }
    // SAFETY: lock the CF_UNICODETEXT block while the clipboard is open.
    let base = NonNull::new(unsafe { GlobalLock(handle) }.cast::<u16>())?;
    let _locked = Lock(handle);
    let mut text = Vec::new();
    for index in 0..size / 2 {
        // SAFETY: the format is a NUL-terminated UTF-16 string. Stay
        // within the locked allocation and never read after the NUL.
        let unit = unsafe { base.as_ptr().add(index).read_unaligned() };
        if unit == 0 {
            return Some(String::from_utf16_lossy(&text));
        }
        text.push(unit);
    }
    None
}

struct Owned(HGLOBAL);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the block is unlocked and was never given to Windows.
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

pub(crate) fn write_text(text: &str) {
    if text.is_empty() || text.len() >= MAX_BYTES / 2 || text.contains('\0') {
        return;
    }
    let units: Vec<_> = text.encode_utf16().chain([0]).collect();
    // SAFETY: a bounded, nonempty allocation of movable global memory,
    // the storage required by SetClipboardData.
    let Ok(handle) = (unsafe { GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, units.len() * 2) })
    else {
        return;
    };
    let block = Owned(handle);
    {
        // SAFETY: the fresh allocation belongs to block.
        let Some(dest) = NonNull::new(unsafe { GlobalLock(handle) }.cast::<u16>()) else {
            return;
        };
        let _locked = Lock(handle);
        // SAFETY: GlobalAlloc is 8-byte aligned. The entire slice fits
        // in this freshly allocated block, disjoint from the vector.
        unsafe {
            dest.as_ptr()
                .copy_from_nonoverlapping(units.as_ptr(), units.len())
        };
    }
    let Some(_open) = Open::foreground() else {
        return;
    };
    // SAFETY: opened on this thread. Empty only after preparing all data.
    if unsafe { EmptyClipboard() }.is_err() {
        return;
    }
    // SAFETY: initialized, unlocked, movable NUL-terminated text. Ownership
    // moves to Windows exactly on success, otherwise Owned frees it.
    if unsafe { SetClipboardData(CF_UNICODETEXT, Some(HANDLE(handle.0))) }.is_ok() {
        std::mem::forget(block);
    }
}
