#!/usr/bin/env python3
"""Run patch 238 (the Rust patch `sort_surfaces`, sort_surfaces_026g.asm and
.c) beside the original on made-up render lists.

    python check_sort_surfaces_026g.py <original survarium.exe>

Requires Python `unicorn`. The exe's sections are loaded as they are, the
original's and the default build's, and each runs renderer::sort_models
(0x13C160) on the same made-up scene: surfaces whose material effects come
from their instance's table (get_material_effects, a key found or not) or
from the defaults by vertex input type (use_one_material, or no table),
techniques of two LODs (get_shader_lod_index's own test), passes whose
vertex and pixel shaders and texture lists are shared among a few, so that
many surfaces tie on every key, and factors of every kind (equal, 3.0, by
the band, zero, infinite, NaN). Each of 1500 cases draws r_sort_by_distance,
r_sort0, r_sort2 and use_one_material, the stage, by LOD, and a list of 0 to
1200 surfaces (most over 16, so the introsort's partitions, its recursion
and both insertion sorts run). Both must leave the same list (the order, its
end), the same scene (every shader's reference count among it) and EBX,
ESI, EDI, EBP and ESP, and return.

The heap sort the introsort falls back to past its depth limit needs a list
made against the median of three; it is run directly instead: the
original's partial_sort (0x1477D0, first to last) and the build's
sort_surfaces_heap on the same 600 lists of entries, the same order.

Prints the instructions each takes (Unicorn's count).
"""
import os
import random
import struct
import sys

from unicorn import Uc, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESI,
                               UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP, UC_X86_REG_EIP)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

SORT_MODELS, PARTIAL_SORT = 0x13C160, 0x1477D0
SITES = {SORT_MODELS: "sort_surfaces_sort_models"}
FLAGS = {"by_distance": 0x1F1D97B, "keys": 0x1F1D97C, "band": 0x1F1D97E, "one_material": 0x1F1D991}
DEFAULT_EFFECTS = 0x1E1B7BC                 # the default material effects by vertex input type index
LOD_OPTIONS = 0x2260498                     # get_shader_lod_index's options: +0E8h the mode, +131h on
STUBS, SCENE, STACK = 0x30000000, 0x30100000, 0x37000000
SCENE_SIZE = 0x400000
RETURN = STUBS
GPRS = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)
INPUT_TYPES = [1 << k for k in range(15)]   # vertex_input_type_index's one-bit types
KEYS = INPUT_TYPES + [3, 5, 0x8000]         # a table's keys (use_one_material takes them as types: 4000h)
STAGES = (0, 1, 3, 0x1A)
COUNTED = 40                                # the cases whose instructions are counted


class Machine:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        for at, size in ((STUBS, 0x1000), (SCENE, SCENE_SIZE), (STACK, 0x100000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        emu.mem_write(RETURN, b"\xf4")
        self.steps = 0

    def count(self, _emu, _address, _size, _data):
        self.steps += 1

    def call(self, start, regs, args=(), count=False):
        """Runs `start` as called from RETURN; the instructions it took when
        `count` (a hook on every instruction: slow)."""
        emu = self.emu
        sp = STACK + 0xFF000
        for value in reversed((RETURN,) + tuple(args)):
            sp -= 4
            emu.mem_write(sp, struct.pack("<I", value & 0xFFFFFFFF))
        for reg, value in regs.items():
            emu.reg_write(reg, value)
        emu.reg_write(UC_X86_REG_ESP, sp)
        self.steps = 0
        hook = emu.hook_add(UC_HOOK_CODE, self.count) if count else None
        emu.emu_start(start, RETURN, count=200_000_000)
        if hook is not None:
            emu.hook_del(hook)
        if emu.reg_read(UC_X86_REG_EIP) != RETURN:
            raise RuntimeError(f"{start:#x} did not return (at {emu.reg_read(UC_X86_REG_EIP):#x})")
        return self.steps

    def gprs(self):
        return [self.emu.reg_read(r) for r in GPRS]


class Scene:
    """Made-up objects laid out from SCENE: (address, bytes) writes."""

    def __init__(self):
        self.at, self.writes = SCENE, []

    def alloc(self, size):
        address = self.at
        self.at += (size + 15) & ~15
        assert self.at < SCENE + SCENE_SIZE
        return address

    def put(self, address, data):
        self.writes.append((address, data))

    def word(self, address, value):
        self.put(address, struct.pack("<I", value & 0xFFFFFFFF))

    def obj(self, size, fields):
        address = self.alloc(size)
        self.put(address, bytes(size))
        for offset, value in fields.items():
            self.word(address + offset, value)
        return address


def a_factor(rng, pool):
    kind = rng.randrange(12)
    if kind < 5:
        return rng.choice(pool)
    if kind < 9:
        return struct.pack("<f", rng.choice([rng.uniform(0, 6), rng.uniform(2.9, 3.1), float(rng.randrange(7))]))
    return struct.pack("<f", rng.choice([3.0, 0.0, -0.0, float("inf"), float("-inf"), float("nan"), 1e-40]))


def make_scene(rng, n, stage):
    s = Scene()
    hw = lambda value: s.obj(16, {8: value})             # a resource's +4 object, its +8 the hardware shader
    vertex = [s.obj(16, {4: hw(rng.randrange(1, 6) * 0x100)}) for _ in range(rng.randrange(1, 5))]
    textures = [s.obj(16, {}) for _ in range(6)]
    pixel = []
    for _ in range(rng.randrange(1, 7)):
        items = [rng.choice(textures) for _ in range(rng.randrange(0, 4))]
        array = s.alloc(4 * max(len(items), 1))
        for i, t in enumerate(items):
            s.word(array + 4 * i, t)
        listing = s.obj(16, {4: array, 8: array + 4 * len(items)})
        pixel.append(s.obj(16, {0: rng.randrange(1, 4), 4: hw(rng.randrange(1, 4) * 0x100), 0xC: listing}))
    passes = [s.obj(0x20, {8: rng.choice(vertex), 0x10: rng.choice(pixel)}) for _ in range(rng.randrange(1, 9))]

    def technique():
        return s.obj(16, {8: s.obj(16, {0: rng.choice(passes)})})

    def effect():
        effect = s.alloc(0x5630)
        s.put(effect, bytes(0x5630))
        s.word(effect + 0x5624, s.obj(16, {0: technique(), 4: technique()}))
        return effect

    effects = [effect() for _ in range(rng.randrange(1, 5))]

    def fill_effects(at):
        s.word(at + 0x28 + 4 * stage, rng.choice(effects))
        s.put(at + 4, bytes([rng.randrange(3)]))
        s.put(at + 0xD, bytes([rng.randrange(3)]))

    tables = []
    for _ in range(rng.randrange(1, 4)):
        count = rng.randrange(1, 4)
        entries = s.alloc(0x94 * count)
        s.put(entries, bytes(0x94 * count))
        keys = rng.sample(KEYS, count)
        for i in range(count):
            s.word(entries + 0x94 * i + 0x24, keys[i])
            fill_effects(entries + 0x94 * i)
        tables.append((s.obj(0x230, {0x21C: entries, 0x220: count}), keys))
    defaults = []
    for _ in range(15):
        d = s.alloc(0x94)
        s.put(d, bytes(0x94))
        fill_effects(d)
        defaults.append(d)
    factors = [a_factor(rng, [b"\0\0\0\0"]) for _ in range(4)]
    instances = []
    for _ in range(n):
        if rng.random() < 0.6 and tables:
            owner, keys = rng.choice(tables)
            key = rng.choice(keys) if rng.random() < 0.8 else rng.choice(KEYS)
        else:
            owner, key = 0, rng.choice(INPUT_TYPES)
        surface = s.obj(0x50, {0x1C: owner, 0x48: key})
        instance = s.obj(0x60, {0x38: surface})
        s.put(instance + 0x58, struct.pack("<f", rng.uniform(0, 0.02)))
        s.put(instance + 0x5C, a_factor(rng, factors))
        instances.append(instance)
    array = s.alloc(4 * max(n, 1))
    for i, instance in enumerate(instances):
        s.word(array + 4 * i, instance)
    vector = s.obj(16, {0: array, 4: array + 4 * n, 8: array + 4 * n})
    options = s.obj(0x140, {0xE8: rng.choice([0, 0, 1, 2])})
    s.put(options + 0x131, bytes([rng.choice([0, 1, 1])]))
    return s, vector, array, defaults, options


def install(m, scene, defaults, options, flags):
    m.emu.mem_write(SCENE, bytes(SCENE_SIZE))
    for address, data in scene.writes:
        m.emu.mem_write(address, data)
    for i, d in enumerate(defaults):
        m.emu.mem_write(DEFAULT_EFFECTS + 4 * i, struct.pack("<I", d))
    m.emu.mem_write(DEFAULT_EFFECTS + 4 * 0x4000, struct.pack("<I", defaults[0]))
    m.emu.mem_write(LOD_OPTIONS, struct.pack("<I", options))
    for name, at in FLAGS.items():
        m.emu.mem_write(at, bytes([flags[name]]))


def check_sorts(stock, patched, rng):
    failed, steps, cases = 0, [0, 0], 1500
    for n in range(cases):
        count = rng.choice([0, 1, 2, 3, 5, 15, 16, 17, 18, 33, rng.randrange(0, 120), rng.randrange(17, 400),
                            rng.randrange(400, 1200)])
        stage = rng.choice(STAGES)
        scene, vector, array, defaults, options = make_scene(rng, count, stage)
        flags = {name: rng.choice([0, 0, 1]) for name in FLAGS}
        by_lod = rng.choice([0, 1, 0x100])          # the low byte alone is read
        regs = {r: rng.getrandbits(32) for r in GPRS[:-1]}
        regs.update({UC_X86_REG_EAX: rng.getrandbits(32), UC_X86_REG_ECX: rng.getrandbits(32),
                     UC_X86_REG_EDX: rng.getrandbits(32)})
        out = []
        for i, m in enumerate((stock, patched)):
            install(m, scene, defaults, options, flags)
            steps[i] += m.call(SORT_MODELS, regs, args=(vector, stage, by_lod), count=n < COUNTED)
            out.append((bytes(m.emu.mem_read(SCENE, scene.at - SCENE)), m.gprs()))
        if out[0] != out[1]:
            if failed < 5:
                a = struct.unpack(f"<{count}I", out[0][0][array - SCENE:array - SCENE + 4 * count])
                b = struct.unpack(f"<{count}I", out[1][0][array - SCENE:array - SCENE + 4 * count])
                where = next((i for i in range(count) if a[i] != b[i]), None)
                print(f"  FAIL  case {n}: {count} surfaces, flags {flags}, stage {stage}, by LOD {by_lod}: "
                      f"first difference at {where}, registers {out[0][1] == out[1][1]}")
            failed += 1
    print(f"  {'ok' if not failed else 'FAIL'}  sort_models, {cases} lists of 0 to 1200 surfaces: the order, the "
          f"scene (reference counts) and EBX..ESP the original's; instructions over the first {COUNTED} "
          f"{steps[0]} -> {steps[1]} ({steps[1] / max(steps[0], 1):.2f})")
    return failed


def check_heap(stock, patched, rng, heap):
    """The original's entries (0x13BFA0's layout) to partial_sort, the same
    surfaces as the build's entries (sort_surfaces_026g.c: the material key as a
    64-bit number, the pixel shader's key and its texture list) to sort_surfaces_heap."""
    failed, cases = 0, 600
    for n in range(cases):
        count = rng.choice([0, 1, 2, 3, 4, 7, 16, 17, rng.randrange(2, 300)])
        flags = {name: rng.choice([0, 0, 1]) for name in FLAGS}
        s = Scene()
        textures = [s.obj(16, {}) for _ in range(4)]
        shaders = []
        for _ in range(rng.randrange(1, 5)):
            items = sorted(rng.choice(textures) for _ in range(rng.randrange(0, 3)))
            array = s.alloc(4 * max(len(items), 1))
            for i, t in enumerate(items):
                s.word(array + 4 * i, t)
            listed = s.obj(16, {4: array, 8: array + 4 * len(items)})
            shaders.append((s.obj(16, {0: 2, 0xC: listed}), listed))
        pool = [a_factor(rng, [b"\0\0\0\0"]) for _ in range(3)]
        stock_entries, built_entries = [], []
        for i in range(count):
            (shader, listed), instance = rng.choice(shaders), SCENE + 0x100000 + 4 * i
            vertex, pixel = rng.randrange(1, 4) * 0x100, rng.randrange(1, 4) * 0x100
            factor, rank, kind = a_factor(rng, pool), rng.randrange(3), rng.randrange(3)
            stock_entries.append(struct.pack("<IIII4sBBH", shader, instance, vertex, pixel, factor, rank, kind, 0))
            material = kind << 40 | (255 - rank) << 32 | vertex if flags["keys"] else 0
            built_entries.append(struct.pack("<QII4sI", material, pixel, listed, factor, instance))
        first = s.alloc(24 * max(count, 1))
        order = s.obj(16, {0: 1 if not flags["by_distance"] else 0})
        s.put(order + 4, bytes([flags["keys"], flags["band"]]))
        out = []
        for m, entries, run, place in (
                (stock, stock_entries, lambda m: m.call(PARTIAL_SORT, {UC_X86_REG_EAX: first + 24 * count},
                                                        args=(first, first + 24 * count, 0)), 4),
                (patched, built_entries, lambda m: m.call(heap, {}, args=(order, first, first + 24 * count)), 20)):
            install(m, s, [0] * 15, 0, flags)
            m.emu.mem_write(first, b"".join(entries))
            run(m)
            out.append([bytes(m.emu.mem_read(first + 24 * i + place, 4)) for i in range(count)])
        if out[0] != out[1]:
            if failed < 5:
                print(f"  FAIL  heap case {n}: {count} entries, flags {flags}")
            failed += 1
    print(f"  {'ok' if not failed else 'FAIL'}  the heap sort, {cases} lists: partial_sort's order")
    return failed


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    late = open(base.late_join_bin(), "rb").read()
    built, _ = base.build(original, "section", code, None, late)
    hooks = {h[0]: h[2] for h in base.RUST_HOOKS if h[2].startswith("sort_surfaces_")}
    if hooks != SITES:
        sys.exit(f"the build hooks {[(hex(v), s) for v, s in hooks.items()]}, not the site")
    heap = base.arena().symbols["sort_surfaces_heap"]
    stock, patched = Machine(original), Machine(bytes(built))
    failed = check_sorts(stock, patched, random.Random(238))
    failed += check_heap(stock, patched, random.Random(239), heap)
    if failed:
        sys.exit(f"{failed} check(s) failed")
    print("all cases passed")


if __name__ == "__main__":
    main()
