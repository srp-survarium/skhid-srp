#!/usr/bin/env python3
"""Run patch 147 (rust/patches/src/run_logs.rs, vostok/run_log.rs and the
patches' log, vostok/log.rs: every run's logs in files of their own,
docs/notes/run-logs.md) in the default build, on a made-up folder of files.

    python check_run_logs_026g.py <original survarium.exe>

Requires Python `unicorn`. Run as the game: logging_initialize (0xE30E0,
patch 600's), whole, what it asks the game for answered here: the log's name
(generate_log_file_name 0xE29C0), the first rules and their command.
kernel32 is a made-up disk:
FindFirstFileA/FindNextFileA/FindClose list it (a pattern's `*` any run of
characters, as Windows matches a long name), DeleteFileA deletes, CreateFileA
makes (CREATE_NEW refused on a name there, OPEN_ALWAYS appends), WriteFile
appends; the local time is 2026-11-15 14:03:07. Checked:

- the hook in place (`jmp` to its entry); allocate_arenas' chain this
  patch's first, patch 83's after it;
- a first run: the engine's log opened is `..\\..\\logs\\Survarium_tester.2026-11-15_14-03-07.log`
  (game\\logs); nothing deleted;
- the user's run logs and old unstamped log an earlier exe left in
  Documents\\Survarium deleted, but one Windows does not delete;
  another user's runs, user.cfg and the launcher's log untouched; the patches' log a new file made with
  CREATE_NEW, `..\\..\\logs\\srp_patches.2026-11-15_14-03-07.log` (game\\logs, made
  first with CreateDirectoryA), holding the patch's line;
- a folder with 100 of the user's run logs,
  another user's run logs and other files: the oldest run log alone deleted
  (100 with the new one), nothing else touched;
- 600 MiB in three run logs: the oldest deleted (400 MiB left, under 500);
- a name taken (another game started in the same second): `_2`, and the
  patches' log's `_2` likewise, the files there kept as they were;
- the engine's file made (CREATE_NEW, empty) when it is named, so that a game
  started in the same second takes the next; a name another game made after
  the walk (CREATE_NEW refused): the next, `_2`;
- 120 old patches' logs, and beside the exe the old srp_patches.log /
  srp_patches.old.log and a run log: the 21 oldest run logs deleted, the
  ones beside the exe kept;
- a folder whose path leaves no room for the stamp: the engine's name kept,
  the line says so;
- the clock set back (the earliest stamp written last): the least recently
  written goes, not the earliest stamp;
- a read-only oldest (DeleteFileA refuses it): passed over, the next ones go;
- this second's files (the run's own parts, 600 MiB): kept, an older run
  deleted, the next name past the highest of the second (`_4` after `_3`);
- a Shift-JIS user name whose trail byte is 5Ch, in a folder with one
  (IsDBCSLeadByte by GetProcAddress): the run's name in the same folder, the
  kind's oldest deleted;
- patch 100's ad_log (C) called as the game does: its line in the run's file
  through the entry log.c_line, no srp_patches.log made.
"""
import fnmatch
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDI, UC_X86_REG_ESP, UC_X86_REG_EIP

import patch_026g as base

START, USAGE = 0xE30E0, 0x1B3A1B8
GAMES_OWN = {0xE29C0: "name", 0xE2F40: "rules", 0xFDDC0: "command"}      # what logging_initialize asks the game for
KERNEL32 = {   # IAT slot: (name, stdcall argument count)
    0x870244: ("GetSystemTimeAsFileTime", 1), 0x870230: ("FileTimeToLocalFileTime", 2),
    0x87022C: ("FileTimeToSystemTime", 2), 0x870238: ("FindFirstFileA", 2), 0x87023C: ("FindNextFileA", 2),
    0x870228: ("FindClose", 1), 0x87021C: ("DeleteFileA", 1), 0x870048: ("CreateFileA", 7),
    0x870108: ("WriteFile", 5), 0x870040: ("CloseHandle", 1), 0x870118: ("GetCurrentThreadId", 0),
    0x87003C: ("GetModuleHandleA", 1), 0x870084: ("GetProcAddress", 2), 0x870220: ("CreateDirectoryA", 2),
    0x870050: ("GetProcessHeap", 0), 0x87004C: ("HeapAlloc", 3), 0x870054: ("HeapFree", 3), 0x87005C: ("GetLastError", 0),
    0x8700F4: ("InitializeCriticalSectionAndSpinCount", 2),
}
DYNAMIC = {"IsDBCSLeadByte": 1}           # kernel32's, by GetProcAddress (vostok::run_log::lead_byte)
KERNEL32_MODULE = 0x7C800000
RETURN = 0x30000F00                       # where a made-up call of ours returns
STUBS, STACK, HEAP = 0x30000000, 0x31000000, 0x32000000
INVALID = 0xFFFFFFFF
DOCS = "c:\\users\\tester\\documents\\survarium\\"
LOGS = "..\\..\\logs\\"                    # game\logs from the exe's folder, the working folder
STAMP = "2026-11-15_14-03-07"
MB = 1 << 20

failed = 0
DEBUG = False


def shift_jis(byte):
    """Code page 932's lead bytes."""
    return 0x81 <= byte <= 0x9F or 0xE0 <= byte <= 0xFC


def check(ok, what):
    global failed
    failed += not ok
    print(f"  {'ok' if ok else 'FAIL'}  {what}")


class Disk:
    """Files by full path (the exe's folder is ''): their sizes, last writes (by default in the
    order of their names), the ones DeleteFileA refuses (read-only) and the ones another game
    makes once a walk did not see them (CreateFileA's CREATE_NEW is the first to); made files'
    bytes and the folders CreateDirectoryA was asked for."""

    def __init__(self, files, written=None, stuck=(), racing=(), denied=()):
        self.sizes = dict(files)
        self.written = {path: n for n, path in enumerate(sorted(self.sizes))}
        self.written.update(written or {})
        self.stuck = set(stuck)
        self.racing = set(racing)       # made by another game between a walk and a create
        self.denied = set(denied)
        self.refused = []
        self.bytes = {}
        self.deleted, self.made, self.folders = [], [], []
        self.opened = None              # the engine's log, as it is opened to be written

    def folder(self, path):
        """Up to the last separator, as Windows reads a Shift-JIS path (a lead byte's trail
        byte is none); the made-up paths have no other bytes past 7Fh."""
        at, end = 0, 0
        while at < len(path):
            if path[at] == "\\":
                end = at + 1
            at += 2 if shift_jis(ord(path[at])) else 1
        return path[:end]

    def listing(self, pattern):
        folder = self.folder(pattern)
        mask = pattern[len(folder):].lower()
        return [p[len(folder):] for p in sorted(self.sizes)
                if self.folder(p) == folder and fnmatch.fnmatchcase(p[len(folder):].lower(), mask)]


class Game:
    def __init__(self, exe, disk):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(exe).sections(exe):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(exe[raw:raw + min(rsize, vsize or rsize)]))
        for at in (STUBS, STACK, HEAP):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        self.stubs = {}
        for n, (slot, (name, args)) in enumerate(KERNEL32.items()):
            stub = STUBS + 0x10 * n
            self.word(slot, stub)
            self.stubs[stub] = (name, args)
            emu.hook_add(UC_HOOK_CODE, self.kernel32, begin=stub, end=stub)
        for n, (name, args) in enumerate(DYNAMIC.items()):
            stub = STUBS + 0x800 + 0x10 * n
            self.stubs[stub] = (name, args)
            emu.hook_add(UC_HOOK_CODE, self.kernel32, begin=stub, end=stub)
        for at in GAMES_OWN:
            emu.hook_add(UC_HOOK_CODE, self.the_games, begin=at, end=at)
        emu.hook_add(UC_HOOK_CODE, self.stop, begin=RETURN, end=RETURN)
        self.disk, self.finds, self.handles = disk, {}, {}
        self.next_handle = 0x100
        self.heap = HEAP + 0x1000
        self.lead = lambda byte: False

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def text(self, at):
        out = bytearray()
        while (byte := self.emu.mem_read(at + len(out), 1)[0]) != 0:
            out.append(byte)
        return out.decode("latin-1")

    def find_data(self, at, name):
        """A WIN32_FIND_DATAA: attributes, last write (+14h), sizes (+1Ch high, +20h low),
        cFileName (+2Ch)."""
        path = self.disk.folder(self.find_pattern) + name
        size = self.disk.sizes[path]
        data = bytearray(320)
        struct.pack_into("<I", data, 0, 0x80)
        struct.pack_into("<Q", data, 20, self.disk.written.get(path, 1 << 40))
        struct.pack_into("<II", data, 28, size >> 32, size & 0xFFFFFFFF)
        data[44:44 + len(name)] = name.encode("latin-1")
        self.emu.mem_write(at, bytes(data))

    def kernel32(self, emu, address, size, _):
        name, count = self.stubs[address]
        sp = emu.reg_read(UC_X86_REG_ESP)
        a = [self.read(sp + 4 + 4 * i) for i in range(count)]
        result = 1
        if DEBUG: print("   ", name, [hex(x) for x in a], self.text(a[0]) if name in ("FindFirstFileA", "CreateFileA", "DeleteFileA") else "")
        if name == "GetSystemTimeAsFileTime":
            emu.mem_write(a[0], struct.pack("<Q", 0x1DC_0000_0000_0000))
        elif name == "FileTimeToLocalFileTime":
            emu.mem_write(a[1], bytes(emu.mem_read(a[0], 8)))
        elif name == "FileTimeToSystemTime":    # 2026-11-15 (a Sunday) 14:03:07.250
            emu.mem_write(a[1], struct.pack("<8H", 2026, 11, 0, 15, 14, 3, 7, 250))
        elif name == "FindFirstFileA":
            self.find_pattern = self.text(a[0])
            names = self.disk.listing(self.find_pattern)
            if not names:
                result = INVALID
            else:
                handle, self.next_handle = self.next_handle, self.next_handle + 4
                self.finds[handle] = (self.find_pattern, names[1:])
                self.find_data(a[1], names[0])
                result = handle
        elif name == "FindNextFileA":
            pattern, rest = self.finds[a[0]]
            if rest:
                self.find_pattern = pattern
                self.find_data(a[1], rest[0])
                self.finds[a[0]] = (pattern, rest[1:])
            else:
                result = 0
        elif name == "FindClose":
            self.finds.pop(a[0])  # only a successful FindFirstFileA owns a search handle
            result = 1
        elif name == "DeleteFileA":
            path = self.text(a[0])
            if path in self.disk.stuck or path not in self.disk.sizes:   # read-only, or no such file
                result = 0
            else:
                self.disk.deleted.append(path)
                del self.disk.sizes[path]
                result = 1
        elif name == "CreateFileA":
            path, disposition = self.text(a[0]), a[4]
            if disposition == 2:
                self.disk.opened, self.disk.sizes[path] = path, 0
                self.disk.bytes[path] = b""
                handle, self.next_handle = self.next_handle, self.next_handle + 4
                self.handles[handle] = path
                result = handle
            elif path in self.disk.denied:
                self.disk.refused.append(path)
                result = INVALID
            elif disposition == 1 and path in self.disk.racing:     # another game made it a moment ago
                self.disk.racing.discard(path)
                self.disk.sizes[path] = 0
                result = INVALID
            elif disposition == 1 and path in self.disk.sizes:    # CREATE_NEW on a name there
                result = INVALID
            else:
                self.disk.made.append((path, disposition, a[1], a[2]))
                self.disk.sizes.setdefault(path, 0)
                self.disk.bytes.setdefault(path, b"")
                handle, self.next_handle = self.next_handle, self.next_handle + 4
                self.handles[handle] = path
                result = handle
        elif name == "WriteFile":
            path = self.handles[a[0]]
            self.disk.bytes[path] += bytes(emu.mem_read(a[1], a[2]))
            self.disk.sizes[path] += a[2]
            self.word(a[3], a[2])
        elif name == "CloseHandle":
            self.handles.pop(a[0])
        elif name == "GetCurrentThreadId":
            result = 1
        elif name == "HeapAlloc":
            result, self.heap = self.heap, self.heap + (a[2] + 15 & ~15)
        elif name == "GetModuleHandleA":
            result = KERNEL32_MODULE if self.text(a[0]).lower() == "kernel32.dll" else 0
        elif name == "GetProcAddress":
            wanted = self.text(a[1])
            result = next((at for at, (n, _) in self.stubs.items() if n == wanted and n in DYNAMIC), 0) \
                if a[0] == KERNEL32_MODULE else 0
        elif name == "CreateDirectoryA":
            self.disk.folders.append(self.text(a[0]))
        elif name == "IsDBCSLeadByte":
            result = int(self.lead(a[0] & 0xFF))
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + 4 * count)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def stop(self, emu, *_):
        emu.emu_stop()

    def the_games(self, emu, at, *_):
        """What logging_initialize asks the game for: only the name matters here."""
        if GAMES_OWN[at] == "name":
            string = emu.reg_read(UC_X86_REG_EDI)
            begin = self.read(string)
            emu.mem_write(begin, self.path + b"\0")
            self.word(string + 4, begin + len(self.path))
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_ESP, sp + 4)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def name_log(self, path):
        """logging_initialize, the game's own name for its log `path`: the file it opens."""
        self.path = path.encode("latin-1")
        self.word(USAGE, 1)
        try:
            at, _ = self.call(START)
        except UcError as error:
            return None, f"fault at {self.emu.reg_read(UC_X86_REG_EIP):#x}: {error}"
        return self.disk.opened, None if at == RETURN else f"stopped at {at:#x}"

    def call(self, at, *arguments):
        """A cdecl call of ours (from C) to `at`, its arguments words; the registers it leaves."""
        sp = STACK + 0x4000
        for n, word in enumerate((RETURN,) + arguments):
            self.word(sp + 4 * n, word)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.emu.emu_start(at, 0, count=5_000_000)
        return self.emu.reg_read(UC_X86_REG_EIP), self.emu.reg_read(UC_X86_REG_ESP) - sp


def run(exe, files, path=DOCS + "Survarium_tester.log", written=None, stuck=(), lead=None, then=None, racing=(), denied=()):
    disk = Disk(files, written, stuck, racing, denied)
    game = Game(exe, disk)
    if lead:
        game.lead = lead
    named, fault = game.name_log(path)
    if then:
        then(game)
    return disk, named, fault


def patches_log(disk):
    made = [(path, disposition) for path, disposition, *_ in disk.made if "srp_patches." in path]
    return made, {path: disk.bytes[path] for path, _ in made}


def engine_files(disk):
    """The engine's run logs made: (path, disposition, access)."""
    return [(path, disposition, access) for path, disposition, access, _ in disk.made if "Survarium_" in path]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    built, _ = base.build(original, "section", open(base.default_bin("section"), "rb").read(), None,
                          open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    linked = base.arena()
    reader = base.hooks_026g.original_reader(original)
    ours = [h for h in base.hooks_026g.hooks(exe=reader)
            if any(m["patch"] == "run_logs" for m in h.get("chain", [h])) and h["site"] is not None]   # log.c_line: an entry, no site
    installs = {h[0]: h for h in base.rust_hooks(original)}
    for h in ours:
        va, old, symbol, opcode = installs[h["site"]]
        at = base.file_offset(va)
        new = base.hook_bytes(linked.symbols[symbol], va, old, 0, opcode)
        check(opcode == 0xE9 and original[at:at + len(old)] == old and built[at:at + len(new)] == new,
              f"{va:#x}: {old.hex()} in the original, `jmp {symbol}` here")
    chain = next((h.get("chain") for h in ours if installs[h["site"]][0] == 0xE9580), None)
    check(chain is not None and [m["patch"] for m in chain] == ["run_logs", "user_folder", "hud_options"],
          f"allocate_arenas: run_logs first, then user_folder and hud_options ({chain and [m['patch'] for m in chain]})")
    at = base.file_offset(START)
    check(len(ours) == 1 and built[at] == 0xE9, "logging_initialize is patch 600's, which names the log so")

    new_engine = LOGS + f"Survarium_tester.{STAMP}.log"
    new_patches = LOGS + f"srp_patches.{STAMP}.log"

    print("a first run")
    disk, named, fault = run(built, {})
    check(fault is None and named == new_engine,
          f"the engine's log opened is {new_engine} ({fault or named})")
    made, logs = patches_log(disk)
    check(made == [(new_patches, 1)] and not disk.deleted,
          f"the patches' log: {new_patches} made with CREATE_NEW, nothing deleted ({made}, {disk.deleted})")
    made = engine_files(disk)
    check(made == [(new_engine, 1, 0x40000000)] and disk.sizes.get(new_engine) == 0,
          f"the engine's file made empty when it is named, CREATE_NEW ({made})")
    check(disk.folders and disk.folders[0] == LOGS[:-1], f"game\\logs made first ({disk.folders})")
    check(logs.get(new_patches) == b"srp: run_logs: the game's log is the run's, 0 in its old folder and "
                                   b"0 old ones deleted\r\n", f"its line ({logs.get(new_patches)!r})")

    print("the logs an earlier exe left in Documents\\Survarium")
    left = {DOCS + f"Survarium_tester.2026-10-0{day}_00-00-00.log": day for day in (1, 2, 3)}
    left[DOCS + "Survarium_tester.log"] = 50     # of before the runs were named
    held = DOCS + "Survarium_tester.2026-10-04_00-00-00.log"
    stay = {held: 4, DOCS + "Survarium_other.2026-10-01_00-00-00.log": 60,
            DOCS + "user.cfg": 70, DOCS + "survarium_launcher_tester.log": 80}
    disk, named, fault = run(built, {**left, **stay}, stuck=[held])
    _, logs = patches_log(disk)
    check(fault is None and named == new_engine and sorted(disk.deleted) == sorted(left)
          and all(disk.sizes.get(p) == n for p, n in stay.items()),
          f"the kind's runs and its old unstamped log deleted; a held one, another user's, user.cfg and the "
          f"launcher's log stay ({disk.deleted})")
    check(logs.get(new_patches, b"").endswith(b", 4 in its old folder and 0 old ones deleted\r\n"),
          f"the line counts them ({logs})")
    access = [(a, s) for p, _, a, s in disk.made if "srp_patches." in p]
    check(access == [(4, 7)], f"appends only, every sharing ({access})")

    print("100 run logs of the user's, and others")
    old = {LOGS + f"Survarium_tester.2026-10-{day:02}_{hour:02}-00-00.log": 1000
           for day in range(1, 26) for hour in (1, 2, 3, 4)}
    others = {DOCS + f"Survarium_other.2026-09-01_00-00-00.log": 10,
              DOCS + "user.cfg": 10, DOCS + "Survarium_tester.2026-09-01_00-00-00.txt": 10}
    disk, named, fault = run(built, {**old, **others})
    oldest = LOGS + "Survarium_tester.2026-10-01_01-00-00.log"
    check(fault is None and named == new_engine, f"the run's name ({fault or named})")
    check(disk.deleted == [oldest], f"the oldest alone deleted ({disk.deleted})")
    kept = [p for p in disk.sizes if p.startswith(LOGS + "Survarium_tester.2026") and p.endswith(".log")]
    check(len(kept) == 100 and new_engine in kept and all(p in disk.sizes for p in others),
          f"99 kept and the new one, the others untouched ({len(kept)})")
    _, logs = patches_log(disk)
    check(logs.get(new_patches, b"").endswith(b", 0 in its old folder and 1 old ones deleted\r\n"), f"the line counts it ({logs})")

    print("600 MiB in three")
    big = {LOGS + f"Survarium_tester.2026-10-0{day}_00-00-00.log": 200 * MB for day in (1, 2, 3)}
    disk, named, fault = run(built, big)
    check(disk.deleted == [LOGS + "Survarium_tester.2026-10-01_00-00-00.log"] and named == new_engine,
          f"the oldest deleted, 400 MiB left ({disk.deleted})")

    print("a name taken")
    taken = {new_engine: 7, new_patches: 9}
    disk, named, fault = run(built, taken)
    second = LOGS + f"Survarium_tester.{STAMP}_2.log"
    made, logs = patches_log(disk)
    check(named == second, f"the engine's {second} ({named})")
    check(made == [(LOGS + f"srp_patches.{STAMP}_2.log", 1)] and disk.sizes[new_engine] == 7
          and disk.sizes[new_patches] == 9 and not disk.deleted,
          f"the patches' `_2`, the files there as they were ({made})")

    print("another game started in the same second, its files made after the walk")
    disk, named, fault = run(built, {}, racing=[new_engine])
    check(named == second and engine_files(disk) == [(second, 1, 0x40000000)],
          f"the engine's CREATE_NEW refused on the name, the next made: {second} ({named}, {engine_files(disk)})")

    print("the engine's file cannot be created")
    disk, named, fault = run(built, {}, denied=[new_engine])
    check(fault is None and named == DOCS + "Survarium_tester.log"
          and disk.refused == [new_engine] and not engine_files(disk),
          f"the original name kept after one refusal ({fault or named}, {len(disk.refused)} attempts)")

    print("120 old patches' logs")
    srp = {LOGS + f"srp_patches.2026-10-{day:02}_{hour:02}-00-00.log": 100
           for day in range(1, 31) for hour in (1, 2, 3, 4)}
    # beside the exe: the old names, and run logs the updater did not move
    legacy = {"srp_patches.log": 50, "srp_patches.old.log": 60, "srp_patches.2026-09-01_00-00-00.log": 70}
    disk, named, fault = run(built, {**srp, **legacy})
    gone = sorted(srp)[:21]
    check(disk.deleted == gone, f"the 21 oldest deleted ({len(disk.deleted)}: {disk.deleted[:2]}...)")
    check(all(p in disk.sizes for p in legacy) and sum(p in disk.sizes for p in srp) == 99,
          "the files beside the exe kept, 99 run logs and the new one")

    print("no room for the stamp")
    deep = "c:\\s\\Survarium_" + "u" * 240 + ".log"     # a user name near MAX_PATH
    assert len(deep) < 0x104 and len(LOGS) + len(deep) - len("c:\\s\\") + len(STAMP) + 1 > 259
    disk, named, fault = run(built, {}, deep)
    _, logs = patches_log(disk)
    check(fault is None and named == deep, f"the engine's name kept ({fault or named})")
    check(logs.get(new_patches, b"").startswith(b"srp: run_logs: the game's log keeps its name"),
          f"the line says so ({logs})")

    print("the clock set back")
    hundred = {LOGS + f"Survarium_tester.2026-10-{day:02}_{hour:02}-00-00.log": 1 for day in range(1, 26)
               for hour in (1, 2, 3, 4)}
    first = LOGS + "Survarium_tester.2026-10-01_01-00-00.log"     # the earliest stamp, written last
    disk, named, fault = run(built, hundred, written={first: 1 << 30})
    check(disk.deleted == [LOGS + "Survarium_tester.2026-10-01_02-00-00.log"] and first in disk.sizes,
          f"the least recently written deleted, not the earliest stamp ({disk.deleted})")

    print("a read-only oldest")
    disk, named, fault = run(built, {**hundred, LOGS + "Survarium_tester.2026-09-30_00-00-00.log": 1},
                             stuck=[LOGS + "Survarium_tester.2026-09-30_00-00-00.log"])
    check(disk.deleted == [first, LOGS + "Survarium_tester.2026-10-01_02-00-00.log"]
          and named == new_engine,
          f"passed over, the next two deleted: 99 left ({disk.deleted})")

    print("this second's files")
    mine = {LOGS + f"srp_patches.{STAMP}.log": 300 * MB, LOGS + f"srp_patches.{STAMP}_3.log": 300 * MB,
            LOGS + "srp_patches.2026-10-01_00-00-00.log": 1}
    disk, named, fault = run(built, mine)
    made, _ = patches_log(disk)
    check(disk.deleted == [LOGS + "srp_patches.2026-10-01_00-00-00.log"]
          and made == [(LOGS + f"srp_patches.{STAMP}_4.log", 1)],
          f"600 MiB of this second's kept, the older run deleted, the next name past the highest ({disk.deleted}, {made})")

    print("a Japanese user name (Shift-JIS, a trail byte 5Ch)")
    user = "Survarium_\x83\x5c\x83\x6a\x81\x5b"
    folder = "c:\\users\\\x95\x5c\\documents\\survarium\\"
    old_run = folder + user + ".2026-10-01_00-00-00.log"
    full = {folder + user + f".2026-10-{day:02}_{hour:02}-00-00.log": 1 for day in range(1, 26) for hour in (1, 2, 3, 4)}
    disk, named, fault = run(built, full, folder + user + ".log", lead=shift_jis)
    check(fault is None and named == LOGS + user + f".{STAMP}.log",
          f"the run's name in game\\logs ({fault or named!a})")
    check(sorted(disk.deleted) == sorted(full) and old_run not in disk.deleted,
          f"its kind's 100 in its old folder deleted ({len(disk.deleted)})")

    print("patch 100's C log line")
    ad_log = linked.symbols.get("ad_log")
    outcome = {}

    def c_line(game):
        text = HEAP + 0x100
        game.emu.mem_write(text, b"a send to a voice not made again, left out\0")
        outcome["stop"] = game.call(ad_log, text, 0x1234)

    disk, named, fault = run(built, {}, then=c_line)
    _, logs = patches_log(disk)
    check(ad_log is not None and outcome.get("stop", (0,))[0] == RETURN
          and logs.get(new_patches, b"").endswith(
              b"\r\nsrp: audio_device: a send to a voice not made again, left out 0x00001234\r\n")
          and "srp_patches.log" not in disk.sizes,
          f"ad_log's line in the run's file, nothing in srp_patches.log ({outcome}, {logs})")

    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all checks passed")


if __name__ == "__main__":
    main()
