#!/usr/bin/env python3
"""The game's own numbers for frame warp's turn maths
(rust/patches/src/frame_warp/look.rs, half.rs; docs/notes/frame-warp.md).

    python check_frame_warp_look_026g.py <original survarium.exe> [--write]

Requires Python `unicorn`. Runs the original exe's routines in Unicorn and
prints, a set a line, how many outputs and the FNV-1a 64 of their bytes in
order, and compares them with look.rs's table (LOOK_EXE: a difference fails);
`--write` writes the table instead. look.rs's tests (`cargo test -p patches
frame_warp`) make the same inputs and compare with it:

- float_to_half (0xF65A0, cdecl): every value of a float's top 20 bits with
  four low parts (0, 1, 0xFFF, a mix of the top), 4 Mi floats: the low 12
  bits reach the result only as "the mantissa is 0", so this is every case
  of its code; and 1 Mi random floats;
- half_to_float (0xF66D0, AX in, EAX out): all 65536 halves;
- half_add (0xF67B0, EDX and the stack): every half beside each of 64 edge
  values (zero, denormals, the normal range's ends, infinity, NaNs, both
  signs), on either side, 8 Mi pairs; and 4 Mi random pairs;
- player_input_handler::on_mouse_move (0x240200 to the wheel's store
  0x2403E7) on a made-up handler (check_mouse_pitch_026g.py's), its halves
  read from +338h and +33Ah: 16 Ki random moves (counts of four sizes,
  sensitivities and fov factors over their ranges, the invert, a third of
  the halves before the move not 0) locked (patch 112's 0.5625: the original
  at a 1920 x 1080 window, whose h / w is it exactly), and 16 Ki unlocked:
  the pitch's step patch 112's lohook gives at 0x2402E9 (XMM1, XMM2 s, on at
  0x2402FB), made here in single precision as patch 112's Pitch::step makes
  it, factor x ((fov factor x vertical) x 0.1).
"""
import argparse
import math
import struct
import sys
from array import array
from pathlib import Path

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI, UC_X86_REG_EIP,
                               UC_X86_REG_ESI, UC_X86_REG_ESP, UC_X86_REG_XMM1, UC_X86_REG_XMM2)

FLOAT_TO_HALF, HALF_TO_FLOAT, HALF_ADD = 0xF65A0, 0xF66D0, 0xF67B0
MOVE, MOVE_END, PITCH_STEP, PITCH_STEP_END = 0x240200, 0x2403E7, 0x2402E9, 0x2402FB
SENSITIVITY, INVERT, JOURNAL = 0xA74AEC, 0x1F1D9D3, 0xA8394C
CODE, STACK, IN, OUT = 0x60000000, 0x61000000, 0x62000000, 0x64000000
OBJECTS = 0x66000000
HANDLER, WORLD, GAME, RENDER, RVT = (OBJECTS + 0x1000 * i for i in range(5))
SIZE_STUB, RETURN, SP = OBJECTS + 0x8000, OBJECTS + 0x8010, OBJECTS + 0xF000
CHUNK = 1 << 20
LOOK_EXE = Path(__file__).resolve().parent / 'rust/patches/src/frame_warp/look_exe.tsv'
HEADER = '# set\toutputs\tFNV-1a 64 of their bytes: written by check_frame_warp_look_026g.py from the original exe\n'

EDGES = (0x0000, 0x0001, 0x0002, 0x0007, 0x0100, 0x01FF, 0x0200, 0x03FF, 0x0400, 0x0401, 0x07FF, 0x0800,
         0x0C00, 0x1000, 0x2000, 0x2E66, 0x3555, 0x3800, 0x3BFF, 0x3C00, 0x3C01, 0x3E00, 0x4000, 0x4248,
         0x5000, 0x6000, 0x7000, 0x7800, 0x7BFF, 0x7C00, 0x7C01, 0x7E00)


def f32(x):
    """x rounded to single precision (a product of two singles is exact in a double)."""
    return struct.unpack('<f', struct.pack('<f', x))[0]


def bits(x):
    return struct.unpack('<I', struct.pack('<f', x))[0]


def from_bits(b):
    return struct.unpack('<f', struct.pack('<I', b))[0]


class Draw:
    """xorshift32, look.rs's."""
    def __init__(self, seed):
        self.x = seed

    def next(self):
        x = self.x
        x ^= (x << 13) & 0xFFFFFFFF
        x ^= x >> 17
        x ^= (x << 5) & 0xFFFFFFFF
        self.x = x
        return x

    def bits(self, low, high):
        low, high = bits(low), bits(high)
        return from_bits(low + self.next() % (high - low + 1))


class Digest:
    def __init__(self):
        self.h = 0xCBF29CE484222325

    def bytes(self, data):
        h = self.h
        for byte in data:
            h = ((h ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
        self.h = h


def signed(x, width):
    return x - (1 << width) if x >> (width - 1) else x


class Exe:
    def __init__(self, data):
        pe = struct.unpack_from('<I', data, 0x3C)[0]
        sections = struct.unpack_from('<H', data, pe + 6)[0]
        optional = struct.unpack_from('<H', data, pe + 20)[0]
        base = struct.unpack_from('<I', data, pe + 24 + 28)[0]
        self.emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for i in range(sections):
            _name, size, rva, raw_size, raw = struct.unpack_from('<8sIIII', data, pe + 24 + optional + 40 * i)
            start = (base + rva) & ~0xFFF
            end = (base + rva + max(size, raw_size) + 0xFFF) & ~0xFFF
            self.emu.mem_map(start, end - start, UC_PROT_ALL)
            self.emu.mem_write(base + rva, data[raw:raw + min(size, raw_size)])
        for region, size in ((CODE, 0x1000), (STACK, 0x100000), (IN, 0x2000000), (OUT, 0x1000000), (OBJECTS, 0x10000)):
            self.emu.mem_map(region, size, UC_PROT_ALL)

    def word(self, address, value):
        self.emu.mem_write(address, struct.pack('<I', value & 0xFFFFFFFF))

    def loop(self, at, body, inputs, count, out_size):
        """`body` (machine code at `at` + 5, reading [esi], writing [edi])
        `count` times over `inputs`; the outputs' bytes. Each routine's loop
        has its own place: Unicorn keeps the code it translated."""
        code = b'\xbb' + struct.pack('<I', count) + body
        # dec ebx / jnz back to the body's start
        back = -(len(body) + 3)
        code += b'\x4b\x75' + struct.pack('<b', back)
        end = at + len(code)
        emu = self.emu
        emu.mem_write(at, code)
        emu.mem_write(IN, inputs)
        emu.reg_write(UC_X86_REG_ESI, IN)
        emu.reg_write(UC_X86_REG_EDI, OUT)
        emu.reg_write(UC_X86_REG_ESP, STACK + 0xFF000)
        emu.emu_start(at, end)
        return bytes(emu.mem_read(OUT, count * out_size))

    @staticmethod
    def call(target, at):
        return b'\xe8' + struct.pack('<i', target - (at + 5))

    def float_to_half(self, floats):
        # mov eax,[esi] / push eax / call / add esp,4 / mov [edi],ax / add esi,4 / add edi,2
        at = CODE
        body = b'\x8b\x06\x50' + self.call(FLOAT_TO_HALF, at + 5 + 3) + b'\x83\xc4\x04\x66\x89\x07\x83\xc6\x04\x83\xc7\x02'
        return self.loop(at, body, array('I', floats).tobytes(), len(floats), 2)

    def half_to_float(self, halves):
        # movzx eax,word [esi] / call / mov [edi],eax / add esi,2 / add edi,4
        at = CODE + 0x100
        body = b'\x0f\xb7\x06' + self.call(HALF_TO_FLOAT, at + 5 + 3) + b'\x89\x07\x83\xc6\x02\x83\xc7\x04'
        return self.loop(at, body, array('H', halves).tobytes(), len(halves), 4)

    def half_add(self, pairs):
        """pairs: (EDX, the stack's) as one dword each, the first in the low half."""
        # movzx edx,word [esi] / movzx eax,word [esi+2] / push eax / call / add esp,4 / mov [edi],ax / add esi,4 / add edi,2
        head = b'\x0f\xb7\x16\x0f\xb7\x46\x02\x50'
        at = CODE + 0x200
        body = head + self.call(HALF_ADD, at + 5 + len(head)) + b'\x83\xc4\x04\x66\x89\x07\x83\xc6\x04\x83\xc7\x02'
        return self.loop(at, body, array('I', pairs).tobytes(), len(pairs), 2)


def chunked(exe_call, values, digest):
    for start in range(0, len(values), CHUNK):
        digest.bytes(exe_call(values[start:start + CHUNK]))


class Mouse:
    """on_mouse_move on a made-up handler (check_mouse_pitch_026g.py's)."""
    def __init__(self, exe):
        self.exe = exe
        self.step = None
        emu = exe.emu
        emu.hook_add(UC_HOOK_CODE, self.size, begin=SIZE_STUB, end=SIZE_STUB)
        emu.hook_add(UC_HOOK_CODE, self.pitch_step, begin=PITCH_STEP, end=PITCH_STEP)

    def read(self, address, size=4):
        return bytes(self.exe.emu.mem_read(address, size))

    def size(self, emu, _address, _size, _user):
        sp = emu.reg_read(UC_X86_REG_ESP)
        out = struct.unpack('<I', self.read(sp + 4))[0]
        emu.mem_write(out, struct.pack('<ff', 1920.0, 1080.0))
        emu.reg_write(UC_X86_REG_EAX, out)
        emu.reg_write(UC_X86_REG_ESP, sp + 8)
        emu.reg_write(UC_X86_REG_EIP, struct.unpack('<I', self.read(sp))[0])

    def pitch_step(self, emu, _address, _size, _user):
        """Patch 112's lohook, unlocked: XMM1 its step, XMM2 the yaw's (the
        game's [esp+28h]), on at 0x2402FB."""
        if self.step is None:
            return
        sp = emu.reg_read(UC_X86_REG_ESP)
        s = struct.unpack('<I', self.read(sp + 0x28))[0]
        emu.reg_write(UC_X86_REG_XMM1, bits(self.step))
        emu.reg_write(UC_X86_REG_XMM2, s)
        emu.reg_write(UC_X86_REG_EIP, PITCH_STEP_END)

    def move(self, previous, x, y, sensitivity, fov_factor, invert, step):
        exe, emu = self.exe, self.exe.emu
        emu.mem_write(OBJECTS, bytes(0xE000))
        emu.mem_write(SIZE_STUB, b'\xcc')
        emu.mem_write(RETURN, b'\xcc')
        exe.word(HANDLER + 0x358, 0)
        emu.mem_write(HANDLER + 0x94, struct.pack('<f', fov_factor))
        emu.mem_write(HANDLER + 0x338, struct.pack('<HH', *previous))
        exe.word(HANDLER + 0x334, WORLD)
        exe.word(WORLD + 0x9C, GAME)
        exe.word(GAME + 0x5348, RENDER)
        exe.word(RENDER, RVT)
        exe.word(RVT + 0x1C, SIZE_STUB)
        emu.mem_write(INVERT, bytes([invert]))
        emu.mem_write(SENSITIVITY, struct.pack('<f', sensitivity))
        exe.word(JOURNAL, 0)
        exe.word(SP, RETURN)
        for i, value in enumerate((0, x, y, 0)):
            exe.word(SP + 4 + 4 * i, value)
        self.step = step
        for reg in (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_EDI, UC_X86_REG_ESI):
            emu.reg_write(reg, 0)
        emu.reg_write(UC_X86_REG_ECX, HANDLER)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.emu_start(MOVE, MOVE_END)
        return self.read(HANDLER + 0x338, 4)


def counts(draw):
    kind = draw.next() % 4
    if kind == 0:
        return draw.next() % 201 - 100
    if kind == 1:
        return signed(draw.next() & 0xFFFF, 16)
    if kind == 2:
        return signed(draw.next(), 32) >> 8
    return signed(draw.next(), 32)


def previous(draw):
    b = draw.next()
    if b % 3 != 0:
        return 0
    half = b >> 16
    return half & 0xBFFF if (half & 0x7C00) == 0x7C00 else half


FACTORS = (1.0, f32(60.0 / 67.5), f32(math.pi / 3))     # patch 112's View::Up, Down, Orbit


def moves(mouse, seed, split):
    draw, digest = Draw(seed), Digest()
    for _ in range(1 << 14):
        before = (previous(draw), previous(draw))
        x, y = counts(draw), counts(draw)
        sensitivity = draw.bits(0.01, 10.0)
        fov_factor = draw.bits(0.2, 1.0)
        invert = draw.next() & 1
        vertical = draw.bits(0.01, 10.0)
        view = draw.next() % 3
        step = f32(FACTORS[view] * f32(f32(fov_factor * vertical) * f32(0.1))) if split else None
        digest.bytes(mouse.move(before, x, y, sensitivity, fov_factor, invert, step))
    return 1 << 14, digest


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('exe')
    parser.add_argument('--write', action='store_true', help='write the table instead of comparing')
    args = parser.parse_args()
    exe = Exe(open(args.exe, 'rb').read())
    rows = []

    def row(name, count, digest):
        rows.append(f'{name}\t{count}\t{digest.h:016x}')
        print(rows[-1], flush=True)

    floats = [high << 12 | low for high in range(1 << 20)
              for low in (0, 1, 0xFFF, ((high * 0x9E3779B1) & 0xFFFFFFFF) >> 20 & 0xFFF)]
    digest = Digest()
    chunked(exe.float_to_half, floats, digest)
    row('float_to_half_structured', len(floats), digest)

    draw = Draw(0x12345678)
    floats = [draw.next() for _ in range(1 << 20)]
    digest = Digest()
    chunked(exe.float_to_half, floats, digest)
    row('float_to_half_random', len(floats), digest)

    digest = Digest()
    digest.bytes(exe.half_to_float(list(range(1 << 16))))
    row('half_to_float_all', 1 << 16, digest)

    pairs = []
    for x in range(1 << 16):
        for edge in EDGES:
            for y in (edge, edge | 0x8000):
                pairs.append(x | y << 16)
                pairs.append(y | x << 16)
    digest = Digest()
    chunked(exe.half_add, pairs, digest)
    row('half_add_structured', len(pairs), digest)

    draw = Draw(0x0BADF00D)
    pairs = [draw.next() for _ in range(1 << 22)]
    digest = Digest()
    chunked(exe.half_add, pairs, digest)
    row('half_add_random', len(pairs), digest)

    mouse = Mouse(exe)
    row('on_mouse_move_locked', *moves(mouse, 0x0C0FFEE5, False))
    row('on_mouse_move_split', *moves(mouse, 0x5EED1E55, True))

    table = HEADER + ''.join(line + '\n' for line in rows)
    if args.write:
        LOOK_EXE.write_text(table)
    elif LOOK_EXE.read_text() != table:
        return f"FAIL the exe's numbers differ from {LOOK_EXE.name}"
    else:
        print(f"ok {LOOK_EXE.name}: the exe's numbers, all {len(rows)} sets")


if __name__ == '__main__':
    sys.exit(main())
