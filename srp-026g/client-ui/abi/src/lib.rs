//! ABI between the freestanding 0.26g patch and its optional Rust UI DLL.
//! No allocator, Rust reference, or VM object passes across the boundary.
//! The caller owns every input buffer for the duration of a call. A view
//! cookie is only an identity and is never dereferenced by the DLL.
#![no_std]
#![forbid(unsafe_code)]

use core::ffi::c_void;

pub const VERSION: u32 = 1;
pub const ENTRY: &core::ffi::CStr = c"skhid_ui_v1";

/// A new export name is required for a different table layout. A missing
/// export or mismatched version leaves the original game path active.
pub type Entry = unsafe extern "system" fn() -> *const Api;

/// Bytes in the caller's address space, readable for one call. This is
/// never a C string and never includes a terminator.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Text {
    pub data: *const u8,
    pub len: u32,
}

impl Text {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Some(Self {
            data: bytes.as_ptr(),
            len: bytes.len().try_into().ok()?,
        })
    }
}

/// The script value types used in native game calls. Object and array
/// names, like movie cookies, are opaque and local to the movie.
#[repr(C, u32)]
#[derive(Clone, Copy)]
pub enum Argument {
    Undefined,
    Null,
    Bool(bool),
    Int(i32),
    Uint(u32),
    // The i686 Linux arena aligns f64 to four bytes, the MSVC DLL to
    // eight. Carry the exact little-endian representation instead.
    Number([u8; 8]),
    String(Text),
    Object(u32),
    Array(u32),
}

/// Input aliases the caller's storage only for the duration of event().
/// The DLL must take an owned copy before passing any data to the player.
#[repr(C, u32)]
#[derive(Clone, Copy)]
pub enum Event {
    Resize {
        width: u32,
        height: u32,
    },
    Advance {
        seconds: f32,
    },
    Move {
        x: f32,
        y: f32,
    },
    Wheel {
        delta: f32,
    },
    Button {
        x: f32,
        y: f32,
        number: u32,
        down: bool,
    },
    Key {
        code: u32,
        modifiers: u8,
        down: bool,
    },
    Character {
        unit: u16,
    },
    NewObject {
        object: u32,
    },
    NewArray {
        array: u32,
    },
    Member {
        object: u32,
        name: Text,
        value: Argument,
        /// A return site in the original executable, never data from
        /// the property name, value or object.
        source: Option<core::num::NonZeroU32>,
    },
    Element {
        array: u32,
        index: u32,
        value: Argument,
    },
    Append {
        array: u32,
        value: Argument,
    },
    Invoke {
        method: Text,
        arguments: *const Argument,
        count: u32,
    },
    Set {
        path: Text,
        value: Argument,
    },
    /// The caller could not represent a game operation. Stop replacing
    /// this view until it is reopened, so stale UI is never shown.
    Unsupported(Reason),
    Bind(Binding),
    ElementAction {
        action: ElementAction,
        target: ElementTarget,
    },
    /// Ask the owner at the end of the replay frame. Zero means the
    /// existing game method must run and be mirrored as an Invoke.
    ReplayKey(Text),
    ReplayPlaces([bool; REPLAY_SEATS]),
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum ElementAction {
    Enable,
    Highlight,
}

/// Keep the display object in its own movie from lookup through use.
#[derive(Clone, Copy)]
#[repr(C, u32)]
pub enum ElementTarget {
    Path { path: Text, enabled: bool },
    Indexed { method: Text, index: u32 },
}

/// The three CreateFunction installations made by the game. The DLL
/// never receives the function, a game pointer or executable code.
#[derive(Clone, Copy)]
#[repr(C, u32)]
pub enum Binding {
    Setting { object: u32 },
    Chat,
    Relocate,
}

/// Record only the kind of operation that could not be represented.
/// No strings, input data, movie values or object identities.
#[derive(Clone, Copy, Debug)]
#[repr(C, u32)]
pub enum Reason {
    Invocation,
    MissingValues,
    Path,
    Property,
    DisplayMember,
    ValueType(u32),
    Text,
    Handler,
    Arity(u32),
}

// The live rev 111 lobby passes 68 values in one invocation. Keep
// the freestanding hook's temporary slice below two KiB on x86.
pub const MAX_ARGUMENTS: usize = 128;

/// LoginMenu limits both text fields to 120 characters. Keep the two
/// UTF-8 strings owned by the action until the game callback returns.
/// Deliberately no Debug, Copy or Clone for text entered by the player.
#[repr(transparent)]
pub struct Field([u8; 120 * 4 + 1]);

impl Field {
    pub fn new(value: &str) -> Option<Self> {
        if value.contains('\0') || value.encode_utf16().count() > 120 {
            return None;
        }
        let mut bytes = [0; 120 * 4 + 1];
        bytes[..value.len()].copy_from_slice(value.as_bytes());
        Some(Self(bytes))
    }

    pub fn text(&self) -> &core::ffi::CStr {
        core::ffi::CStr::from_bytes_until_nul(&self.0).unwrap_or_default()
    }
}

#[repr(C)]
pub struct Form {
    pub login: Field,
    pub password: Field,
    pub save: bool,
}

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum LoginCursor {
    Arrow = 1,
    Button = 2,
    IBeam = 6,
}

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum LoginSound {
    Click = 0,
    Hover = 1,
    Type = 4,
    Backspace = 8,
    Message = 13,
}

/// The complete set of game callbacks handled by the 0.26g login view.
/// A movie never supplies a function name, pointer or untyped argument
/// to the game. The observer has no route to this queue.
#[repr(C, u32)]
pub enum LoginAction {
    Submit(Form),
    Accept(Form),
    Decline,
    Quit,
    Cursor(LoginCursor),
    Sound(LoginSound),
}

pub const REPLAY_SEATS: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct ReplayPlace(u8);

impl ReplayPlace {
    pub fn new(index: u32) -> Option<Self> {
        (index < REPLAY_SEATS as u32).then_some(Self(index as u8))
    }

    pub fn index(self) -> u32 {
        self.0.into()
    }
}

/// ReplayPlayer's slider and the native seek both use milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct Position(u32);

impl Position {
    pub fn from_millis(ms: u32) -> Self {
        Self(ms)
    }

    pub fn millis(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct PlaybackRate([u8; 8]);

impl PlaybackRate {
    pub fn new(value: f64) -> Option<Self> {
        (0.01..=10.)
            .contains(&value)
            .then(|| Self(value.to_le_bytes()))
    }

    pub fn get(self) -> f64 {
        f64::from_le_bytes(self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Perspective {
    FirstPerson = 0,
    ThirdPerson = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ButtonSound {
    Click = 0,
    Hover = 1,
}

/// Only callbacks actually implemented by game_world_ui's replay branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C, u32)]
pub enum ReplayAction {
    Toggle(bool),
    Seek(Position),
    Rate(PlaybackRate),
    Smooth(bool),
    FreeView,
    Follow(ReplayPlace, Perspective),
    Sound(ButtonSound),
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum RenderMode {
    Replace,
    Compare,
}

/// One permanent loss report per independent instance. A pending
/// resize, device change or hidden cursor still returns zero.
pub const MOVIE_STOPPED: u32 = 3;

/// The game owns its callback object. The arena uses its generated
/// nullable handle. The DLL sees only the corresponding opaque pointer.
/// The host tests have no native game or x86 calling convention.
#[cfg(target_arch = "x86")]
pub type StateRef<S> = unsafe extern "thiscall" fn(S);
#[cfg(not(target_arch = "x86"))]
pub type StateRef<S> = unsafe extern "C" fn(S);

#[cfg(target_arch = "x86")]
pub type External<S, M, V> = unsafe extern "thiscall" fn(S, M, *const u8, V, u32);
#[cfg(not(target_arch = "x86"))]
pub type External<S, M, V> = unsafe extern "C" fn(S, M, *const u8, V, u32);

#[cfg(target_arch = "x86")]
pub type Function<S> = unsafe extern "thiscall" fn(S, *const c_void);
#[cfg(not(target_arch = "x86"))]
pub type Function<S> = unsafe extern "C" fn(S, *const c_void);

/// Generated game entry points. Only the thread which installed a
/// handler may call it. Reference counts use the game's atomic operations.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Engine<S = *mut c_void, M = *mut c_void, V = *mut c_void> {
    pub retain: StateRef<S>,
    pub release: StateRef<S>,
    pub external: External<S, M, V>,
    pub function: Function<S>,
    pub external_vtable: u32,
    pub function_vtable: u32,
    pub recipients: Recipients,
}

/// Identify the game subobject before passing its typed arguments.
/// Two visually similar controls can read an integer and a double.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Recipients {
    pub hud: u32,
    pub options: u32,
    pub lobby: u32,
    pub chat: u32,
    pub relocate: u32,
    pub checkbox: u32,
    pub slider: [u32; 2],
    pub selector: [u32; 5],
}

/// Operations used by the arena's own movie clients. They have direct
/// bindings to the AS3 functions, so must dispatch independently owned
/// values to their actual interface before making those calls.
#[repr(u32)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Recognize,
    Release,
    GetMember,
    SetMember,
    GetElement,
    SetElement,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Api<S = *mut c_void, M = *mut c_void, V = *mut c_void> {
    pub version: u32,
    pub size: u32,
    pub event_size: u32,
    /// 0 declines the view, 1 accepts cursor updates and 2 accepts the
    /// complete event stream. No updates precede a successful open.
    pub open: unsafe extern "C" fn(
        movie: u32,
        name: *const u8,
        name_len: u32,
        data: *const u8,
        len: u32,
    ) -> u32,
    pub close: unsafe extern "C" fn(movie: u32),
    pub pointer: unsafe extern "C" fn(movie: u32, x: f32, y: f32),
    pub cursor: unsafe extern "C" fn(movie: u32, frame: u32),
    /// Return 1 only when this movie was composited. Zero leaves the
    /// game's original draw intact. Two additionally requests a comparison
    /// after the original draw. MOVIE_STOPPED signals permanent loss
    /// in an independent view. Each context is a call-local borrow.
    pub present: unsafe extern "C" fn(
        movie: u32,
        width: u32,
        height: u32,
        context: *mut c_void,
        mode: RenderMode,
    ) -> u32,
    /// Zero observes an event. One takes ownership of an input and the
    /// original movie must not handle the same input again. Two retires
    /// this stream and leaves the original in charge until another open.
    pub event: unsafe extern "C" fn(movie: u32, event: *const Event) -> u32,
    pub compare: unsafe extern "C" fn(context: *mut c_void) -> u32,
    /// Write one complete owned action to caller storage and return 1,
    /// or leave the output untouched and return 0.
    pub next_login: unsafe extern "C" fn(movie: u32, action: *mut LoginAction) -> u32,
    /// Same ownership as next_login, at the end of a replay frame.
    pub next_replay: unsafe extern "C" fn(movie: u32, action: *mut ReplayAction) -> u32,
    /// Ask for an independent player before CreateMovie. Same return
    /// codes as open. Zero leaves the output untouched. On success
    /// the game borrows the returned ABI object until close and the
    /// engine operations must remain valid through that close.
    pub create: unsafe extern "C" fn(
        view: u32,
        name: *const u8,
        name_len: u32,
        data: *const u8,
        len: u32,
        engine: *const Engine<S, M, V>,
        instance: *mut *mut c_void,
    ) -> u32,
    /// MovieImpl::Restart drops the previous match's script and state.
    pub restart: unsafe extern "C" fn(movie: u32),
    pub access:
        unsafe extern "C" fn(op: Access, value: V, name: *const u8, index: u32, other: V) -> u32,
    pub engine_size: u32,
    /// Direct game deletion, before reusing a callback identity. The
    /// callback's ordinary final RefCountImpl::Release skips this call.
    pub retire: extern "C" fn(identity: u32),
}

// Both 32-bit compilers must agree on every aggregate, even when a new
// payload is added to the command set.
#[cfg(target_pointer_width = "32")]
const _: () = {
    assert!(size_of::<Text>() == 8);
    assert!(size_of::<Argument>() == 12 && align_of::<Argument>() == 4);
    assert!(size_of::<Event>() == 32 && align_of::<Event>() == 4);
    assert!(size_of::<Form>() == 963);
    assert!(size_of::<LoginAction>() == 968 && align_of::<LoginAction>() == 4);
    assert!(size_of::<ReplayAction>() == 12 && align_of::<ReplayAction>() == 4);
    assert!(size_of::<Engine>() == 76 && align_of::<Engine>() == 4);
    assert!(size_of::<Api>() == 68 && align_of::<Api>() == 4);
};
