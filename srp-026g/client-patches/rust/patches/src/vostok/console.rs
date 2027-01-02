//! The game's console as the patches extend it: a command of ours, and a
//! line of the game's own log, which the console shows (its tick reads the
//! logging core's lines, console_impl::tick 0x1D0D0) and the game's
//! Survarium_<user>.log keeps.
//!
//! A command is a cc_delegate (cc_delegate::cc_delegate 0xEC780) whose vtable
//! is a generated copy of cc_delegate's (a patch's `[[vtable]]`): its execute
//! slot the patch's handler, the rest the game's. console_commands::execute
//! (0xEB980) finds it by name in the list and calls that slot (0xEBB98) on
//! the game's thread, for a console line (mask 2) or a user.cfg line.

use core::cell::UnsafeCell;
use core::ffi::CStr;
use core::marker::PhantomData;

use super::hook::{Handle, Thread};
use super::project::NativeVtable;
use super::settings::Registration;
use super::ui::{TEXT_LIMIT, c_string};
use crate::raw;

/// The kinds a console line runs (on_text_commit 0x1D6D6: mask 2), and
/// user.cfg's (mask 2 too). A cc_delegate's save_to writes nothing
/// (0x15A4B0), so the command is never saved.
const CONSOLE: u32 = 2;

/// At console_commands::execute's kind test. The original demo_play
/// belongs to startup.cfg (mask 1). Only an interactive request for the
/// same command in the match can play a recorded path. Leave startup,
/// including its file argument, and every other delegate to the engine.
pub(crate) fn demo_play<'t>(ctx: &'t super::Context<'_>) -> Option<ConsoleArguments<'t>> {
    use raw::site::demorecord_play as site;

    // SAFETY: this is execute's own frame. EDI is the NUL-terminated
    // remainder of its command line or null when the name was alone.
    unsafe {
        if site::command(ctx) != raw::image::DEMO_PLAY_COMMAND || *site::frame(ctx)?.kinds() != CONSOLE {
            return None;
        }
        Some(ConsoleArguments::from_raw(ctx.thread(), site::args(ctx) as *const u8))
    }
}

/// A command of ours in the engine's list, once registered.
pub struct Command {
    storage: UnsafeCell<raw::CcDelegateStorage>,
    registration: UnsafeCell<Registration>,
}

// SAFETY: registered inside a hook and read by the console's execute, both
// on the game's one thread (Thread is not Send).
unsafe impl Sync for Command {}

impl Command {
    pub const fn new() -> Command {
        Command {
            storage: UnsafeCell::new(raw::CcDelegateStorage::zeroed()),
            registration: UnsafeCell::new(Registration::Unregistered),
        }
    }

    /// Puts the command in the engine's list once, under `name`, its methods
    /// `methods` (the patch's generated copy of cc_delegate's vtable). Its
    /// delegate is empty: the copy's execute is the patch's and never calls
    /// it. Its status byte is 0, so the name alone executes it too
    /// (console_commands::execute 0xEBACF).
    pub fn register(&'static self, _: &Thread, name: &'static CStr, methods: NativeVtable<raw::CcDelegateMethods>) {
        // SAFETY: on the game's thread; the object (a cc_delegate's 60h bytes)
        // is this static's, never moved or freed; the name lives as long; the
        // delegate the constructor copies (0x28F040) is an empty one, its
        // manager 0, read before it returns. The constructor leaves
        // cc_delegate's vtable (0x9E7C0C), which the copy then replaces, as
        // the game writes cc_bool's after cc_value<bool>'s.
        unsafe {
            if matches!(*self.registration.get(), Registration::Registered) {
                return;
            }
            let object = (*self.storage.get()).handle();
            let empty = raw::LogFunctionStorage::zeroed();
            raw::engine_cc_delegate(Some(object), name.as_ptr().cast(), (&raw const empty).cast(), 0, CONSOLE);
            *object.vtable() = methods.address();
            *self.registration.get() = Registration::Registered;
        }
    }
}

impl Default for Command {
    fn default() -> Self {
        Self::new()
    }
}

/// The command the console executes (a [`Command`]'s object), on its thread.
pub struct ConsoleCommand<'t> {
    native: raw::CcDelegate,
    thread: &'t Thread,
}

impl<'t> Handle<'t> for ConsoleCommand<'t> {
    type Raw = raw::CcDelegate;

    unsafe fn from_raw(thread: &'t Thread, native: Option<raw::CcDelegate>) -> Option<Self> {
        Some(ConsoleCommand { native: native?, thread })
    }
}

impl<'t> ConsoleCommand<'t> {
    pub(in crate::vostok) fn raw(&self) -> raw::CcDelegate {
        self.native
    }

    /// The hook's thread it borrows.
    pub fn thread(&self) -> &'t Thread {
        self.thread
    }
}

/// The text after the command's name and its space, or none for a line of
/// the name alone (console_commands::execute passes 0 then).
pub struct ConsoleArguments<'t> {
    at: *const u8,
    thread: PhantomData<&'t Thread>,
}

impl<'t> ConsoleArguments<'t> {
    /// # Safety
    /// `at` is 0 or a C string alive while the hook runs, on its thread.
    pub(in crate::vostok) unsafe fn from_raw(_: &'t Thread, at: *const u8) -> ConsoleArguments<'t> {
        ConsoleArguments { at, thread: PhantomData }
    }

    pub(in crate::vostok) fn raw(&self) -> *const u8 {
        self.at
    }

    /// The text, when the line had any (and it is shorter than 200h bytes).
    pub fn text(&self) -> Option<&CStr> {
        // SAFETY: from_raw's: 0 or the line's C string, alive for the call.
        unsafe { c_string(self.at, TEXT_LIMIT) }
    }
}

/// Where a line of the game's log is from: its channel, as the filters and as the line name it, and its level.
struct Heading {
    channel: &'static CStr,
    said: &'static CStr,
    level: u32,
}

/// The level of a line: info, as the console's own echo of a line (0x1D67F).
const INFO: u32 = 4;
/// An error: the console draws it red.
const ERROR: u32 = 2;
/// A warning (the log's verbosities: 2 error, 3 warning, 4 info; 0x111910).
const WARNING: u32 = 3;
/// The game's own lines.
const GAME: Heading = Heading { channel: c"game", said: c"game:", level: INFO };
/// The game's own warnings: the log and the console mark them.
const GAME_WARNING: Heading = Heading { level: WARNING, ..GAME };
/// The game's own errors: the console draws them red.
const GAME_ERROR: Heading = Heading { level: ERROR, ..GAME };
/// What a step of the world says of itself (tick_events 0x2D24F3: the channel `atomic_tick`, an error's level).
const STEP: Heading = Heading { channel: c"atomic_tick", said: c"atomic_tick", level: ERROR };
/// The match's warnings (0x32E624).
const MATCH_WARNING: Heading = Heading { channel: c"game_core", said: c"game_core:", level: WARNING };

/// Runs `line` as the console runs a typed line (on_text_commit 0x1D6DB:
/// `console_commands::execute(line, 2, 2)`), on the game's thread: the
/// command its first word names, the rest its arguments; a render option's
/// change is applied as one from the menu or user.cfg is.
pub fn execute(_: &Thread, line: &CStr) {
    // SAFETY: a NUL-ended line the function only reads (strchr, then a copy
    // on its own stack), on the game's thread as the console's own call.
    unsafe { raw::engine_console_execute(line.as_ptr().cast(), 2, CONSOLE) }
}

/// The log's sink as every caller of log_message makes it on its stack: the
/// function {its manager | 1, 0, the sink} (trivially copied), or an empty one.
fn sink() -> raw::LogFunctionStorage {
    let mut function = raw::LogFunctionStorage::zeroed();
    // SAFETY: the logging globals are the image's; the function is ours.
    unsafe {
        let to = *raw::image::log_state().sink();
        if to != 0 {
            *function.handle().manager() = raw::image::LOG_FUNCTION_MANAGER | 1;
            *function.handle().sink() = to;
        }
    }
    function
}

/// Whether a line of the channel and the level is written at all.
fn passes(channel: &CStr, level: u32) -> bool {
    // SAFETY: the logging globals are the image's; the name is terminated.
    // The answer is a byte: the word's rest is whatever was there.
    unsafe {
        *raw::image::log_state().filtered() == 0 || raw::engine_log_passes(channel.as_ptr().cast(), level) as u8 != 0
    }
}

/// The code a line of the game's log comes from.
pub(super) struct Source {
    pub channel: &'static CStr,
    pub file: &'static CStr,
    pub line: u32,
    pub function: &'static CStr,
}

/// Writes a line of the game's own, as the code it replaces did.
///
/// # Safety
/// `format` takes no more than the two words, as numbers.
pub(super) unsafe fn log(_: &Thread, from: &Source, format: &CStr, words: [u32; 2]) {
    if !passes(from.channel, INFO) {
        return;
    }
    let state = raw::image::log_state();
    // SAFETY: the logging globals are the image's, on the game's thread; the
    // names are terminated statics, and the sink is ours until the call
    // returns; the format's words are the caller's promise.
    unsafe {
        raw::engine_log_message(
            Some(sink().handle()),
            *state.context(),
            Some(raw::image::log_template()),
            from.file.as_ptr().cast(),
            from.line,
            from.function.as_ptr().cast(),
            from.channel.as_ptr().cast(),
            INFO,
            format.as_ptr().cast(),
            words[0],
            words[1],
        );
    }
}

/// Writes `text` as a line of the game's log, channel "game", info, as
/// log_message (0x111ED0) writes its callers' with the format "%s": only when
/// the filters pass it (has_passed_filters, asked only while the log is
/// filtered), through the log's sink (none: nothing written).
pub fn game_line(thread: &Thread, text: &CStr) {
    write(thread, &GAME, text);
}

/// A line of a step of the world, as tick_events writes its own.
pub fn step_line(thread: &Thread, text: &CStr) {
    write(thread, &STEP, text);
}

/// [`game_line`] as a warning: the log and the console mark it.
pub fn game_warning(thread: &Thread, text: &CStr) {
    write(thread, &GAME_WARNING, text);
}

/// [`game_line`] as an error: the console draws it red.
pub fn game_error(thread: &Thread, text: &CStr) {
    write(thread, &GAME_ERROR, text);
}

/// A fault of the game's data or device told once a run of the game, however many frames meet it.
pub struct Fault {
    text: &'static CStr,
    told: super::Lock<bool>,
}

impl Fault {
    pub const fn new(text: &'static CStr) -> Fault {
        Fault { text, told: super::Lock::new(false) }
    }

    pub fn tell(&self, thread: &Thread) {
        if !self.told.with(thread, |told| core::mem::replace(told, true)) {
            game_error(thread, self.text);
        }
    }
}

/// Writes `text` as a warning of the match's.
pub fn match_warning(thread: &Thread, text: &CStr) {
    write(thread, &MATCH_WARNING, text);
}

fn write(_: &Thread, heading: &Heading, text: &CStr) {
    if !passes(heading.channel, heading.level) {
        return;
    }
    let state = raw::image::log_state();
    let mut function = sink();
    let mut helper = raw::LogHelperStorage::zeroed();
    // SAFETY: the logging globals are the image's, read as every caller of
    // log_message reads them, on a thread of the game's (each of them logs
    // through it, the render thread too). The function and the
    // helper are ours, alive until helper::write returns, which is the
    // line's whole life (log_message's own, on its stack); the helper is the
    // template's copy (helper::helper 0x111C90). The format "%s" takes one C
    // string, the va_list's one word.
    unsafe {
        let line = raw::engine_log_helper(
            Some(function.handle()),
            *state.context(),
            Some(helper.handle()),
            Some(raw::image::log_template()),
            c"srp".as_ptr().cast(),
            0,
            c"srp".as_ptr().cast(),
            heading.said.as_ptr().cast(),
            heading.level,
        );
        let arguments = [text.as_ptr() as usize as u32];
        raw::engine_log_write(line, c"%s".as_ptr().cast(), arguments.as_ptr().cast());
    }
}

/// The longest line (a longer one is cut), its zero after it.
const MOST: usize = 240;

/// A line of a console command's text, ASCII, with room for its zero.
pub struct Line {
    bytes: [u8; MOST + 1],
    len: usize,
}

impl Line {
    pub fn new() -> Line {
        Line { bytes: [0; MOST + 1], len: 0 }
    }

    fn byte(&mut self, byte: u8) {
        if self.len < MOST {
            self.bytes[self.len] = byte;
            self.len += 1;
        }
    }

    pub fn push(&mut self, text: &str) {
        text.bytes().for_each(|b| self.byte(b));
    }

    /// # Safety
    /// `text` is a C string.
    pub(super) unsafe fn push_c(&mut self, text: *const u8) {
        // SAFETY: the caller's: every byte up to the terminator is there.
        (0..).map(|n| unsafe { text.add(n).read() }).take_while(|byte| *byte != 0).for_each(|byte| self.byte(byte));
    }

    /// ` x y z`, each to `decimals`.
    pub fn point(&mut self, point: [f32; 3], decimals: u32) {
        for value in point {
            self.byte(b' ');
            self.fixed(value, decimals);
        }
    }

    /// `value` rounded to `decimals` (at most 3): `-51.899`; `nan`, `inf`,
    /// or `big` past a million.
    pub fn fixed(&mut self, value: f32, decimals: u32) {
        if value.is_nan() {
            return self.push("nan");
        }
        if value.is_infinite() {
            return self.push(if value > 0.0 { "inf" } else { "-inf" });
        }
        if value.abs() >= 1_000_000.0 {
            return self.push("big");
        }
        let scale = 10u32.pow(decimals.min(3));
        let scaled = f64::from(value.abs()) * f64::from(scale) + 0.5;
        let units = scaled as u32; // below 1e9: 1e6 x 1000
        if value < 0.0 && units != 0 {
            self.byte(b'-');
        }
        self.number(units / scale);
        if decimals > 0 {
            self.byte(b'.');
            let fraction = units % scale;
            let mut digit = scale / 10;
            while digit > 0 {
                self.byte(b'0' + (fraction / digit % 10) as u8);
                digit /= 10;
            }
        }
    }

    pub fn number(&mut self, value: u32) {
        let mut digits = [0u8; 10];
        let mut n = 0;
        let mut v = value;
        loop {
            digits[n] = b'0' + (v % 10) as u8;
            n += 1;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        digits[..n].iter().rev().for_each(|&d| self.byte(d));
    }

    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("?")
    }

    pub fn c_str(&self) -> &core::ffi::CStr {
        core::ffi::CStr::from_bytes_until_nul(&self.bytes[..=self.len]).unwrap_or(c"?")
    }
}

impl Default for Line {
    fn default() -> Self {
        Self::new()
    }
}

/// A character the console's text edit can show: a byte of its font, the
/// 256 glyphs of ui_font_arial_21_1024 (ui_font::init_font 0x346270, the
/// table 0xAA3598), laid out as Windows-1251. Printable ASCII, and the
/// Russian, Ukrainian and Belarusian letters and № (the font has no Ґ ґ).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsoleChar(u8);

impl ConsoleChar {
    /// The console's byte for a UTF-16 character, if its font draws it.
    pub fn of(character: u16) -> Option<ConsoleChar> {
        let byte = match character {
            0x20..=0x7E => character as u8,
            0x0410..=0x044F => (character - 0x0410 + 0xC0) as u8,
            0x0401 => 0xA8, // Ё
            0x0451 => 0xB8, // ё
            0x0404 => 0xAA, // Є
            0x0454 => 0xBA, // є
            0x0406 => 0xB2, // І
            0x0456 => 0xB3, // і
            0x0407 => 0xAF, // Ї
            0x0457 => 0xBF, // ї
            0x040E => 0xA1, // Ў
            0x045E => 0xA2, // ў
            0x2116 => 0xB9, // №
            _ => return None,
        };
        Some(ConsoleChar(byte))
    }

    pub fn byte(self) -> u8 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_characters_are_the_fonts_windows_1251() {
        let byte = |c: char| ConsoleChar::of(c as u16).map(ConsoleChar::byte);
        assert_eq!(byte('w'), Some(b'w'));
        assert_eq!(byte('~'), Some(b'~'));
        assert_eq!(byte('А'), Some(0xC0));
        assert_eq!(byte('я'), Some(0xFF));
        assert_eq!(byte('ц'), Some(0xF6));
        assert_eq!(byte('ё'), Some(0xB8));
        assert_eq!(byte('Ї'), Some(0xAF));
        assert_eq!(byte('ў'), Some(0xA2));
        assert_eq!(byte('№'), Some(0xB9));
        assert_eq!(byte('ґ'), None, "no glyph");
        assert_eq!(byte('ω'), None);
        assert_eq!(ConsoleChar::of(0x16), None, "Ctrl+V's control character");
        assert_eq!(ConsoleChar::of(0x7F), None);
    }

    #[test]
    fn numbers_as_written() {
        let fixed = |value: f32, decimals| {
            let mut line = Line::new();
            line.fixed(value, decimals);
            line.text().to_string()
        };
        assert_eq!(fixed(-0.0004, 3), "0.000");
        assert_eq!(fixed(-0.0006, 3), "-0.001");
        assert_eq!(fixed(1234.5678, 3), "1234.568");
        assert_eq!(fixed(359.96, 1), "360.0");
        assert_eq!(fixed(f32::NAN, 3), "nan");
        assert_eq!(fixed(f32::NEG_INFINITY, 3), "-inf");
        assert_eq!(fixed(2e6, 3), "big");
        assert_eq!(fixed(7.0, 0), "7");
    }

    #[test]
    fn a_long_line_is_cut_with_its_zero() {
        let mut line = Line::new();
        line.push(&"x".repeat(500));
        assert_eq!(line.text().len(), MOST);
        assert_eq!(line.c_str().to_bytes().len(), MOST);
    }
}
