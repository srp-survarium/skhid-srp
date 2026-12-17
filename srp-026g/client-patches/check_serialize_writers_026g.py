#!/usr/bin/env python3
"""Run patch 405 (serialize_writers_026g.asm: code hooks at the entries of
buffer_writer::w<unsigned int> 0x1F48A0, w<float> 0x804E0, w<unsigned char>
0x1F3DE0 and w<bool> 0x80FA0) in the default build and the original exe on
the same writers, buffers and values, and require the same results.

    python check_serialize_writers_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, with
the x87 control word 0x007F and MXCSR 0x9FC0, and each writer runs from its
entry to a sentinel return (EAX the value's address; the writer, a file, a
line, a function and a name pushed; `ret 14h`), call after call on one writer:

- buffers with an allocator from empty (each growth: the first to the size
  asked, then doubling), with a capacity of 0 to 64 and a size up to it, and
  with no allocator within their capacity (a packet's); sizes of 2^31 and
  more: the size plus the width wrapping, near 2^32, and a growth from empty
  that the allocator refuses (both stores then fault at one instruction);
- values of every byte (a bool 0, 1, 80h, FFh and any), and values that are
  the buffer's own size, capacity or data pointer, the writer's buffer
  pointer, or the bytes being written;
- the debug bytes 0x1F1D32C (-debug_hash_mismatch), 0x1F1D32D (set while
  load_history_state 0x325270 loads a kept state; with 0x1F1D32C a record of
  the field, from the stubbed 0x80450 and 0x420724), 0x1F1D32E (the field's
  log, never set by the game: the run stops at the log's first instruction and
  the whole frame is compared there) and 0x1F1D32F (another flag), each set
  and clear.

The growth's realloc (the allocator's vtable +14h, thiscall, `ret 18h`) is a
stub that copies into a fresh block. Compared after every call: EAX, ECX,
EDX, EBX, ESI, EDI, EBP, ESP, the flags, XMM0..7, MXCSR and the x87 control,
status and tag words; every write outside the stack, in order; the reads of
the writer, its buffer and the value between one write and the next; the
stubs' calls; and at a sequence's end the writer, the buffer and every block.
Also: the built exe's writers past their first six bytes, resize (0x7AB30)
and reallocate (0x7AB70) are the original's bytes.

Prints the instructions each took: one field of each writer with the dump
off and room in the buffer, and a place's block (936 bytes in 300 fields).
"""
import os
import random
import struct
import sys

from unicorn import (Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE, UC_HOOK_MEM_READ,
                     UC_HOOK_MEM_WRITE)
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESP,
                               UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_EFLAGS,
                               UC_X86_REG_MXCSR, UC_X86_REG_FPCW, UC_X86_REG_FPSW, UC_X86_REG_FPTAG,
                               UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3,
                               UC_X86_REG_XMM4, UC_X86_REG_XMM5, UC_X86_REG_XMM6, UC_X86_REG_XMM7)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

# name: (entry, its end, the width, the log's first instruction)
WRITERS = {
    "u32": (0x1F48A0, 0x1F5357, 4, 0x1F4964),
    "float": (0x804E0, 0x80F97, 4, 0x805A4),
    "u8": (0x1F3DE0, 0x1F4897, 1, 0x1F3EA4),
    "bool": (0x80FA0, 0x81A63, 1, 0x81070),
}
RESIZE, REALLOCATE, RECORD, TYPE_NAME = (0x7AB30, 0x7AC09), (0x7AB70, 0x7AC09), 0x80450, 0x420724
DEBUG = 0x1F1D32C                   # +0 -debug_hash_mismatch, +1 a kept state's load, +2 the log, +3 another flag
DATA, STACK, STUBS, HEAP = 0x20000000, 0x21000000, 0x22000000, 0x23000000
WRITER, BUFFER, ALLOCATOR, VTABLE, VALUE, NAMES = (DATA, DATA + 0x40, DATA + 0x80, DATA + 0xC0, DATA + 0x200,
                                                   DATA + 0x300)
REALLOC, SENTINEL, HEAP_SIZE = STUBS + 0x10, STUBS + 0x100, 0x400000
STACK_TOP = STACK + 0x80000
FLAGS = 0x0CD5                      # CF PF AF ZF SF DF OF
XMMS = (UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3, UC_X86_REG_XMM4, UC_X86_REG_XMM5,
        UC_X86_REG_XMM6, UC_X86_REG_XMM7)
REGS = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP, UC_X86_REG_ESP)
LIMIT = 20000
BODIES = {entry + 6 for entry, _, _, _ in WRITERS.values()}    # past the hook: the stock's way


def word(x):
    return struct.pack("<I", x & 0xFFFFFFFF)


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((DATA, 0x100000), (STACK, 0x100000), (STUBS, 0x1000), (HEAP, HEAP_SIZE)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(ALLOCATOR, word(VTABLE))
        emu.mem_write(VTABLE + 0x14, word(REALLOC))
        self.stubs = {REALLOC: self._realloc, RECORD: self._record, TYPE_NAME: self._type_name}
        for at in self.stubs:
            emu.hook_add(UC_HOOK_CODE, self._stub, begin=at, end=at)
        emu.hook_add(UC_HOOK_MEM_WRITE, self._write)
        emu.hook_add(UC_HOOK_MEM_READ, self._read, begin=DATA, end=HEAP + HEAP_SIZE - 1)
        emu.hook_add(UC_HOOK_CODE, self._stop, begin=0x10000, end=0x0FFFFFFF)
        self.steps = self.bodies = self.growths = 0
        self.counting = False
        self.stop_at = None
        self.trace = []
        self.reset()

    def reset(self):
        """A new sequence: the heap empty, the trace and the stubs' calls none."""
        self.emu.mem_write(HEAP, bytes(HEAP_SIZE))
        self.next, self.blocks = HEAP + 0x40, {}

    def allocate(self, size):
        at = self.next
        self.blocks[at] = size
        self.next = (at + size + 0x40 + 15) & ~15        # 64 bytes between blocks: a stray write lands in them
        return at

    def read(self, at, size=4):
        return bytes(self.emu.mem_read(at, size))

    def _stub(self, emu, address, size, user):
        sp = emu.reg_read(UC_X86_REG_ESP)
        back = struct.unpack("<I", self.read(sp))[0]
        result, pops = self.stubs[address](sp)
        self.trace.append(("stub", address, result))
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, back)

    def _realloc(self, sp):
        old, size = struct.unpack("<II", self.read(sp + 4, 8))
        self.trace.append(("realloc", self.emu.reg_read(UC_X86_REG_ECX), old, size))
        self.growths += 1
        if size > 0x100000:
            return 0, 0x18              # refused
        fresh = self.allocate(size)
        if old:
            self.emu.mem_write(fresh, self.read(old, min(self.blocks[old], size)))
        return fresh, 0x18

    def _record(self, sp):
        return self.allocate(0x20), 0

    def _type_name(self, sp):
        return NAMES, 4

    def _write(self, emu, access, address, size, value, user):
        if not STACK <= address < STACK + 0x100000:
            self.trace.append(("write", address, size, value & ((1 << 8 * size) - 1)))
            self.reads = None

    def _read(self, emu, access, address, size, value, user):
        if STACK <= address < STACK + 0x100000:
            return
        if self.reads is None:
            self.reads = set()
            self.trace.append(("reads", self.reads))
        self.reads.add((address, size))

    def _stop(self, emu, address, size, user):
        if self.counting:
            self.steps += 1
        if address in BODIES:
            self.bodies += 1
        if address == self.stop_at:
            emu.emu_stop()

    def call(self, writer, value, regs, flags):
        """One call of the writer: (where it ended, the machine, the trace)."""
        emu = self.emu
        entry, _, _, log = WRITERS[writer]
        sp = STACK_TOP - 0x18
        emu.mem_write(sp - 0x1000, bytes(0x1000))       # the frames below: nothing an earlier call left
        emu.mem_write(sp, word(SENTINEL) + word(WRITER) + word(NAMES + 0x10) + word(1234) + word(NAMES + 0x20)
                      + word(NAMES + 0x30))
        for reg, v in regs.items():
            emu.reg_write(reg, v)
        emu.reg_write(UC_X86_REG_EAX, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_EFLAGS, flags)
        emu.reg_write(UC_X86_REG_FPCW, 0x007F)
        emu.reg_write(UC_X86_REG_MXCSR, 0x9FC0)
        self.trace, self.reads, self.stop_at = [], None, log
        try:
            emu.emu_start(entry, SENTINEL, count=LIMIT)
        except UcError as error:
            return ("fault", str(error), emu.reg_read(UC_X86_REG_EIP)), None, self.trace
        eip = emu.reg_read(UC_X86_REG_EIP)
        machine = (tuple(emu.reg_read(r) for r in REGS), emu.reg_read(UC_X86_REG_EFLAGS) & FLAGS,
                   tuple(emu.reg_read(r) for r in XMMS), emu.reg_read(UC_X86_REG_MXCSR),
                   emu.reg_read(UC_X86_REG_FPCW), emu.reg_read(UC_X86_REG_FPSW), emu.reg_read(UC_X86_REG_FPTAG))
        if eip == log:                  # the stock's log: its whole frame too
            esp = emu.reg_read(UC_X86_REG_ESP)
            machine += (self.read(esp, STACK_TOP - esp),)
        where = ("returned",) if eip == SENTINEL else ("log",) if eip == log else ("stopped", eip)
        return where, machine, self.trace

    def state(self):
        return (self.read(WRITER, 0x20), self.read(BUFFER, 0x10),
                tuple((at, self.read(at - 0x40, size + 0x80)) for at, size in sorted(self.blocks.items())))


class Sequence:
    """One writer's buffer and the calls on it, the same for both runs."""

    def __init__(self, rng, kind):
        self.rng, self.kind = rng, kind
        self.debug = bytes(4)
        if kind == "debug":
            self.debug = bytes(rng.choice((0, 0, 1, 0xFF)) for _ in range(4))

    def setup(self, run):
        run.reset()
        run.emu.mem_write(DEBUG, self.debug)
        run.emu.mem_write(WRITER, bytes(0x14) + word(BUFFER) + bytes(8))
        run.emu.mem_write(WRITER + 0x10, bytes((self.flag,)))
        allocator, data, capacity, size = ALLOCATOR, 0, 0, 0
        if self.kind in ("sized", "debug", "aliased"):
            capacity = self.capacity
            data = run.allocate(capacity) if capacity else 0
            size = self.size
        elif self.kind == "packet":
            allocator, capacity, size = 0, self.capacity, self.size
            data = run.allocate(capacity)
        elif self.kind == "wrap":
            capacity, size = self.capacity, self.size
            data = run.allocate(8)
        run.emu.mem_write(BUFFER, word(allocator) + word(data) + word(capacity) + word(size))
        if data:
            run.emu.mem_write(data, self.fill)

    def plan(self):
        """The calls: (writer, the value's place, its bytes)."""
        rng = self.rng
        self.flag = rng.choice((0, 1, 0xFF))
        self.capacity = rng.randrange(0, 65) if self.kind != "packet" else rng.randrange(4, 0x200)
        self.size = rng.randrange(0, self.capacity + 1) if self.capacity else 0
        if self.kind == "wrap":
            self.writer = rng.choice(tuple(WRITERS))
            below = rng.randrange(1, 9)
            self.size = 0x100000000 - below     # 1 to 8 bytes below the data; the stock's doubling ends
            self.capacity = rng.choice((0, 1, 4, 0xFFFFFFFE, 0xFFFFFFFF) if below <= WRITERS[self.writer][2]
                                       else (0xFFFFFFFE, 0xFFFFFFFF) if below > WRITERS[self.writer][2] + 1
                                       else (0xFFFFFFFF,))
            if rng.random() < 0.25:             # 2^31 or more from empty: a growth the allocator refuses
                self.size, self.capacity = 0x80000000 + rng.randrange(0x7FFFFFF0), 0
        self.fill = bytes(rng.getrandbits(8) for _ in range(self.capacity if self.kind != "wrap" else 8))
        count = {"empty": 40, "sized": 30, "packet": 30, "debug": 6, "aliased": 12, "wrap": 1}[self.kind]
        if self.kind == "packet":
            room = self.capacity - self.size
            calls = []
            while len(calls) < count:
                writer = rng.choice(tuple(WRITERS))
                if WRITERS[writer][2] > room:
                    break
                room -= WRITERS[writer][2]
                calls.append(writer)
        elif self.kind == "wrap":
            calls = [self.writer]
        else:
            calls = [rng.choice(tuple(WRITERS)) for _ in range(count)]
        self.calls = []
        for writer in calls:
            value = rng.choice((b"\0", b"\1", b"\x80", b"\xff", bytes((rng.getrandbits(8),)))) + \
                bytes(rng.getrandbits(8) for _ in range(3))
            place = "value"
            if self.kind == "aliased":
                place = rng.choice(("value", "size", "capacity", "data", "buffer", "field", "field-1"))
            regs = {reg: rng.getrandbits(32) for reg in (UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX,
                                                          UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)}
            flags = 0x2 | (rng.getrandbits(12) & (FLAGS & ~0x400))
            self.calls.append((writer, place, value, regs, flags))
        return self

    def value_at(self, run, place, value):
        """The value's address in this run's memory as the call starts."""
        if place == "value":
            run.emu.mem_write(VALUE, value)
            return VALUE
        data, capacity, size = struct.unpack("<III", run.read(BUFFER + 4, 12))
        return {"size": BUFFER + 0xC, "capacity": BUFFER + 8, "data": BUFFER + 4, "buffer": WRITER + 0x14,
                "field": data + size if data else VALUE, "field-1": data + size - 1 if data else VALUE}[place]


def compare(stock, patched, rng, kind, count):
    """count sequences of the kind on both runs; the cases that differ."""
    bad, total = [], 0
    patched.bodies = 0
    for n in range(count):
        seq = Sequence(rng, kind).plan()
        seq.setup(stock)
        seq.setup(patched)
        for i, (writer, place, value, regs, flags) in enumerate(seq.calls):
            a = stock.call(writer, seq.value_at(stock, place, value), regs, flags)
            b = patched.call(writer, seq.value_at(patched, place, value), regs, flags)
            total += 1
            if a != b:
                bad.append((n, i, writer, place, seq.debug.hex(), a, b))
                break
            if a[0][0] != "returned":
                break
        else:
            if stock.state() != patched.state():
                bad.append((n, "state", seq.debug.hex(), stock.state()[:2], patched.state()[:2]))
    return bad, total, patched.bodies


def bodies(original, built):
    """The writers past their hooks, resize and reallocate: the original's bytes in the build."""
    def at(data, va, size):
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            if base.IMAGE_BASE + rva <= va < base.IMAGE_BASE + rva + rsize:
                return bytes(data[raw + va - base.IMAGE_BASE - rva:][:size])
        raise SystemExit(f"{va:#x} is in no section")
    ranges = [(entry + 6, end) for entry, end, _, _ in WRITERS.values()] + [RESIZE, REALLOCATE]
    return [f"{a:#x}..{b:#x}" for a, b in ranges if at(original, a, b - a) != at(built, a, b - a)]


def count_steps(run, calls, setup):
    """The instructions the calls take, the dump off, and the buffer's growths."""
    setup(run)
    run.counting, run.steps, run.growths = True, 0, 0
    for writer, value in calls:
        run.emu.mem_write(VALUE, value)
        where, _, _ = run.call(writer, VALUE, {}, 0x2)
        if where[0] != "returned":
            raise SystemExit(f"{writer}: {where}")
    run.counting = False
    return run.steps, run.growths


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    failed = 0
    changed = bodies(original, built)
    print(f"  {'ok' if not changed else 'FAIL'}  the writers past their six bytes, resize and reallocate: "
          f"the original's bytes{' but ' + ', '.join(changed) if changed else ''}")
    failed += bool(changed)
    stock, patched = Run(original), Run(built)
    rng = random.Random(405)
    for kind, count, what in (
            ("empty", 300, "buffers from empty, grown by the stock's resize"),
            ("sized", 600, "buffers of a capacity of 0 to 64, a size up to it"),
            ("packet", 300, "buffers with no allocator, within their capacity"),
            ("wrap", 400, "sizes of 2^31 and more: the size plus the width wrapping, near 2^32, a growth refused"),
            ("aliased", 600, "values that are the buffer's size, capacity, data, the writer's buffer, the field"),
            ("debug", 1500, "the debug bytes 0x1F1D32C..F set and clear: the dump's records, the log")):
        bad, total, slow = compare(stock, patched, rng, kind, count)
        failed += bool(bad)
        print(f"  {'ok' if not bad else 'FAIL'}  {what}: {count} sequences, {total} calls "
              f"({total - slow} by the patch, {slow} by the stock's way), {len(bad)} differ")
        for case in bad[:3]:
            print(f"        {case}")

    def fresh(capacity):
        def setup(run):
            run.reset()
            run.emu.mem_write(DEBUG, bytes(4))
            run.emu.mem_write(WRITER, bytes(0x14) + word(BUFFER) + bytes(8))
            data = run.allocate(capacity) if capacity else 0
            run.emu.mem_write(BUFFER, word(ALLOCATOR) + word(data) + word(capacity) + word(0))
        return setup

    one = {writer: [count_steps(run, [(writer, b"\x01\x02\x03\x04")], fresh(64))[0] for run in (stock, patched)]
           for writer in WRITERS}
    print("  instructions a field, the dump off and room in the buffer (original, patched): "
          + ", ".join(f"w<{w}> {a}, {b}" for w, (a, b) in one.items()))
    # A place's block: 936 bytes in about 300 fields (#3707): 212 of four bytes, 88 of one, in the
    # proportion of the writers' calls in the exe (123 u32 to 61 float, 90 u8 to 62 bool).
    fields = ["u32"] * 141 + ["float"] * 71 + ["u8"] * 52 + ["bool"] * 36
    random.Random(936).shuffle(fields)
    block = [(writer, bytes(random.Random(i).getrandbits(8) for _ in range(4))) for i, writer in enumerate(fields)]
    kept = [count_steps(run, block, fresh(1024)) for run in (stock, patched)]
    grown = [count_steps(run, block, fresh(0)) for run in (stock, patched)]
    print(f"  instructions a place's block (300 fields, 936 bytes): {kept[0][0]} original, {kept[1][0]} patched "
          f"into a buffer with room; {grown[0][0]} original, {grown[1][0]} patched from an empty buffer "
          f"({grown[0][1]} and {grown[1][1]} growths)")
    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
