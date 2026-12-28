//! Patch 227's reads of the PC (`crate::system_report`): plain user-mode
//! calls any program can make, each turned here into a typed value
//! (`Reading`: read, absent, or the call failed). They run once a game run
//! on a thread of their own ([`start`]), never the game's: some can take
//! long (GetAdaptersAddresses with VPN or virtual adapters, a driver's
//! EnumDisplaySettings). The raw identifiers go only to the patch, which
//! hashes them; [`SURVEY`] owns the result.
use super::files::{File, Path};
use super::{Lock, Thread, generated};
use crate::raw;
use core::ffi::{CStr, c_void};
use core::ptr::{NonNull, null, null_mut};
use srp_validate::system_report::{
    DISPLAY, LAYOUTS, LOCALE, List, MONITORS, Monitors, Reading, Size, SystemInfo, Text, Version, ZONE,
};

/// The read of a game run, as the game's thread sees it.
#[derive(Clone, Copy)]
pub(crate) enum Survey {
    /// Not started yet, or its thread is reading.
    Pending,
    /// Read, in `took_ms` of GetTickCount.
    Ready { info: SystemInfo, took_ms: u32 },
    /// Its thread could not be started: nothing to tell this run.
    Unavailable,
}

#[derive(Clone, Copy)]
enum Run {
    NotStarted,
    Reading,
    Done(SystemInfo, u32),
    Unavailable,
}

/// The one owner of the run: the game's thread starts it and reads it, the
/// reading thread fills it once.
static SURVEY: Lock<Run> = Lock::new(Run::NotStarted);

/// Starts the read on a thread of its own, the first time; later calls do nothing.
pub(crate) fn start(thread: &Thread) {
    let first = SURVEY.with(thread, |run| match *run {
        Run::NotStarted => {
            *run = Run::Reading;
            true
        }
        _ => false,
    });
    if !first {
        return;
    }
    let started = function(c"kernel32.dll", c"CreateThread").is_some_and(|create| {
        // SAFETY: CreateThread's own export: the generated ThreadProc entry
        // (process lifetime), no parameter; null and 0 are valid for the
        // security, stack size, flags and the optional thread id.
        let handle =
            unsafe { raw::engine_create_thread(create, null_mut(), 0, generated::system_report_worker as *const _, null_mut(), 0, null_mut()) };
        if handle.is_null() {
            return false;
        }
        // SAFETY: the thread runs on without this handle of ours, closed once.
        unsafe { (raw::engine_close_handle)(handle) };
        true
    });
    if !started {
        SURVEY.with(thread, |run| *run = Run::Unavailable);
        super::log::line(&[super::log::Piece::Text("system info: its reading thread could not start")]);
    }
}

/// Where the read is.
pub(crate) fn survey(thread: &Thread) -> Survey {
    SURVEY.with(thread, |run| match *run {
        Run::NotStarted | Run::Reading => Survey::Pending,
        Run::Done(info, took_ms) => Survey::Ready { info, took_ms },
        Run::Unavailable => Survey::Unavailable,
    })
}

/// The reading thread (the generated ThreadProc entry's handler).
pub(super) unsafe fn worker(_: *mut c_void) -> u32 {
    let at = super::files::tick_count();
    let info = crate::system_report::read_all();
    let took_ms = super::files::tick_count().wrapping_sub(at);
    SURVEY.with_current(|run| *run = Run::Done(info, took_ms));
    0
}

/// Committed pages of our own (VirtualAlloc), zeroed, given back when dropped.
struct Pages {
    base: NonNull<u8>,
    len: usize,
}

impl Pages {
    fn new(len: usize) -> Option<Self> {
        const MEM_COMMIT: u32 = 0x1000;
        const MEM_RESERVE: u32 = 0x2000;
        const PAGE_READWRITE: u32 = 0x04;
        let size = u32::try_from(len).ok().filter(|&size| size > 0)?;
        // SAFETY: the exe's import: fresh zeroed pages of our own, or null.
        let base = unsafe { (raw::engine_virtual_alloc)(null_mut(), size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
        NonNull::new(base.cast::<u8>()).map(|base| Self { base, len })
    }

    fn address(&self) -> u32 {
        self.base.as_ptr() as usize as u32
    }

    fn bytes(&mut self) -> &mut [u8] {
        // SAFETY: `len` committed bytes, ours alone while this lives; the
        // borrow is this owner's, so it ends before the pages go back.
        unsafe { core::slice::from_raw_parts_mut(self.base.as_ptr(), self.len) }
    }
}

impl Drop for Pages {
    fn drop(&mut self) {
        const MEM_RELEASE: u32 = 0x8000;
        // SAFETY: the exe's import on the pages `new` committed, released once.
        unsafe { (raw::engine_virtual_free)(self.base.as_ptr().cast(), 0, MEM_RELEASE) };
    }
}

/// UTF-16 text of a fixed room: up to `N` units, its NUL not counted.
#[derive(Clone, Copy)]
pub(crate) struct Wide<const N: usize> {
    units: [u16; N],
    len: usize,
}

impl<const N: usize> Wide<N> {
    fn written(units: [u16; N]) -> Self {
        let len = units.iter().position(|&unit| unit == 0).unwrap_or(N);
        Self { units, len }
    }

    pub(crate) fn as_slice(&self) -> &[u16] {
        self.units.get(..self.len).unwrap_or_default()
    }
}

/// `text` (ASCII) as a NUL-terminated UTF-16 literal.
const fn wide<const N: usize>(text: &str) -> [u16; N] {
    let bytes = text.as_bytes();
    assert!(bytes.len() < N);
    let mut out = [0; N];
    let mut at = 0;
    while at < bytes.len() {
        out[at] = bytes[at] as u16;
        at += 1;
    }
    out
}

fn module(name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: GetModuleHandleA (the exe's import), a NUL-terminated name of
    // a DLL the exe imports (kernel32, advapi32, user32) or ntdll: loaded
    // for the process's life.
    NonNull::new(unsafe { (raw::engine_get_module_handle_a)(name.as_ptr().cast()) })
}

fn export(module: NonNull<c_void>, name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: GetProcAddress (the exe's import) on a loaded module, a NUL-terminated name.
    NonNull::new(unsafe { (raw::engine_get_proc_address)(module.as_ptr(), name.as_ptr().cast()) })
}

/// A loaded DLL's export.
pub(super) fn function(dll: &CStr, name: &CStr) -> Option<NonNull<c_void>> {
    export(module(dll)?, name)
}

/// The registry's roots.
#[derive(Clone, Copy)]
enum Root {
    LocalMachine,
    CurrentUser,
}

const KEY_QUERY_VALUE: u32 = 0x1;
const KEY_SET_VALUE: u32 = 0x2;
/// The 64-bit view: the game is 32-bit, HKLM's SOFTWARE is otherwise its WOW64 copy.
const KEY_WOW64_64KEY: u32 = 0x100;
const ERROR_FILE_NOT_FOUND: u32 = 2;
const REG_SZ: u32 = 1;
const REG_BINARY: u32 = 3;

struct Registry {
    open: NonNull<c_void>,
    create: NonNull<c_void>,
    query: NonNull<c_void>,
    set: NonNull<c_void>,
    close: NonNull<c_void>,
}

/// An open key, closed when dropped.
struct Key<'r> {
    handle: NonNull<c_void>,
    registry: &'r Registry,
}

impl Drop for Key<'_> {
    fn drop(&mut self) {
        // SAFETY: RegCloseKey's own export on the key this owns, closed once.
        unsafe { raw::engine_reg_close_key(self.registry.close, self.handle.as_ptr()) };
    }
}

impl Registry {
    fn get() -> Option<Self> {
        let advapi32 = module(c"advapi32.dll")?;
        Some(Self {
            open: export(advapi32, c"RegOpenKeyExW")?,
            create: export(advapi32, c"RegCreateKeyExW")?,
            query: export(advapi32, c"RegQueryValueExW")?,
            set: export(advapi32, c"RegSetValueExW")?,
            close: export(advapi32, c"RegCloseKey")?,
        })
    }

    /// A predefined key: a handle value, no address (HKEY_CURRENT_USER
    /// 8000_0001h, HKEY_LOCAL_MACHINE 8000_0002h).
    fn root(root: Root) -> *mut c_void {
        const PREDEFINED: usize = 1 << 31;
        let low = match root {
            Root::CurrentUser => 1,
            Root::LocalMachine => 2,
        };
        (PREDEFINED | low) as *mut c_void
    }

    /// The key `path` (NUL-terminated) below `root`, or the call's error.
    fn open(&self, root: Root, path: &[u16], access: u32) -> Result<Key<'_>, u32> {
        let mut handle = null_mut();
        // SAFETY: RegOpenKeyExW's own export: a predefined root, a
        // NUL-terminated path, a place for the key.
        let status = unsafe { raw::engine_reg_open_key_ex_w(self.open, Self::root(root), path.as_ptr(), 0, access, &mut handle) };
        match NonNull::new(handle) {
            Some(handle) if status == 0 => Ok(Key { handle, registry: self }),
            _ => Err(status),
        }
    }

    /// The key `path` below `root`, made if it is not there.
    fn create(&self, root: Root, path: &[u16], access: u32) -> Option<Key<'_>> {
        let mut handle = null_mut();
        // SAFETY: RegCreateKeyExW's own export: a predefined root, a
        // NUL-terminated path, no class, no security, a place for the key.
        let status = unsafe {
            raw::engine_reg_create_key_ex_w(
                self.create,
                Self::root(root),
                path.as_ptr(),
                0,
                null_mut(),
                0,
                access,
                null_mut(),
                &mut handle,
                null_mut(),
            )
        };
        NonNull::new(handle).filter(|_| status == 0).map(|handle| Key { handle, registry: self })
    }

    /// The value `name` (NUL-terminated) of `key` into `out`: its type and
    /// its bytes, or the call's error (234: more than `out` holds).
    fn value(&self, key: &Key<'_>, name: &[u16], out: &mut [u8]) -> Result<(u32, usize), u32> {
        let (mut kind, mut size) = (0, out.len() as u32);
        // SAFETY: RegQueryValueExW's own export on an open key, a
        // NUL-terminated name, `out` and its size.
        let status = unsafe {
            raw::engine_reg_query_value_ex_w(self.query, key.handle.as_ptr(), name.as_ptr(), null_mut(), &mut kind, out.as_mut_ptr(), &mut size)
        };
        if status != 0 {
            return Err(status);
        }
        Ok((kind, (size as usize).min(out.len())))
    }

    fn set_binary(&self, key: &Key<'_>, name: &[u16], bytes: &[u8]) -> bool {
        // SAFETY: RegSetValueExW's own export on a key open for setting, a
        // NUL-terminated name, the bytes and their size.
        unsafe {
            raw::engine_reg_set_value_ex_w(self.set, key.handle.as_ptr(), name.as_ptr(), 0, REG_BINARY, bytes.as_ptr(), bytes.len() as u32) == 0
        }
    }
}

/// The Windows install's id: HKLM's `SOFTWARE\Microsoft\Cryptography`,
/// `MachineGuid` (its 64-bit view), as text.
pub(crate) fn install() -> Reading<Wide<64>> {
    const PATH: [u16; 32] = wide("SOFTWARE\\Microsoft\\Cryptography");
    const NAME: [u16; 12] = wide("MachineGuid");
    let Some(registry) = Registry::get() else { return Reading::Unread };
    let key = match registry.open(Root::LocalMachine, &PATH, KEY_QUERY_VALUE | KEY_WOW64_64KEY) {
        Ok(key) => key,
        Err(ERROR_FILE_NOT_FOUND) => return Reading::Absent,
        Err(_) => return Reading::Unread,
    };
    let mut bytes = [0u8; 128];
    match registry.value(&key, &NAME, &mut bytes) {
        Ok((REG_SZ, len)) => {
            let mut units = [0u16; 64];
            for (unit, pair) in units.iter_mut().zip(bytes.get(..len).unwrap_or_default().chunks_exact(2)) {
                *unit = u16::from_le_bytes([pair[0], pair[1]]);
            }
            Reading::of(Some(Wide::written(units)).filter(|wide| wide.len > 0))
        }
        Ok(_) => Reading::Unread,
        Err(ERROR_FILE_NOT_FOUND) => Reading::Absent,
        Err(_) => Reading::Unread,
    }
}

/// The game's own id of this Windows user: 16 random bytes under HKCU's
/// `Software\Skhid`, `Id`, written the first time.
pub(crate) fn own() -> Reading<[u8; 16]> {
    const PATH: [u16; 15] = wide("Software\\Skhid");
    const NAME: [u16; 3] = wide("Id");
    let Some(registry) = Registry::get() else { return Reading::Unread };
    let Some(key) = registry.create(Root::CurrentUser, &PATH, KEY_QUERY_VALUE | KEY_SET_VALUE) else { return Reading::Unread };
    let mut id = [0u8; 16];
    if let Ok((REG_BINARY, 16)) = registry.value(&key, &NAME, &mut id) {
        return Reading::Read(id);
    }
    let Some(id) = random() else { return Reading::Unread };
    if registry.set_binary(&key, &NAME, &id) { Reading::Read(id) } else { Reading::Unread }
}

/// 16 random bytes (RtlGenRandom).
fn random() -> Option<[u8; 16]> {
    let call = function(c"advapi32.dll", c"SystemFunction036")?;
    let mut bytes = [0u8; 16];
    // SAFETY: RtlGenRandom's own export (advapi32's SystemFunction036), our 16 bytes.
    (unsafe { raw::engine_rtl_gen_random(call, bytes.as_mut_ptr().cast(), 16) } != 0).then_some(bytes)
}

/// The game install's own id: 16 random bytes in `skhid.id` beside the exe
/// (the working folder), written the first time the game runs there. The
/// id is what the file holds after the write: two games started at once
/// tell the same one.
pub(crate) fn game_install() -> Reading<[u8; 16]> {
    let Some(file) = Path::new(b"skhid.id\0") else { return Reading::Unread };
    let stored = || {
        // A byte of room past the id: a longer file is not one.
        let mut bytes = [0u8; 17];
        let read = File::open(file)?.read(&mut bytes)?;
        <[u8; 16]>::try_from(bytes.get(..read as usize)?).ok()
    };
    if let Some(id) = stored() {
        return Reading::Read(id);
    }
    let Some(id) = random() else { return Reading::Unread };
    let Some(mut made) = File::create_always(file) else { return Reading::Unread };
    made.write(&id);
    drop(made);
    stored().map_or(Reading::Unread, Reading::Read)
}

/// SMBIOS ('RSMB' of GetSystemFirmwareTable) as `parse` reads its bytes;
/// `None`: the call failed.
pub(crate) fn firmware<R>(parse: impl FnOnce(&[u8]) -> R) -> Option<R> {
    const RSMB: u32 = u32::from_be_bytes(*b"RSMB");
    let call = function(c"kernel32.dll", c"GetSystemFirmwareTable")?;
    // SAFETY: GetSystemFirmwareTable's own export, asked only its size (no buffer).
    let size = unsafe { raw::engine_get_system_firmware_table(call, RSMB, 0, null_mut(), 0) };
    if size == 0 || size > 1 << 20 {
        return None;
    }
    let mut pages = Pages::new(size as usize)?;
    let table = pages.bytes();
    // SAFETY: as above, into our `size` bytes.
    let written = unsafe { raw::engine_get_system_firmware_table(call, RSMB, 0, table.as_mut_ptr().cast(), size) };
    (written > 0 && written <= size).then(|| parse(table.get(..written as usize).unwrap_or_default()))
}

/// The system drive's volume serial (that of the Windows folder's root).
pub(crate) fn volume() -> Reading<u32> {
    const PATH: usize = 260;
    let (Some(folder), Some(information)) =
        (function(c"kernel32.dll", c"GetWindowsDirectoryW"), function(c"kernel32.dll", c"GetVolumeInformationW"))
    else {
        return Reading::Unread;
    };
    let mut path = [0u16; PATH];
    // SAFETY: GetWindowsDirectoryW's own export, given its buffer's room.
    let written = unsafe { raw::engine_get_windows_directory_w(folder, path.as_mut_ptr(), PATH as u32) } as usize;
    // Its root: through the first backslash (`C:\`).
    let Some(end) = path.get(..written.min(PATH)).and_then(|path| path.iter().position(|&unit| unit == u16::from(b'\\'))) else {
        return Reading::Unread;
    };
    // Room for the root and its NUL after it.
    let mut root = [0u16; 8];
    let Some(prefix) = root.get_mut(..=end).filter(|prefix| prefix.len() < 8) else { return Reading::Unread };
    prefix.copy_from_slice(&path[..=end]);
    let mut serial = 0;
    // SAFETY: GetVolumeInformationW's own export: a NUL-terminated root,
    // the serial's place, every other out null with no room.
    let read = unsafe {
        raw::engine_get_volume_information_w(information, root.as_ptr(), null_mut(), 0, &mut serial, null_mut(), null_mut(), null_mut(), 0)
    };
    match (read, serial) {
        (0, _) => Reading::Unread,
        (_, 0) => Reading::Absent,
        (_, serial) => Reading::Read(serial),
    }
}

/// A network adapter as GetAdaptersAddresses lists it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Link {
    /// `IfType` (6 Ethernet, 71 Wi-Fi).
    pub kind: u32,
    /// `PhysicalAddress`, its first `PhysicalAddressLength` bytes.
    pub address: [u8; 8],
    pub len: u8,
}

/// Adapters listed at most.
pub(crate) const LINKS: usize = 32;

/// The adapters, at most [`LINKS`], in the list's order; `None`: the call failed.
pub(crate) fn adapters() -> Option<([Link; LINKS], usize)> {
    // No unicast, anycast, multicast or DNS server addresses: the adapters alone.
    const FLAGS: u32 = 0x0F;
    const ERROR_NO_DATA: u32 = 232;
    const ERROR_BUFFER_OVERFLOW: u32 = 111;
    // SAFETY: LoadLibraryExW (kernel32's export) of a NUL-terminated name, from System32 only
    // (LOAD_LIBRARY_SEARCH_SYSTEM32), never the game's folder; kept loaded.
    let iphlpapi = NonNull::new(unsafe {
        raw::engine_load_library_ex_w(function(c"kernel32.dll", c"LoadLibraryExW")?, wide::<13>("iphlpapi.dll").as_ptr(), null_mut(), 0x800)
    })?;
    let call = export(iphlpapi, c"GetAdaptersAddresses")?;
    let mut size: u32 = 16 << 10;
    for _ in 0..2 {
        let mut pages = Pages::new(size as usize)?;
        let base = pages.address();
        let list = pages.bytes();
        // SAFETY: GetAdaptersAddresses' own export: any family, our `size`
        // bytes (VirtualAlloc's, 64 KiB aligned) and their size.
        let status = unsafe { raw::engine_get_adapters_addresses(call, 0, FLAGS, null_mut(), list.as_mut_ptr().cast(), &mut size) };
        match status {
            0 => return Some(links(list, base)),
            ERROR_NO_DATA => return Some(([Link::default(); LINKS], 0)),
            ERROR_BUFFER_OVERFLOW if size <= 1 << 20 => continue,
            _ => return None,
        }
    }
    None
}

/// The `IP_ADAPTER_ADDRESSES` list in `list` (its first at the start,
/// `base` its address): each one's `Next` must be inside it, after the one
/// before. Fields read (x86, the XP part of the struct): `Next` +8,
/// `PhysicalAddress` +44 (8 bytes), `PhysicalAddressLength` +52, `IfType` +64.
fn links(list: &[u8], base: u32) -> ([Link; LINKS], usize) {
    const HEAD: usize = 68;
    let word = |at: usize| list.get(at..at.checked_add(4)?).map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]));
    let mut out = [Link::default(); LINKS];
    let mut count = 0;
    let mut at = Some(0usize);
    while let Some(here) = at
        && count < LINKS
        && here.checked_add(HEAD).is_some_and(|end| end <= list.len())
    {
        let (Some(next), Some(len), Some(kind)) = (word(here + 8), word(here + 52), word(here + 64)) else { break };
        let mut address = [0; 8];
        address.copy_from_slice(&list[here + 44..here + 52]);
        out[count] = Link { kind, address, len: len.min(8) as u8 };
        count += 1;
        at = next.checked_sub(base).map(|offset| offset as usize).filter(|&offset| offset > here);
    }
    (out, count)
}

/// cpuid's brand string (leaves 8000_0002h to 8000_0004h); `None`: the CPU has none.
pub(crate) fn cpu_brand() -> Option<[u8; 48]> {
    use core::arch::x86::__cpuid;
    // The extended leaves (8000_0000h on): a leaf number, no address.
    const EXTENDED: u32 = 1 << 31;
    if __cpuid(EXTENDED).eax < EXTENDED | 4 {
        return None;
    }
    let mut brand = [0u8; 48];
    for (leaf, out) in (EXTENDED | 2..).zip(brand.chunks_exact_mut(16)) {
        let words = __cpuid(leaf);
        for (word, bytes) in [words.eax, words.ebx, words.ecx, words.edx].into_iter().zip(out.chunks_exact_mut(4)) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }
    }
    Some(brand)
}

/// Logical processors, every group's.
pub(crate) fn cpus() -> Reading<u16> {
    const ALL_PROCESSOR_GROUPS: u32 = 0xFFFF;
    let Some(call) = function(c"kernel32.dll", c"GetActiveProcessorCount") else { return Reading::Unread };
    // SAFETY: GetActiveProcessorCount's own export, a group number.
    match unsafe { raw::engine_get_active_processor_count(call, ALL_PROCESSOR_GROUPS) } {
        0 => Reading::Unread,
        n => Reading::Read(u16::try_from(n).unwrap_or(u16::MAX)),
    }
}

/// Physical memory, MiB.
pub(crate) fn ram_mib() -> Reading<u32> {
    // MEMORYSTATUSEX: dwLength, dwMemoryLoad, then ullTotalPhys and six more u64 (64 bytes).
    let mut status = [0u32; 16];
    status[0] = 64;
    // SAFETY: kernel32's import; it fills the 64 bytes it is given.
    if unsafe { (raw::engine_global_memory_status_ex)(status.as_mut_ptr().cast()) } == 0 {
        return Reading::Unread;
    }
    let total = u64::from(status[2]) | u64::from(status[3]) << 32;
    Reading::Read(u32::try_from(total >> 20).unwrap_or(u32::MAX))
}

/// DISPLAY_DEVICEW.
#[repr(C)]
struct DisplayDevice {
    size: u32,
    name: [u16; 32],
    string: [u16; 128],
    flags: u32,
    id: [u16; 128],
    key: [u16; 128],
}

/// The primary display adapter's name, and the monitors of the desktop
/// (each display output attached to it, not a mirroring driver's) whose
/// current mode reads, with its size.
pub(crate) fn displays() -> (Reading<Text<DISPLAY>>, Reading<Monitors>) {
    const ATTACHED_TO_DESKTOP: u32 = 0x1;
    const PRIMARY_DEVICE: u32 = 0x4;
    const MIRRORING_DRIVER: u32 = 0x8;
    const ENUM_CURRENT_SETTINGS: u32 = u32::MAX;
    let (Some(devices), Some(settings)) =
        (function(c"user32.dll", c"EnumDisplayDevicesW"), function(c"user32.dll", c"EnumDisplaySettingsW"))
    else {
        return (Reading::Unread, Reading::Unread);
    };
    let mut primary = None;
    let mut count = 0u8;
    let mut sizes = [Size::default(); MONITORS];
    let mut listed = 0;
    for index in 0..16 {
        let mut device = DisplayDevice { size: 840, name: [0; 32], string: [0; 128], flags: 0, id: [0; 128], key: [0; 128] };
        // SAFETY: EnumDisplayDevicesW's own export: the adapters (no
        // device name), `index`, our DISPLAY_DEVICEW with its size set.
        if unsafe { raw::engine_enum_display_devices_w(devices, null(), index, (&raw mut device).cast(), 0) } == 0 {
            if index == 0 {
                return (Reading::Unread, Reading::Unread);
            }
            break;
        }
        if device.flags & PRIMARY_DEVICE != 0 && primary.is_none() {
            primary = Text::of_utf16(&device.string);
        }
        if device.flags & ATTACHED_TO_DESKTOP == 0 || device.flags & MIRRORING_DRIVER != 0 {
            continue;
        }
        // DEVMODEW (220 bytes): dmSize (u16) +68, dmPelsWidth +172, dmPelsHeight +176.
        let mut mode = [0u32; 55];
        mode[17] = 220;
        // SAFETY: EnumDisplaySettingsW's own export: the device's
        // NUL-terminated name, our DEVMODEW with its size set.
        let read = unsafe { raw::engine_enum_display_settings_w(settings, device.name.as_ptr(), ENUM_CURRENT_SETTINGS, mode.as_mut_ptr().cast()) };
        // A monitor whose mode is not read is left out (its count too).
        let dimension = |value: u32| u16::try_from(value).ok().filter(|&value| value > 0);
        let (Some(width), Some(height)) = (dimension(mode[43]), dimension(mode[44])) else { continue };
        if read == 0 {
            continue;
        }
        let size = Size { width, height };
        count = count.saturating_add(1);
        if let Some(slot) = sizes.get_mut(listed) {
            *slot = size;
            listed += 1;
        }
    }
    (Reading::of(primary), Reading::of(Monitors::new(count, &sizes[..listed])))
}

/// The user's UI language (a LANGID).
pub(crate) fn ui_language() -> Reading<u16> {
    let Some(call) = function(c"kernel32.dll", c"GetUserDefaultUILanguage") else { return Reading::Unread };
    // SAFETY: GetUserDefaultUILanguage's own export, no arguments.
    Reading::Read(unsafe { raw::engine_get_user_default_ui_language(call) })
}

/// The user's locale name.
pub(crate) fn locale() -> Reading<Text<LOCALE>> {
    const LOCALE_NAME_MAX_LENGTH: usize = 85;
    let Some(call) = function(c"kernel32.dll", c"GetUserDefaultLocaleName") else { return Reading::Unread };
    let mut name = [0u16; LOCALE_NAME_MAX_LENGTH];
    // SAFETY: GetUserDefaultLocaleName's own export, our buffer and its room.
    match unsafe { raw::engine_get_user_default_locale_name(call, name.as_mut_ptr(), LOCALE_NAME_MAX_LENGTH as u32) } {
        0 => Reading::Unread,
        _ => Reading::of(Text::of_utf16(&name)),
    }
}

/// The keyboard layouts installed for the user (HKLs), sorted.
pub(crate) fn layouts() -> Reading<List<u32, LAYOUTS>> {
    const ROOM: usize = 32;
    let Some(call) = function(c"user32.dll", c"GetKeyboardLayoutList") else { return Reading::Unread };
    let mut handles = [null_mut::<c_void>(); ROOM];
    // SAFETY: GetKeyboardLayoutList's own export, our room for ROOM handles.
    let count = unsafe { raw::engine_get_keyboard_layout_list(call, ROOM as u32, handles.as_mut_ptr()) } as usize;
    if count == 0 {
        return Reading::Unread;
    }
    let mut layouts = [0u32; ROOM];
    for (layout, handle) in layouts.iter_mut().zip(&handles[..count.min(ROOM)]) {
        *layout = *handle as usize as u32;
    }
    let layouts = &mut layouts[..count.min(ROOM)];
    layouts.sort_unstable();
    let mut unique = [0u32; ROOM];
    let mut kept = 0;
    for &layout in layouts.iter() {
        if kept == 0 || unique[kept - 1] != layout {
            unique[kept] = layout;
            kept += 1;
        }
    }
    Reading::of(List::of(&unique[..kept]))
}

/// DYNAMIC_TIME_ZONE_INFORMATION.
#[repr(C)]
struct TimeZone {
    bias: i32,
    standard_name: [u16; 32],
    standard_date: [u16; 8],
    standard_bias: i32,
    daylight_name: [u16; 32],
    daylight_date: [u16; 8],
    daylight_bias: i32,
    key: [u16; 128],
    disabled: u8,
}

/// The time zone's key name and its bias, minutes.
pub(crate) fn time_zone() -> (Reading<Text<ZONE>>, Reading<i32>) {
    const TIME_ZONE_ID_INVALID: u32 = u32::MAX;
    let Some(call) = function(c"kernel32.dll", c"GetDynamicTimeZoneInformation") else {
        return (Reading::Unread, Reading::Unread);
    };
    let mut zone = TimeZone {
        bias: 0,
        standard_name: [0; 32],
        standard_date: [0; 8],
        standard_bias: 0,
        daylight_name: [0; 32],
        daylight_date: [0; 8],
        daylight_bias: 0,
        key: [0; 128],
        disabled: 0,
    };
    // SAFETY: GetDynamicTimeZoneInformation's own export, our structure (432 bytes).
    if unsafe { raw::engine_get_dynamic_time_zone_information(call, (&raw mut zone).cast()) } == TIME_ZONE_ID_INVALID {
        return (Reading::Unread, Reading::Unread);
    }
    (Reading::of(Text::of_utf16(&zone.key)), Reading::Read(zone.bias))
}

/// Windows' version (ntdll's RtlGetVersion: not the compatibility mode's),
/// and whether ntdll is Wine's.
pub(crate) fn version() -> (Reading<Version>, Reading<bool>) {
    let Some(ntdll) = module(c"ntdll.dll") else { return (Reading::Unread, Reading::Unread) };
    let wine = Reading::Read(export(ntdll, c"wine_get_version").is_some());
    let Some(call) = export(ntdll, c"RtlGetVersion") else { return (Reading::Unread, wine) };
    // RTL_OSVERSIONINFOW (276 bytes): its size, major, minor, build, platform, CSD text.
    let mut information = [0u32; 69];
    information[0] = 276;
    // SAFETY: RtlGetVersion's own export, our structure with its size set.
    if unsafe { raw::engine_rtl_get_version(call, information.as_mut_ptr().cast()) } != 0 {
        return (Reading::Unread, wine);
    }
    (Reading::Read(Version { major: information[1], minor: information[2], build: information[3] }), wine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_adapter_list_is_walked_inside_its_buffer() {
        let base = 0x0100_0000u32;
        let mut list = std::vec![0u8; 400];
        let mut put = |at: usize, next: u32, kind: u32, address: &[u8]| {
            list[at + 8..at + 12].copy_from_slice(&next.to_le_bytes());
            list[at + 44..at + 44 + address.len()].copy_from_slice(address);
            list[at + 52..at + 56].copy_from_slice(&(address.len() as u32).to_le_bytes());
            list[at + 64..at + 68].copy_from_slice(&kind.to_le_bytes());
        };
        put(0, base + 200, 6, &[1, 2, 3, 4, 5, 6]);
        put(200, base + 100, 71, &[7, 8, 9, 10, 11, 12]); // backwards: the walk ends
        let (links, count) = links(&list, base);
        assert_eq!(count, 2);
        assert_eq!(links[0], Link { kind: 6, address: [1, 2, 3, 4, 5, 6, 0, 0], len: 6 });
        assert_eq!(links[1].kind, 71);
        // a Next past the buffer's end, and an empty list
        let mut list = std::vec![0u8; 100];
        list[8..12].copy_from_slice(&(base + 90).to_le_bytes());
        assert_eq!(super::links(&list, base).1, 1);
        assert_eq!(super::links(&[0; 10], base).1, 0);
    }
}
