//! The game's log in its memory, for patch 600 (engine_log): the rules and the look of a line are ours, the file too; what the
//! game's console still reads of it itself (its lock, how many lines it has) stands where the game had it.
//!
//! Any thread writes lines and asks whether they are written. The rules and the look are said on the main thread, the file is
//! read there by the console, and written out on any, the crash handler's too.

use alloc::boxed::Box;
use alloc::ffi::CString;
use alloc::vec::Vec;
use core::ffi::CStr;
use core::sync::atomic::{AtomicU32, Ordering};

use engine_host::log::format::{self, BEFORE};
use engine_host::log::{Before, Clock, Filters, Format, Heading, Lines, Piece, Place, Reader, Verbosity, rule};

use super::context::{Context, Reg};
use super::files::{self, File};
use super::hook::Thread;
use super::run_log::EngineLogName;
use super::sync::Lock;
use super::ui::c_string;
use crate::raw::{self, site};

/// The most of a name that is read.
const NAME: usize = 0x200;
/// The longest line of a console command's arguments.
const ARGUMENTS: usize = 0x1000;
/// A message's text with its zero, as long as it may be.
const MESSAGE: usize = 0x4000;
/// A line the console reads, with its end.
const SHOWN: usize = 0x1FF;

static FILTERS: Lock<Filters> = Lock::new(Filters::new());
static FORMAT: Lock<Format> = Lock::new(Format::nothing());
static WRITTEN: Lock<Option<Written>> = Lock::new(None);
static WINDOW: Lock<Window> = Lock::new(Window::Unasked);

/// The open log.
struct Written {
    file: File,
    name: CString,
    len: u64,
    lines: Lines,
    reader: Reader,
}

/// The console window a line may go to beside the file: made when the first one is to.
#[derive(Clone, Copy)]
enum Window {
    Unasked,
    Shown,
    Refused,
}

/// Runs `f` on the open log, if it is, with the game's own lock held: the console holds it from one of its reads to the next.
fn with_written<R>(thread: &Thread, f: impl FnOnce(raw::LogFile, &mut Written) -> R) -> Option<R> {
    struct Held(raw::CriticalSection);
    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: entered below, on this thread.
            unsafe { (raw::engine_leave_critical_section)(Some(self.0)) };
        }
    }
    // SAFETY: the image's word, set once, by `start`, to a file that is never freed.
    let file = unsafe { raw::image::log_state().file() }?;
    // SAFETY: `start` initialised its section before it set the word.
    let section = unsafe { file.section() };
    // SAFETY: the same; a thread may enter it again.
    unsafe { (raw::engine_enter_critical_section)(Some(section)) };
    let _held = Held(section);
    WRITTEN.with(thread, |written| written.as_mut().map(|written| f(file, written)))
}

/// logging_initialize: the first rules, then the file, which `rename` may give a name of its own.
pub fn start(thread: &Thread, rename: impl FnOnce(&EngineLogName<'_>)) {
    let command = Box::leak(Box::new(raw::LoggingRuleStorage::zeroed())).handle();
    // SAFETY: memory::initialize calls this once, before the game's other threads are: the word every caller of has_passed_filters
    // looks at, a command's room that is never freed, and the game's own functions, each called where it called them.
    let kept = unsafe {
        raw::image::log_state().filtered().write(1);
        raw::engine_log_rule_command(Some(command));
        raw::engine_log_first_rule();
        raw::image::log_usage().usage().read() != 0
    };
    if !kept {
        return;
    }
    let mut path = raw::NativePathStringStorage::zeroed();
    let string = named(path.handle());
    rename(&EngineLogName::of(string));
    // SAFETY: the string over `path`, which ends in a zero.
    let name = CString::from(unsafe { c_string(string.begin(), NAME) }.expect("log: the file's name"));
    files::create_folders_of(&name);
    let written = File::create_shared(name.as_c_str().into())
        .map(|file| Written { file, name, len: 0, lines: Lines::new(), reader: Reader::new() });
    WRITTEN.with(thread, |place| *place = written);
    let file = Box::leak(Box::new(raw::LogFileStorage::zeroed())).handle();
    // SAFETY: the file's room is never freed; its section is initialised before any thread is told of it.
    unsafe {
        (raw::engine_initialize_critical_section)(Some(file.section()), 0x2710);
        raw::image::log_state().set_file(Some(file));
    }
}

/// The log's name as the game makes it.
fn named(path: raw::NativePathString) -> raw::BufferString {
    // SAFETY: `path` is the caller's zeroed room, laid out as the game's constructor does; generate_log_file_name writes the name.
    unsafe {
        let string = path.string();
        string.set_begin(path.room());
        string.set_end(path.room());
        string.set_capacity_end(path.separator());
        path.separator().write(b'\\');
        raw::engine_log_file_name(Some(string));
        string
    }
}

/// A rule the game gives.
pub fn rule_given(ctx: &Context<'_>) {
    // SAFETY: the site's: push_filter's arguments; the channel a C string or 0, every channel.
    let (channel, level) = unsafe {
        let arguments = site::logging_rule_given::arguments(ctx).expect("log: a rule");
        (c_string(arguments.channel(), NAME), arguments.level().read())
    };
    // a verbosity there is not lets nothing through
    let verbosity = Verbosity::of(level).unwrap_or(Verbosity::Silent);
    FILTERS.with(ctx.thread(), |filters| filters.push(channel.map_or(b"", CStr::to_bytes), verbosity));
}

/// A verbosity by its name.
pub fn verbosity_named(ctx: &mut Context<'_>) {
    // SAFETY: the site's: a C string.
    let name = unsafe { c_string(site::logging_verbosity_named::name(ctx).expect("log: a name").first(), NAME) };
    let verbosity = name.and_then(|name| Verbosity::named(name.to_bytes()));
    ctx.set_reg(Reg::Eax, verbosity.map_or(0, |verbosity| verbosity as u32));
}

/// Whether a line is written.
pub fn passes(ctx: &mut Context<'_>) {
    // SAFETY: the site's: has_passed_filters' arguments.
    let (channel, level) = unsafe {
        let arguments = site::logging_passes::arguments(ctx).expect("log: a line");
        (c_string(arguments.channel(), NAME).expect("log: a channel"), arguments.level().read())
    };
    let passes = written(ctx.thread(), channel, level);
    ctx.set_reg(Reg::Eax, u32::from(passes));
}

/// Whether a line of the channel and the level is written.
pub(super) fn written(thread: &Thread, channel: &CStr, level: u32) -> bool {
    FILTERS.with(thread, |filters| filters.passes(channel.to_bytes(), level as i32))
}

/// logging_rule, as the console and user.cfg say it.
pub fn rule_command(ctx: &Context<'_>) {
    // SAFETY: the site's: the command and the rest of its line, a C string or 0.
    let (command, text, given) = unsafe {
        let text = site::logging_rule_command::arguments(ctx).expect("log: a command's arguments").text();
        (site::logging_rule_command::command(ctx), text, c_string(text, ARGUMENTS))
    };
    match given.and_then(|given| rule(given.to_bytes())) {
        Some((channel, verbosity)) => FILTERS.with(ctx.thread(), |filters| filters.push(channel, verbosity)),
        // SAFETY: the site's command and its arguments, as they came.
        None => unsafe { raw::engine_console_invalid(command, text) },
    }
}

/// The rules as lines of user.cfg.
pub fn rules_saved(ctx: &Context<'_>) {
    // SAFETY: the site's: the lines of the file.
    let saved = unsafe { site::logging_rules_saved::arguments(ctx).expect("log: a file").lines() }.expect("log: its lines");
    let lines: Vec<CString> = FILTERS.with(ctx.thread(), |filters| {
        let line = |(channel, verbosity): (&[u8], Verbosity)| [b"logging_rule ", channel, b" ", verbosity.name().as_bytes()].concat();
        filters.kept().map(|rule| CString::new(line(rule)).expect("log: a rule without a zero")).collect()
    });
    for line in lines {
        // SAFETY: the vector of the game's C strings, one more put at its end as the game does: a copy of its allocator's.
        unsafe {
            let copy = raw::engine_duplicate_text(saved.allocator().cast(), line.as_ptr().cast());
            let end = saved.end();
            if end == saved.room_end() {
                raw::engine_grow_texts(Some(saved), end, (&raw const copy).cast());
            } else {
                end.write(copy as usize as u32);
                saved.set_end(end.add(1));
            }
        }
    }
}

/// What every line begins with from now on.
pub fn format_set(ctx: &Context<'_>) {
    // SAFETY: the site's: a format expression of the exe's.
    let format = unsafe {
        let expression = site::logging_format_set::arguments(ctx).and_then(|arguments| arguments.expression());
        format_of(expression.expect("log: a format"))
    };
    FORMAT.with(ctx.thread(), |place| *place = format);
}

/// A format as the game says it: pieces in a row, the message the last of them.
///
/// # Safety
/// `expression` is a whole one, its texts C strings.
unsafe fn format_of(expression: raw::LogFormat) -> Format {
    /// Its pieces in their order; the message is none.
    ///
    /// # Safety
    /// As `format_of`'s.
    unsafe fn pieces(expression: raw::LogFormat, into: &mut Vec<Option<Piece>>) {
        // SAFETY: the caller's.
        unsafe {
            if let Some(left) = expression.left() {
                pieces(left, into);
                return pieces(expression.right().expect("log: a format's second half"), into);
            }
            into.push(match expression.kind().read() {
                1 => Some(Piece::Thread),
                2 => Some(Piece::Channel),
                3 => Some(Piece::Time),
                4 => Some(Piece::TimeBrief),
                5 => Some(Piece::Verbosity),
                6 => None,
                7 => Some(Piece::Text(c_string(expression.text(), 0x80).expect("log: a format's text").to_bytes().to_vec())),
                kind => panic!("log: a format's piece {kind}"),
            });
        }
    }
    let mut all = Vec::new();
    // SAFETY: the caller's.
    unsafe { pieces(expression, &mut all) };
    assert_eq!(all.pop(), Some(None), "log: a format ends in the message");
    Format::new(all.into_iter().collect::<Option<_>>().expect("log: a format says the message once"))
}

/// What a message's lines begin with.
enum Look {
    Set,
    Own(Format),
}

/// A message on its way into the log.
pub(super) struct Message<'a> {
    /// What its lines go through.
    pub function: raw::LogFunction,
    pub context: u32,
    pub file: *const u8,
    pub line: u32,
    pub caller: *const u8,
    pub channel: &'a CStr,
    pub level: u32,
}

/// log_message: a message of the game's.
pub fn message(ctx: &Context<'_>) {
    // SAFETY: the site's: log_message's arguments.
    let frame = unsafe { site::logging_message::frame(ctx) }.expect("log: a message");
    // SAFETY: the same.
    let look = if unsafe { frame.template() }.is_some() { Look::Set } else { Look::Own(Format::nothing()) };
    // SAFETY: the same.
    unsafe { of_the_game(ctx.thread(), frame, &look) }
}

/// The same for a message that says what its lines begin with.
pub fn message_as(ctx: &Context<'_>) {
    // SAFETY: the site's: the arguments of log_message, a format expression in its template's place.
    unsafe {
        let frame = site::logging_message_as::frame(ctx).expect("log: a message");
        let look = Look::Own(format_of(frame.expression().expect("log: a format")));
        of_the_game(ctx.thread(), frame, &look);
    }
}

/// # Safety
/// `frame` holds a running log_message's arguments.
unsafe fn of_the_game(thread: &Thread, frame: raw::LogMessageFrame, look: &Look) {
    // SAFETY: the caller's: names of the exe's, its function alive until the call returns, the arguments its format asks for.
    unsafe {
        let Some(function) = frame.function() else { return };
        let message = Message {
            function,
            context: frame.context().read(),
            file: frame.file(),
            line: frame.line().read(),
            caller: frame.caller(),
            channel: c_string(frame.channel(), NAME).expect("log: a channel"),
            level: frame.level().read(),
        };
        say(thread, &message, look, frame.format(), frame.arguments());
    }
}

/// Writes a message as the game's own are.
///
/// # Safety
/// `message`'s texts are terminated and `arguments` are what `format` asks for, all alive until this returns.
pub(super) unsafe fn write(thread: &Thread, message: &Message<'_>, format: &CStr, arguments: &[u32]) {
    // SAFETY: the caller's.
    unsafe { say(thread, message, &Look::Set, format.as_ptr().cast(), arguments.as_ptr()) }
}

/// # Safety
/// As `write`'s, `format` a C string.
unsafe fn say(thread: &Thread, message: &Message<'_>, look: &Look, format: *const u8, arguments: *const u32) {
    // SAFETY: the caller's.
    if unsafe { message.function.manager().read() } == 0 {
        return;
    }
    let _writing = Writing::begin();
    let mut room = [0; BEFORE + MESSAGE];
    // SAFETY: the C library's, over the room after BEFORE, whose zero it writes; the rest is the caller's.
    unsafe { raw::engine_log_print_to(room[BEFORE..].as_mut_ptr(), MESSAGE as u32, MESSAGE as u32 - 1, format, arguments) };
    let len = room[BEFORE..].iter().position(|&byte| byte == 0).expect("log: a message's end");

    let channel = message.channel.to_bytes();
    let mut called = [0; NAME + 1];
    called[..channel.len()].copy_from_slice(channel);
    called[channel.len()] = b':';

    let verbosity = Verbosity::of(message.level).expect("log: a line's level");
    let before = || -> Before {
        let heading = Heading { thread: thread_name(), channel, verbosity };
        match look {
            Look::Set => FORMAT.with(thread, |format| format.before(&heading, now)),
            Look::Own(format) => format.before(&heading, now),
        }
    };
    format::say(&mut room, len, before, |line, place| {
        let place = match place {
            Place::First => 1,
            Place::Between => 0,
            Place::Last => 2,
        };
        // SAFETY: the caller's function, not empty, called as the game calls it, with texts that outlive the call.
        unsafe {
            raw::engine_log_hand_on(Some(message.function), message.context, message.file, message.line, message.caller,
                                    called.as_ptr(), message.level, line.as_ptr(), line.len() as u32 - 1, place);
        }
    });
}

/// While a line is written, what a debugger is told does not come back as lines.
struct Writing(&'static AtomicU32);

impl Writing {
    fn begin() -> Writing {
        // SAFETY: the image's word, which all change by Interlocked functions.
        let count = unsafe { AtomicU32::from_ptr(raw::image::log_writers().count()) };
        count.fetch_add(1, Ordering::SeqCst);
        Writing(count)
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The name of this thread, once it has one.
fn thread_name() -> Option<&'static [u8]> {
    // SAFETY: the image's word; a name in the thread's storage is a C string for its life.
    unsafe {
        let name = (raw::engine_tls_get_text)(raw::image::thread_name().index().read());
        c_string(name, NAME).map(CStr::to_bytes)
    }
}

/// The local time.
fn now() -> Clock {
    let mut time = [0; 8];
    // SAFETY: a SYSTEMTIME's room.
    unsafe { (raw::engine_get_local_time)(time.as_mut_ptr()) };
    let [_, _, _, _, hour, minute, second, millisecond] = time;
    Clock { hour, minute, second, millisecond }
}

/// logging_callback: a line on its way out, to the debugger, the file and a console window.
pub fn sink(ctx: &Context<'_>) {
    // SAFETY: the site's: logging_callback's arguments, the text a C string of its length.
    let (context, line) = unsafe {
        let arguments = site::logging_sink::arguments(ctx).expect("log: a line");
        let line = core::slice::from_raw_parts(arguments.text(), arguments.length().read() as usize + 1);
        (arguments.context().read(), CStr::from_bytes_with_nul(line).expect("log: a line's end"))
    };
    tell_debugger(line);
    let _ = with_written(ctx.thread(), |file, written| {
        written.append(line.to_bytes());
        written.append(b"\r\n");
        // SAFETY: a live log file's word, its lock held.
        unsafe { file.last_line().write(written.lines.count()) };
    });
    show(ctx.thread(), context, line);
}

fn tell_debugger(line: &CStr) {
    // SAFETY: the exe's imports and an image byte.
    if unsafe { (raw::engine_is_debugger_present)() != 1 || raw::image::log_quiet().quiet().read() != 0 } {
        return;
    }
    let line = [line.to_bytes(), b"\n\0"].concat();
    // SAFETY: a C string.
    unsafe { (raw::engine_output_debug_string_a)(line.as_ptr()) };
}

/// The line where the switches and `context` want it beside the file.
fn show(thread: &Thread, context: u32, line: &CStr) {
    const STDOUT: u32 = 0;
    const STDERR: u32 = 1;
    // SAFETY: the C library's streams, written as the game does.
    let print = |stream| unsafe { raw::engine_log_print(stream, c"%s\r\n".as_ptr().cast(), line.as_ptr().cast()) };
    // SAFETY: the game's own question, which any thread may ask.
    let asked = context & 1 != 0 || unsafe { raw::engine_log_of_tests() } != 0;
    let shown = asked && window(thread);
    if shown {
        print(STDOUT);
    }
    // SAFETY: the image's word.
    if unsafe { raw::image::log_state().filtered().read() } == 0 {
        return;
    }
    if context & 2 != 0 {
        print(STDERR);
    }
    // SAFETY: a switch of the exe's.
    if unsafe { raw::engine_command_line_has(Some(raw::image::log_to_stdout())) } != 0 && !shown {
        print(STDOUT);
    }
}

/// Whether there is a console window.
fn window(thread: &Thread) -> bool {
    match WINDOW.with(thread, |window| *window) {
        Window::Shown => true,
        Window::Refused => false,
        Window::Unasked => {
            // SAFETY: the game's own, which tries once. It may write a line itself, so no lock of ours is held.
            let shown = unsafe { raw::engine_log_open_window() } != 0;
            WINDOW.with(thread, |window| *window = if shown { Window::Shown } else { Window::Refused });
            shown
        }
    }
}

impl Written {
    fn append(&mut self, text: &[u8]) {
        if text.is_empty() {
            return;
        }
        let at = self.file.to_end();
        self.len += u64::from(self.file.write(text));
        self.lines.add(at, text);
    }

    /// Copies the log to a file of another name.
    fn copy_to(&mut self, name: &CStr) {
        self.file.go_to(0);
        files::create_folders_of(name);
        let Some(mut copy) = File::create_shared(name.into()) else { return };
        let mut block = [0; 0x1000];
        loop {
            let len = self.file.read(&mut block).unwrap_or(0) as usize;
            if len > 0 {
                copy.write(&block[..len]);
            }
            if len < block.len() {
                break;
            }
        }
        copy.flush();
    }

    /// The reader, how long the log is, and how it is read from a place on.
    fn reading(&mut self) -> (&mut Reader, &Lines, u64, impl FnMut(u64, &mut [u8]) -> usize + '_) {
        let Written { file, len, lines, reader, .. } = self;
        let read = |at, room: &mut [u8]| {
            file.go_to(at);
            file.read(room).unwrap_or(0) as usize
        };
        (reader, lines, *len, read)
    }
}

/// The log written out to the disk, and to another file too if one is named.
pub fn flush(ctx: &Context<'_>) {
    // SAFETY: the site's: a C string or none.
    let name = unsafe { site::logging_flush::name(ctx).and_then(|name| c_string(name.first(), NAME)) };
    let _ = with_written(ctx.thread(), |_, written| {
        written.file.flush();
        if let Some(name) = name.filter(|name| !name.to_bytes().eq_ignore_ascii_case(written.name.to_bytes())) {
            written.copy_to(name);
        }
    });
}

/// The console goes on reading from a line.
pub fn go_to_line(ctx: &Context<'_>) {
    // SAFETY: the site's: goto_line's argument.
    let line = unsafe { site::logging_go_to_line::arguments(ctx).expect("log: which line").line().read() };
    let _ = with_written(ctx.thread(), |_, written| {
        let (reader, lines, end, mut read) = written.reading();
        reader.go_to(line, lines, end, &mut read);
    });
}

/// The console reads the next line.
pub fn next_line(ctx: &mut Context<'_>) {
    // SAFETY: the site's: where the line goes.
    let place = unsafe { site::logging_next_line::place(ctx) }.expect("log: where to");
    let mut room = [0; SHOWN + 1];
    let len = with_written(ctx.thread(), |_, written| {
        let (reader, _, end, mut read) = written.reading();
        reader.line(&mut room[..SHOWN], end, &mut read)
    });
    if let Some(len) = len.flatten() {
        room[len] = 0;
        // SAFETY: the console has room for a whole line and its zero there, and is told where the next one goes.
        unsafe {
            let to = place.at();
            to.copy_from_nonoverlapping(room.as_ptr(), len + 1);
            place.set_at(to.add(len + 1));
        }
    }
    ctx.set_reg(Reg::Eax, u32::from(len.flatten().is_some()));
}

/// The log ends here, all of it on the disk.
pub fn close(ctx: &Context<'_>) {
    WRITTEN.with(ctx.thread(), |written| {
        if let Some(mut written) = written.take() {
            written.file.flush();
        }
    });
}
