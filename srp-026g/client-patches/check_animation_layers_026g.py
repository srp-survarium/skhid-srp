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
  each, as evaluate_frame reads them; the scales' channels about 1, and with
  the flag no weight whose power the CRT's pow could not take; the CRT's
  _errno and RaiseException, which its math errors reach, stubs: they need
  the thread's data and an import);
- 1 to 5 layers, the bone's mask, the flag 0 or 1 (6 or 9 channels, the
  scales mixed or not), the overweight flag (+14h) set or clear before;
- each also with the MXCSR's FTZ and DAZ set.

The out matrix and scale (4Ch bytes), the computer's 18h bytes (the
overweight flag), EAX, EBX, ESI, EDI, EBP, MXCSR and how far ESP moved compared.
The instructions of the first 300 poses are printed.

The private track sampler also runs against the original evaluate_frame
directly. Compare the output, red zones and MXCSR, including on two-knot
tracks all the way through and a longer channel in each possible slot.

Compare the domain count and MXCSR at the end of a mapped page, including
gaps either side of the threshold, unordered inputs and all scalar tails.
Run the registered animation cook's size, create and destroy methods in both
executables. Check the finished clip down to the last byte, with and without
events. Compare the inputs, pins, references and MXCSR, and count calls to
domains_count separately for allocation and construction.
"""
import math
import os
import random
import struct
import sys
import zlib

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, \
    UC_X86_REG_ESP, UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP, UC_X86_REG_MXCSR, UC_X86_REG_FPCW, \
    UC_X86_REG_XMM0

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

LOCAL_MATRIX = 0x3B23A0
EVALUATE_FRAME = 0x3B3180
DOMAINS = 0x3B3050
COOK, COOK_VTABLE, FINISH = 0x225FAC0, 0xA2470C, 0xF0D00
SSE2_MATH = 0xA2B40B8           # the CRT's __use_sse2_mathfcns: set at its start on an SSE2 CPU (pow 0x8260F0 reads it)
RAISE_EXCEPTION = 0x870144      # the import RaiseException (the CRT's math error, _raise_exc_ex 0x434106)
ERRNO = 0x423C61                # the CRT's _errno: its thread data through TlsGetValue, an import
PROLOGUE = bytes.fromhex("558bec81ec08010000")      # push ebp / mov ebp,esp / sub esp,108h
DATA, STACK, SENTINEL = 0x20000000, 0x21000000, 0x23000000
COMPUTER, OUT, BONE, STATES, NODES, ANIMS = (DATA, DATA + 0x100, DATA + 0x200, DATA + 0x1000, DATA + 0x8000,
                                            DATA + 0x10000)
ANIM_SIZE = 0x3000
CONFIG = DATA + 0x80000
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
        emu.mem_write(SSE2_MATH, struct.pack("<I", 1))
        emu.mem_write(SENTINEL + 0x800, bytes.fromhex("c21000"))   # RaiseException: a continuable return (ret 10h)
        emu.mem_write(RAISE_EXCEPTION, struct.pack("<I", SENTINEL + 0x800))
        emu.mem_write(ERRNO, b"\xb8" + struct.pack("<I", SENTINEL + 0x900) + b"\xc3")  # mov eax, a dword / ret
        self.steps = 0
        self.counting = None

    def _step(self, *_):
        self.steps += 1

    def count(self, on):
        """Count the instructions of the next cases (slow under Unicorn) or not."""
        if on and self.counting is None:
            self.counting = self.emu.hook_add(UC_HOOK_CODE, self._step)
            # The direct track and inactive-bone checks already translated
            # part of both paths without this instruction counter.
            self.emu.ctl_flush_tb()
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
        emu.reg_write(UC_X86_REG_FPCW, 0x27F)  # the x87 as the CRT sets it: double precision, exceptions masked
        self.steps = 0
        try:
            emu.emu_start(LOCAL_MATRIX, SENTINEL, count=LIMIT)
        except UcError as error:
            return f"fault: {error}"
        if emu.reg_read(UC_X86_REG_EIP) != SENTINEL:
            return "no end"
        return (tuple(emu.reg_read(r) for r in (*KEPT, UC_X86_REG_MXCSR)) + (emu.reg_read(UC_X86_REG_ESP) - sp,),
                bytes(emu.mem_read(OUT, 0x4C)), bytes(emu.mem_read(COMPUTER, 0x18)))

    def sample(self, address, track, count, frame, mxcsr):
        emu = self.emu
        # Alternate positive and negative offsets, without assuming the
        # alignment or adjacency of coefficient sets from different axes.
        headers = ANIMS + 0x1000
        emu.mem_write(ANIMS, track)
        emu.mem_write(OUT - 4, b"\xA5" * 44)
        emu.mem_write(STATES, bytes(36))
        sp = STACK + 0x80000
        emu.mem_write(sp, struct.pack("<IIII", SENTINEL, frame, STATES, count))
        for reg, value in {**GAME, UC_X86_REG_EAX: OUT, UC_X86_REG_ECX: headers, UC_X86_REG_EDX: count,
                           UC_X86_REG_ESP: sp, UC_X86_REG_XMM0: (0xDEADBEEF << 32) | frame,
                           UC_X86_REG_MXCSR: mxcsr}.items():
            emu.reg_write(reg, value)
        emu.emu_start(address, SENTINEL, count=20000)
        if emu.reg_read(UC_X86_REG_EIP) != SENTINEL or emu.reg_read(UC_X86_REG_ESP) != sp + 4 or any(
                emu.reg_read(k) != v for k, v in GAME.items()):
            raise SystemExit(f"bad return from {address:#x}")
        if emu.mem_read(ANIMS, len(track)) != track:
            raise SystemExit(f"track changed at {address:#x}")
        return bytes(emu.mem_read(OUT - 4, 44)), emu.reg_read(UC_X86_REG_MXCSR)

    def domains(self, resource, mxcsr):
        emu = self.emu
        # End a channel at a page boundary. Neither the last vector
        # nor the scalar tail may fetch one knot beyond it.
        source = DATA + 0x200000 - len(resource)
        sp = STACK + 0x80000
        emu.mem_write(source, resource)
        emu.mem_write(sp, struct.pack("<I", SENTINEL))
        keep = {**GAME, UC_X86_REG_EDI: source}
        for reg, value in {**keep, UC_X86_REG_ESP: sp, UC_X86_REG_MXCSR: mxcsr}.items():
            emu.reg_write(reg, value)
        emu.emu_start(DOMAINS, SENTINEL, count=LIMIT)
        if (emu.reg_read(UC_X86_REG_EIP) != SENTINEL or emu.reg_read(UC_X86_REG_ESP) != sp + 4
                or any(emu.reg_read(k) != v for k, v in keep.items()) or emu.mem_read(source, len(resource)) != resource):
            raise SystemExit("bad return or input changed by domains_count")
        return emu.reg_read(UC_X86_REG_EAX), emu.reg_read(UC_X86_REG_MXCSR)

    def prepare(self, bones, resource, mxcsr):
        emu = self.emu
        out, managed, query = DATA + 0x100000, DATA + 0x60000, DATA + 0x70000
        sp = STACK + 0x80000
        config = names(bones)
        emu.mem_write(CONFIG, config)
        emu.mem_write(ANIMS, resource)
        emu.mem_write(sp - 0x8000, bytes(0x8000))  # padding in the temporary bone names

        def word(address):
            return struct.unpack("<I", emu.mem_read(address, 4))[0]

        def call(slot, *args):
            target = word(COOK_VTABLE + slot)
            emu.mem_write(sp, struct.pack(f"<{1 + len(args)}I", SENTINEL, *args))
            for reg, value in {**GAME, UC_X86_REG_ECX: COOK, UC_X86_REG_ESP: sp, UC_X86_REG_MXCSR: mxcsr}.items():
                emu.reg_write(reg, value)
            if slot == 0x24:
                # The only stub is the handoff to the resource manager.
                # The previous call may already have translated the ret.
                emu.ctl_remove_cache(FINISH, FINISH + 3)
                emu.emu_start(target, FINISH, count=LIMIT)
                finish = emu.reg_read(UC_X86_REG_ESP)
                if (emu.reg_read(UC_X86_REG_EIP) != FINISH
                        or struct.unpack("<4I", emu.mem_read(finish + 4, 16)) != (query, 3, 1, 0)
                        or word(out - 8) != 1 or word(managed + 0xDC) != 3):
                    raise SystemExit("missing success or live pin at finish_query")
                emu.mem_write(FINISH, b"\xc2\x10\x00")
                target = FINISH
            emu.emu_start(target, SENTINEL, count=LIMIT)
            if (emu.reg_read(UC_X86_REG_EIP) != SENTINEL or emu.reg_read(UC_X86_REG_ESP) != sp + 4 + 4 * len(args)
                    or any(emu.reg_read(k) != v for k, v in GAME.items())):
                raise SystemExit(f"bad return from cook slot {slot:#x}")
            return emu.reg_read(UC_X86_REG_MXCSR)

        hook = emu.hook_add(UC_HOOK_CODE, self._step, begin=DOMAINS, end=DOMAINS)
        emu.ctl_remove_cache(DOMAINS, DOMAINS + 1)
        self.steps = 0
        try:
            status = call(0x20, ANIMS, len(resource), 1)
            size = emu.reg_read(UC_X86_REG_EAX)
            if self.steps != bones * 9 or size > 0x40000:
                raise SystemExit(f"size pass: {self.steps} counts for {bones} bones, {size} bytes")
            # A second reference is passed by value. The node precedes its storage.
            emu.mem_write(managed, bytes(0x100))
            emu.mem_write(managed + 0x5C, struct.pack("<I", size))
            emu.mem_write(managed + 0xD4, struct.pack("<I4xI", out - 0x34, 2))
            emu.mem_write(out - 0x34, bytes(0x34))
            emu.mem_write(out, b"\xA5" * (size + 32))
            self.steps = 0
            baked = call(0x24, query, ANIMS, len(resource), managed)
        finally:
            emu.hook_del(hook)
        result = bytes(emu.mem_read(out, size))
        if word(out - 8) or word(managed + 0xDC) != 1:
            raise SystemExit("pin or reference leaked by create_resource")
        call(0x28, managed)
        if (emu.mem_read(out - 0x34, 0x34) != bytes(0x34) or word(managed + 0xDC) != 1
                or emu.mem_read(CONFIG, len(config)) != config
                or emu.mem_read(ANIMS, len(resource)) != resource or emu.mem_read(out + size, 32) != b"\xA5" * 32):
            raise SystemExit("resource lifetime, source or allocation guard changed")
        # The final channel ends exactly at the event header or the end of storage.
        last = out + word(out + 0x14) + 72 * bones - 8
        end = last + word(last + 4) + 20 * word(last) - out
        if resource[0x112]:
            if (word(out + 8) != 1 or word(out + 12) + 8 != end or result[end:end + 5] != b"step\0"
                    or result[end + 44:] != bytes([0, 1, 2, 0, 1]) + struct.pack("<5f", 0, 1, 2, 3, 4)):
                raise SystemExit(f"bad event channel at {end} of {size} bytes")
        elif word(out + 8) or end != size:
            raise SystemExit(f"last channel ends at {end} of {size} bytes")
        return result, size, status, baked


def domain_cases():
    rng = random.Random(3050)
    cutoff = bits(1e-7)
    edges = [0, 0x80000000, 1, 0x80000001, cutoff - 1, cutoff, cutoff + 1,
             bits(1.0), bits(-1.0), bits(math.inf), bits(-math.inf), *NANS]
    for mode in (PLAIN, FLUSH):
        for n in (*range(1, 37), 65, 256, 511):
            # Interleaved value fields are never arithmetic inputs.
            for knots in ([bits(float(k)) for k in range(n)], [0] * n,
                          [rng.choice(edges) for _ in range(n)]):
                yield struct.pack("<I", n) + b"".join(struct.pack("<II", k, NANS[-1]) for k in knots), mode
        for k in edges:
            for at in (4, 5, 6, 7, 8):
                knots = [0] * at + [k]
                yield struct.pack("<I", len(knots)) + b"".join(struct.pack("<II", v, 0) for v in knots), mode


def names(bones):
    """A binary config with one field, bones_names, referring to the original track order."""
    config = bytearray(0x140 + 24 * bones)
    key = b"bones_names"
    struct.pack_into("<I", config, 0xD0, 1)
    struct.pack_into("<I", config, 0x108, CONFIG + 0x110)
    struct.pack_into("<I18xH", config, 0x110, CONFIG + 0x128, 1)
    struct.pack_into("<I4xI4xI2xH", config, 0x128, CONFIG + 0x140, CONFIG + len(config), zlib.crc32(key), bones)
    config.extend(key + b"\0")
    for bone in range(bones):
        struct.pack_into("<I", config, 0x140 + 24 * bone, CONFIG + len(config))
        config.extend(f"bone{bone}\0".encode())
    return bytes(config)


def resources():
    rng = random.Random(3250)
    for bones in (1, 2, 7, 32):
        for mode in (PLAIN, FLUSH):
            source = bytearray(0x114 + 72 * bones + 16)
            struct.pack_into("<HBB", source, 0x110, bones, mode == FLUSH, 0)
            for k in range(9 * bones):
                # Only the low dword of a source slot is a pointer. Include
                # constant tracks, repeated knots and gaps around the cutoff.
                struct.pack_into("<II", source, 0x114 + k * 8, ANIMS + len(source), rng.getrandbits(32))
                knots = [0.0] * 4
                for _ in range(rng.choice((1, 2, 6, 14, 32))):
                    knots.append(f32(knots[-1] + rng.choice((0.0, 1e-8, 1e-7, 1e-6, 0.125, 3.0))))
                knots.append(knots[-1] + 1.0)
                source.extend(struct.pack("<I", len(knots)))
                for knot in knots:
                    source.extend(struct.pack("<ff", knot, rng.uniform(-5, 5)))
            struct.pack_into("<I", source, 0x108, CONFIG)
            struct.pack_into("<I4xHBB", source, 0x114 + 72 * bones, ANIMS + len(source), 5, 5, 1)
            source.extend(struct.pack("<5f5B", 0, 1, 2, 3, 4, 0, 1, 2, 0, 1) + b"step\0")
            yield bones, bytes(source), mode


def track_cases():
    rng = random.Random(3180)
    exceptional = [0, 0x80000000, 1, 0x80000003, bits(math.inf), bits(-math.inf), *NANS]
    for count in (6, 9):
        for longer in (None, *range(count)):
            for i in range(32):
                track = bytearray(0x2000)
                for k in range(count):
                    at = 0x1000 + k * 8
                    addr = 0x104 + 0x100 * k if k & 1 else 0x1108 + 0x100 * k
                    n = 5 if longer == k else 2
                    struct.pack_into("<Ii", track, at, n, addr - at)
                    coeff = [bits(rng.uniform(-3, 3)) if i % 4 else rng.choice(exceptional) for _ in range(4 * n)]
                    start = (k - 3) * 0.125
                    knots = [start + (0 if i % 7 == 0 else j) for j in range(n)]
                    struct.pack_into(f"<{4*n}I{n}f", track, addr, *coeff, *knots)
                frame = rng.choice(exceptional) if i % 3 == 0 else bits(rng.choice([-5, 0.125, 0.5, 1, 9]))
                yield bytes(track), count, frame, PLAIN if i & 1 else FLUSH


def channel(rng, at, offset, scale=False):
    """A time_channel<float4> at `at`: {n, offset}; at `at` + offset n domains
    {c0, c1, c2, c3}, then n knots. A scale's stays between 0.5 and 1.5 or so:
    mix_scales takes it to the weight's power (the CRT's pow, 0x8260F0), and a
    negative or zero base raises the CRT's math error, whose RaiseException is
    an import no harness binds."""
    n = rng.choice([2, 2, 3, 4, 9])     # one knot: no domain to find, a search that never ends
    knots = sorted(f32(rng.uniform(0, 3)) for _ in range(n))
    if rng.random() < 0.1:
        knots = [knots[0]] * n
    if scale:
        domains = b"".join(struct.pack("<4f", f32(rng.uniform(0.6, 1.4)), *(f32(rng.uniform(-0.02, 0.02))
                                                                             for _ in range(3))) for _ in range(n))
    else:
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
            memory += channel(rng, place, 0x800 + 0x100 * (9 * track + c) - (tracks + 0x48 * track + 8 * c), c >= 6)
    return memory


def weight(rng, scaled):
    """A weight; with the scales mixed (pow(scale, weight)) none whose power would
    overflow or be undefined (the CRT's math error: see channel)."""
    pick = rng.random()
    if scaled and pick < 0.2:
        return bits(rng.choice([0.0, -0.0, f32(rng.uniform(-1, 0)), 1e-30, 1.0]))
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
    flag = rng.choice([0, 1, 0x100, 0xFFFFFF01])  # the flag: its low byte counts
    weights = [weight(rng, flag & 0xFF) for _ in range(n)]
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
    args = [COMPUTER, OUT, BONE, rng.choice([1, 2, 4, 7, 0xFFFFFFFF, 3]), flag]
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
    original_run = Run(original)
    assert bytes(original_run.emu.mem_read(LOCAL_MATRIX, 9)) == PROLOGUE
    for i, args in enumerate(domain_cases(), 1):
        a = original_run.domains(*args)
        b = patched.domains(*args)
        if a != b:
            sys.exit(f"domain count {i}: {a} != {b}")
    print(f"  ok  {i} domain counts, source buffers and MXCSR match")
    before = after = 0
    for args in resources():
        a = original_run.prepare(*args)
        b = patched.prepare(*args)
        if a != b or original_run.steps != 27 * args[0] or patched.steps != 9 * args[0]:
            sys.exit(f"preparing {args[0]} bones, counts {original_run.steps}/{patched.steps}, "
                     f"same clips {a[0] == b[0]}, size and MXCSR {a[1:]} / {b[1:]}")
        before += original_run.steps
        after += patched.steps
    print(f"  ok  identical clips, events and resource lifetime, {before} -> {after} construction counts")
    sample = base.arena().symbols["animation_sample_track"]
    for n, args in enumerate(track_cases(), 1):
        a = original_run.sample(EVALUATE_FRAME, *args)
        b = patched.sample(sample, *args)
        if a != b:
            sys.exit(f"track {n}, count/frame/MXCSR {args[1:]}: {a} != {b}")
    print(f"  ok  {n} six- and nine-channel tracks match the original evaluate_frame, including MXCSR")
    # No bone or clip is needed unless a state actually reaches this
    # bone. Use unmapped addresses so an eager lookup fails the test.
    for layer, mask in ((0, 0), (1, 1)):
        state = bytearray(0xB0)
        struct.pack_into("<I", state, 0x68, bits(1))
        struct.pack_into("<I", state, 0xA8, NODES)
        node = bytearray(0x60)
        struct.pack_into("<I", node, 0x30, OBJECT)
        struct.pack_into("<II", node, 0x54, layer, 1)
        memory = [(COMPUTER, struct.pack("<6I", OBJECT, 0, STATES, 1, 1, 0)),
                  (STATES, bytes(state)), (NODES, bytes(node))]
        args = [COMPUTER, OUT, 0, mask, 0]
        a = stock.case(memory, args, PLAIN)
        if isinstance(a, str) or a != patched.case(memory, args, PLAIN):
            sys.exit(f"inactive track, mask {mask}: expected {a}")
    print("  ok  masked and out-of-layer states need neither bone nor clip")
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
