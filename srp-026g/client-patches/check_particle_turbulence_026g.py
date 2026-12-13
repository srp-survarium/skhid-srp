#!/usr/bin/env python3
"""Run patch 297 (the Rust patch `particle_turbulence`) in the default build
and the original exe, on the same inputs, and require the same results.

    python check_particle_turbulence_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are; the
game's own functions run whole, from their entry to a sentinel return:

- particle_action_turbulence::update (0x36B5D0; ECX the action, the emitter
  instance, the particle and the time delta on the stack, `ret 0Ch`) in the
  original, and the slot 4 (+10h) of the patch's copy of the action's
  vtable (`particle_turbulence_methods_vtable`) in the build, through the
  native dispatch the emitter's tick makes (thiscall): 60000 made-up actions
  and particles (box and sphere domains of a size under 1e-7 on one side,
  the path the patch works out itself; real domains, other domain types,
  both noise kinds, 0 to 6 octaves, ratios of 0, under 1e-7, NaN; lifetimes
  inside and past a duration, none, negative, NaN; any seed), the noise's
  gradients made-up, made by the game (guards set) or not yet (the first
  call makes them), the x87 at precision 24 (the render thread's) and in a
  twentieth of the cases 53, the MXCSR with and without FTZ and DAZ
  (the patch then hands the particle to the game's update): the particle's
  bytes, the action's, the gradients, the guards, initNoise's seed, ESP and
  the kept registers compared;
- the two construction sites (construct_action 0x365776 and
  create_action_by_index 0x3728D8): a turbulence the game made takes the
  copy in the build (its vtable word the copy's, the methods it calls next
  the same), the game's own in the original.

The x87's fsin here is Unicorn's (QEMU's), not a CPU's: what this shows is
that the patched update gives what the original gives, both ways (ours or
the game's own). That the sine times its ratio is a real x87's is
vostok::trig's tests; that the normalize at precision 24 and the floor are,
particle_turbulence's tests (on the CPU they run on).
"""
import math
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE, UC_HOOK_BLOCK
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_MXCSR, \
    UC_X86_REG_FPCW

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

UPDATE, METHODS, SLOT = 0x36B5D0, 0xA20B5C, 0x10
MADE_CONFIG, MADE_CONFIG_NEXT = 0x365776, 0x36577B
MADE_BINARY, MADE_BINARY_RET = 0x3728C6, 0x3728E5
LATTICE, LATTICE_SIZE = 0x1F1BB3C, 0x7FC
GUARDS = (0x2261A30, 0x10)          # the two sums' guards (+0Ch, +4h) and their statics
SEED = 0xAA48F8                     # initNoise's LCG seed
DATA, STACK, SENTINEL, STUBS = 0x20000000, 0x21000000, 0x22000000, 0x23000000
ACTION, PARTICLE, INSTANCE, FRAME = DATA, DATA + 0x400, DATA + 0x800, DATA + 0xC00
IMPORTS = {0x8701B4: ("GetEnvironmentVariableA", 12), 0x870118: ("GetCurrentThreadId", 0)}
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP)
LIMIT = 5_000_000
F = struct.Struct("<f")


def f32(x):
    return F.unpack(F.pack(x))[0]


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (DATA, STACK, SENTINEL, STUBS):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        self.stubs = {}
        for i, (slot, (name, pops)) in enumerate(IMPORTS.items()):
            emu.mem_write(STUBS + 0x10 * i, b"\xCC")
            self.stubs[STUBS + 0x10 * i] = (name, pops)
            self.word(slot, STUBS + 0x10 * i)
        self.steps = self.native = 0
        emu.hook_add(UC_HOOK_CODE, self.step, begin=STUBS, end=STUBS + 0xFF)
        emu.hook_add(UC_HOOK_CODE, self.entered, begin=UPDATE, end=UPDATE)
        emu.hook_add(UC_HOOK_BLOCK, self.block)

    def entered(self, *_):
        self.native += 1

    def block(self, *_):
        self.steps += 1

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def dword(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def read(self, at, n):
        return bytes(self.emu.mem_read(at, n))

    def step(self, emu, address, size, _):
        stub = self.stubs.get(address)
        if stub is None:
            return
        name, pops = stub
        sp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, 1 if name == "GetCurrentThreadId" else 0)   # the variable unset
        emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        emu.reg_write(UC_X86_REG_EIP, self.dword(sp))

    def call(self, start, stop, regs, args, control=0x07F, mxcsr=0x9FC0):
        """`start` with `regs` and the dwords `args` on the stack, to `stop`: (how far ESP moved,
        the kept registers), or the error's text."""
        emu = self.emu
        sp = STACK + 0x80000 - 4 * (len(args) + 1)
        emu.mem_write(sp, struct.pack(f"<{len(args) + 1}I", SENTINEL, *args))
        for i, reg in enumerate((UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX) + KEPT):
            emu.reg_write(reg, regs.get(reg, 0x11111111 * (i + 1)))
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_FPCW, control)
        emu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        try:
            emu.emu_start(start, stop, count=LIMIT)
        except UcError as error:
            return f"fault: {error} at {emu.reg_read(UC_X86_REG_EIP):#x}"
        if emu.reg_read(UC_X86_REG_EIP) != stop:
            return f"stopped at {emu.reg_read(UC_X86_REG_EIP):#x}"
        return emu.reg_read(UC_X86_REG_ESP) - sp, tuple(emu.reg_read(r) for r in KEPT if r not in regs)


def floats(*values):
    return b"".join(F.pack(v) for v in values)


def odd(rng):
    """A float of the kinds the fields can hold, now and then an odd one."""
    r = rng.random()
    if r < 0.02:
        return math.nan
    if r < 0.04:
        return rng.choice((0.0, -0.0, 1e-8, -1e-8, 1e30, math.inf, 1e-40, -3e-39))
    return None


def make_case(rng):
    action = bytearray(rng.getrandbits(8) for _ in range(0x128))
    size = [rng.uniform(0.5, 5.0) for _ in range(3)]
    kind = rng.random()
    if kind < 0.75:                                   # a domain of no size: the patch's own path
        domain_type = rng.choice((4, 5))
        size[rng.randrange(3)] = rng.choice((0.0, -0.0, 1e-8, -9e-8))
        radius = rng.choice((0.0, 5e-8, -1e-9))
    elif kind < 0.9:                                  # a real domain: the game's own
        domain_type, radius = rng.choice((4, 5)), rng.uniform(0.5, 50.0)
    else:
        domain_type, radius = rng.choice((0, 1, 2, 3, 6, 7, 10, 200)), 0.0
    values = [rng.uniform(0, 3), rng.uniform(-1, 1), rng.uniform(-0.5, 1.5), rng.uniform(0.05, 8.0)]
    values = [o if (o := odd(rng)) is not None else v for v in values]
    struct.pack_into("<4f", action, 0x18, *values)
    struct.pack_into("<I", action, 0x28, rng.choice((0, 1, 1, 2, 2, 3, 4, 6)))
    ratios = [rng.choice((rng.uniform(-2, 2), rng.uniform(-2, 2), 0.0, 1e-8, odd(rng) or 0.7)) for _ in range(3)]
    struct.pack_into("<3f", action, 0x2C, *ratios)
    struct.pack_into("<3f", action, 0x38 + 0xCC, *size)
    struct.pack_into("<f", action, 0x38 + 0xDC, radius)
    action[0x38 + 0xE6] = domain_type
    struct.pack_into("<I", action, 0x120, rng.choice((0, 0, 1, 1, 2)))
    particle = bytearray(rng.getrandbits(8) for _ in range(0x180))
    lifetime = rng.choice((rng.uniform(0, 10), rng.uniform(0, 10), rng.uniform(0, 1e4), -rng.uniform(0, 3),
                           odd(rng) or 0.25))
    duration = rng.choice((0.0, rng.uniform(0.001, 5), 0.0005, -1.0, rng.uniform(1, 20)))
    struct.pack_into("<3f", particle, 0x2C, *(odd(rng) or rng.uniform(-200, 200) for _ in range(3)))
    struct.pack_into("<f", particle, 0xCC, rng.choice((0.0, 2.0, 0.0005)))
    struct.pack_into("<2f", particle, 0x150, lifetime, duration)
    struct.pack_into("<I", particle, 0x174, rng.getrandbits(32))
    instance = bytes(rng.getrandbits(8) for _ in range(0x40))
    lattice = floats(*(f32(rng.uniform(-1, 1)) for _ in range(LATTICE_SIZE // 4)))
    guards = bytes(16) if rng.random() < 0.125 else b"\x01\0\0\0" * 4
    seed = rng.getrandbits(32)
    delta = rng.choice((rng.uniform(0, 0.1), 0.016, 0.0))
    control = 0x27F if rng.random() < 0.05 else 0x07F
    mxcsr = 0x1F80 if rng.random() < 0.3 else 0x9FC0
    return bytes(action), bytes(particle), instance, lattice, guards, seed, delta, control, mxcsr


def update_case(run, entry, methods, case):
    action, particle, instance, lattice, guards, seed, delta, control, mxcsr = case
    emu = run.emu
    emu.mem_write(ACTION, action)
    run.word(ACTION, methods)
    emu.mem_write(PARTICLE, particle)
    emu.mem_write(INSTANCE, instance)
    emu.mem_write(LATTICE, lattice)
    emu.mem_write(GUARDS[0], guards)
    run.word(SEED, seed)
    result = run.call(entry, SENTINEL, {UC_X86_REG_ECX: ACTION},
                      (INSTANCE, PARTICLE, struct.unpack("<I", F.pack(delta))[0]), control, mxcsr)
    return (result, run.read(PARTICLE, 0x180), run.read(ACTION + 4, 0x124), run.read(INSTANCE, 0x40),
            run.read(LATTICE, LATTICE_SIZE), run.read(GUARDS[0], GUARDS[1]), run.dword(SEED))


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    copy = base.arena().symbols["particle_turbulence_methods_vtable"] + 4     # its RTTI word first
    stock, patched = Run(original), Run(bytes(built))
    entry = patched.dword(copy + SLOT)
    failed = 0
    if stock.dword(METHODS + SLOT) != UPDATE or not (base.ARENA_VA <= entry < base.ARENA_VA + base.ARENA_LIMIT) \
            or patched.read(copy - 4, 4) != stock.read(METHODS - 4, 4):
        sys.exit("FAIL: the copy's update slot is not the patch's entry, or its RTTI not the game's")
    others = [i for i in range(15) if i != 4 and patched.dword(copy + 4 * i) != stock.dword(METHODS + 4 * i)]
    print(f"  {'ok' if not others else 'FAIL'}  the copy: the game's 15 methods but update ({entry:#x}), its RTTI")
    failed += bool(others)

    rng = random.Random(297)
    bad, steps, moved = [], [0, 0], 0
    for _ in range(60000):
        case = make_case(rng)
        stock.steps = patched.steps = 0
        a = update_case(stock, UPDATE, METHODS, case)
        b = update_case(patched, entry, copy, case)
        steps[0] += stock.steps
        steps[1] += patched.steps
        moved += a[1] != case[1]
        if a != b or not isinstance(a[0], tuple) or a[0][0] != 16:
            bad.append((case, a, b))
    failed += bool(bad)
    print(f"  {'ok' if not bad else 'FAIL'}  update through the emitter tick's thiscall dispatch: 60000 cases ({moved} particles moved; the patch handed "
          f"{patched.native} to the game's update), {len(bad)} differ; "
          f"basic blocks run {steps[0]} original, {steps[1]} patched")
    for case, a, b in bad[:5]:
        diff = [i for i in range(len(a)) if a[i] != b[i]]
        print(f"        fields {diff}: original {a[0]} {a[1][0x2C:0x38].hex()}, patched {b[0]} {b[1][0x2C:0x38].hex()}"
              f"; action {case[0][0x18:0x38].hex()} domain {case[0][0x38 + 0xE6]} control {case[7]:#x}")

    def made(run, start, stop, regs, _):
        run.word(ACTION, METHODS)
        result = run.call(start, stop, regs, ())
        return result if isinstance(result, str) else (run.dword(ACTION), run.emu.reg_read(UC_X86_REG_EDX))

    a = made(stock, MADE_CONFIG, MADE_CONFIG_NEXT, {UC_X86_REG_EBX: ACTION, UC_X86_REG_EBP: FRAME}, METHODS)
    b = made(patched, MADE_CONFIG, MADE_CONFIG_NEXT, {UC_X86_REG_EBX: ACTION, UC_X86_REG_EBP: FRAME}, copy)
    good = a == (METHODS, METHODS) and b == (copy, copy)
    failed += not good
    print(f"  {'ok' if good else 'FAIL'}  construct_action's turbulence takes the copy: original {a}, patched {b}")
    cursor = FRAME + 0x100
    for run in (stock, patched):
        run.word(cursor, ACTION)
        run.word(cursor + 4, 0x1000)
    a = made(stock, MADE_BINARY, MADE_BINARY_RET, {UC_X86_REG_ESI: cursor, UC_X86_REG_ECX: 0}, METHODS)
    b = made(patched, MADE_BINARY, MADE_BINARY_RET, {UC_X86_REG_ESI: cursor, UC_X86_REG_ECX: 0}, copy)
    good = a == (METHODS, a[1]) and b == (copy, b[1]) and stock.read(cursor, 8) == patched.read(cursor, 8)
    failed += not good
    print(f"  {'ok' if good else 'FAIL'}  create_action_by_index's turbulence takes the copy: original {a}, patched {b}")
    if failed:
        sys.exit(1)
    print("all checks passed")


if __name__ == "__main__":
    main()
