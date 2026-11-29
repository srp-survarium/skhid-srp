#!/usr/bin/env python3
"""Run patch 226 (the Rust patch `locator_names`, locator_names_026g.asm)
beside the original on the IK solver's locator names.

    python check_locator_names_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the
original's and the default build's, and each runs the game's own code:

- fixed_string<32>::createf (0x20B410; EAX the string, the format and its
  argument on the stack, cdecl) on the sixteen names set_weapon_locators
  makes and 3000 seeded cases: "%s" and texts of every length around the
  32 bytes, empty ones, a '%' in the text ("%%", "%d", "%s"), formats not
  "%s" first, a null argument. The CRT's _vsnprintf_s (0x420EF7, which
  appendf_va_list 0xE45D0 calls) is a model: "%s" and "%%" formatted, -1
  when the output does not fit its count. Both must leave the same string
  {begin, end, capacity} and bytes up to its NUL, the same EAX, EBX, ESI, EDI,
  EBP and ESP; the patch calls the CRT only where the original's output is
  not "%s" and text in 31 bytes. An output past 31 bytes faults in both (the
  CRT's -1 makes appendf copy towards the end of memory: the game's own
  crash, the patch's call of the original);
- hand_to_weapon_ik_solver::set_weapon_locators (0x392AE0, `ret 8`: the
  solver, the weapon's model instance) whole, the model's get_locator
  (vtable +24h, thiscall, `ret 8`) a stub that records the names asked and
  finds some of them: the same names asked in the same order, the same
  solver records (2 x 33Ch bytes).

Prints the instructions of each.
"""
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

CREATEF, SET_WEAPON_LOCATORS, VSNPRINTF_S = 0x20B410, 0x392AE0, 0x420EF7
FORMATS = (0xA23544, 0xA2354C, 0xA23558, 0xA23568)      # "%s_idle", "%s_reload", "%s_reload_pivot", "%s_lobby"
HANDS = (0xA21108, 0xA210FC)                            # "LeftHand", "RightHand"
STUBS, OBJ, TEXT, STACK = 0x30000000, 0x30100000, 0x30200000, 0x37000000
RETURN, GET_LOCATOR = STUBS, STUBS + 0x10
STRING, SOLVER, MODEL, VTABLE = OBJ, OBJ + 0x1000, OBJ + 0x3000, OBJ + 0x3100
RECORD = 0x64                       # model_locator_item
GAME = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_EBP: 0x22222222, UC_X86_REG_ESI: 0x33333333,
        UC_X86_REG_EDI: 0x44444444}
KEPT = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)


class Machine:
    """One exe loaded, the CRT's _vsnprintf_s and a model's get_locator as stubs."""

    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((STUBS, 0x1000), (OBJ, 0x10000), (TEXT, 0x10000), (STACK, 0x100000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(RETURN, b"\xf4")
        emu.mem_write(GET_LOCATOR, b"\xc2\x08\x00")
        emu.hook_add(UC_HOOK_CODE, self.model, begin=VSNPRINTF_S, end=VSNPRINTF_S)
        emu.hook_add(UC_HOOK_CODE, self.model, begin=GET_LOCATOR, end=GET_LOCATOR)
        emu.hook_add(UC_HOOK_CODE, self.count)
        self.found = {}

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def text(self, at):
        out = b""
        while True:
            b = bytes(self.emu.mem_read(at + len(out), 1))
            if b == b"\0":
                return out
            out += b

    def count(self, _emu, _address, _size, _data):
        self.steps += 1

    def model(self, emu, address, _size, _data):
        sp = emu.reg_read(UC_X86_REG_ESP)
        if address == VSNPRINTF_S:          # (buffer, size, count, format, va_list), cdecl
            buffer, size, count, fmt, va = (self.read(sp + 4 + 4 * i) for i in range(5))
            out, f, k = b"", self.text(fmt), 0
            i = 0
            while i < len(f):
                if f[i:i + 2] == b"%s":
                    arg = self.read(va + 4 * k)
                    out += b"(null)" if arg == 0 else self.text(arg)
                    k += 1
                    i += 2
                elif f[i:i + 2] == b"%%":
                    out += b"%"
                    i += 2
                elif f[i:i + 1] == b"%":
                    raise AssertionError(f"format {f!r}: only %s and %% are modelled")
                else:
                    out += f[i:i + 1]
                    i += 1
            self.calls.append(("vsnprintf", f, out))
            if len(out) >= min(size, count):
                emu.mem_write(buffer, b"\0")
                result = 0xFFFFFFFF
            else:
                emu.mem_write(buffer, out + b"\0")
                result = len(out)
            emu.reg_write(UC_X86_REG_EAX, result)
            emu.reg_write(UC_X86_REG_EIP, self.read(sp))
            emu.reg_write(UC_X86_REG_ESP, sp + 4)
        elif address == GET_LOCATOR:        # thiscall (name, record), ret 8: true when found
            name, record = self.read(sp + 4), self.read(sp + 8)
            name = self.text(name)
            self.calls.append(("get_locator", name, record - SOLVER))
            index = self.found.get(name)
            if index is not None:
                emu.mem_write(record, bytes((index * 7 + j) & 0xFF for j in range(RECORD)))
            emu.reg_write(UC_X86_REG_EAX, int(index is not None))

    def start(self, at, sp, until):
        for reg, value in GAME.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        self.calls, self.steps = [], 0
        self.emu.emu_start(at, until, count=1_000_000)
        assert self.emu.reg_read(UC_X86_REG_EIP) == RETURN, "did not return"

    def createf(self, fmt, arg):
        """createf(fmt, arg): the string's header (relative), its bytes to the NUL, the kept registers, the
        CRT's calls."""
        emu = self.emu
        emu.mem_write(TEXT, fmt + b"\0")
        argument = 0
        if arg is not None:
            argument = TEXT + 0x1000
            emu.mem_write(argument, arg + b"\0")
        emu.mem_write(STRING, bytes(random.Random(len(fmt)).getrandbits(8) for _ in range(0x2C)))
        sp = STACK + 0xF0000 - 12
        emu.mem_write(sp, struct.pack("<3I", RETURN, TEXT, argument))
        emu.reg_write(UC_X86_REG_EAX, STRING)
        try:
            self.start(CREATEF, sp, RETURN)
        except UcError:
            return "fault", self.calls          # the CRT's -1: appendf copies to the end of memory
        begin, end, cap = (self.read(STRING + 4 * i) for i in range(3))
        return ((begin - STRING, end - STRING, cap - STRING), self.text(begin),
                tuple(emu.reg_read(r) for r in KEPT), self.calls)

    def set_weapon_locators(self, found):
        emu = self.emu
        self.found = found
        self.word(MODEL, VTABLE)            # again: a faulting createf's copy runs over these
        self.word(VTABLE + 0x24, GET_LOCATOR)
        emu.mem_write(SOLVER, bytes(0x33C * 2))
        sp = STACK + 0xF0000 - 12
        emu.mem_write(sp, struct.pack("<3I", RETURN, SOLVER, MODEL))
        self.start(SET_WEAPON_LOCATORS, sp, RETURN)
        return (bytes(emu.mem_read(SOLVER, 0x33C * 2)), tuple(emu.reg_read(r) for r in KEPT[1:]),
                [c for c in self.calls if c[0] == "get_locator"])


def cases(rng, stock):
    """(format, argument) pairs: the game's sixteen, then made-up ones."""
    for hand in HANDS:
        for fmt in FORMATS:
            yield stock.text(fmt), stock.text(hand)
    letters = b"abcLeftHand_RightHand0123 ."
    for _ in range(3000):
        arg = bytes(rng.choice(letters) for _ in range(rng.choice((0, 1, 8, 9, rng.randrange(0, 40)))))
        text = bytes(rng.choice(letters) for _ in range(rng.choice((0, 5, rng.randrange(0, 40)))))
        if rng.random() < .1:
            at = rng.randrange(len(text) + 1)
            text = text[:at] + rng.choice((b"%%", b"%s")) + text[at:]
        fmt = b"%s" + text
        if rng.random() < .05:
            fmt = rng.choice((b"", b"%%", b"s%s", b"%%s")) + text
        yield fmt, (None if rng.random() < .02 else arg)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Machine(original), Machine(bytes(built))
    rng = random.Random(226)
    failed, bad, steps, fast, faults = 0, [], [0, 0], 0, 0
    for fmt, arg in cases(rng, stock):
        a, b = stock.createf(fmt, arg), patched.createf(fmt, arg)
        if a[0] == "fault" or b[0] == "fault":
            faults += 1
            if a != b:
                bad.append((fmt, arg, a, b))
            continue
        fast += not b[3]
        steps[0] += stock.steps
        steps[1] += patched.steps
        if a[:3] != b[:3] or (b[3] and b[3] != a[3]):
            bad.append((fmt, arg, a, b))
    failed += bool(bad)
    print(f"  {'ok' if not bad else 'FAIL'}  createf: 3016 cases ({fast} without the CRT, {faults} past 31 bytes "
          f"where both fault), {len(bad)} differ; "
          f"instructions of the others {steps[0]} original (the CRT a model), {steps[1]} patched")
    for fmt, arg, a, b in bad[:5]:
        print(f"        {fmt!r} {arg!r}: original {a}, patched {b}")
    names = [stock.text(f).replace(b"%s", stock.text(h)) for h in HANDS for f in FORMATS]
    bad, steps = [], [0, 0]
    for n in range(200):
        found = {name: i for i, name in enumerate(names) if rng.random() < (.9 if n % 2 else .5)}
        a, b = stock.set_weapon_locators(found), patched.set_weapon_locators(found)
        steps[0] += stock.steps
        steps[1] += patched.steps
        if a != b:
            bad.append((n, a[2], b[2]))
    failed += bool(bad)
    print(f"  {'ok' if not bad else 'FAIL'}  set_weapon_locators: 200 models, {len(bad)} differ; instructions "
          f"{steps[0]} original (the CRT a model), {steps[1]} patched")
    for n, a, b in bad[:3]:
        print(f"        model {n}: original {a}, patched {b}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
