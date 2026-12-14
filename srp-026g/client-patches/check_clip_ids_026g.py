#!/usr/bin/env python3
"""Run patch 392 (rust/patches/src/clip_ids.toml: clip_ids_026g.asm's `code`
hooks and the entry clip_ids.past_field, rust/patches/src/clip_ids.rs; a world
saves an animation interval's clip id in 11 bits; ../docs/notes/saved_mixing_tree.md)
in the default build, the original beside it.

    python check_clip_ids_026g.py <original survarium.exe>

Requires Python `unicorn`. The world's tree writes an interval's clip id in
n_ary_tree_serializer::visit (from 0x396910, EBX the interval, EDI the
serializer, to 0x39691E past its call of append 0x396180) and reads it in
anim_read_node_record (from 0x3A8F76, EDI the decoder, EBX the record's
interval, to 0x3A8F82 past the store of what the bit reader 0x3A8980 read).
Each id is written into a buffer by one build and read back by the same:

- the original writes 10 bits: an id past them is logged (append's
  "value - bits[10]", not run here: its start is noted and skipped) and its
  low 10 bits are written, so 1500 loads as 476;
- the build writes and reads world-frame's CLIP_ID_BITS (11, the width the
  world check walks): 1023, 1500 and 2047 load as themselves, nothing logged;
- the build's save of an id past 11 bits (2048, the lookup's 0FFFFh) writes
  nothing: patch 392's entry logs the clip's name and the game stops at the
  patch's panic (ud2), with kernel32's CreateFileA, WriteFile and CloseHandle
  (the log's import slots) stubs that record the lines.
"""
import os
import re
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ESP, UC_X86_REG_ESI, \
    UC_X86_REG_EDI, UC_X86_REG_EIP

import patch_026g as base

HERE = os.path.dirname(os.path.abspath(__file__))
SAVE, SAVED = 0x396910, 0x39691E           # visit's interval id: mov eax,[ebx+8] .. past the call of append
LOGGED, NOT_LOGGED = 0x3961AB, 0x39627D    # append: a value past its bits logged .. its write
LOAD, LOADED = 0x3A8F76, 0x3A8F82          # anim_read_node_record's id: mov eax,0Ah .. past mov [ebx],eax
CREATE_FILE, WRITE_FILE, CLOSE_HANDLE = 0x870048, 0x870108, 0x870040   # the import slots
THREAD_SLOT = 0x870118                     # GetCurrentThreadId (the log's lock)
DATA, STACK, STUBS = 0x41000000, 0x42000000, 0x43000000
INTERVAL, RESOURCE, ENTRY, NAME_AT = DATA, DATA + 0x100, DATA + 0x200, DATA + 0x300
SERIALIZER, DECODER = DATA + 0x1000, DATA + 0x4000   # 0x2050 bytes each
BUFFER, RECORD = DATA + 0x8000, DATA + 0x8100
NAME = b"animations/single/weapons/srp_set_021/rifles/hands/reload_empty"


def clip_id_bits():
    """world-frame's CLIP_ID_BITS: the width the world check walks."""
    with open(os.path.join(HERE, "..", "crates", "world-frame", "src", "lib.rs")) as f:
        return int(re.search(r"pub const CLIP_ID_BITS: usize = (\d+);", f.read()).group(1))


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        self.arena = []
        for name, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
            if name.startswith(b".srpx"):
                self.arena.append((start, start + max(vsize, rsize)))
        for at, size in ((DATA, 0x10000), (STACK, 0x10000), (STUBS, 0x1000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        for slot, stub in ((CREATE_FILE, STUBS), (WRITE_FILE, STUBS + 0x10), (CLOSE_HANDLE, STUBS + 0x20)):
            self.word(slot, stub)
        emu.mem_write(STUBS + 0x30, bytes.fromhex("b801000000c3"))   # mov eax,1 / ret
        self.word(THREAD_SLOT, STUBS + 0x30)
        for address in (STUBS, STUBS + 0x10, STUBS + 0x20):
            emu.hook_add(UC_HOOK_CODE, self.stub, begin=address, end=address)
        emu.hook_add(UC_HOOK_CODE, self.logged, begin=LOGGED, end=LOGGED)
        for end in (SAVED, LOADED):
            emu.hook_add(UC_HOOK_CODE, self.stop, begin=end, end=end)
        # The interval's clip, a resource registered by name.
        self.word(INTERVAL, RESOURCE)
        self.word(RESOURCE + 0xB0, ENTRY)
        self.word(ENTRY + 4, RESOURCE)
        self.word(ENTRY + 8, NAME_AT)
        emu.mem_write(NAME_AT, NAME + b"\0")

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, emu, address, size, _):
        sp = emu.reg_read(UC_X86_REG_ESP)
        args = [self.read(sp + 4 * i) for i in range(1, 6)]
        if address == STUBS:               # CreateFileA: 7 arguments, a handle
            pops, result = 28, 0x1234
        elif address == STUBS + 0x10:      # WriteFile(file, bytes, size, &written, 0)
            self.lines.append(bytes(emu.mem_read(args[1], args[2])).decode())
            self.word(args[3], args[2])
            pops, result = 20, 1
        else:                              # CloseHandle
            pops, result = 4, 1
        emu.reg_write(UC_X86_REG_EAX, result)
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def logged(self, emu, address, size, _):
        """append's log of a value past its bits: noted, not run (the engine's logger)."""
        self.log_calls += 1
        emu.reg_write(UC_X86_REG_EIP, NOT_LOGGED)

    def stop(self, emu, address, size, _):
        self.stopped = True
        emu.emu_stop()

    def run(self, start, regs):
        self.lines, self.stopped, self.log_calls = [], False, 0
        for reg, value in regs.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, STACK + 0x8000)
        try:
            self.emu.emu_start(start, 0, count=200_000)
        except UcError as error:
            eip = self.emu.reg_read(UC_X86_REG_EIP)
            return f"{error} at {eip:#x}" + (" (ours)" if any(a <= eip < b for a, b in self.arena) else "")
        assert self.stopped, "the run did not reach its end"
        return None

    def save(self, id):
        """The interval's id saved into an empty buffer: (fault, bits written, the bits)."""
        self.emu.mem_write(BUFFER, bytes(0x40))
        self.word(INTERVAL + 8, id)
        self.word(SERIALIZER + 0x2024, BUFFER)
        self.word(SERIALIZER + 0x202C, 7)  # the next bit: the top of the byte
        fault = self.run(SAVE, {UC_X86_REG_EBX: INTERVAL, UC_X86_REG_EDI: SERIALIZER, UC_X86_REG_ESI: 0})
        written = 8 * (self.read(SERIALIZER + 0x2024) - BUFFER) + 7 - self.read(SERIALIZER + 0x202C)
        return fault, written, bytes(self.emu.mem_read(BUFFER, 0x40))

    def load(self, bits):
        """What the record's interval reads from `bits`, and how many bits it took."""
        self.emu.mem_write(BUFFER, bits)
        self.word(DECODER + 0x203C, BUFFER)
        self.emu.mem_write(DECODER + 0x2048, b"\x07")
        self.word(RECORD, 0xDDDDDDDD)
        fault = self.run(LOAD, {UC_X86_REG_EBX: RECORD, UC_X86_REG_EDI: DECODER})
        assert fault is None, fault
        return self.read(RECORD), 8 * (self.read(DECODER + 0x203C) - BUFFER) + 7 - self.emu.mem_read(DECODER + 0x2048, 1)[0]


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, ours = Run(original), Run(bytes(built))
    width = clip_id_bits()
    failed = 0

    def case(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    def round_trip(run, id):
        fault, written, bits = run.save(id)
        if fault:
            return fault, written, None, None, run.log_calls
        logged = run.log_calls
        loaded, taken = run.load(bits)
        return fault, written, loaded, taken, logged

    case(f"world-frame's CLIP_ID_BITS is 11", width == 11, width)
    for id in (0, 476, 1023):
        result = round_trip(stock, id)
        case(f"original: id {id} saved in 10 bits and loaded as itself", result == (None, 10, id, 10, 0), result)
    for id, loads in ((1024, 0), (1500, 476), (2047, 1023)):
        result = round_trip(stock, id)
        case(f"original: id {id} past 10 bits: logged, its low bits saved, loaded as {loads}",
             result == (None, 10, loads, 10, 1), result)
    for id in (0, 476, 1023, 1024, 1500, 2047):
        result = round_trip(ours, id)
        case(f"patched: id {id} saved in {width} bits and loaded as itself, nothing logged",
             result == (None, width, id, width, 0) and ours.lines == [], (result, ours.lines))
    for id in (2048, 0xFFFF):
        fault, written, _ = ours.save(id)
        want = f"srp: clip_ids: clip id 0x{id:08x} is past the world's {width} bits: 0x{RESOURCE:08x} {NAME.decode()}\r\n"
        case(f"patched: id {id:#x} past {width} bits: nothing written, the clip's name logged, the game stopped "
             "in the patch", fault is not None and "INSN_INVALID" in fault and fault.endswith("(ours)")
             and written == 0 and ours.lines[:1] == [want]
             and len(ours.lines) == 2 and ours.lines[1].startswith("srp: a patch panicked at "),
             (fault, written, ours.lines))
    print("all cases passed" if not failed else f"{failed} FAILED")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
