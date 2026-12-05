#!/usr/bin/env python3
"""Run patch 296 (animation_layers_026g.asm, a code hook at
bone_matrices_computer::computed_local_bone_matrix 0x3B23A0) and the game's
own function in the default build, on the same poses, and require the same
bytes.

    python check_animation_layers_026g.py <original survarium.exe>

Requires Python `unicorn`. The default build is loaded twice: once as built,
once with the hook's nine bytes put back (push ebp / mov ebp,esp / sub
esp,108h), so both run the same evaluate_frame, mix functions and the
build's other patches (patch 136's sines and cosines among them) and only
the hook differs. computed_local_bone_matrix runs whole in both, from its
entry to a sentinel return, on made-up computers:

- 0 to 40 animations, each with its parameters (+30h the object: the
  computer's or another's, +54h the layer: one of the computer's or past
  them, +58h a mask), its weight (+68h: 0, -0, NaN of several payloads, a
  denormal, negative, large, or weights that sum to about 1, to exactly 1,
  to 0 or below), its time (+6Ch: inside, outside and on the knots) and its
  animation (+54h: a bone table and nine channels a track, 2 to 9 knots
  each, as evaluate_frame reads them);
- 1 to 5 layers, the bone's mask, the flag 0 or 1 (6 or 9 channels, the
  scales mixed or not), the overweight flag (+14h) set or clear before;
- each also with the MXCSR's FTZ and DAZ set.

The out matrix and scale (4Ch bytes), the computer's 18h bytes (the
overweight flag), EAX, EBX, ESI, EDI, EBP and how far ESP moved compared.
The instructions of the first 300 poses are printed.
"""
import math
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_MXCSR

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

LOCAL_MATRIX = 0x3B23A0
PROLOGUE = bytes.fromhex("558bec81ec08010000")      # push ebp / mov ebp,esp / sub esp,108h
DATA, STACK, SENTINEL = 0x20000000, 0x21000000, 0x23000000
COMPUTER, OUT, BONE, STATES, NODES, ANIMS = (DATA, DATA + 0x100, DATA + 0x200, DATA + 0x1000, DATA + 0x8000,
                                            DATA + 0x10000)
ANIM_SIZE = 0x2000
OBJECT, OTHER = 0x0BAD0B1E, 0x0DD0B1E5
GAME = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_EBP: 0x22222222, UC_X86_REG_ESI: 0x33333333,
        UC_X86_REG_EDI: 0x44444444}
KEPT = (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI)
LIMIT = 20_000_000
PLAIN, FLUSH = 0x1F80, 0x1F80 | 0x8040      # MXCSR: exceptions masked; with DAZ and FTZ
NANS = (0x7FC00000, 0xFFC00001, 0x7F800001, 0xFFBFFFFF)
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
        emu.mem_map(DATA, 0x200000, UC_PROT_ALL)
        emu.mem_map(STACK, 0x100000, UC_PROT_ALL)
        emu.mem_map(SENTINEL, 0x1000, UC_PROT_ALL)
        self.steps = 0
        self.counting = None

    def _step(self, *_):
        self.steps += 1

    def count(self, on):
        """Count the instructions of the next cases (slow under Unicorn) or not."""
        if on and self.counting is None:
            self.counting = self.emu.hook_add(UC_HOOK_CODE, self._step)
        elif not on and self.counting is not None:
            self.emu.hook_del(self.counting)
            self.counting = None

    def case(self, memory, args, mxcsr):
        emu = self.emu
        emu.mem_write(DATA, bytes(0x200000))
        for at, blob in memory:
            emu.mem_write(at, blob)
        emu.mem_write(OUT, b"\xAB" * 0x4C)
        sp = STACK + 0x80000 - 4 * (len(args) + 1)
        emu.mem_write(sp, struct.pack("<I", SENTINEL) + b"".join(struct.pack("<I", a) for a in args))
        for reg, value in {**GAME, UC_X86_REG_EAX: 0x77777777, UC_X86_REG_ECX: 0x66666666,
                           UC_X86_REG_EDX: 0x55555555}.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        emu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        self.steps = 0
        try:
            emu.emu_start(LOCAL_MATRIX, SENTINEL, count=LIMIT)
        except UcError as error:
            return f"fault: {error}"
        if emu.reg_read(UC_X86_REG_EIP) != SENTINEL:
            return "no end"
        return (tuple(emu.reg_read(r) for r in KEPT) + (emu.reg_read(UC_X86_REG_ESP) - sp,),
                bytes(emu.mem_read(OUT, 0x4C)), bytes(emu.mem_read(COMPUTER, 0x18)))


def channel(rng, at, offset):
    """A time_channel<float4> at `at`: {n, offset}; at `at` + offset n domains
    {c0, c1, c2, c3}, then n knots."""
    n = rng.choice([2, 2, 3, 4, 9])     # one knot: no domain to find, a search that never ends
    knots = sorted(f32(rng.uniform(0, 3)) for _ in range(n))
    if rng.random() < 0.1:
        knots = [knots[0]] * n
    domains = b"".join(struct.pack("<4f", *(f32(rng.uniform(-2, 2)) for _ in range(4))) for _ in range(n))
    return [(at, struct.pack("<II", n, offset)), (at + offset, domains + b"".join(F.pack(k) for k in knots))]


def animation(rng, at, bones):
    """An animation as computed_local_bone_transform reads it: [+0] the bone
    table's offset (its entry for a bone at +44h + 48h * bone: the track),
    [+14h] the tracks' offset (48h a track: nine channels of 8 bytes)."""
    tables, tracks = 0x40, 0x400
    memory = [(at, struct.pack("<I", tables)), (at + 0x14, struct.pack("<I", tracks))]
    count = rng.randrange(1, 4)
    for bone in range(bones):
        memory.append((at + tables + 0x48 * bone + 0x44, struct.pack("<I", rng.randrange(count))))
    for track in range(count):
        for c in range(9):
            place = at + tracks + 0x48 * track + 8 * c
            memory += channel(rng, place, 0x800 + 0x100 * (9 * track + c) - (tracks + 0x48 * track + 8 * c))
    return memory


def weight(rng):
    pick = rng.random()
    if pick < 0.08:
        return bits(rng.choice([0.0, -0.0]))
    if pick < 0.11:
        return rng.choice(NANS)
    if pick < 0.13:
        return rng.choice([1, 0x80000003, 0x00400000])       # denormals
    if pick < 0.18:
        return bits(f32(rng.uniform(-1, 0)))
    if pick < 0.2:
        return bits(rng.choice([3e38, -3e38, math.inf]))
    return bits(f32(rng.uniform(0, 1)))


def pose(rng):
    bones = 3
    n = rng.choice([0, 1, 2, 3, 4, 6, 8, 12, 20, 40])
    layers = rng.choice([1, 1, 2, 2, 3, 3, 4, 5])
    anims = [ANIMS + ANIM_SIZE * i for i in range(min(n, 6) or 1)]
    memory = []
    for at in anims:
        memory += animation(rng, at, bones)
    states, nodes = bytearray(0xB0 * n), bytearray(0x60 * n)
    weights = [weight(rng) for _ in range(n)]
    if n and rng.random() < 0.3:               # weights of the layers that sum to about 1, or exactly
        parts = [rng.random() for _ in range(n)]
        total = sum(parts) * rng.choice([1.0, 1.0, 1.000001, 0.99999, 1.5, 0.3])
        weights = [bits(f32(p / total)) for p in parts]
    for i in range(n):
        node = NODES + 0x60 * i
        struct.pack_into("<I", nodes, 0x60 * i + 0x30, OBJECT if rng.random() < 0.85 else OTHER)
        struct.pack_into("<I", nodes, 0x60 * i + 0x54,
                         rng.randrange(layers) if rng.random() < 0.95 else layers + rng.randrange(2))
        struct.pack_into("<I", nodes, 0x60 * i + 0x58, rng.choice([1, 2, 4, 5, 7, 0xFFFFFFFF, 0, 8]))
        time = rng.choice([f32(rng.uniform(-0.01, 0.11)), 0.0, f32(rng.uniform(0, 0.2))])
        struct.pack_into("<IIII", states, 0xB0 * i + 0x54, rng.choice(anims), 0, 0, 0)
        struct.pack_into("<II", states, 0xB0 * i + 0x68, weights[i], bits(time))
        struct.pack_into("<I", states, 0xB0 * i + 0xA8, node)
    computer = struct.pack("<IIIIIB3x", OBJECT, 0x5E1E7011, STATES, n, layers, rng.choice([0, 0, 0, 1]))
    bone = struct.pack("<20xI", rng.randrange(bones))
    memory += [(COMPUTER, computer), (BONE, bone), (STATES, bytes(states)), (NODES, bytes(nodes))]
    args = [COMPUTER, OUT, BONE, rng.choice([1, 2, 4, 7, 0xFFFFFFFF, 3]),
            rng.choice([0, 1, 0x100, 0xFFFFFF01])]  # the flag: its low byte counts
    return memory, args


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    built = bytes(built)
    patched = Run(built)
    stock = Run(built)
    stock.emu.mem_write(LOCAL_MATRIX, PROLOGUE)
    assert bytes(patched.emu.mem_read(LOCAL_MATRIX, 9)) != PROLOGUE, "the hook is not installed"
    assert bytes(Run(original).emu.mem_read(LOCAL_MATRIX, 9)) == PROLOGUE
    rng = random.Random(296)
    bad, steps, reached = [], [0, 0], 0
    count, counted = 6000, 300
    for i in range(count):
        stock.count(i < counted)
        patched.count(i < counted)
        memory, args = pose(rng)
        mxcsr = FLUSH if i % 4 == 3 else PLAIN
        a = stock.case(memory, args, mxcsr)
        steps[0] += stock.steps
        b = patched.case(memory, args, mxcsr)
        steps[1] += patched.steps
        if a != b or isinstance(a, str):
            bad.append((i, args, a, b))
        elif a[1] != b"\xAB" * 0x4C:
            reached += 1
    print(f"  {'ok' if not bad else 'FAIL'}  computed_local_bone_matrix 0x3B23A0: {count} poses, "
          f"{len(bad)} differ ({reached} wrote the matrix); instructions of the first {counted}: {steps[0]} "
          f"original, {steps[1]} patched")
    for args in bad[:5]:
        print(f"        {args}")
    if bad:
        sys.exit("the check failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
