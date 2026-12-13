//! What is inside the game's process, for patch 125's report
//! (`srp_validate::modules`):
//! - the loader's modules, by kernel32's Toolhelp walk (`CreateToolhelp32Snapshot`,
//!   `Module32FirstW`/`NextW`), each one's folder told from the game's (the
//!   exe's, the walk's first entry), the temporary and the Windows folder;
//! - then the address space, by `VirtualQuery` from 0 to its end: each
//!   allocation that runs code and is no module of that list (`CodeScan`),
//!   where a DLL mapped by hand runs;
//! - what the watch kept since the game's start ([`super::module_watch`]):
//!   the DLLs the loader said it loaded;
//! - the other processes' windows that are always on top and over the
//!   game's ([`windows_over`]): overlays; and the size and SHA-256 of each
//!   such window's exe file outside the Windows folder ([`Files`]), read a
//!   step a frame;
//! - for patch 125's upload ([`super::executable`]), the code allocations
//!   that are no module ([`Blocks`]) and their bytes ([`Block`]).
//!
//! Memory is read only with `ReadProcessMemory`, which fails instead of
//! faulting on a page made unreadable or freed meanwhile. The kernel32
//! functions are the library's dynamic rows.

use super::executable::Executable;
use super::world::read;
use super::{Context, Lock, Thread, ThreadBound, module_watch};
use crate::executable_report::{Hashed, Hashing, Source};
use crate::raw;
use core::ffi::{CStr, c_void};
use core::ptr::NonNull;
use core::sync::atomic::{AtomicUsize, Ordering};
use srp_validate::modules::{
    CodeScan, Entry, Exe, File, Found, Home, Module, Moment, Name, Over, PeMarks, Place, Rect, Region, Report, Unseen, START,
};
use srp_validate::executable::{MAX_CODE, MAX_FILE};

/// kernel32's `MODULEENTRY32W` (32-bit: 1064 bytes).
#[repr(C)]
struct ModuleEntry {
    size: u32,
    module_id: u32,
    process_id: u32,
    global_usage: u32,
    process_usage: u32,
    base: *const u8,
    base_size: u32,
    module: *mut c_void,
    name: [u16; 256],
    path: [u16; 260],
}

/// kernel32's `MEMORY_BASIC_INFORMATION` (32-bit: 28 bytes).
#[repr(C)]
#[derive(Default)]
pub(super) struct MemoryInfo {
    base: usize,
    allocation: usize,
    allocation_protect: u32,
    size: usize,
    state: u32,
    protect: u32,
    kind: u32,
}

const SNAP_MODULE: u32 = 8;
const SNAP_PROCESS: u32 = 2;
/// Windows over the game's told at most, the topmost first.
const MAX_OVER: usize = 16;
/// Windows walked at most from the top of their order (a desktop has hundreds).
const MAX_WINDOWS: usize = 4096;
/// Exe files read in one match connection at most, the first seen.
const MAX_FILES: usize = 8;

/// A match connection: its client and match seed.
type Key = (usize, u32);

/// kernel32's `PROCESSENTRY32W` (32-bit: 556 bytes).
#[repr(C)]
struct ProcessEntry {
    size: u32,
    usage: u32,
    process: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    file: [u16; 260],
}
/// `MAX_PATH` and room for its terminator.
pub(super) const PATH: usize = 261;
/// The module bases kept to tell a listed image from an unlisted one.
const MAX_BASES: usize = 1024;
/// Regions walked at most (a 32-bit process has some thousands).
const MAX_REGIONS: usize = 1 << 18;

/// A wide path a kernel32 call wrote: its units before the terminator.
#[derive(Clone, Copy)]
pub(super) struct Path {
    units: [u16; PATH],
    len: usize,
}
impl Path {
    pub(super) const NONE: Path = Path { units: [0; PATH], len: 0 };
    /// `written` as the call returned it: 0 is a failure, as much as the
    /// room or more a path that did not fit; both are no folder.
    pub(super) fn written(units: [u16; PATH], written: u32) -> Path {
        let len = written as usize;
        if len == 0 || len >= PATH { Path::NONE } else { Path { units, len } }
    }
    fn of_entry(entry: &ModuleEntry) -> &[u16] {
        let len = entry.path.iter().position(|&unit| unit == 0).unwrap_or(entry.path.len());
        entry.path.get(..len).unwrap_or_default()
    }
    pub(super) fn as_units(&self) -> &[u16] { self.units.get(..self.len).unwrap_or_default() }

    /// Its units and the terminator after them, for a call that takes a path.
    pub(super) fn terminated(&self) -> Option<&[u16]> {
        self.units.get(..=self.len).filter(|units| units.last() == Some(&0))
    }

    /// The folder of the file this is the path of.
    pub(super) fn folder(&self) -> Path {
        let mut folder = *self;
        folder.len = folder_of(self.as_units()).len();
        folder
    }
}

/// The folder of a file's path: its units up to and with its last `\`.
fn folder_of(path: &[u16]) -> &[u16] {
    let end = path.iter().rposition(|&unit| unit == 0x5C || unit == 0x2F).map_or(0, |at| at + 1);
    path.get(..end).unwrap_or_default()
}

/// Where the listed modules start, to tell an image the loader does not
/// list. `TooMany`: more than could be kept, so no image is told as unlisted.
pub(super) enum Bases {
    Known { bases: [usize; MAX_BASES], len: usize },
    TooMany,
}
impl Bases {
    fn add(&mut self, base: usize) {
        if let Bases::Known { bases, len } = self {
            match bases.get_mut(*len) {
                Some(slot) => { *slot = base; *len += 1; }
                None => *self = Bases::TooMany,
            }
        }
    }
    pub(super) fn listed(&self, base: usize) -> bool {
        match self {
            Bases::Known { bases, len } => bases.get(..*len).unwrap_or_default().contains(&base),
            Bases::TooMany => true,
        }
    }
}

/// The kernel32 functions the walks call, from its own exports.
pub(super) struct Kernel32 {
    module: *mut c_void,
    module_file_name: NonNull<c_void>,
    snapshot: NonNull<c_void>,
    first: NonNull<c_void>,
    next: NonNull<c_void>,
    temp_path: NonNull<c_void>,
    windows_directory: NonNull<c_void>,
    current_process: NonNull<c_void>,
    read_memory: NonNull<c_void>,
}
impl Kernel32 {
    pub(super) fn get() -> Option<Kernel32> {
        // SAFETY: GetModuleHandleA and GetProcAddress (the exe's imports)
        // with NUL-terminated names; kernel32 is in every process and never
        // unloaded, so its exports stay valid.
        unsafe {
            let kernel32 = (raw::engine_get_module_handle_a)(c"kernel32.dll".as_ptr().cast());
            if kernel32.is_null() { return None; }
            let function = |name: &CStr| NonNull::new((raw::engine_get_proc_address)(kernel32, name.as_ptr().cast()));
            Some(Kernel32 {
                module: kernel32,
                module_file_name: function(c"GetModuleFileNameW")?,
                snapshot: function(c"CreateToolhelp32Snapshot")?,
                first: function(c"Module32FirstW")?,
                next: function(c"Module32NextW")?,
                temp_path: function(c"GetTempPathW")?,
                windows_directory: function(c"GetWindowsDirectoryW")?,
                current_process: function(c"GetCurrentProcess")?,
                read_memory: function(c"ReadProcessMemory")?,
            })
        }
    }

    /// Where kernel32 has the function `name` (0: it has none).
    pub(super) fn export(&self, name: &CStr) -> usize {
        // SAFETY: GetProcAddress (the exe's import) on kernel32's module, a NUL-terminated name.
        unsafe { (raw::engine_get_proc_address)(self.module, name.as_ptr().cast()) as usize }
    }

    /// The full path of the file of the image at `module` (null: the exe's).
    pub(super) fn file_of(&self, module: *mut c_void) -> Path {
        let mut units = [0; PATH];
        // SAFETY: GetModuleFileNameW's own export, given its buffer's room; a module that is none fails.
        let written = unsafe { raw::engine_get_module_file_name_w(self.module_file_name, module, units.as_mut_ptr(), PATH as u32) };
        Path::written(units, written)
    }

    pub(super) fn temp(&self) -> Path {
        let mut units = [0; PATH];
        // SAFETY: GetTempPathW's own export, given its buffer's room.
        let written = unsafe { raw::engine_get_temp_path_w(self.temp_path, PATH as u32, units.as_mut_ptr()) };
        Path::written(units, written)
    }

    pub(super) fn windows(&self) -> Path {
        let mut units = [0; PATH];
        // SAFETY: GetWindowsDirectoryW's own export, given its buffer's room.
        let written = unsafe { raw::engine_get_windows_directory_w(self.windows_directory, units.as_mut_ptr(), PATH as u32) };
        Path::written(units, written)
    }

    /// `N` bytes of this process at `address`, or `None` where they cannot
    /// be read. The address is only handed to kernel32, never dereferenced
    /// here.
    fn read<const N: usize>(&self, address: usize) -> Option<[u8; N]> {
        let mut bytes = [0; N];
        self.read_into(address, &mut bytes).then_some(bytes)
    }

    /// As [`Kernel32::read`], into `bytes`: whether all of them were read.
    fn read_into(&self, address: usize, bytes: &mut [u8]) -> bool {
        let mut read = 0;
        // SAFETY: GetCurrentProcess's pseudo-handle and ReadProcessMemory's
        // own export: it copies into `bytes` (its length of room) or fails,
        // never faulting on the address.
        let done = unsafe {
            let process = raw::engine_get_current_process(self.current_process);
            raw::engine_read_process_memory(
                self.read_memory, process, address as *const c_void, bytes.as_mut_ptr().cast(), bytes.len() as u32, &mut read,
            )
        };
        done != 0 && read as usize == bytes.len()
    }

    /// The build marks of a PE image at `base`, if a 32-bit PE header is there.
    pub(super) fn pe_marks(&self, base: usize) -> Option<PeMarks> {
        PeMarks::of(&self.read::<0x40>(base)?, |at| self.read::<92>(base.checked_add(at as usize)?))
    }

    /// The region `address` is in; `None` past the address space's end.
    pub(super) fn query(&self, address: usize) -> Option<MemoryInfo> {
        Kernel32::region(address)
    }

    /// As `query`, which needs none of kernel32's own exports.
    pub(super) fn region(address: usize) -> Option<MemoryInfo> {
        let mut info = MemoryInfo::default();
        // SAFETY: VirtualQuery (the exe's import), given the structure's
        // size; it only describes the address, never touches it.
        let written = unsafe {
            (raw::engine_virtual_query)(address as *const c_void, (&raw mut info).cast(), size_of::<MemoryInfo>() as u32)
        };
        (written as usize == size_of::<MemoryInfo>()).then_some(info)
    }
}

/// The loader's modules outside the Windows folder, in Toolhelp's order (the
/// exe first), each to `tell`; where every listed module starts.
fn modules(kernel32: &Kernel32, mut tell: impl FnMut(Entry)) -> Option<Bases> {
    let (temp, windows) = (kernel32.temp(), kernel32.windows());
    // SAFETY: CreateToolhelp32Snapshot's own export for this process (0);
    // the handle is closed below on every path that made one.
    let snapshot = unsafe { raw::engine_create_toolhelp32_snapshot(kernel32.snapshot, SNAP_MODULE, 0) };
    if snapshot.is_null() || snapshot as usize == usize::MAX { return None; }
    let mut entry = ModuleEntry {
        size: size_of::<ModuleEntry>() as u32, module_id: 0, process_id: 0, global_usage: 0, process_usage: 0,
        base: core::ptr::null(), base_size: 0, module: core::ptr::null_mut(), name: [0; 256], path: [0; 260],
    };
    let mut bases = Bases::Known { bases: [0; MAX_BASES], len: 0 };
    let mut game = Path::NONE;
    // SAFETY: Module32FirstW/NextW's own exports on the snapshot made above,
    // each given the entry with its size set; they write only into it.
    let mut more = unsafe { raw::engine_module32_first_w(kernel32.first, snapshot, (&raw mut entry).cast()) } != 0;
    while more {
        let path = Path::of_entry(&entry);
        let base = entry.base as usize;
        bases.add(base);
        if game.len == 0 {
            let folder = folder_of(path);
            game.units.iter_mut().zip(folder).for_each(|(unit, &from)| *unit = from);
            game.len = folder.len().min(PATH);
        }
        if let (Some(place), Some(name)) =
            (Place::of(path, game.as_units(), temp.as_units(), windows.as_units()), Name::of_path(path))
        {
            tell(Entry::Module(Module { name, place, image_size: entry.base_size, pe: kernel32.pe_marks(base) }));
        }
        // SAFETY: as Module32FirstW.
        more = unsafe { raw::engine_module32_next_w(kernel32.next, snapshot, (&raw mut entry).cast()) } != 0;
    }
    // SAFETY: the snapshot's own handle, closed once.
    unsafe { (raw::engine_close_handle)(snapshot) };
    Some(bases)
}

/// The executable allocations that are no listed module, each to `each`.
fn code(kernel32: &Kernel32, bases: &Bases, mut each: impl FnMut(Found)) {
    let mut scan = CodeScan::default();
    let mut tell = |found: Option<Found>| found.into_iter().for_each(&mut each);
    let mut address = 0usize;
    for _ in 0..MAX_REGIONS {
        let Some(info) = kernel32.query(address) else { break };
        let region = Region {
            base: info.base, allocation: info.allocation, size: info.size,
            state: info.state, protect: info.protect, kind: info.kind,
        };
        tell(scan.region(region, |base| bases.listed(base)));
        match info.base.checked_add(info.size) {
            Some(next) if next > address => address = next,
            _ => break,
        }
    }
    tell(scan.end());
}

/// The window the game's swap chain presents to, as its last Present named
/// it (0: none yet). A handle only: user32 refuses one that is no window
/// any more.
static WINDOW: AtomicUsize = AtomicUsize::new(0);

pub(super) fn presented_window() -> Option<NonNull<c_void>> {
    NonNull::new(WINDOW.load(Ordering::Relaxed) as *mut c_void)
}

/// render_output.present: the window the game is about to present to.
pub fn presenting(ctx: &Context<'_>) {
    // SAFETY: the context is this site's: ESI the render output, alive in its own present.
    let window = unsafe { raw::site::render_output_present::output(ctx).map(|output| read(output.window())) };
    if let Some(window) = window {
        WINDOW.store(window as usize, Ordering::Relaxed);
    }
}

/// The exe file name of each process of `ids`, from the process list
/// (`None`: it lists none, or cannot be had).
fn process_names<const N: usize>(kernel32: &Kernel32, ids: &[Option<u32>; N]) -> [Option<Name>; N] {
    let function = |name: &CStr| NonNull::new(kernel32.export(name) as *mut c_void);
    let mut names = [None; N];
    let (Some(first), Some(next)) = (function(c"Process32FirstW"), function(c"Process32NextW")) else { return names };
    // SAFETY: CreateToolhelp32Snapshot's own export, of the processes; closed below if one was made.
    let snapshot = unsafe { raw::engine_create_toolhelp32_snapshot(kernel32.snapshot, SNAP_PROCESS, 0) };
    if snapshot.is_null() || snapshot as usize == usize::MAX {
        return names;
    }
    let mut entry = ProcessEntry {
        size: size_of::<ProcessEntry>() as u32, usage: 0, process: 0, heap: 0, module: 0, threads: 0, parent: 0,
        priority: 0, flags: 0, file: [0; 260],
    };
    // SAFETY: Process32FirstW/NextW's own exports on the snapshot made above, each given
    // the entry with its size set; they write only into it.
    let mut more = unsafe { raw::engine_process32_first_w(first, snapshot, (&raw mut entry).cast()) } != 0;
    while more {
        let len = entry.file.iter().position(|&unit| unit == 0).unwrap_or(entry.file.len());
        for (name, _) in names.iter_mut().zip(ids).filter(|(_, id)| **id == Some(entry.process)) {
            *name = Name::of_path(entry.file.get(..len).unwrap_or_default());
        }
        // SAFETY: as Process32FirstW.
        more = unsafe { raw::engine_process32_next_w(next, snapshot, (&raw mut entry).cast()) } != 0;
    }
    // SAFETY: the snapshot's own handle, closed once.
    unsafe { (raw::engine_close_handle)(snapshot) };
    names
}

/// The full path of the exe of the process `process`, asked of Windows
/// through a handle that can ask nothing else of the process
/// (`PROCESS_QUERY_LIMITED_INFORMATION`: not its memory, not its handles),
/// closed at once. `None`: Windows refuses the handle or the name.
fn exe_of(kernel32: &Kernel32, process: u32) -> Option<Path> {
    /// `PROCESS_QUERY_LIMITED_INFORMATION`: the least right a handle can have.
    const ASK: u32 = 0x1000;
    let function = |name: &CStr| NonNull::new(kernel32.export(name) as *mut c_void);
    let (open, name_of) = (function(c"OpenProcess")?, function(c"QueryFullProcessImageNameW")?);
    // SAFETY: OpenProcess's own export; null when Windows refuses.
    let handle = NonNull::new(unsafe { raw::engine_open_process(open, ASK, 0, process) })?;
    let mut units = [0; PATH];
    let mut len = PATH as u32;
    // SAFETY: QueryFullProcessImageNameW's own export on the handle opened above: it writes at
    // most `len` units into `units` and the units written into `len`; then the handle is closed, once.
    let named = unsafe {
        let named = raw::engine_query_full_process_image_name_w(name_of, handle.as_ptr(), 0, units.as_mut_ptr(), &mut len);
        (raw::engine_close_handle)(handle.as_ptr());
        named
    };
    (named != 0).then(|| Path::written(units, len)).filter(|path| !path.as_units().is_empty())
}

/// The exe files of the processes whose windows were over the game's in one
/// match connection ([`windows_over`]), read through one after the other, a
/// step a frame ([`Hashing`]). Of a file only its size and SHA-256 are kept,
/// and its handle only while it is read.
struct Files<F> {
    slots: [Option<Slot<F>>; MAX_FILES],
}

struct Slot<F> {
    path: Path,
    name: Name,
    place: Place,
    state: Reading<F>,
}

enum Reading<F> {
    /// Not opened yet: the files before it are read first.
    Waiting,
    Hashing(Hashing<F>),
    Done(File),
}

impl<F> Reading<F> {
    /// After the file's opening or a step of its reading.
    fn of(hashed: Hashed<F>) -> Reading<F> {
        match hashed {
            Hashed::More(hashing) => Reading::Hashing(hashing),
            Hashed::Whole(_, identity) => Reading::Done(File::Hashed(identity)),
            Hashed::TooBig => Reading::Done(File::TooBig),
            Hashed::Unread => Reading::Done(File::Unread),
        }
    }
}

impl<F: Source> Files<F> {
    fn new() -> Files<F> {
        Files { slots: core::array::from_fn(|_| None) }
    }

    /// A window of the exe at `path` is over the game's: its file is read, once.
    fn saw(&mut self, path: &Path, place: Place) {
        let Some(name) = Name::of_path(path.as_units()) else { return };
        if self.slots.iter().flatten().any(|slot| slot.path.as_units() == path.as_units()) {
            return;
        }
        if let Some(free) = self.slots.iter_mut().find(|slot| slot.is_none()) {
            *free = Some(Slot { path: *path, name, place, state: Reading::Waiting });
        }
    }

    /// A frame: the first file not read through yet is opened and asked its
    /// size (one too big is done with at once, never read), or read on.
    fn step(&mut self, open: impl FnOnce(&Path) -> Option<F>) {
        let Some(slot) = self.slots.iter_mut().flatten().find(|slot| !matches!(slot.state, Reading::Done(_))) else { return };
        slot.state = match core::mem::replace(&mut slot.state, Reading::Done(File::Unread)) {
            Reading::Waiting => open(&slot.path).map_or(Reading::Done(File::Unread), |file| Reading::of(Hashing::start(file, MAX_FILE))),
            Reading::Hashing(hashing) => Reading::of(hashing.step()),
            done @ Reading::Done(_) => done,
        };
    }

    /// The files read through, as told, in the order their windows were seen.
    fn told(&self) -> [Option<Exe>; MAX_FILES] {
        let done = self.slots.iter().flatten().filter_map(|slot| match &slot.state {
            Reading::Done(file) => Some(Exe { name: slot.name, place: slot.place, file: *file }),
            Reading::Waiting | Reading::Hashing(_) => None,
        });
        let mut told = [None; MAX_FILES];
        told.iter_mut().zip(done).for_each(|(told, exe)| *told = Some(exe));
        told
    }
}

/// The files of one match connection; another connection's look starts anew.
struct Watched {
    key: Key,
    files: ThreadBound<Files<Executable>>,
}
static FILES: Lock<Option<Watched>> = Lock::new(None);

/// A frame of the match connection `connection`: a step of reading the exe
/// files of the windows its looks saw.
pub fn read_files(thread: &Thread, connection: Key) {
    FILES.with(thread, |watched| {
        let files = watched.as_mut().filter(|watched| watched.key == connection).and_then(|watched| watched.files.get_mut(thread));
        if let Some(files) = files {
            files.step(Executable::of_window);
        }
    });
}

/// The match connection `connection` closes: its files are read no more
/// and the one open is closed.
pub fn forget_files(thread: &Thread, connection: Key) {
    FILES.with(thread, |watched| {
        if watched.as_ref().is_some_and(|watched| watched.key == connection) {
            *watched = None;
        }
    });
}

/// The other processes' windows over the game's ([`Over`]): from the top of
/// the windows' order down to the game's own, each one that is visible,
/// always on top and over some of the game's window, the first
/// [`MAX_OVER`]. Only user32's own questions about a window are asked and
/// nothing of its content is read; its process is opened only to ask where
/// its exe is ([`exe_of`]). `saw` hears each such exe outside the Windows
/// folder, by its path and its place as told.
fn windows_over(kernel32: &Kernel32, mut saw: impl FnMut(&Path, Place)) -> Result<[Option<Over>; MAX_OVER], Unseen> {
    /// `GW_HWNDNEXT`: the window below in the order.
    const BELOW: u32 = 2;
    /// `GA_ROOT`: the top-level window a window is in.
    const ROOT: u32 = 2;
    const GWL_EXSTYLE: u32 = -20i32 as u32;
    const CLASS: usize = 64;
    let presented = presented_window().ok_or(Unseen::NoWindow)?;
    // SAFETY: GetModuleHandleA and GetProcAddress (the exe's imports), NUL-terminated names; the
    // exe imports user32, so it is loaded and never unloaded.
    let function = |name: &CStr| unsafe {
        let user32 = (raw::engine_get_module_handle_a)(c"user32.dll".as_ptr().cast());
        if user32.is_null() { None } else { NonNull::new((raw::engine_get_proc_address)(user32, name.as_ptr().cast())) }
    };
    let (Some(top), Some(below), Some(root), Some(visible), Some(process_of), Some(rect_of), Some(class_of)) = (
        function(c"GetTopWindow"),
        function(c"GetWindow"),
        function(c"GetAncestor"),
        function(c"IsWindowVisible"),
        function(c"GetWindowThreadProcessId"),
        function(c"GetWindowRect"),
        function(c"GetClassNameW"),
    ) else {
        return Err(Unseen::NoWindow);
    };
    let rect = |window: *mut c_void| {
        let mut rect = Rect::default();
        // SAFETY: GetWindowRect's own export: it writes the RECT or fails on what is no window.
        (unsafe { raw::engine_get_window_rect(rect_of, window, (&raw mut rect).cast()) } != 0).then_some(rect)
    };
    // SAFETY: GetAncestor's own export; null for what is no window. GetCurrentProcessId (the exe's import).
    let (game, own) = unsafe { (raw::engine_get_ancestor(root, presented.as_ptr(), ROOT), (raw::engine_get_current_process_id)()) };
    let place = NonNull::new(game).and_then(|game| rect(game.as_ptr())).ok_or(Unseen::NoWindow)?;
    let mut found: [Option<(u32, Over)>; MAX_OVER] = [None; MAX_OVER];
    // SAFETY: GetTopWindow's own export, of the desktop: the top of the order.
    let mut window = unsafe { raw::engine_get_top_window(top, core::ptr::null_mut()) };
    for _ in 0..MAX_WINDOWS {
        if window.is_null() {
            break;
        }
        if window == game {
            // the usual look (once a minute in a match): nothing over the game, no process list taken
            if found.iter().all(Option::is_none) {
                return Ok([None; MAX_OVER]);
            }
            let names = process_names(kernel32, &found.map(|found| found.map(|(process, _)| process)));
            let (folder, temp, windows) = (kernel32.file_of(core::ptr::null_mut()).folder(), kernel32.temp(), kernel32.windows());
            let mut told = [None; MAX_OVER];
            for ((process, over), name) in found.iter().flatten().zip(names) {
                let exe = exe_of(kernel32, *process);
                let home = exe.as_ref().map_or(Home::Unknown, |exe| {
                    Home::of(exe.as_units(), folder.as_units(), temp.as_units(), windows.as_units())
                });
                if let (Some(exe), Home::At(place)) = (&exe, home) {
                    saw(exe, place);
                }
                let over = Some(Over { name, home, ..*over });
                // two windows alike are told once
                if let Some(slot) = told.iter_mut().find(|slot| slot.is_none() || **slot == over) {
                    *slot = over;
                }
            }
            return Ok(told);
        }
        let mut process = 0;
        // SAFETY: user32's own exports, each asked of a window handle: one that is no window
        // any more answers 0. GetClassNameW writes at most CLASS units into `class`.
        let (thread, shown, style) = unsafe {
            (
                raw::engine_get_window_thread_process_id(process_of, window, &mut process),
                raw::engine_is_window_visible(visible, window) != 0,
                (raw::engine_get_window_long_a)(window, GWL_EXSTYLE),
            )
        };
        let over = (thread != 0 && process != own && shown && style & Over::TOPMOST != 0)
            .then(|| rect(window).and_then(|rect| rect.overlap(place)))
            .flatten();
        if let (Some((width, height)), Some(slot)) = (over, found.iter_mut().find(|slot| slot.is_none())) {
            let mut class = [0; CLASS];
            // SAFETY: as above.
            let len = unsafe { raw::engine_get_class_name_w(class_of, window, class.as_mut_ptr(), CLASS as u32) } as usize;
            let class = Name::of(class.get(..len).unwrap_or_default());
            *slot = Some((process, Over { name: None, class, style, width, height, home: Home::Unknown }));
        }
        // SAFETY: GetWindow's own export; null at the order's end or for what is no window.
        window = unsafe { raw::engine_get_window(below, window, BELOW) };
    }
    Err(Unseen::NoOrder)
}

/// What a look at the other processes' windows over the game's saw
/// ([`windows_over`]), or why it could not tell; and the exe files of the
/// connection's such windows that are read through by now ([`Files`]), so a
/// file whose reading ended since the last look is a change to tell, its
/// window still there or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Windows {
    over: Result<[Option<Over>; MAX_OVER], Unseen>,
    files: [Option<Exe>; MAX_FILES],
}

impl Windows {
    /// A look now, of the match connection `connection`. `None`: kernel32
    /// lacks a function the walks need.
    pub fn look(thread: &Thread, connection: Key) -> Option<Windows> {
        let kernel32 = Kernel32::get()?;
        FILES.with(thread, |watched| {
            // another connection's files, or another thread's (which this one may not touch): anew
            if watched.as_ref().is_none_or(|watched| watched.key != connection || watched.files.get(thread).is_none()) {
                *watched = Some(Watched { key: connection, files: ThreadBound::new(thread, Files::new()) });
            }
            let files = watched.as_mut()?.files.get_mut(thread)?;
            let over = windows_over(&kernel32, |exe, place| files.saw(exe, place));
            Some(Windows { over, files: files.told() })
        })
    }

    /// A look that could not tell, for `unseen`.
    #[cfg(test)]
    pub fn unseen(unseen: Unseen) -> Windows {
        Windows { over: Err(unseen), files: [None; MAX_FILES] }
    }

    /// Its entries, into `report`.
    fn add_to(self, report: &mut Report) {
        match self.over {
            Ok(overs) => overs.into_iter().flatten().for_each(|over| report.add(Entry::Over(over))),
            Err(unseen) => report.add(Entry::Unseen(unseen)),
        }
        self.files.into_iter().flatten().for_each(|exe| report.add(Entry::Exe(exe)));
    }

    /// A report of these windows only (a minute's look).
    pub fn report(self, moment: Moment) -> Report {
        let mut report = Report::new(moment);
        self.add_to(&mut report);
        report
    }
}

/// Everything patch 125 tells of this process at `moment`, with the
/// windows a look just saw. What is rare
/// and says most goes first, so a long module list cannot crowd it out:
/// the windows over the game, then the modules, the watch's loads and the
/// code that is no module. `None`: the
/// walks could not run (kernel32 lacks a function, or no snapshot); a
/// report then says nothing.
pub fn snapshot(thread: &Thread, moment: Moment, windows: Windows) -> Option<Report> {
    let kernel32 = Kernel32::get()?;
    let mut report = Report::new(moment);
    let kept = module_watch::kept(thread);
    windows.add_to(&mut report);
    let bases = modules(&kernel32, |entry| report.add(entry))?;
    kept.loads(|base| bases.listed(base)).for_each(|load| report.add(Entry::Load(load)));
    code(&kernel32, &bases, |found| {
        let start = kernel32.read::<START>(found.first_exec);
        report.add(Entry::Code(found.code(start.as_ref(), kernel32.pe_marks(found.base))));
    });
    Some(report)
}

/// Code allocations offered in one match connection at most, the first in
/// address order.
const MAX_BLOCKS: usize = 32;

/// The code allocations that are no listed module and at most
/// [`MAX_CODE`] bytes, as [`snapshot`]'s walks find them now; each
/// [`Blocks::next`] is one to send.
pub(super) struct Blocks { found: [(usize, u32); MAX_BLOCKS], len: usize, next: usize }
impl Blocks {
    pub(super) fn now() -> Blocks {
        let mut blocks = Blocks { found: [(0, 0); MAX_BLOCKS], len: 0, next: 0 };
        if let Some(kernel32) = Kernel32::get()
            && let Some(bases) = modules(&kernel32, |_| {})
        {
            code(&kernel32, &bases, |found| {
                if found.size <= MAX_CODE && let Some(slot) = blocks.found.get_mut(blocks.len) {
                    *slot = (found.base, found.size);
                    blocks.len += 1;
                }
            });
        }
        blocks
    }
    pub(super) fn next(&mut self) -> Option<Block> {
        let &(base, size) = self.found.get(self.next..self.len)?.first()?;
        self.next += 1;
        Some(Block { kernel32: Kernel32::get()?, base, size, at: 0 })
    }
}

/// A code allocation's bytes, read from this process with
/// `ReadProcessMemory` a page at a time: a page that cannot be read (freed
/// or made unreadable meanwhile) reads as zeros.
pub(super) struct Block { kernel32: Kernel32, base: usize, size: u32, at: u32 }
impl Source for Block {
    fn size(&mut self) -> Option<u64> { Some(u64::from(self.size)) }
    fn read(&mut self, into: &mut [u8]) -> Option<usize> {
        const PAGE: usize = 0x1000;
        let n = into.len().min(self.size.saturating_sub(self.at) as usize);
        let mut done = 0;
        while done < n {
            let address = self.base.checked_add(self.at as usize + done)?;
            let piece = into.get_mut(done..n.min(done + PAGE - address % PAGE))?;
            if !self.kernel32.read_into(address, piece) { piece.fill(0); }
            done += piece.len();
        }
        self.at += n as u32;
        Some(n)
    }
    fn seek(&mut self, offset: u32) -> bool {
        let ok = offset <= self.size;
        if ok { self.at = offset; }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel32s_structures_and_a_folder_ends_at_its_separator() {
        #[cfg(target_pointer_width = "32")]
        {
            assert_eq!(size_of::<ModuleEntry>(), 1064);
            assert_eq!(size_of::<ProcessEntry>(), 556);
            assert_eq!(size_of::<MemoryInfo>(), 28);
        }
        let path: std::vec::Vec<u16> = "C:\\Games\\Skhid\\Survarium.exe".encode_utf16().collect();
        assert_eq!(std::string::String::from_utf16(folder_of(&path)).unwrap(), "C:\\Games\\Skhid\\");
        assert!(folder_of(&[0x61]).is_empty());
        assert_eq!(Path::written([0; PATH], 0).len, 0);
        assert_eq!(Path::written([0; PATH], PATH as u32).len, 0);
        assert_eq!(Path::written([0; PATH], 7).len, 7);
    }

    #[test]
    fn the_windows_exe_files_are_read_one_after_the_other_and_told_when_whole() {
        use srp_validate::executable::{Identity, MAX_FILE};
        /// A file of so many zeros left to read.
        struct Zeros(usize);
        impl Source for Zeros {
            fn size(&mut self) -> Option<u64> { Some(self.0 as u64) }
            fn read(&mut self, into: &mut [u8]) -> Option<usize> {
                assert!(self.0 <= MAX_FILE as usize, "a file too big is never read");
                let read = into.len().min(self.0);
                self.0 -= read;
                Some(read)
            }
            fn seek(&mut self, _: u32) -> bool { false }
        }
        let path = |text: &str| {
            let mut units = [0; PATH];
            text.encode_utf16().zip(&mut units).for_each(|(from, unit)| *unit = from);
            Path::written(units, text.len() as u32)
        };
        let open = |path: &Path| match Name::of_path(path.as_units())?.as_str() {
            "small.exe" => Some(Zeros(8193)),
            "big.exe" => Some(Zeros(MAX_FILE as usize + 1)),
            _ => None,
        };
        let told = |files: &Files<Zeros>| files.told().map(|exe| exe.map(|exe| (exe.name, exe.file)));
        let (small, none, big) = (path("C:\\a\\small.exe"), path("C:\\a\\none.exe"), path("C:\\a\\big.exe"));
        assert_eq!(small.terminated().map(<[u16]>::len), Some(small.as_units().len() + 1));
        let name = |path: &Path| Name::of_path(path.as_units()).unwrap();
        let mut files = Files::new();
        [small, none, small, big].iter().for_each(|path| files.saw(path, Place::bare(srp_validate::modules::Folder::Other)));
        // small.exe: opened, read twice, then its end; nothing is told of a file before that
        for _ in 0..3 {
            files.step(open);
            assert_eq!(told(&files), [None; MAX_FILES]);
        }
        files.step(open);
        let mut hash = sign_in_cipher::Sha256::new();
        hash.update(&[0; 8193]);
        let whole = File::Hashed(Identity::new(8193, hash.finish()).unwrap());
        assert_eq!(told(&files)[..2], [Some((name(&small), whole)), None]);
        // none.exe cannot be opened; big.exe is opened and too big by its size at once, with no read
        (0..2).for_each(|_| files.step(open));
        assert_eq!(told(&files)[1..4], [Some((name(&none), File::Unread)), Some((name(&big), File::TooBig)), None]);
        files.step(|_| panic!("every file is read through"));
    }

    #[test]
    fn too_many_bases_tell_no_image_as_unlisted() {
        let mut bases = Bases::Known { bases: [0; MAX_BASES], len: 0 };
        bases.add(0x40_0000);
        assert!(bases.listed(0x40_0000) && !bases.listed(0x50_0000));
        (0..MAX_BASES).for_each(|n| bases.add(n));
        assert!(matches!(bases, Bases::TooMany) && bases.listed(0x50_0000));
    }
}
