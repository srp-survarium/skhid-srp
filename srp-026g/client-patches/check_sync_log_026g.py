#!/usr/bin/env python3
"""Run patch 210, the sync log (rust/patches/src/sync_log.rs, vostok/desync.rs;
../docs/notes/sync-log.md), in the default build beside the original exe.

    python check_sync_log_026g.py <original survarium.exe> [--patched <built exe of this tree>]

Requires Python `unicorn`. Its three sites run from their entry to the end of
their span (the hook, then the game's own displaced instructions); a world's
load (game_world_core::deserialize 0x2D2770, Rust in the build: patch 523,
which tells the log of each load before all else) runs from its start as far
as it says that the world is being loaded (core +18FE0h), its first act in
both exes; and a player's input and tick, which are Rust, run whole
(quiet_player_026g.py): on a
made-up player (place 2), world core and history item, with kernel32's
GetEnvironmentVariableA, CreateFileA, WriteFile and CloseHandle stubs that
record the switch's reads and the lines, plus a fixed clock for the frame
and a fixed thread id. Every other import is a failure.

- the minimap's sites and the frame's: after each, the registers and every byte
  of the made-up memory are the original's, the log on or off (it only
  reads); after a load as far as it goes here, and after an input that asks
  for nothing (0x2D86E0, called by player::set_input), the memory is;
- SKHID_SYNC_LOG unset: the switch is read once, and nothing is written;
- SKHID_SYNC_LOG=on: an input applied at 334697 ms is a line (its place, time,
  the player's last tick, set_input's caller, live or replay); one at 334700
  is not; the clips that go on with an input that asks for something at 334698
  are a line, at 334700 not; with a tick (0x2DAA60) to 334697 (a frame's part) not, from 334697 to
  334700 (a step that went on from a part) a line, naming the rollback load
  of 334600 before it; the server's world (0x2D0FB9's call) is a line with
  its time; the minimap's test of an enemy (0x239505) and its listing (0x23951B)
  write nothing at once (the map line is a second's, at the frame); a second of game time writes 20 lines at most, and says how
  many it held back.
"""
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_HOOK_MEM_WRITE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import hooks_026g
import patch_026g as base
import quiet_player_026g as quiet_player

ENVIRONMENT, CREATE_FILE, WRITE_FILE, CLOSE_HANDLE, THREAD_SLOT = 0x8701B4, 0x870048, 0x870108, 0x870040, 0x870118
ENGINE_TSV = "engine_026g.tsv"
LOAD = (0x2D2770, 8)
IS_LOADING = 0x18FE0          # the core's: a world is being loaded
FRAME = (0x1F7C3C, 5)
MINIMAP_TEST, MINIMAP_LISTED = (0x239505, 6), (0x23951B, 6)
SET_INPUT_CALLED, SET_INPUT_CALLER = 0x1F3731, 0x2D1F2A
ROLLBACK, SERVER = 0x2D2FF5, 0x2D0FBE
DATA, CORE, ITEM, STACK, STUBS = 0x30000000, 0x32000000, 0x34000000, 0x21000000, 0x31000000
PLAYER, PACKET = DATA, DATA + 0x8000
QUIET = CORE + 0x1A000        # what goes on with every player
RETURNED = STUBS + 0x60
IMPORT, FORBIDDEN, THREAD = STUBS, STUBS + 0x40, STUBS + 0x50
KEY = 1                       # a key held: they walk
WHOLE = {3, 4, 5, 6}          # the calls below that have a player's clips go on
SP = STACK + 0xF0000  # space for the ragdoll handler sharing game_world.after_move
REGS = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP, UC_X86_REG_ESP)
MAPPED = ((DATA, 0x10000), (CORE, 0x20000), (ITEM, 0xC1000), (STACK, 0x100000))
# compared after a site: the made-up objects and the stack from the entry's ESP up (below it the
# hook's own frame)
MEMORY = ((DATA, 0x10000), (CORE, 0x20000), (ITEM, 0xC1000), (SP, 0x8000))


class Run:
    def __init__(self, data, switch=None):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in MAPPED + ((STUBS, 0x1000),):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.switch, self.environment, self.lines, self.forbidden = switch, 0, [], []
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        for slot, stub in ((ENVIRONMENT, IMPORT), (CREATE_FILE, IMPORT + 4), (WRITE_FILE, IMPORT + 8),
                           (CLOSE_HANDLE, IMPORT + 12), (THREAD_SLOT, THREAD),
                           (0x870158, IMPORT + 16), (0x870150, IMPORT + 20)):
            self.word(slot, stub)
        emu.hook_add(UC_HOOK_CODE, self.code, begin=STUBS, end=STUBS + 0x4F)
        self.word(PLAYER + 0x114, 2)                             # place 2 (a byte; the rest zero)
        self.word(PLAYER + 0x120, CORE)                          # its world core
        self.emu.mem_write(PLAYER + 0x33C, b"\x01")              # alive
        self.word(CORE + 0x18FBC, 50)                            # the tick
        self.word(PLAYER + 0x348, 0)                             # not spotted
        self.word(PLAYER + 0x10C, DATA + 0x2000)                 # an inventory (the listing reads its +178h)
        quiet_player.quiet(emu, PLAYER, QUIET)
        self.word(PLAYER + quiet_player.CLIPS, PLAYER)                # some clips
        self.word(ENVIRONMENT, IMPORT)

    def watch(self):
        """Count real entry saves, gate tests and reads of the loaded world's time."""
        self.saves = self.tests = self.loads = 0

        def save(*_):
            self.saves += 1

        def test(*_):
            self.tests += 1

        def load(*_):
            self.loads += 1

        for at, _ in (MINIMAP_TEST, MINIMAP_LISTED, FRAME):
            entry = (at + 5 + self.read(at + 1)) & 0xFFFFFFFF
            saving = entry + hooks_026g.save_call(bytes(self.emu.mem_read(entry, 96)))
            self.emu.hook_add(UC_HOOK_CODE, save, begin=saving, end=saving)
        gate = base.arena().symbols["sync_log_gate_Log"]
        self.emu.hook_add(UC_HOOK_MEM_READ, test, begin=gate, end=gate)
        self.emu.hook_add(UC_HOOK_MEM_READ, load, begin=ITEM + 0xC0BB0, end=ITEM + 0xC0BB3)

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def code(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 6)]
        if address == IMPORT:                                    # GetEnvironmentVariableA(name, buffer, size)
            name = bytes(emu.mem_read(args[0], 32)).split(b"\0")[0]
            self.environment += name == b"SKHID_SYNC_LOG"
            value = self.switch if name == b"SKHID_SYNC_LOG" else None
            if value is None:
                self.ret(12, 0)
            else:
                emu.mem_write(args[1], value + b"\0")
                self.ret(12, len(value))
        elif address == IMPORT + 4:                              # CreateFileA: 7 arguments, a handle
            self.ret(28, 0x1234)
        elif address == IMPORT + 8:                              # WriteFile(file, bytes, size, &written, 0)
            self.lines.append(bytes(emu.mem_read(args[1], args[2])).decode())
            self.word(args[3], args[2])
            self.ret(20, 1)
        elif address == IMPORT + 12:                             # CloseHandle
            self.ret(4, 1)
        elif address in (IMPORT + 16, IMPORT + 20):           # QueryPerformanceCounter, Frequency
            emu.mem_write(args[0], struct.pack("<Q", 2_500_000 if address == IMPORT + 16 else 10_000_000))
            self.ret(4, 1)
        elif address == FORBIDDEN:
            self.forbidden.append(hex(self.read(sp)))
            emu.emu_stop()

    def ret(self, pops, eax):
        emu = self.emu
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, eax)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def site(self, site, stack, registers):
        """The code from the site's entry to the end of its span: the registers after it and
        the made-up memory, and the lines it wrote."""
        begin, span = site
        emu = self.emu
        self.lines = []
        emu.mem_write(SP, b"".join(struct.pack("<I", word) for word in stack))
        for reg in REGS:
            emu.reg_write(reg, 0x5A5A5A5A)
        emu.reg_write(UC_X86_REG_EBP, 0x0019FF00)
        for reg, value in registers.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.reg_write(UC_X86_REG_EFLAGS, 0xAD7)
        emu.emu_start(begin, begin + span, count=2_000_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == begin + span, hex(emu.reg_read(UC_X86_REG_EIP))
        after = {reg: emu.reg_read(reg) for reg in (*REGS, UC_X86_REG_EFLAGS)}
        return after, self.memory(), [line.rstrip("\r\n") for line in self.lines]

    def memory(self):
        return b"".join(bytes(self.emu.mem_read(at, size)) for at, size in MEMORY)

    def is_as(self, memory):
        for at, size in MEMORY:
            self.emu.mem_write(at, memory[:size])
            memory = memory[size:]

    def whole(self, function, stack, returns):
        """One of the player's functions, from its start to its return."""
        emu = self.emu
        self.lines = []
        emu.mem_write(SP, b"".join(struct.pack("<I", word) for word in stack))
        emu.reg_write(UC_X86_REG_ECX, PLAYER)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.emu_start(function, returns, count=2_000_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == returns, hex(emu.reg_read(UC_X86_REG_EIP))
        return {UC_X86_REG_ESP: emu.reg_read(UC_X86_REG_ESP)}, self.memory(), \
            [line.rstrip("\r\n") for line in self.lines if "sync" in line]    # a tick has other patches' lines too

    def input(self, time, previous, newest, keys=0):
        """One that asks for nothing, or for the keys that are new."""
        self.word(PLAYER + 0x324, previous)
        self.word(PLAYER + 0x330, 0)
        self.word(PACKET + 4, keys)
        self.word(CORE + 0x18FC4, newest)
        return self.whole(quiet_player.INPUT, [SET_INPUT_CALLED, time, PACKET, 0x0E5E5E5E, SET_INPUT_CALLER], SET_INPUT_CALLED)

    def tick(self, previous, now, newest):
        self.word(PLAYER + 0x324, previous)
        self.word(CORE + 0x18FC4, newest)
        return self.whole(quiet_player.TICK, [RETURNED, now], RETURNED)

    def load(self, caller, time):
        """A world's load, called from `caller`, as far as it says that the world is being loaded: the made-up memory
        then, and the lines it wrote."""
        self.word(ITEM + 0xC0BB0, time)
        emu = self.emu
        self.lines = []
        emu.mem_write(SP, b"".join(struct.pack("<I", word) for word in (caller, CORE, ITEM, 8)))
        for reg in REGS:
            emu.reg_write(reg, 0x5A5A5A5A)
        emu.reg_write(UC_X86_REG_EBP, 0x0019FF00)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.reg_write(UC_X86_REG_EFLAGS, 0xAD7)
        said = []

        def says(emu, *_):
            said.append(True)
            emu.emu_stop()

        hook = emu.hook_add(UC_HOOK_MEM_WRITE, says, begin=CORE + IS_LOADING, end=CORE + IS_LOADING)
        emu.emu_start(LOAD[0], 0, count=2_000_000)
        emu.hook_del(hook)
        assert said and not self.forbidden, (said, self.forbidden)
        self.emu.mem_write(CORE + IS_LOADING, b"\0")
        return {}, self.memory(), [line.rstrip("\r\n") for line in self.lines]


def main():
    original = open(sys.argv[1], "rb").read()
    if sys.argv[2:3] == ["--patched"]:
        built = open(sys.argv[3], "rb").read()
    else:
        code = open(base.default_bin("section"), "rb").read()
        built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    # Every call, the same in the original, the build with the log off and with it on: but for what a player's clips do, which
    # is another check's (check_player_tick_026g.py).
    calls = [("an input at 334697", lambda r: r.input(334697, 334650, 334650)),
             ("an input at 334700", lambda r: r.input(334700, 334650, 334650)),
             ("a rollback's load of 334600", lambda r: r.load(ROLLBACK, 334600)),
             ("a key at 334698", lambda r: r.input(334698, 334650, 334650, KEY)),
             ("a key at 334700", lambda r: r.input(334700, 334650, 334650, KEY)),
             ("a step to a frame's part, 334697", lambda r: r.tick(334650, 334697, 334650)),
             ("a step from 334697 to 334700, replayed", lambda r: r.tick(334697, 334700, 334750)),
             ("the server's world of 92250", lambda r: r.load(SERVER, 92250)),
             ("the minimap's test of an enemy", lambda r: r.site(MINIMAP_TEST, [], {UC_X86_REG_EAX: PLAYER, UC_X86_REG_ESI: 0})),
             ("the minimap's listing", lambda r: r.site(MINIMAP_LISTED, [], {UC_X86_REG_EAX: PLAYER})),
             ("a frame with no world", lambda r: r.site(FRAME, [], {UC_X86_REG_EBX: 0}))]
    stock, off, on = Run(original), Run(bytes(built)), Run(bytes(built), b"on")
    off.watch()
    on.watch()
    written = []
    for i, (what, call) in enumerate(calls):
        before = [run.memory() for run in (off, on)]
        (got_off, off_memory, off_lines), (got_on, on_memory, on_lines) = call(off), call(on)
        want, want_memory, _ = (got_off, off_memory, None) if i in WHOLE else call(stock)
        if i in WHOLE:
            off.is_as(before[0])
            on.is_as(before[1])
        case(f"{what}: registers and memory as the original's, off and on",
             want == got_off == got_on and want_memory == off_memory == on_memory)
        case(f"{what}: off, nothing written", not off_lines, off_lines)
        written.append(on_lines)
    # The three sites must still run their neighbours when the log is off. A load is no site any more: it tells the
    # side's state and the log of itself (its kind and the loaded state's time, read once for each), whatever the switch.
    case("one gate test per call of a site", off.tests == on.tests == 3, (off.tests, on.tests))
    case("only shared entries save while off", off.saves == 2 and on.saves == 3, (off.saves, on.saves))
    case("both loads tell the side's state and the log", off.loads == on.loads == 4, (off.loads, on.loads))
    case("off: the switch read once", off.environment == 1, off.environment)
    case("on: the switch read once", on.environment == 1, on.environment)

    def lines(i):
        return [line.split("srp: ", 1)[-1] for line in written[i]]

    expect = [
        ["sync log: on (SKHID_SYNC_LOG)",
         "sync: input p2 t334697 prev 334650 via set_input from 0x002d1f2a live"],
        [],
        [],
        ["sync: input p2 t334698 prev 334650 via set_input from 0x002d1f2a live",
         "sync: tick p2 t334698 prev 334650 by input live"],
        [],
        [],
        ["sync: tick p2 t334700 prev 334697 by step replay (newest 334750) after a load of 334600 by rollback"],
        ["sync: the server's world loaded (a join or a resync), its time 92250"],
        [],
        [],
        [],
    ]
    for (what, _), want, i in zip(calls, expect, range(len(calls))):
        case(f"on: {what}: {len(want)} line(s)", lines(i) == want, (written[i], want))

    # The entry of its own can be the first event. A closed gate must
    # never prevent the initial environment read or lose that event.
    for index in (9,):
        what, call = calls[index]
        for value in (None, b"1"):
            fresh = Run(bytes(built), value)
            fresh.watch()
            first = call(fresh)[2]
            # A different time so the logger cannot fold this into a repeat.
            second = fresh.input(334698, 334650, 334650)[2]
            case(f"{what} first, switch {value!r}: resolve once and gate the next save",
                 fresh.environment == 1 and fresh.tests == 1 and fresh.saves == 1, (fresh.environment, fresh.tests, fresh.saves))
            logged = [text.split("srp: ", 1)[-1] for text in first + second]
            following = "sync: input p2 t334698 prev 334650 via set_input from 0x002d1f2a live"
            want = ["sync log: on (SKHID_SYNC_LOG)", *expect[index], following] if value else []
            case(f"{what} first: switch and event lines", logged == want, (logged, want))

    # The budget: 25 inputs in second 400 write 20; the next second's first says what was held.
    for i in range(25):
        on.input(400_001 + i, 400_000, 400_000)
    _, _, first = on.input(401_003, 401_000, 401_000)
    first = [line.split("srp: ", 1)[-1] for line in first]
    case("on: a second writes 20 lines, the next says 5 held back",
         first[:1] == ["sync: 5 lines held back in second 400"] and first[1].startswith("sync: input p2 t401003"),
         first)
    print("all cases passed" if not failed else f"{failed} FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
