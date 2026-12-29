//! This probe runs only on the throwaway X display and Wine prefix of
//! tools/check rust-ui-d3d11. Ordinary d3d11.exe runs leave the desktop
//! alone. Check ownership before pasting. No clipboard text is logged.

use ui_abi::Event;
use windows::{
    Win32::{
        Foundation::HWND,
        System::DataExchange::{GetClipboardOwner, GetClipboardSequenceNumber},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetForegroundWindow, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
    },
    core::w,
};

struct Foreground(HWND);

impl Foreground {
    fn new() -> Self {
        // SAFETY: STATIC is a predefined system class. The OS owns both
        // class and procedure. No parent, menu or application data.
        let window = unsafe {
            CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("Skhid movie test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                12,
                12,
                160,
                90,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        // SAFETY: read-only system query.
        assert_eq!(unsafe { GetForegroundWindow() }, window);
        Self(window)
    }

    fn assert_owner(&self) {
        // SAFETY: the returned handle is only compared for identity.
        assert_eq!(unsafe { GetClipboardOwner() }.unwrap(), self.0);
    }
}

impl Drop for Foreground {
    fn drop(&mut self) {
        // SAFETY: the window is still owned by this probe on this thread.
        unsafe { DestroyWindow(self.0) }.unwrap();
    }
}

fn sequence() -> u32 {
    // SAFETY: no arguments or data are exchanged by this query.
    unsafe { GetClipboardSequenceNumber() }
}

pub fn isolated() -> bool {
    std::env::args_os().skip(1).eq(["--isolated-clipboard"])
}

fn key(send: &impl Fn(Event), code: u32, modifiers: u8) {
    for down in [true, false] {
        send(Event::Key {
            code,
            modifiers,
            down,
        });
    }
}

pub fn password(send: impl Fn(Event), drain: impl Fn()) {
    let _window = Foreground::new();
    let before = sequence();
    key(&send, 65, 2);
    key(&send, 67, 2);
    key(&send, 88, 2);
    key(&send, 35, 0); // End
    send(Event::Character { unit: b'y'.into() });
    drain();
    assert_eq!(sequence(), before);
    println!("Password copy and cut left the isolated clipboard unchanged");
}

pub fn lobby(send: impl Fn(Event), drain: impl Fn()) {
    let window = Foreground::new();
    let before = sequence();
    for unit in "Кі".encode_utf16() {
        send(Event::Character { unit });
    }
    key(&send, 65, 2);
    key(&send, 67, 2);
    drain();
    window.assert_owner();
    let copied = sequence();
    assert_ne!(before, copied);
    key(&send, 88, 2);
    drain();
    window.assert_owner();
    assert_ne!(copied, sequence());
    key(&send, 86, 2);
    send(Event::Character { unit: 'т' as u16 });
    drain();
}
