#!/usr/bin/env python3
"""Run patch 237 (the Rust patch `matrix_setup`, matrix_setup_026g.asm)
beside the original on made-up matrices.

    python check_matrix_setup_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the
original's and the default build's, and each runs the game's own code:

- transpose (0x58B70), 3000 seeded cases: floats of every kind (normal,
  huge, tiny, denormal, zero, infinite, NaN with payloads), the result apart
  from the source, the same, or over it at offsets of 4 to 60 bytes either
  way; every register given made-up values. Both must leave the same memory
  (source and result), EAX..EBP, ESP and XMM0..7, and return to the caller.
- set_w (0x149D10), 2000 seeded cases on a made-up renderer context and
  backend: the world, view and projection matrices of those floats (now and
  then singular, so try_invert fails, and the world matrix the context's own
  m_w), the constants' bindings bound or not, their buffers' shadows
  (patch 134's set_memory in the build, the original's in the original).
  Both must leave the same context, backend and shadows, EBX, ESI, EDI, EBP
  and ESP (EAX, ECX and EDX too: the last constant set's), and return.
  XMM0..7 are not compared: the original leaves the values its callees
  worked with in all eight (multiply_affine and mul4x4 use every one), so no
  caller keeps one across set_w.

Prints the instructions each takes (Unicorn's count).
"""
import os
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_XMM0,
                               UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3, UC_X86_REG_XMM4,
                               UC_X86_REG_XMM5, UC_X86_REG_XMM6, UC_X86_REG_XMM7)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

TRANSPOSE, SET_W = 0x58B70, 0x149D10
SITES = {TRANSPOSE: "matrix_setup_transpose", SET_W: "matrix_setup_set_w"}
BACKEND_REF = 0x2260490             # backend::ref()
STUBS, OBJ, STACK = 0x30000000, 0x30100000, 0x37000000
RETURN = STUBS                      # the made-up caller: a hlt the run stops at
MATRICES = OBJ                      # transpose's source and result
CONTEXT = OBJ + 0x1000              # the renderer context (0x5500 bytes and more)
BACKEND = OBJ + 0x8000              # the backend (0x2A40 bytes and more)
TABLES = OBJ + 0xC000               # the constant handlers' buffer tables
BINDINGS = OBJ + 0xD000             # the constants' bindings
BUFFERS = OBJ + 0xE000              # shader_constant_buffer objects (0x68 bytes)
SHADOWS = OBJ + 0x10000             # their shadows (patch 134's block: 2 x size + 16)
WORLD = OBJ + 0x18000               # set_w's matrix when it is not the context's
CONTEXT_SIZE, BACKEND_SIZE = 0x5600, 0x2A40
CTX_W, CTX_V, CTX_P = 0x4D98, 0x4E18, 0x4F58
BINDING_FIELDS = (0x54C4, 0x54E4, 0x54D4, 0x54DC)   # m_c_w, m_c_wv_inv, m_c_wv, m_c_wvp
VS_SHADER, PS_SHADER = 0x2A38, 0x2A3C   # the backend's bound shaders, compared with a binding's
VS_HANDLER, PS_HANDLER = 0x1AC, 0x16E4  # the vertex constants' handler (its +8 the tables), the pixel's table
BUFFER_SIZE = 0x200
GPRS = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP, UC_X86_REG_ESP)
GPR_NAMES = ("eax", "ecx", "edx", "ebx", "esi", "edi", "ebp", "esp")
XMMS = (UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3, UC_X86_REG_XMM4, UC_X86_REG_XMM5,
        UC_X86_REG_XMM6, UC_X86_REG_XMM7)


class Machine:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((STUBS, 0x1000), (OBJ, 0x20000), (STACK, 0x10000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(RETURN, b"\xf4")
        self.steps = 0
        emu.hook_add(UC_HOOK_CODE, self.count)

    def count(self, _emu, _address, _size, _data):
        self.steps += 1

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def call(self, start, regs, args=(), xmm=None):
        emu = self.emu
        sp = STACK + 0xF000
        for value in reversed((RETURN,) + tuple(args)):
            sp -= 4
            self.word(sp, value)
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        for reg, value in (xmm or {}).items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        self.steps = 0
        emu.emu_start(start, RETURN, count=1_000_000)
        if emu.reg_read(UC_X86_REG_EIP) != RETURN:
            raise RuntimeError(f"{start:#x} did not return (at {emu.reg_read(UC_X86_REG_EIP):#x})")
        return self.steps

    def gprs(self):
        return [self.emu.reg_read(r) for r in GPRS]

    def xmms(self):
        return [self.emu.reg_read(r) for r in XMMS]


def a_float(rng):
    kind = rng.randrange(10)
    if kind < 4:
        return struct.pack("<f", rng.uniform(-100, 100))
    if kind == 4:
        return struct.pack("<f", rng.choice([0.0, -0.0, 1.0, -1.0, 1e30, -1e-30, float("inf"), float("-inf")]))
    if kind == 5:
        return struct.pack("<I", rng.getrandbits(23) | rng.choice([0, 0x80000000]))            # denormal
    if kind == 6:
        return struct.pack("<I", 0x7F800000 | rng.getrandbits(23) | 1 | rng.choice([0, 0x80000000]))  # NaN
    return struct.pack("<I", rng.getrandbits(32))


def a_matrix(rng, singular=False):
    m = bytearray(b"".join(a_float(rng) for _ in range(16)))
    if rng.randrange(3) == 0:   # an ordinary affine transform: a rotation-like 3x3, a translation, w 0 0 0 1
        for i in range(16):
            m[i * 4:i * 4 + 4] = struct.pack("<f", rng.uniform(-2, 2) if i % 4 != 3 else float(i == 15))
    if singular:
        m[16:32] = m[0:16] * 1      # two rows the same
    return bytes(m)


def compare(name, n, stock, built, failed):
    if stock != built and failed < 10:
        print(f"  FAIL  {name} case {n}: {stock!r:.300} != {built!r:.300}")
    return failed + (stock != built)


def check_transpose(stock, patched, rng):
    failed, steps = 0, [0, 0]
    for n in range(3000):
        source = MATRICES + 0x100
        result = rng.choice([MATRICES + 0x400, source, source + rng.choice([4, 8, 12, 16, 20, 32, 48, 60]),
                             source - rng.choice([4, 8, 16, 28, 32, 60])])
        memory = b"".join(a_float(rng) for _ in range(0x600 // 4))
        regs = {r: rng.getrandbits(32) for r in GPRS[2:7]}
        regs.update({UC_X86_REG_ECX: source, UC_X86_REG_EAX: result})
        xmm = {r: rng.getrandbits(128) for r in XMMS}
        out = []
        for i, m in enumerate((stock, patched)):
            m.emu.mem_write(MATRICES, memory)
            steps[i] += m.call(TRANSPOSE, regs, xmm=xmm)
            out.append((bytes(m.emu.mem_read(MATRICES, 0x600)), m.gprs(), m.xmms()))
        failed = compare("transpose", n, out[0], out[1], failed)
    print(f"  {'ok' if not failed else 'FAIL'}  transpose, 3000 cases (result apart, the same or over the "
          f"source): memory, EAX..ESP and XMM0..7 the original's; instructions {steps[0] // 3000} -> "
          f"{steps[1] // 3000} a call")
    return failed


def set_w_world(m, rng, singular):
    """A context, a backend and their constants; the matrix set_w is given."""
    m.emu.mem_write(CONTEXT, bytes(rng.getrandbits(8) for _ in range(CONTEXT_SIZE)))
    m.emu.mem_write(BACKEND, bytes(rng.getrandbits(8) for _ in range(BACKEND_SIZE)))
    m.word(BACKEND_REF, BACKEND)
    m.word(BACKEND + VS_SHADER, 0x1111)
    m.word(BACKEND + PS_SHADER, 0x2222)
    m.word(BACKEND + VS_HANDLER + 8, TABLES)            # the vertex handler's tables
    m.word(TABLES + 0x310, TABLES + 0x400)
    m.word(BACKEND + PS_HANDLER, TABLES + 0x800)        # the pixel table
    m.word(TABLES + 0x800 + 0x310, TABLES + 0xC00)
    for i in range(4):
        buffer = BUFFERS + i * 0x80
        m.word(TABLES + 0x400 + i * 4, buffer)
        m.word(TABLES + 0xC00 + i * 4, buffer)
        m.word(buffer + 0x58, SHADOWS + i * (2 * BUFFER_SIZE + 16 + 0x30))
        m.word(buffer + 0x5C, BUFFER_SIZE)
    m.emu.mem_write(SHADOWS, bytes(rng.getrandbits(8) for _ in range(4 * (2 * BUFFER_SIZE + 16 + 0x30))))
    for i, field in enumerate(BINDING_FIELDS):
        binding = BINDINGS + i * 0x40
        m.word(CONTEXT + field, binding)
        vs_bound, ps_bound = rng.random() < 0.8, rng.random() < 0.8
        m.word(binding + 0x24, 0x1111 if vs_bound else 0x3333)
        m.emu.mem_write(binding + 0x08, struct.pack("<HHHH", rng.choice([16, 48, 64]), 0, rng.choice([0, 1, 2, 3, 0xFFFF]), i * 64))
        m.word(binding + 0x28, 0x2222 if ps_bound else 0x4444)
        m.emu.mem_write(binding + 0x10, struct.pack("<HHHH", rng.choice([16, 48, 64]), 0, rng.choice([0, 1, 2, 3, 0xFFFF]), i * 64 + 0x100))
    for at in (CTX_V, CTX_P):
        m.emu.mem_write(CONTEXT + at, a_matrix(rng))
    m.emu.mem_write(WORLD, a_matrix(rng, singular))


def check_set_w(stock, patched, rng):
    failed, steps = 0, [0, 0]
    for n in range(2000):
        seed, singular = rng.getrandbits(64), rng.random() < 0.15
        own = rng.random() < 0.1    # the context's own m_w
        regs = {r: rng.getrandbits(32) for r in GPRS[1:7]}
        regs[UC_X86_REG_EAX] = CONTEXT + CTX_W if own else WORLD
        xmm = {r: rng.getrandbits(128) for r in XMMS}
        out = []
        for i, m in enumerate((stock, patched)):
            set_w_world(m, random.Random(seed), singular)
            if own:
                m.emu.mem_write(CONTEXT + CTX_W, bytes(m.emu.mem_read(WORLD, 64)))
            steps[i] += m.call(SET_W, regs, args=(CONTEXT,), xmm=xmm)
            out.append((bytes(m.emu.mem_read(OBJ, 0x20000)), m.gprs()))
        failed = compare("set_w", n, out[0], out[1], failed)
    print(f"  {'ok' if not failed else 'FAIL'}  set_w, 2000 cases: the context, the backend, the shadows and "
          f"EAX..ESP the original's; instructions {steps[0] // 2000} -> {steps[1] // 2000} a call")
    return failed


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late = open(base.late_join_bin(), "rb").read()
    built, _ = base.build(original, "section", code, None, late)
    hooks = {h[0]: h[2] for h in base.RUST_HOOKS if h[2].startswith("matrix_setup_")}
    if hooks != SITES:
        sys.exit(f"the build hooks {[(hex(v), s) for v, s in hooks.items()]}, not the two sites")
    stock, patched = Machine(original), Machine(bytes(built))
    failed = check_transpose(stock, patched, random.Random(1))
    failed += check_set_w(stock, patched, random.Random(2))
    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
