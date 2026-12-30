#!/usr/bin/env python3
"""Run patch 136 (the Rust patch `animation_math`)
in the default build and the original exe, on the same inputs, and require
the same results.

    python check_animation_math_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are and the
game's own functions run whole, from their entry to a sentinel return:

- quaternion::quaternion(float3 angles) (0xED2E0; ESI the quaternion, the
  three angles on the stack, `ret 0Ch`): patch 299's code hook
  (quaternion_angles_026g.asm: the six sines and cosines of patch 136's
  `vostok::trig`, two angles at a time); 20000 angle triples (the animation's range, wider ones, 0, -0,
  multiples of pi, a NaN, huge ones), the four floats written compared bit
  for bit;
- quaternion::quaternion(axis, angle) (0x74290; ESI out, EDI the axis, the
  angle on the stack, `ret 4`) for 5000 angles.

Patches 560 and 561 retired the native knot search. check_poses_026g.py
and check_lexemes_026g.py call the Rust sampler through the actual entries.

The x87's sin and cos here are Unicorn's (QEMU's), not a CPU's: what
this shows is that the patched calls give what the original's give through
the same callers, both ways (fast or the game's own function). That the fast
answers are a real x87's is vostok::trig's tests (every float, on the CPU
they run on). The instructions each run took are printed.
"""
import math
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

QUATERNION_ANGLES, QUATERNION_AXIS = 0xED2E0, 0x74290
DATA, STACK, SENTINEL = 0x20000000, 0x21000000, 0x22000000
OUT, AXIS = DATA, DATA + 0x100
GAME = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_EBP: 0x22222222, UC_X86_REG_ESI: 0x33333333,
        UC_X86_REG_EDI: 0x44444444}
LIMIT = 20000
F = struct.Struct("<f")


def f32(x):
    return F.unpack(F.pack(x))[0]


def bits(x):
    return struct.unpack("<I", F.pack(x))[0]


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (DATA, STACK, SENTINEL):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        self.steps = 0
        emu.hook_add(UC_HOOK_CODE, self._step)

    def _step(self, *_):
        self.steps += 1

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at, n=4):
        return bytes(self.emu.mem_read(at, n))

    def call(self, start, regs, args):
        """`start` called with `regs` and the dwords `args` on the stack,
        run to its return: (returned, how far ESP moved, the registers it
        must keep); returned is False when it did not return in LIMIT
        instructions, the error's text when it faulted."""
        emu = self.emu
        sp = STACK + 0x80000 - 4 * (len(args) + 1)
        self.word(sp, SENTINEL)
        for i, a in enumerate(args):
            self.word(sp + 4 + 4 * i, a)
        for reg, value in {**GAME, **regs}.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_EAX, regs.get(UC_X86_REG_EAX, 0x77777777))
        emu.reg_write(UC_X86_REG_EDX, 0x55555555)
        emu.reg_write(UC_X86_REG_ECX, regs.get(UC_X86_REG_ECX, 0x66666666))
        try:
            emu.emu_start(start, SENTINEL, count=LIMIT)
        except UcError as error:
            return f"fault: {error}", None, None
        if emu.reg_read(UC_X86_REG_EIP) != SENTINEL:
            return False, None, None
        kept = {reg: emu.reg_read(reg) for reg in GAME if reg not in regs}
        return True, emu.reg_read(UC_X86_REG_ESP) - sp, kept


def angles_case(run, x, y, z):
    run.emu.mem_write(OUT, bytes(16))
    done, moved, kept = run.call(QUATERNION_ANGLES, {UC_X86_REG_ESI: OUT}, [bits(x), bits(y), bits(z)])
    return (done, moved, kept, run.read(OUT, 16))


def axis_case(run, axis, angle):
    run.emu.mem_write(OUT, bytes(16))
    run.emu.mem_write(AXIS, b"".join(F.pack(c) for c in axis))
    done, moved, kept = run.call(QUATERNION_AXIS, {UC_X86_REG_ESI: OUT, UC_X86_REG_EDI: AXIS}, [bits(angle)])
    return (done, moved, kept, run.read(OUT, 16), run.emu.reg_read(UC_X86_REG_EAX))


def angles(rng):
    pick = rng.random()
    if pick < 0.6:
        return f32(rng.uniform(-math.pi, math.pi))
    if pick < 0.8:
        return f32(rng.uniform(-200.0, 200.0))
    if pick < 0.85:
        return f32(rng.choice([-1, 1]) * rng.randint(1, 40) * math.pi / 2)
    if pick < 0.9:
        return f32(rng.uniform(-1e-5, 1e-5))
    return rng.choice([0.0, -0.0, 1e-30, -1e-30, float("nan"), 1e30, -1e30, 64.0, -64.0, 64.00001])


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Run(original), Run(bytes(built))
    rng = random.Random(134)
    failed = 0

    def check(what, count, make, case):
        nonlocal failed
        bad, steps = [], [0, 0]
        for _ in range(count):
            args = make()
            stock.steps = patched.steps = 0
            a, b = case(stock, *args), case(patched, *args)
            steps[0] += stock.steps
            steps[1] += patched.steps
            if a != b or a[0] is not True:
                bad.append((args, a, b))
        failed += bool(bad)
        print(f"  {'ok' if not bad else 'FAIL'}  {what}: {count} cases, {len(bad)} differ; "
              f"instructions {steps[0]} original, {steps[1]} patched")
        for args, a, b in bad[:5]:
            print(f"        {args}: original {a}, patched {b}")

    check("quaternion(angles) 0xED2E0, its six sin/cos", 20000,
          lambda: (angles(rng), angles(rng), angles(rng)), angles_case)

    def axis():
        v = [rng.uniform(-1, 1) for _ in range(3)]
        n = math.sqrt(sum(c * c for c in v)) or 1.0
        return [f32(c / n) for c in v], angles(rng)
    check("quaternion(axis, angle) 0x74290, its sin and cos", 5000, axis, axis_case)

    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
