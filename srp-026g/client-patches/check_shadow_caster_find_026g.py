#!/usr/bin/env python3
"""Run patch 326, a sun cascade's cached casters found in the frame before's
casters by a table (rust/patches/src/shadow_caster_find.rs,
vostok/shadow_casters.rs; ../docs/notes/client_patch.md 3.142), in the default
build beside the original exe.

    python check_shadow_caster_find_026g.py <original survarium.exe>

Requires Python `unicorn`. stage_shadow_direct::execute's split of the
cascades' casters for their cache (0x17321E, after `cmp byte [esp+17h],0`, to
0x1732DF, the loop's end) runs in both exes over a made-up stage: for each
cascade its casters of this frame (C, +400F4h + 800Ch x i) and of the frame
before (D, +60124h), each caster 8 bytes (a surface, its crosses-edge byte,
three bytes of whatever), and its static (A, +94h) and moving (B, +200C4h)
lists holding casters of an earlier frame. is_cached_caster (0x172BF0) is a
stub in both, the same answer for a surface and a cascade (it reads the
surface only through the scene); push_back (0x176000) and `find` (0x1762E0)
are the game's. Every import is a failure, GetCurrentThreadId 1.

- Cases: lists of 0 to 4096 casters; surfaces repeated in C and in D (with
  differing crosses-edge bytes: the first of D answers), a surface of 0 in D,
  surfaces of one hash bucket, a C of 4096 new casters against a D of 4096;
  the loop from cascade 0 and from cascade 1 (three cascades). These casters'
  kept byte (+5) is one the push never writes, so the build asks the stub
  about each, as the original does.
- After the loop, in the build as in the original: A and B of every cascade
  byte for byte (their ends and every caster, its three loose bytes too),
  C and D untouched, the stub asked about the same casters in the same order,
  EBX, EBP and ESP, and the loop's frame ([esp+28h] C's end).
- EAX, ECX, EDX, ESI and EDI are not compared: the loop leaves them as its
  last caster's search or push left them, and the code after the loop writes
  each before it reads it (0x1732DF..0x173484, 0x1736AF..0x173769).

The kept byte (shadow_caster_kept_026g.asm, vostok/shadow_casters.rs): the
push and then the split, with the game's own is_cached_caster, over made-up
surfaces. prepare_visibile_objects' push loop (0x17552D..0x175579; its frustum
test 0xF2BC0 a stub, the same verdict for a surface in both) fills each
cascade's C from a list of surface instances; then what the game may write
between the cull and the split is written: the models' movable bytes (+115h)
again, some 0 to 1 and some 1 to 0, and in some stages the console's
use_one_material (0x1F1D991), set or cleared; then the split runs.

- The surfaces: every vertex type (1 to 4000h), wind_motion 0 and not, a
  material whose record for the type is the first, a later one or missing
  (the first answers, with its own type), no material (the default
  material's table 0x1E1B7BC); models movable and not; lists of 0 to 4096;
  use_one_material off, on, set after the push and cleared after it.
- After the push, in the build as in the original: every register, ESP and
  prepare's frame but its caster's byte +5; C's casters but that byte, which
  in the build is what the surface's own material says, 0 with none (made
  here from the same memory, not by the game's code).
- After the split: A and B of every cascade the original's, caster for caster
  in order (the surface, the crosses-edge byte, the two loose bytes), C and D
  as before it, EBX, EBP, ESP and the frame; the original asked
  is_cached_caster about every caster, the build about those with no
  material of their own, or about every one with use_one_material set at
  the split, in the same order.
"""
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_HOOK_CODE, UC_PROT_ALL
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDI,
                               UC_X86_REG_EDX, UC_X86_REG_EFLAGS, UC_X86_REG_EIP, UC_X86_REG_ESI, UC_X86_REG_ESP)

import patch_026g as base

START, END, SITE = 0x17321E, 0x1732DF, 0x173261
IS_CACHED = 0x172BF0
PUSH_START, PUSH_END, PUSH_SITE = 0x17552D, 0x175579, 0x17556B
FRUSTUM_TEST = 0xF2BC0
DEFAULT_EFFECTS, DEFAULT_SWITCH = 0x1E1B7BC, 0x1F1D991
SCENE, SCENE_SIZE = 0x32000000, 0x800000
KEPT_NONE, KEPT_PLAIN, KEPT_WIND, KEPT_SKINNED = 0, 0x80, 0x81, 0x82
SKINNED = (8, 0x10, 0x20, 0x40)
EVERY = (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI,
         UC_X86_REG_EBP, UC_X86_REG_ESP)
THREAD_SLOT = 0x870118
ENGINE_TSV = "engine_026g.tsv"
DATA, STACK, STUBS = 0x30000000, 0x21000000, 0x31000000
FORBIDDEN, THREAD = STUBS, STUBS + 0x10
STAGE = DATA
SP = STACK + 0x8000
LIST, ROOM = 0x800C, 4096
A, B, C, D = 0x94, 0x200C4, 0x400F4, 0x60124
KEPT = (UC_X86_REG_EBX, UC_X86_REG_EBP)


def list_at(kind, cascade):
    return STAGE + kind + LIST * cascade


class Run:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((DATA, 0x90000), (STACK, 0x10000), (STUBS, 0x1000), (SCENE, SCENE_SIZE)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(THREAD, bytes.fromhex("b801000000c3"))     # GetCurrentThreadId: mov eax,1 / ret
        self.forbidden = []
        for line in open(ENGINE_TSV, encoding="utf-8"):
            cells = line.rstrip("\n").split("\t")
            if len(cells) > 4 and cells[4] == "import":
                self.word(int(cells[1], 16), FORBIDDEN)
        self.word(THREAD_SLOT, THREAD)
        emu.hook_add(UC_HOOK_CODE, self.stub, begin=FORBIDDEN, end=FORBIDDEN)
        emu.hook_add(UC_HOOK_CODE, self.is_cached, begin=IS_CACHED, end=IS_CACHED)
        emu.hook_add(UC_HOOK_CODE, self.frustum_test, begin=FRUSTUM_TEST, end=FRUSTUM_TEST)
        self.cached, self.asked, self.crossing = None, [], None

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def dword(self, at):
        return struct.unpack("<I", bytes(self.emu.mem_read(at, 4)))[0]

    def stub(self, emu, address, size, _):
        self.forbidden.append(hex(self.dword(emu.reg_read(UC_X86_REG_ESP))))
        emu.emu_stop()

    def is_cached(self, emu, address, size, _):
        """is_cached_caster: AL the case's answer for (surface, cascade), ret 4; ECX and EDX
        clobbered as a call may leave them. With no answers given, the game's own code runs."""
        esp = emu.reg_read(UC_X86_REG_ESP)
        surface, cascade = emu.reg_read(UC_X86_REG_EDI), self.dword(esp + 4)
        self.asked.append((surface, cascade))
        if self.cached is None:
            return
        emu.reg_write(UC_X86_REG_EAX, 0x5A5A5A00 | self.cached(surface, cascade))
        emu.reg_write(UC_X86_REG_ECX, 0xC1C1C1C1)
        emu.reg_write(UC_X86_REG_EDX, 0xD1D1D1D1)
        emu.reg_write(UC_X86_REG_ESP, esp + 8)
        emu.reg_write(UC_X86_REG_EIP, self.dword(esp))

    def frustum_test(self, emu, address, size, _):
        """cuboid::test_inexact (EAX the frustum, [esp+4] the box, ret 4): 3 for a surface the case
        says crosses, else 1; ECX and EDX clobbered."""
        esp = emu.reg_read(UC_X86_REG_ESP)
        emu.reg_write(UC_X86_REG_EAX, 3 if self.crossing(self.dword(esp + 4) - 0x20) else 1)
        emu.reg_write(UC_X86_REG_ECX, 0xC1C1C1C1)
        emu.reg_write(UC_X86_REG_EDX, 0xD1D1D1D1)
        emu.reg_write(UC_X86_REG_ESP, esp + 8)
        emu.reg_write(UC_X86_REG_EIP, self.dword(esp))

    def fill(self, kind, cascade, casters):
        at = list_at(kind, cascade)
        begin = at + 0xC
        self.word(at, begin)
        self.word(at + 4, begin + 8 * len(casters))
        self.word(at + 8, begin + 0x8000)
        self.emu.mem_write(begin, b"".join(casters))

    def caster_bytes(self, kind, cascade):
        at = list_at(kind, cascade)
        begin, end, cap = self.dword(at), self.dword(at + 4), self.dword(at + 8)
        return begin, end, cap, bytes(self.emu.mem_read(begin, max(0, end - begin)))

    def run(self, case):
        emu = self.emu
        emu.mem_write(DATA, bytes(0x90000))
        for cascade, lists in enumerate(case["lists"]):
            for kind in (A, B, C, D):
                self.fill(kind, cascade, lists[kind])
        self.cached = case["cached"]
        return self.split(case["first"])

    def split(self, first):
        """execute's split from cascade `first`, over the stage as it is."""
        emu = self.emu
        self.asked = []
        emu.mem_write(SP, bytes(range(0x40)))                    # execute's frame, made up
        self.word(SP + 0x20, STAGE)
        self.word(SP + 0x24, first)
        self.word(SP + 0x2C, 4)
        regs = {UC_X86_REG_EAX: 0x11111111, UC_X86_REG_EBX: 4, UC_X86_REG_ECX: 0x22222222,
                UC_X86_REG_EDX: 0x33333333, UC_X86_REG_ESI: 0x44444444, UC_X86_REG_EDI: 0x55555555,
                UC_X86_REG_EBP: 0x66666666}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        emu.emu_start(START, END, count=400_000_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == END, hex(emu.reg_read(UC_X86_REG_EIP))
        return {
            "lists": {(kind, cascade): self.caster_bytes(kind, cascade) for cascade in range(4) for kind in (A, B, C, D)},
            "asked": list(self.asked),
            "registers": {reg: emu.reg_read(reg) for reg in KEPT},
            "stack pointer": emu.reg_read(UC_X86_REG_ESP) - SP,
            "frame": bytes(emu.mem_read(SP, 0x40)),
        }

    def push(self, cascade, begin, count):
        """prepare_visibile_objects' push loop: the `count` surface instances listed at `begin`
        into the cascade's C."""
        emu = self.emu
        emu.mem_write(SP, bytes((7 * i + 0x81) & 0xFF for i in range(0x200)))   # prepare's frame, made up
        self.word(SP + 0x178, begin)
        self.word(SP + 0x17C, begin + 4 * count)
        self.word(SP + 0x34, list_at(C, cascade))
        regs = {UC_X86_REG_EAX: 0x11111111, UC_X86_REG_EBX: 0x77777777, UC_X86_REG_ECX: 0x22222222,
                UC_X86_REG_EDX: 0x33333333, UC_X86_REG_ESI: 0x44444444, UC_X86_REG_EDI: 0x55555555,
                UC_X86_REG_EBP: 0x66666666}
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, SP)
        emu.reg_write(UC_X86_REG_EFLAGS, 0x202)
        emu.emu_start(PUSH_START, PUSH_END, count=400_000_000)
        assert not self.forbidden, f"an import called: {self.forbidden}"
        assert emu.reg_read(UC_X86_REG_EIP) == PUSH_END, hex(emu.reg_read(UC_X86_REG_EIP))
        frame = bytearray(emu.mem_read(SP, 0x200))
        frame[0x21] = 0                                          # the caster's byte +5 in prepare's copy
        return {"registers": {reg: emu.reg_read(reg) for reg in EVERY}, "frame": bytes(frame)}

    def run_pushed(self, case):
        """The case's surfaces culled into C by the push, the models' movable bytes written
        again, then the split."""
        emu = self.emu
        emu.mem_write(DATA, bytes(0x90000))
        emu.mem_write(SCENE, case["scene"])
        emu.mem_write(DEFAULT_EFFECTS, case["defaults"])
        emu.mem_write(DEFAULT_SWITCH, bytes([case["switch"][0]]))
        for cascade, lists in enumerate(case["lists"]):
            for kind in (A, B, D):
                self.fill(kind, cascade, lists[kind])
            self.fill(C, cascade, [])
        self.cached, self.crossing = None, case["crossing"]
        pushes = [self.push(cascade, *lists["culled"]) for cascade, lists in enumerate(case["lists"])]
        pushed = {cascade: self.caster_bytes(C, cascade) for cascade in range(4)}
        for at, movable in case["moved"]:
            emu.mem_write(at + 0x115, bytes([movable]))
        emu.mem_write(DEFAULT_SWITCH, bytes([case["switch"][1]]))
        return pushes, pushed, self.split(case["first"])


def caster(rng, surface, crosses):
    """A caster with loose bytes; its kept byte one that says nothing."""
    kept = rng.choice([b for b in range(256) if b not in (KEPT_PLAIN, KEPT_WIND, KEPT_SKINNED)])
    return struct.pack("<IBB2s", surface, crosses, kept, bytes(rng.randrange(256) for _ in range(2)))


class Scene:
    """Made-up surface instances for the push: instance +38h its surface, +3Ch its model; surface
    +1Ch its material (0: the default material), +48h its vertex type; material +21Ch its
    records, +220h their count; record (94h) +5 wind_motion, +24h its vertex type; model +115h
    movable. The default material's records are the table at 0x1E1B7BC, one a vertex type."""

    def __init__(self, rng):
        self.rng = rng
        self.memory, self.used = bytearray(SCENE_SIZE), 0x100
        self.kept, self.models, self.instances = {}, [], []
        self.defaults = [self.record(1 << bit, self.wind()) for bit in range(15)]

    def room(self, size):
        at = self.used
        self.used += (size + 15) & ~15
        assert self.used <= SCENE_SIZE
        self.memory[at:at + size] = self.rng.randbytes(size)
        return at

    def put(self, at, offset, value, size=4):
        self.memory[at + offset:at + offset + size] = value.to_bytes(size, "little")

    def wind(self):
        return self.rng.choice((0, 0, 1, 0xFF))

    def record(self, vertex_type, wind, at=None):
        at = self.room(0x94) if at is None else at
        self.put(at, 5, wind, 1)
        self.put(at, 0x24, vertex_type)
        return at, vertex_type, wind

    def model(self, movable):
        at = self.room(0x118)
        self.put(at, 0x115, movable, 1)
        self.models.append(SCENE + at)
        return SCENE + at

    def surface(self, vertex_type, material, model):
        """material: None (none of its own: the default material's record of the type), or its
        records' (vertex type, wind_motion) in order; the first of the surface's type answers,
        else the first. The kept byte is its own material's answer, KEPT_NONE without one."""
        surface, kept = self.room(0x50), KEPT_NONE
        self.put(surface, 0x48, vertex_type)
        self.put(surface, 0x1C, 0)
        if material is not None:
            instance, records = self.room(0x228), self.room(0x94 * len(material))
            self.put(surface, 0x1C, SCENE + instance)
            self.put(instance, 0x21C, SCENE + records)
            self.put(instance, 0x220, len(material))
            made = [self.record(key, wind, records + 0x94 * i) for i, (key, wind) in enumerate(material)]
            _, key, wind = next((r for r in made if r[1] == vertex_type), made[0])
            kept = KEPT_SKINNED if key in SKINNED else KEPT_WIND if wind else KEPT_PLAIN
        instance = self.room(0x40)
        self.put(instance, 0x38, SCENE + surface)
        self.put(instance, 0x3C, model)
        self.kept[SCENE + instance] = kept
        self.instances.append(SCENE + instance)
        return SCENE + instance

    def some_surface(self):
        rng = self.rng
        vertex_type = 1 << rng.randrange(15)
        other = lambda: rng.choice([1 << bit for bit in range(15) if 1 << bit != vertex_type])
        material = rng.choice((
            None,
            [(vertex_type, self.wind())],
            [(other(), self.wind()), (other(), self.wind()), (vertex_type, self.wind()), (0xFFFFFFFF, 0)],
            [(other(), self.wind()), (0xFFFFFFFF, 0)]))          # no record of the type: the first answers
        model = rng.choice(self.models) if self.models and rng.randrange(3) else self.model(rng.choice((0, 0, 1, 0xFF)))
        return self.surface(vertex_type, material, model)

    def culled(self, instances):
        """A cull's result: the surface instances' pointers, in order."""
        at = self.room(4 * len(instances) + 4)
        for i, instance in enumerate(instances):
            self.put(at, 4 * i, instance)
        return SCENE + at, len(instances)


def pushed_case(rng, what, first, sizes, switch=(0, 0), every=False):
    """sizes: per cascade (casters culled, casters of the frame before); switch: use_one_material
    at the push and at the split."""
    scene = Scene(rng)
    if every:                                                    # each vertex type, flag and material shape
        for bit in range(15):
            for wind in (0, 1, 0xFF):
                for movable in (0, 1, 0xFF):
                    key, model = 1 << bit, scene.model(movable)
                    scene.surface(key, None, model)
                    scene.surface(key, [(key, wind)], model)
                    scene.surface(key, [(8 if bit != 3 else 1, 1 - bool(wind)), (key, wind)], model)
                    scene.surface(key, [(1 << ((bit + 5) % 15), wind), (0xFFFFFFFF, 0)], model)
    for _ in range(max(1, max(n for n, _ in sizes) // 3)):
        scene.some_surface()
    crossing = {instance: rng.randrange(2) for instance in scene.instances}
    lists = []
    for n_now, n_before in sizes:
        now = list(scene.instances) if every else [rng.choice(scene.instances) for _ in range(n_now)]
        before = [caster_any(rng, rng.choice(scene.instances), rng.randrange(3) == 0) for _ in range(n_before)]
        old = [caster_any(rng, rng.choice(scene.instances), 1) for _ in range(rng.randrange(5))]
        lists.append({A: old, B: list(old), D: before, "now": now, "culled": scene.culled(now)})
    moved = [(model, rng.choice((0, 1, 0xFF))) for model in scene.models if rng.randrange(3) == 0]
    defaults = b"".join(struct.pack("<I", SCENE + at) for at, _, _ in scene.defaults)
    return {"what": what, "first": first, "lists": lists, "scene": bytes(scene.memory), "defaults": defaults,
            "switch": switch, "crossing": lambda instance: crossing[instance], "moved": moved, "kept": scene.kept,
            "crossings": crossing}


def caster_any(rng, surface, crosses):
    """A caster of an earlier frame: any loose bytes, a kept byte of any meaning too."""
    return struct.pack("<IB3s", surface, crosses, bytes(rng.choice((KEPT_PLAIN, KEPT_WIND, KEPT_SKINNED, rng.randrange(256)))
                                                      for _ in range(3)))


def pushed_cases():
    rng = random.Random(3673)
    yield pushed_case(rng, "every vertex type, wind_motion, movable byte and material shape", 0, [(0, 0)] * 4, every=True)
    yield pushed_case(rng, "the same against a frame before", 0, [(0, 300), (0, 500), (0, 40), (0, 0)], every=True)
    yield pushed_case(rng, "use_one_material on", 0, [(0, 100)] * 4, switch=(1, 1), every=True)
    yield pushed_case(rng, "use_one_material set after the push", 0, [(0, 100)] * 4, switch=(0, 0xFF), every=True)
    yield pushed_case(rng, "use_one_material cleared after the push", 0, [(0, 100)] * 4, switch=(1, 0), every=True)
    yield pushed_case(rng, "empty lists", 0, [(0, 0), (0, 7), (0, 0), (0, 0)])
    yield pushed_case(rng, "mixed lists", 0, [(700, 650), (500, 520), (300, 0), (1, 1)])
    yield pushed_case(rng, "from cascade 1", 1, [(400, 380), (350, 360), (90, 100), (0, 0)])
    yield pushed_case(rng, "full lists", 0, [(ROOM, ROOM), (ROOM, 2000), (9, 9), (0, 0)])


def make_case(rng, what, first, sizes, surfaces, zero_in_d=False):
    """sizes: per cascade (C, D); surfaces(rng) a surface; the stub keeps 3 of 4 (surface, cascade)."""
    lists = []
    for n_now, n_before in sizes:
        before = [caster(rng, 0 if zero_in_d and rng.randrange(20) == 0 else surfaces(rng), rng.randrange(3) == 0)
                  for _ in range(n_before)]
        now = [caster(rng, surfaces(rng), rng.randrange(2)) for _ in range(n_now)]
        old = [caster(rng, surfaces(rng), 1) for _ in range(rng.randrange(5))]
        lists.append({A: old, B: list(old), C: now, D: before})
    salt = rng.randrange(1 << 32)
    return {"what": what, "first": first, "lists": lists,
            "cached": lambda surface, cascade: int((surface * 2654435761 + cascade * 40503 + salt) % 4 != 0)}


def cases():
    rng = random.Random(326)
    few = lambda pool: (lambda r: 0x1000_0000 + 0x40 * r.randrange(pool))
    heap = lambda r: 0x0A00_0000 + 16 * r.randrange(1 << 16)
    bucket = lambda r: r.randrange(1, 1 << 12) << 20
    yield make_case(rng, "empty lists", 0, [(0, 0)] * 4, heap)
    yield make_case(rng, "casters and no frame before", 0, [(40, 0), (0, 30), (5, 5), (0, 0)], heap)
    yield make_case(rng, "a few surfaces repeated in C and in D", 0, [(120, 150), (90, 60), (30, 200), (1, 1)], few(25))
    yield make_case(rng, "repeats, D with surfaces of 0", 0, [(200, 180), (150, 150), (60, 70), (10, 9)], few(40), True)
    yield make_case(rng, "surfaces of one hash bucket", 0, [(300, 300), (250, 280), (100, 90), (20, 30)], bucket)
    yield make_case(rng, "heap-like surfaces, from cascade 1", 1, [(500, 480), (400, 420), (300, 290), (0, 0)], heap)
    yield make_case(rng, "repeats from cascade 1", 1, [(64, 64), (128, 32), (32, 128), (0, 0)], few(16))
    yield make_case(rng, "full lists: 4096 new casters against 4096", 0, [(ROOM, ROOM), (8, 8), (0, 0), (0, 0)],
                    lambda r: 0x0800_0000 + 16 * r.randrange(1 << 20))
    # a C of D's own surfaces, shuffled: every cached caster found
    case = make_case(rng, "this frame's casters the frame before's, shuffled", 0, [(0, 700), (0, 300), (0, 0), (0, 0)], heap)
    for lists in case["lists"]:
        lists[C] = [d[:4] + bytes([rng.randrange(2)]) + d[5:] for d in lists[D]]
        rng.shuffle(lists[C])
    yield case


def main():
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    failed = 0

    def check(what, ok, detail=""):
        nonlocal failed
        failed += not ok
        print(f"  {'ok' if ok else 'FAIL'}  {what}" + (f"\n      {detail}" if not ok and detail else ""))

    check("the site is hooked in the build", bytes(built[SITE - 0x11000 + 0x400:][:1]) == b"\xe9"
          and bytes(original[SITE - 0x11000 + 0x400:][:16]) == bytes.fromhex("8b8330000200 8bab2c000200 89442428"))
    stock_run, build_run = Run(original), Run(bytes(built))
    total = 0
    for case in cases():
        was, now = stock_run.run(case), build_run.run(case)
        what = case["what"]
        drawn = sum(len(was["lists"][(kind, i)][3]) // 8 for kind in (A, B) for i in range(4))
        total += sum(len(lists[C]) for lists in case["lists"])
        for (kind, cascade), lists in was["lists"].items():
            name = {A: "A", B: "B", C: "C", D: "D"}[kind]
            check(f"{what}: cascade {cascade}'s {name} as the original's", lists == now["lists"][(kind, cascade)],
                  f"{len(lists[3]) // 8} / {len(now['lists'][(kind, cascade)][3]) // 8} casters")
        check(f"{what}: is_cached_caster asked the same, in order ({len(was['asked'])})", was["asked"] == now["asked"])
        for key in ("registers", "stack pointer", "frame"):
            check(f"{what}: the {key} as the original's", was[key] == now[key], f"{was[key]!r} / {now[key]!r}")
        if case["what"] == "empty lists":
            check(f"{what}: nothing drawn", drawn == 0)
    check("the push is hooked in the build", bytes(built[PUSH_SITE - 0x11000 + 0x400:][:1]) == b"\xe8"
          and bytes(original[PUSH_SITE - 0x11000 + 0x400:][:5]) == bytes.fromhex("e8900a0000")
          and bytes(built[PUSH_SITE - 0x11000 + 0x400:][:5]) != bytes.fromhex("e8900a0000"))
    strip = lambda casters: [casters[i:i + 5] + casters[i + 6:i + 8] for i in range(0, len(casters), 8)]
    pushed, placed, kinds, moved, asked = 0, {A: 0, B: 0}, set(), 0, 0
    for case in pushed_cases():
        (was_push, was_c, was), (now_push, now_c, now) = stock_run.run_pushed(case), build_run.run_pushed(case)
        what = case["what"]
        split = range(4 - case["first"])
        for cascade, lists in enumerate(case["lists"]):
            culled = [struct.pack("<IB", instance, case["crossings"][instance]) for instance in lists["now"]]
            check(f"{what}: cascade {cascade}'s push leaves the registers and prepare's frame the original's",
                  was_push[cascade] == now_push[cascade])
            check(f"{what}: cascade {cascade}'s C after the push the culled surfaces, in both ({len(culled)})",
                  [c[:5] for c in strip(was_c[cascade][3])] == culled and strip(was_c[cascade][3]) == strip(now_c[cascade][3])
                  and was_c[cascade][:3] == now_c[cascade][:3])
            kept = [now_c[cascade][3][8 * i + 5] for i in range(len(culled))]
            check(f"{what}: cascade {cascade}'s kept bytes what the materials say",
                  kept == [case["kept"][instance] for instance in lists["now"]])
            kinds.update(kept)
            pushed += len(culled) if cascade in split else 0
        for (kind, cascade), lists in was["lists"].items():
            name = {A: "A", B: "B", C: "C", D: "D"}[kind]
            other = now["lists"][(kind, cascade)]
            check(f"{what}: cascade {cascade}'s {name} after the split as the original's",
                  lists[:3] == other[:3] and strip(lists[3]) == strip(other[3]),
                  f"{len(lists[3]) // 8} / {len(other[3]) // 8} casters")
            if kind in (A, B) and cascade in split:
                placed[kind] += len(lists[3]) // 8
        for run_c, after, who in ((was_c, was, "the original"), (now_c, now, "the build")):
            check(f"{what}: the split leaves C as the push made it, in {who}",
                  all(run_c[cascade] == after["lists"][(C, cascade)] for cascade in range(4)))
        check(f"{what}: D as it was, in both",
              all(run["lists"][(D, cascade)][3] == b"".join(lists[D]) for run in (was, now)
                  for cascade, lists in enumerate(case["lists"])))
        every = [(instance, cascade) for cascade in split for instance in case["lists"][cascade]["now"]]
        left = [(instance, cascade) for instance, cascade in every if case["switch"][1] or case["kept"][instance] == KEPT_NONE]
        check(f"{what}: the original asks is_cached_caster about every caster ({len(every)}), the build about those "
              f"left to it ({len(left)}), in order", was["asked"] == every and now["asked"] == left)
        asked += len(left)
        for key in ("registers", "stack pointer", "frame"):
            check(f"{what}: after the split the {key} as the original's", was[key] == now[key], f"{was[key]!r} / {now[key]!r}")
        moved += len(case["moved"])
    check("every kind of kept byte was made", kinds == {KEPT_NONE, KEPT_PLAIN, KEPT_WIND, KEPT_SKINNED})
    check("casters went to A, to B and to neither", placed[A] > 0 and placed[B] > 0 and placed[A] + placed[B] < pushed,
          f"{placed} of {pushed}")
    if failed:
        raise SystemExit(f"patch 326: {failed} failed")
    print(f"patch 326: the split of {total} casters over 9 stages (repeats, surfaces of 0 in D, one hash bucket, "
          f"4096 against 4096, from cascade 0 and 1): A and B byte for byte, the same questions to "
          f"is_cached_caster, C and D untouched, EBX, EBP, ESP and the frame the original's")
    print(f"patch 326: {pushed} casters pushed and split over 9 stages with the game's is_cached_caster (every vertex "
          f"type, wind_motion, material shape, the default material, use_one_material off, on, set and cleared after "
          f"the push, {moved} models' movable bytes written between the push and the split): {placed[A]} to A, "
          f"{placed[B]} to B, the rest left out, each as the original's; the build asked is_cached_caster about "
          f"{asked}, those with no material of their own or under use_one_material")


if __name__ == "__main__":
    main()
