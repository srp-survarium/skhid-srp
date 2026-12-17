#!/usr/bin/env python3
"""Run patch 409 (patch_026g.py SWEEP_CACHE_STEPS: the controllers' sweep caches step to the next
slot without a div) beside the original: each of the six caches' find, whole, on the same rings and
keys, and require the same answer, registers, flags and memory.

    python check_sweep_cache_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the original's and the default
build's, and each runs a find from its entry (ESI the ring, EAX the key; the answer in EAX: the
oldest slot's result whose key floats all compare equal, or 0) to a sentinel return, on rings of
257 slots (head +0, tail +4, the slots from +8):

- every count from 0 to 256 at a random tail, and empty, partly filled, wrapped and full rings at
  the tails 0, 1, 2, 127, 254, 255 and 256;
- keys that miss; that hit the tail, the next three slots (each of the unrolled loop's steps), the
  head and slots between; that are held by several slots (the oldest answers); that differ from a
  slot in one float by an ulp, at each position of the compare; with +0 against -0, a denormal
  against 0, -0 or another denormal, an infinity against itself, and a NaN (quiet and signalling,
  several payloads) in the key or in a slot at each position;

each under MXCSR 0x9FC0 (the engine's) and 0x1FC0. The patch moves no arithmetic between units (the
same ucomiss on the same operands in the same order), so Unicorn's flush-to-zero on the x87 is
beside the point here; denormals-are-zero, which both values set, is what its compares see.

Compared: EAX ECX EDX EBX ESI EDI EBP ESP and the flags, XMM0..7 whole, MXCSR whole (its sticky
flags too: the same compares run), the x87's control and status words, the stack from 200h below
the caller's ESP (the find_if's frame) to 40h above it, the ring and the key. Every case's answer is
also checked against a model of the scan (the oldest equal slot, +0 = -0, a denormal = 0, a NaN equal
to nothing). Prints the instructions a lookup takes in each exe on full rings: a hit near the tail,
one near the head, and a miss.
"""
import os
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP,
                               UC_X86_REG_EFLAGS, UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2,
                               UC_X86_REG_XMM3, UC_X86_REG_XMM4, UC_X86_REG_XMM5, UC_X86_REG_XMM6,
                               UC_X86_REG_XMM7, UC_X86_REG_MXCSR, UC_X86_REG_FPCW, UC_X86_REG_FPSW)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

SLOTS = 257
RING, KEY, STACK, SENTINEL = 0x30000000, 0x30100000, 0x31000000, 0x32000000
TOP = STACK + 0xF0000               # the caller's ESP before its call
BELOW, ABOVE = 0x200, 0x40          # the stack compared around it
GPRS = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
        UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EFLAGS)
XMMS = (UC_X86_REG_XMM0, UC_X86_REG_XMM1, UC_X86_REG_XMM2, UC_X86_REG_XMM3, UC_X86_REG_XMM4, UC_X86_REG_XMM5,
        UC_X86_REG_XMM6, UC_X86_REG_XMM7)
ENGINE, NO_FTZ = 0x9FC0, 0x1FC0     # MXCSR: FTZ and DAZ; DAZ alone
NANS = (0x7FC00000, 0xFFC00000, 0x7FC12345, 0xFFFFFFFF, 0x7F800001, 0xFF812345, 0x7FBFFFFF)
DENORMALS = (0x00000001, 0x80000001, 0x007FFFFF, 0x807FFFFF, 0x00400000)


class Kind:
    """A cache: its find, its slots' size, its key's size and the key floats in the order find_if
    compares them (its unrolled steps, e.g. 0x85506..0x85568)."""

    def __init__(self, name, find, find_if, slot, key, compares):
        self.name, self.find, self.find_if, self.slot, self.key, self.compares = \
            name, find, find_if, slot, key, compares


KINDS = (
    Kind("step down", 0x85310, 0x854A0, 0x50, 0x20, (0xC, 8, 4, 0, 0x10, 0x14, 0x18)),
    Kind("up", 0x86E80, 0x86FB0, 0x30, 0x20, (0xC, 8, 4, 0, 0x10, 0x14)),
    Kind("stand up", 0x87640, 0x87770, 0x30, 0x10, (0xC, 8, 4, 0)),
    Kind("jump", 0x87D50, 0x87DA0, 0x50, 0x20, (0xC, 8, 4, 0, 0x1C, 0x18, 0x14, 0x10)),
    Kind("vertical jump", 0x88830, 0x888F0, 0x50, 0x20, (0xC, 8, 4, 0, 0x10)),
    Kind("move and slide", 0x88F20, 0x88FF0, 0x60, 0x30, (0xC, 8, 4, 0, 0x1C, 0x18, 0x14, 0x10, 0x20)),
)


def as_float(word):
    return struct.unpack("<f", struct.pack("<I", word))[0]


def word(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


def equal(a, b):
    """ucomiss's equality with denormals read as 0: +0 = -0, a NaN equal to nothing."""
    if any(w & 0x7F800000 == 0x7F800000 and w & 0x7FFFFF for w in (a, b)):
        return False
    a, b = (0 if w & 0x7F800000 == 0 else w for w in (a, b))
    return as_float(a) == as_float(b)


class Ring:
    def __init__(self, kind, head, tail, data):
        self.kind, self.head, self.tail, self.data = kind, head, tail, data

    def slot(self, age):
        """The offset of the slot `age` steps from the tail."""
        return 8 + (self.tail + age) % SLOTS * self.kind.slot

    def key_at(self, age):
        at = self.slot(age)
        return bytes(self.data[at:at + self.kind.key])

    def model(self, key):
        count = (self.head - self.tail) % SLOTS
        for age in range(count):
            at = self.slot(age)
            if all(equal(struct.unpack_from("<I", self.data, at + o)[0], struct.unpack_from("<I", key, o)[0])
                   for o in self.kind.compares):
                return RING + at + self.kind.key
        return 0


def new_ring(rng, kind, tail, count):
    """Slots of random keys and results; the vectors' w (the first float compared) mostly one value,
    as the game's are, so the compares go past it."""
    data = bytearray(rng.randbytes(8 + SLOTS * kind.slot))
    w = word(rng.choice((0.0, 1.0)))
    for s in range(SLOTS):
        at = 8 + s * kind.slot
        for o in kind.compares:
            struct.pack_into("<I", data, at + o, word(rng.uniform(-300, 300)))
        for o in (0xC, 0x1C):
            if o in kind.compares and rng.random() < 0.9:
                struct.pack_into("<I", data, at + o, w)
    head = (tail + count) % SLOTS
    struct.pack_into("<II", data, 0, head, tail)
    return Ring(kind, head, tail, data)


def fresh_key(rng, kind):
    key = bytearray(rng.randbytes(kind.key))
    for o in kind.compares:
        struct.pack_into("<I", key, o, word(rng.uniform(-300, 300)))
    return key


def cases(rng, kind):
    """(what, ring, key) for one cache."""
    count_of = lambda ring: (ring.head - ring.tail) % SLOTS
    states = [new_ring(rng, kind, rng.randrange(SLOTS), count) for count in range(SLOTS)]
    for tail in (0, 1, 2, 127, 254, 255, 256):
        for count in (0, 1, 3, 4, 5, 100, 130, 200, 252, 255, 256):
            states.append(new_ring(rng, kind, tail, count))
    for ring in states:
        count = count_of(ring)
        yield "miss", ring, fresh_key(rng, kind)
        if count:
            for age in {0, 1, 2, 3, count - 1, count - 2, rng.randrange(count)}:
                if 0 <= age < count:
                    yield f"hit at age {age} of {count}", ring, bytearray(ring.key_at(age))
        if count >= 3:
            ages = sorted(rng.sample(range(count), rng.randrange(2, min(count, 5) + 1)))
            data = bytearray(ring.data)
            twin = Ring(kind, ring.head, ring.tail, data)
            for age in ages[1:]:
                at = twin.slot(age)
                data[at:at + kind.key] = twin.key_at(ages[0])
            yield f"held at ages {ages}", twin, bytearray(twin.key_at(ages[0]))
    for _ in range(12):
        ring = new_ring(rng, kind, rng.randrange(SLOTS), rng.choice((5, 64, 200, 256)))
        count = count_of(ring)
        for p, o in enumerate(kind.compares):
            yield from special(rng, kind, ring, count, p, o)


def special(rng, kind, ring, count, p, o):
    """The float kinds at compare position p (offset o) of the key and of slots."""
    target = rng.randrange(count)
    later = rng.randrange(target, count)

    def variant(what, changes, key_word):
        data = bytearray(ring.data)
        r = Ring(kind, ring.head, ring.tail, data)
        key = bytearray(r.key_at(later))
        for age, w in changes:
            at = r.slot(age)
            data[at:at + kind.key] = key
            struct.pack_into("<I", data, at + o, w)
        struct.pack_into("<I", key, o, key_word)
        return f"{what} at position {p} (+{o:X}h)", r, key

    w = struct.unpack_from("<I", ring.data, ring.slot(later) + o)[0]
    yield variant("an ulp apart", [(target, w ^ 1)], w)
    yield variant("+0 against -0", [(target, 0x80000000)], 0)
    yield variant("-0 against +0", [(target, 0)], 0x80000000)
    yield variant("a denormal against 0", [(target, 0)], rng.choice(DENORMALS))
    yield variant("0 against a denormal", [(target, rng.choice(DENORMALS))], 0x80000000)
    yield variant("denormals", [(target, rng.choice(DENORMALS))], rng.choice(DENORMALS))
    yield variant("an infinity", [(target, 0xFF800000)], 0xFF800000)
    nan = rng.choice(NANS)
    yield variant("a NaN in the key and the slot", [(target, nan)], nan)
    yield variant("a NaN in the older slot", [(target, nan), (later, w)], w)
    yield variant("a NaN in the key", [(target, w)], nan)


class Machine:
    """One exe loaded; runs a find on a ring and a key."""

    def __init__(self, data, counting=False):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at in (RING, KEY, STACK, SENTINEL):
            emu.mem_map(at, 0x100000, UC_PROT_ALL)
        emu.mem_write(SENTINEL, b"\xf4")
        if counting:
            emu.hook_add(UC_HOOK_CODE, self.count)
        self.steps = self.divs = 0

    def count(self, emu, address, size, _data):
        self.steps += 1
        self.divs += size == 2 and emu.mem_read(address, 2) in (b"\xf7\xf6", b"\xf7\xf1")    # div esi, div ecx

    def run(self, kind, ring, key, setting, mxcsr):
        emu = self.emu
        emu.mem_write(RING, bytes(ring.data))
        emu.mem_write(KEY, bytes(key))
        stack, registers, xmms = setting
        emu.mem_write(TOP - BELOW, stack)
        emu.mem_write(TOP - 4, struct.pack("<I", SENTINEL))
        for reg, value in zip(GPRS, registers):
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESI, RING)
        emu.reg_write(UC_X86_REG_EAX, KEY)
        emu.reg_write(UC_X86_REG_ESP, TOP - 4)
        for reg, value in zip(XMMS, xmms):
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_FPCW, 0x007F)
        emu.reg_write(UC_X86_REG_FPSW, 0)
        emu.reg_write(UC_X86_REG_MXCSR, mxcsr)
        emu.emu_start(kind.find, SENTINEL, count=200_000)
        assert emu.reg_read(UC_X86_REG_EIP) == SENTINEL, "did not return"
        return (tuple(emu.reg_read(r) for r in GPRS), tuple(emu.reg_read(r) for r in XMMS),
                emu.reg_read(UC_X86_REG_MXCSR), emu.reg_read(UC_X86_REG_FPCW), emu.reg_read(UC_X86_REG_FPSW),
                bytes(emu.mem_read(TOP - BELOW, BELOW + ABOVE)), bytes(emu.mem_read(RING, len(ring.data))),
                bytes(emu.mem_read(KEY, len(key))))

    def instructions(self, kind, ring, key, setting):
        self.steps = self.divs = 0
        self.run(kind, ring, key, setting, ENGINE)
        return f"{self.steps} ({self.divs} div)"


def setting(rng):
    """The caller's stack, registers (its arithmetic flags) and XMM registers around a call."""
    registers = [rng.getrandbits(32) for _ in GPRS[:7]] + [TOP - 4, 0x2 | rng.getrandbits(12) & 0x8D5]
    return rng.randbytes(BELOW + ABOVE), registers, [rng.getrandbits(128) for _ in XMMS]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    stock, patched = Machine(original), Machine(bytes(built))
    counted = Machine(original, counting=True), Machine(bytes(built), counting=True)
    rng = random.Random(409)
    failed = 0
    for kind in KINDS:
        bad, runs, hits, held, model_off = [], 0, 0, 0, 0
        for what, ring, key in cases(rng, kind):
            around = setting(rng)
            expected = ring.model(key)
            for mxcsr in (ENGINE, NO_FTZ):
                a, b = stock.run(kind, ring, key, around, mxcsr), patched.run(kind, ring, key, around, mxcsr)
                runs += 1
                hits += a[0][0] != 0
                held += what.startswith("held")
                model_off += a[0][0] != expected
                if a != b or a[0][0] != expected:
                    bad.append((what, mxcsr, expected, a, b))
        failed += bool(bad)
        print(f"  {'ok' if not bad else 'FAIL'}  {kind.name} (find {kind.find:#x}, find_if {kind.find_if:#x}): "
              f"{runs} runs, {hits} hits ({held} of keys several slots hold), {sum(x[3] != x[4] for x in bad)} "
              f"differ, {model_off} unlike the model")
        for what, mxcsr, expected, a, b in bad[:5]:
            print(f"        {what}, MXCSR {mxcsr:#x}: model {expected:#x}")
            for x, y, name in zip(a, b, ("registers", "xmm", "mxcsr", "x87 cw", "x87 sw", "stack", "ring", "key")):
                if x != y and type(x) is bytes:
                    at = next(i for i in range(len(x)) if x[i] != y[i])
                    print(f"          {name} from +{at:#x}: original {x[at:at + 16].hex()}, patched {y[at:at + 16].hex()}")
                elif x != y:
                    print(f"          {name}: original {x}, patched {y}")
            if a[0][0] != expected:
                print(f"          answer {a[0][0]:#x}, the model's {expected:#x}")
    print("  instructions a lookup takes on a full ring (original -> patched):")
    for kind in KINDS:
        ring = new_ring(rng, kind, 100, 256)
        counts = []
        miss = bytearray(ring.key_at(253))
        struct.pack_into("<I", miss, kind.compares[1], word(1000.0))     # past the vectors' common w
        for what, key in (("hit at the 2nd oldest", ring.key_at(1)), ("hit at the 3rd newest", ring.key_at(253)),
                          ("miss", miss)):
            around = setting(rng)
            counts.append(f"{what} {counted[0].instructions(kind, ring, key, around)} -> "
                          f"{counted[1].instructions(kind, ring, key, around)}")
        print(f"    {kind.name}: " + ", ".join(counts))
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
