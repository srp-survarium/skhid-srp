#!/usr/bin/env python3
"""Patch 410: vostok::render::textures_handler<1>::apply (0x3D5C90), the pixel
program's textures, in the original exe and in the built one (Unicorn).

    python check_texture_apply_026g.py <original survarium.exe> [--patched <built exe>]

Each exe runs the same sequences of the handler's own operations, all the
game's code: assign (0x3D6430) of texture lists (growing, shrinking, with 0
entries anywhere, the same list again, lists that share most views, no list),
set_overwrite (0x3D6960, a texture of the bound program by its name: the
handler's private list), the handler's reset (0x3D5BE0; with backend::reset's
PSSetShaderResources(0, 128, 0s) after it, 0x11BEB7) and apply, which runs
fill_changes_buffer (0x3D6B10) for real. The render device's immediate
context (the device [2260478h] +180h) is a recorder: its PSSetShaderResources
(vtable +20h) writes the views into 128 slots; any other method, and any
release (a reference count never reaches 0 here), stops the run.

After every apply: the slots written by that apply (slot and view) and all
128 slots are the original's, the handler (its list, +4, +8, the 128 views,
the views sent, its private list) and every list are the original's bytes,
EBX ESI EDI EBP ESP are the caller's, and the stack above the caller's ESP is
unchanged. Not compared: EAX ECX EDX, the flags and XMM0 (volatile; the
original's memset writes XMM0, and its only caller, backend::flush, writes
XMM0 at 0x3C9203 before it reads it).

Also prints, per apply of a list of each shape, the instructions run (the
recorder's own `ret` not counted) and the context calls, both exes.
"""
import argparse
import random
import struct
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP)

import patch_026g as patch

APPLY, ASSIGN, OVERWRITE, RESET, FILL = 0x3D5C90, 0x3D6430, 0x3D6960, 0x3D5BE0, 0x3D6B10
NEVER = {0x3BEE00: "resource_manager::release (a texture)", 0x3C0210: "resource_manager::release (a list)",
         0x3BC7B0: "get_default_texture", 0x113450: "an assertion"}
DEVICE_GLOBAL, SSE2_AVAILABLE = 0x2260478, 0xA2B40C0
OBJ, STUBS, STACK, SENTINEL = 0x30000000, 0x31000000, 0x32000000, 0x33000000
BACKEND = OBJ
HANDLER = BACKEND + 0x1720
HANDLER_SIZE = 0x521                   # list .. the private list's byte at +410h+110h
PROGRAM_PTR, PROGRAM, RECORDS, NAMES = OBJ + 0x4000, OBJ + 0x5000, OBJ + 0x6000, OBJ + 0x8000
DEVICE, CONTEXT, VTABLE = OBJ + 0x9000, OBJ + 0x9400, OBJ + 0x9800
TEXTURES, LISTS = OBJ + 0x10000, OBJ + 0x40000
TEXTURE_SIZE, LIST_SIZE, CAPACITY = 0x1C0, 0x120, 64
SET_VIEWS, ELSEWHERE = STUBS, STUBS + 0x100
TOP = STACK + 0xF0000
ABOVE = 0x40
SAVED = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)


def view(k):
    return 0x50000000 + 0x40 * k


class Machine:
    """One exe loaded with the fixture: a backend's PS textures handler, a bound program with 64 named
    textures, textures with views, list objects, the device and its recording context."""

    def __init__(self, data, textures):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in patch.Headers(data).sections(data):
            start = patch.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        emu.mem_map(OBJ, 0x100000)
        for at in (STUBS, STACK, SENTINEL):
            emu.mem_map(at, 0x100000)
        emu.mem_write(SENTINEL, b"\xf4")
        emu.mem_write(SET_VIEWS, b"\xc2\x10\x00")            # PSSetShaderResources: ret 10h
        emu.mem_write(ELSEWHERE, b"\xf4")
        emu.mem_write(SSE2_AVAILABLE, struct.pack("<I", 1))   # the CRT's, set at start on an SSE2 CPU
        emu.mem_write(DEVICE_GLOBAL, struct.pack("<I", DEVICE))
        emu.mem_write(DEVICE + 0x180, struct.pack("<I", CONTEXT))
        emu.mem_write(CONTEXT, struct.pack("<I", VTABLE))
        emu.mem_write(VTABLE, b"".join(struct.pack("<I", SET_VIEWS if 4 * i == 0x20 else ELSEWHERE)
                                       for i in range(144)))
        # the handler as backend::backend leaves it (0x3C81DB..0x3C8226), its program bound
        private = HANDLER + 0x410
        emu.mem_write(private, struct.pack("<4I", 1000, private + 0x10, private + 0x10, private + 0x110))
        emu.mem_write(HANDLER + 0x40C, struct.pack("<I", PROGRAM_PTR))
        emu.mem_write(PROGRAM_PTR, struct.pack("<I", PROGRAM))
        emu.mem_write(PROGRAM + 0x8F8, struct.pack("<II", RECORDS, RECORDS + 0x54 * CAPACITY))
        for slot in range(CAPACITY):
            name = NAMES + 8 * slot
            emu.mem_write(name, b"t_%02d\0" % slot)
            emu.mem_write(RECORDS + 0x54 * slot, struct.pack("<I", name))
        for k in range(textures):            # +4 the reference count, +1B4h the view
            texture = TEXTURES + TEXTURE_SIZE * k
            emu.mem_write(texture + 4, struct.pack("<I", 1000))
            emu.mem_write(texture + 0x1B4, struct.pack("<I", view(k)))
        self.slots = [0] * 128
        self.calls = []
        self.counting = False
        self.steps = 0
        emu.hook_add(UC_HOOK_CODE, self.set_views, begin=SET_VIEWS, end=SET_VIEWS)
        emu.hook_add(UC_HOOK_CODE, self.elsewhere, begin=ELSEWHERE, end=ELSEWHERE)
        for at in NEVER:
            emu.hook_add(UC_HOOK_CODE, self.never, begin=at, end=at)
        emu.hook_add(UC_HOOK_CODE, self.count)

    def count(self, _emu, address, _size, _data):
        if self.counting and address != SET_VIEWS:
            self.steps += 1

    def set_views(self, emu, _address, _size, _data):
        sp = emu.reg_read(UC_X86_REG_ESP)
        context, start, n, views = struct.unpack("<4I", emu.mem_read(sp + 4, 16))
        assert context == CONTEXT and start + n <= 128, (context, start, n)
        sent = struct.unpack(f"<{n}I", emu.mem_read(views, 4 * n))
        self.calls.append((start, sent))
        self.slots[start:start + n] = sent

    def elsewhere(self, emu, _address, _size, _data):
        raise AssertionError(f"a context method other than PSSetShaderResources, from "
                             f"{struct.unpack('<I', emu.mem_read(emu.reg_read(UC_X86_REG_ESP), 4))[0]:#x}")

    def never(self, _emu, address, _size, _data):
        raise AssertionError(f"{NEVER[address]} reached")

    def write_list(self, index, entries):
        """List object `index`: +0 its reference count, +4 begin, +8 end, +0Ch the capacity's end, +10h
        64 entries in place; `entries` texture indices or None."""
        at = LISTS + LIST_SIZE * index
        words = [0 if e is None else TEXTURES + TEXTURE_SIZE * e for e in entries]
        self.emu.mem_write(at, struct.pack("<4I", 1000, at + 0x10, at + 0x10 + 4 * len(words), at + 0x110))
        self.emu.mem_write(at + 0x10, struct.pack(f"<{len(words)}I", *words))
        return at

    def call(self, entry, registers=(), arguments=(), pops=None):
        """Runs `entry` to a sentinel return; returns the caller's ESP and the stack above it."""
        emu = self.emu
        caller = TOP - 4 * len(arguments)
        emu.mem_write(caller, struct.pack(f"<{len(arguments)}I", *arguments))
        emu.mem_write(TOP, bytes(range(ABOVE)))
        sp = caller - 4
        emu.mem_write(sp, struct.pack("<I", SENTINEL))
        for i, reg in enumerate(SAVED):
            emu.reg_write(reg, 0x0B0B0B00 + i)
        for reg, value in registers:
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        before = [emu.reg_read(reg) for reg in SAVED if reg not in dict(registers)]
        emu.emu_start(entry, SENTINEL, count=200_000)
        assert emu.reg_read(UC_X86_REG_EIP) == SENTINEL, f"{entry:#x} did not return"
        assert emu.reg_read(UC_X86_REG_ESP) == caller + (pops if pops is not None else 4 * len(arguments)), entry
        after = [emu.reg_read(reg) for reg in SAVED if reg not in dict(registers)]
        assert before == after, f"{entry:#x} changed a callee-saved register"
        return tuple(emu.reg_read(reg) for reg in SAVED + (UC_X86_REG_ESP,)), bytes(emu.mem_read(TOP, ABOVE))

    def assign(self, list_va):
        self.call(ASSIGN, ((UC_X86_REG_EDX, HANDLER), (UC_X86_REG_ESI, list_va)), pops=0)

    def overwrite(self, slot, texture):
        self.call(OVERWRITE, arguments=(HANDLER, NAMES + 8 * slot, TEXTURES + TEXTURE_SIZE * texture))
        return self.emu.reg_read(UC_X86_REG_EAX) & 0xFF

    def reset(self):
        self.call(RESET, ((UC_X86_REG_ESI, HANDLER),), pops=0)
        self.slots = [0] * 128                 # backend::reset's PSSetShaderResources(0, 128, 0s)

    def apply(self):
        self.calls, self.steps, self.counting = [], 0, True
        state = self.call(APPLY, arguments=(HANDLER,))
        self.counting = False
        return state

    def handler(self):
        return bytes(self.emu.mem_read(HANDLER, HANDLER_SIZE))

    def lists(self, count):
        return bytes(self.emu.mem_read(LISTS, LIST_SIZE * count))


def written(calls):
    """Each slot written by an apply and its view, in the order written."""
    return [(start + i, v) for start, views in calls for i, v in enumerate(views)]


class Fixture:
    """Both machines, the same operations on each, compared after every apply."""

    def __init__(self, original, built, textures):
        self.stock, self.linked = Machine(original, textures), Machine(built, textures)
        self.lists = 0
        self.applies = 0
        self.steps = [0, 0]
        self.calls = [0, 0]

    def new_list(self, entries):
        assert len(entries) <= CAPACITY
        va = self.stock.write_list(self.lists, entries)
        assert self.linked.write_list(self.lists, entries) == va
        self.lists += 1
        return va

    def assign(self, va):
        self.stock.assign(va)
        self.linked.assign(va)

    def overwrite(self, slot, texture):
        assert self.stock.overwrite(slot, texture) == self.linked.overwrite(slot, texture)

    def reset(self):
        self.stock.reset()
        self.linked.reset()

    def apply(self, what):
        a, b = self.stock.apply(), self.linked.apply()
        assert a == b, f"{what}: registers or the caller's stack differ: {a} {b}"
        assert written(self.stock.calls) == written(self.linked.calls), \
            f"{what}: slots written {written(self.stock.calls)} by the original, {written(self.linked.calls)} patched"
        assert self.stock.slots == self.linked.slots, f"{what}: the context's slots differ"
        assert self.stock.handler() == self.linked.handler(), f"{what}: the handler differs"
        assert self.stock.lists(self.lists) == self.linked.lists(self.lists), f"{what}: a list differs"
        assert all(v for _, views in self.linked.calls for v in views), f"{what}: the patch sent a 0 view"
        self.applies += 1
        self.steps[0] += self.stock.steps
        self.steps[1] += self.linked.steps
        self.calls[0] += len(self.stock.calls)
        self.calls[1] += len(self.linked.calls)
        return self.stock.steps, self.linked.steps, len(self.stock.calls), len(self.linked.calls)


def random_entries(rng, textures, size, nulls):
    return [None if rng.random() < nulls else rng.randrange(textures) for _ in range(size)]


def sequences(fixture, rng, textures, count):
    """Random sequences of the handler's operations, as backend::flush, res_xs<ps_data>::apply,
    set_overwrite's callers and backend::reset make them."""
    previous = []
    for n in range(count):
        if rng.random() < 0.08:
            fixture.reset()
            previous = []
        for _ in range(rng.choice((1, 1, 1, 2, 3))):
            kind = rng.random()
            if kind < 0.15:                                   # the same entries again (another list)
                entries = list(previous)
            elif kind < 0.35 and previous:                    # most views shared with the last list
                entries = [e if rng.random() < 0.75 else rng.randrange(textures) for e in previous]
            elif kind < 0.50 and previous:                    # grown or shrunk
                size = max(0, min(CAPACITY, len(previous) + rng.randrange(-6, 7)))
                entries = (previous + random_entries(rng, textures, CAPACITY, 0.2))[:size]
            elif kind < 0.55:
                entries = None                                # no list
            else:
                size = rng.choice((0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 16, 24, 32, rng.randrange(CAPACITY + 1)))
                entries = random_entries(rng, textures, size, rng.choice((0.0, 0.0, 0.1, 0.3, 0.6, 1.0)))
            fixture.assign(0 if entries is None else fixture.new_list(entries))
            previous = entries or []
        if previous and rng.random() < 0.3:                   # a draw's own textures: the private list
            for _ in range(rng.choice((1, 2, 4))):
                fixture.overwrite(rng.randrange(min(CAPACITY, len(previous) + 4)), rng.randrange(textures))
        if fixture.lists > 400:
            fixture.lists = 0                                 # objects reused: none of the old ones is held
            fixture.assign(0)
            fixture.reset()
            previous = []
        fixture.apply(f"sequence step {n}")


def shapes(fixture):
    """A list of each shape applied after another list of `before` entries: (shape, instructions and context
    calls of the original and the patch)."""
    cases = []
    for size in (1, 2, 3, 4, 5, 6, 8, 12, 16):
        cases.append((f"{size} textures", list(range(size)), size))
        if size >= 2:
            cases.append((f"{size} textures, a 0 among them", [None if i == size // 2 else i for i in range(size + 1)],
                          size + 1))
        if size >= 3:
            cases.append((f"{size} textures, every other entry 0",
                          [None if i % 2 else i for i in range(2 * size - 1)], 2 * size - 1))
    cases += [("4 textures after a list of 16", list(range(4)), 16), ("1 texture after a list of 16", [0], 16),
              ("no list after a list of 16", None, 16)]
    rows = []
    for what, entries, before in cases:
        fixture.assign(0)
        fixture.reset()
        fixture.assign(fixture.new_list(list(range(100, 100 + before))))
        fixture.apply(what + ": the list before")
        fixture.assign(0 if entries is None else fixture.new_list(entries))
        rows.append((what, fixture.apply(what)))
    return rows


def check(original, built, cases):
    textures = 160
    fixture = Fixture(original, built, textures)
    assert fixture.stock.emu.mem_read(APPLY, 5).hex() == "538b5c2408", "not the original's apply"
    jump = fixture.linked.emu.mem_read(APPLY, 5)
    assert jump[0] == 0xE9, f"no jump at the patched apply: {jump.hex()}"
    rng = random.Random(410)
    sequences(fixture, rng, textures, cases)
    print(f"  ok  {fixture.applies} applies over random sequences: the same slots, handler, lists and registers; "
          f"instructions {fixture.steps[0]} original, {fixture.steps[1]} patched; context calls "
          f"{fixture.calls[0]} original, {fixture.calls[1]} patched")
    fixture.lists = 0
    fixture.assign(0)
    fixture.reset()
    print("  per apply: instructions (the context's own not counted) and context calls, original and patched")
    for what, (s, l, cs, cl) in shapes(fixture):
        print(f"    {what:40} {s:5} {l:5}   {cs:3} {cl:3}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("--patched", type=Path)
    parser.add_argument("--cases", type=int, default=6000)
    args = parser.parse_args()
    original = args.original.read_bytes()
    if args.patched:
        built = args.patched.read_bytes()
    else:
        section = Path(patch.default_bin("section")).read_bytes()
        late_join = Path(patch.late_join_bin()).read_bytes()
        built, _ = patch.build(original, "section", section, None, late_join)
    check(original, bytes(built), args.cases)


if __name__ == "__main__":
    main()
