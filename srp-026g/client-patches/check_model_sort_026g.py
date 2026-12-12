#!/usr/bin/env python3
"""Run patch 360 (the Rust patch `model_sort`: renderer::sort_models in the same order) in the
default build and the original exe on the same lists, and require the same order.

    python check_model_sort_026g.py <original survarium.exe> [captured lists...]

Requires Python `unicorn`. The exe's sections are loaded as they are; each list is sorted by
the game's own call of renderer::sort_models (0x13C160), from stage_gbuffer::execute's call
(0x177B6F, to 0x177B74) or stage_shadow_direct::prepare_visibile_objects's (0x175503, to
0x175508), the arguments pushed as the game pushes them. The surfaces are made up the way the
game's are: an instance (+38h its render surface, +5Ch its sort factor), its render surface
(+1Ch a material instance, whose one record is its material effects; or none, the default
material's effects by the vertex key, the table 0x1E1B7BC), the stage's effect, its
techniques, the first pass, its vertex and pixel shaders (their hardware holders' +8, the
pixel shader's texture list +0Ch). get_shader_lod_index (0x158D20, patched by the distance
detail) is a stub in both, its answer drawn for each surface.

- 1500 seeded lists of 0 to 3000 surfaces, at both sites and with LOD flags 1, 0, 100h and
  FFh: few or many shaders, texture lists with the same textures at other addresses, lists
  that start another, empty ones; factors with ties, +-0, infinities, denormals;
- lists the depth limit sends into the heap sort: McIlroy's adversary plays against the
  original's predicate (0x13C090, its answers made up) and its values are then the factors;
  the original must have reached its heap sort (0x1477D0);
- the game's own sort taking it: each console sort switch on, a NaN factor;
- captured lists (the diagnostic build's dump of a real match, its format in `captured`).

The build must sort each list itself (its call of the game's sort_models counted), but for the
switches and the NaN, where it must call it. Compared after each: the list's slots and end, every byte of the made-up objects (the
original's reference counts back where they were; the patch writes none), EBX, ESI, EDI, EBP
and ESP. Stubbed imports: VirtualAlloc (fresh zeroed room), VirtualFree, GetCurrentThreadId.
"""
import os
import random
import struct
import sys

from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ESP,
                               UC_X86_REG_EBP, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EIP)

if len(sys.argv) > 1:
    os.environ.setdefault("SRP_026G_EXE", sys.argv[1])
import patch_026g as base

SITES = {"gbuffer": (0x177B6F, 0x177B74), "shadow": (0x175503, 0x175508)}
LOD_INDEX, PREDICATE, HEAP_SORT, SORT_MODELS = 0x158D20, 0x13C090, 0x1477D0, 0x13C160
SWITCHES = (0x1F1D97B, 0x1F1D97C, 0x1F1D97E)
DEFAULT_EFFECTS = 0x1E1B7BC
OBJECTS, OBJECTS_SIZE = 0x30000000, 0x8000000
STUBS, STACK, ROOM = 0x3E000000, 0x3C000000, 0x40000000
IMPORTS = {0x87015C: "VirtualAlloc", 0x870160: "VirtualFree", 0x870118: "GetCurrentThreadId"}
POPS = {"VirtualAlloc": 16, "VirtualFree": 12, "GetCurrentThreadId": 0}
KEPT = (UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI, UC_X86_REG_EBP, UC_X86_REG_ESP)
GAME = {UC_X86_REG_EBX: 0x11111111, UC_X86_REG_EBP: 0x22222222, UC_X86_REG_ESI: 0x33333333,
        UC_X86_REG_EDI: 0x44444444, UC_X86_REG_EAX: 0x55555555, UC_X86_REG_ECX: 0x66666666,
        UC_X86_REG_EDX: 0x77777777}
LIMIT = 2_000_000_000


class World:
    """Made-up objects at OBJECTS, the same bytes in both machines."""

    def __init__(self):
        self.mem = bytearray()
        self.lod = {}               # instance -> get_shader_lod_index's AL
        self.default = {}           # default effects' slot -> material effects

    def alloc(self, size):
        at = OBJECTS + len(self.mem)
        self.mem += bytes((size + 15) & ~15)
        return at

    def put(self, at, fmt, *values):
        struct.pack_into(fmt, self.mem, at - OBJECTS, *values)

    def words(self, values):
        at = self.alloc(4 * max(len(values), 1))
        self.put(at, f"<{len(values)}I", *values)
        return at

    def texture_list(self, textures):
        array = self.words(textures)
        made = self.alloc(0x10)
        self.put(made + 4, "<II", array, array + 4 * len(textures))
        return made

    def pixel_shader(self, shader, textures):
        """A pixel shader: its hardware holder's +8 `shader`, the texture list `textures`."""
        hardware = self.alloc(0x10)
        self.put(hardware + 8, "<I", shader)
        ps = self.alloc(0x10)
        self.put(ps, "<II", 1, hardware)                         # its references, its hardware
        self.put(ps + 0xC, "<I", textures)
        return ps

    def pass_of(self, ps, vertex):
        hardware = self.alloc(0x10)
        self.put(hardware + 8, "<I", vertex)
        vs = self.alloc(0x10)
        self.put(vs, "<II", 1, hardware)
        p = self.alloc(0x20)
        self.put(p + 8, "<I", vs)
        self.put(p + 0x10, "<I", ps)
        technique = self.alloc(0x10)
        self.put(technique + 8, "<I", self.words([p]))
        return technique

    def effects(self, stages, flags=(0, 0)):
        """Material effects whose effect of each stage in `stages` has techniques from
        (pixel shader, vertex shader id) pairs, one a shader LOD."""
        me = self.alloc(0x94)
        self.put(me + 4, "<B", flags[0])
        self.put(me + 0xD, "<B", flags[1])
        for stage, pairs in stages.items():
            effect = self.alloc(0x5630)
            self.put(effect + 0x5624, "<I", self.words([self.pass_of(ps, vs) for ps, vs in pairs]))
            self.put(me + 0x28 + 4 * stage, "<I", effect)
        return me

    def material(self, me):
        material = self.alloc(0x230)
        self.put(material + 0x21C, "<II", me, 1)                 # one record (its key +24h 0: any key takes it)
        return material

    def instance(self, factor_bits, lod, material=None, default_slot=None):
        surface = self.alloc(0x50)
        if material is not None:
            self.put(surface + 0x1C, "<I", material)
            self.put(surface + 0x48, "<I", 1)
        else:
            self.put(surface + 0x48, "<I", 1 << default_slot)    # vertex_input_type_index: the bit's number
        instance = self.alloc(0x60)
        self.put(instance + 0x38, "<I", surface)
        self.put(instance + 0x5C, "<I", factor_bits)
        self.lod[instance] = lod
        return instance

    def vector(self, instances):
        slots = self.words(instances)
        vector = self.alloc(0x10)
        self.put(vector, "<III", slots, slots + 4 * len(instances), slots + 4 * len(instances))
        return vector


class Machine:
    def __init__(self, data):
        self.emu = emu = Uc(UC_ARCH_X86, UC_MODE_32)
        for _, rva, vsize, raw, rsize, _ in base.Headers(data).sections(data):
            start = base.IMAGE_BASE + rva
            emu.mem_map(start, (max(vsize, rsize) + 0xFFF) & ~0xFFF, UC_PROT_ALL)
            emu.mem_write(start, bytes(data[raw:raw + min(rsize, vsize or rsize)]))
        self.image = {at: bytes(emu.mem_read(at, 1)) for at in SWITCHES}
        for at, size in ((OBJECTS, OBJECTS_SIZE), (STUBS, 0x1000), (STACK - 0x800000, 0x900000),
                         (ROOM, 0x10000000)):
            emu.mem_map(at, size, UC_PROT_ALL)
        self.stubs = {}
        for i, (slot, name) in enumerate(IMPORTS.items()):
            self.stub(STUBS + 0x10 * i, name)
            self.word(slot, STUBS + 0x10 * i)
        self.stubs[LOD_INDEX] = "lod"
        for at in self.stubs:
            emu.hook_add(UC_HOOK_CODE, self.step, begin=at, end=at)
        self.counted = {HEAP_SORT: 0, SORT_MODELS: 0}
        for at in self.counted:
            emu.hook_add(UC_HOOK_CODE, self.count, begin=at, end=at)
        self.adversary = None
        emu.hook_add(UC_HOOK_CODE, self.predicate, begin=PREDICATE, end=PREDICATE)
        self.room, self.world, self.steps = ROOM, None, 0

    def word(self, at, value):
        self.emu.mem_write(at, struct.pack("<I", value & 0xFFFFFFFF))

    def read(self, at):
        return struct.unpack("<I", self.emu.mem_read(at, 4))[0]

    def stub(self, at, name):
        self.emu.mem_write(at, b"\xCC")
        self.stubs[at] = name

    def ret(self, result, pops):
        sp = self.emu.reg_read(UC_X86_REG_ESP)
        self.emu.reg_write(UC_X86_REG_EAX, result)
        self.emu.reg_write(UC_X86_REG_ESP, sp + 4 + pops)
        self.emu.reg_write(UC_X86_REG_EIP, self.read(sp))

    def step(self, emu, address, size, _):
        name = self.stubs[address]
        sp = emu.reg_read(UC_X86_REG_ESP)
        if name == "lod":                        # stdcall (the instance), AL; EAX's other bytes as they were
            al = self.world.lod[self.read(sp + 4)]
            self.ret((emu.reg_read(UC_X86_REG_EAX) & ~0xFF) | al, 4)
        elif name == "VirtualAlloc":
            size = self.read(sp + 8)
            result, self.room = self.room, self.room + ((size + 0xFFFF) & ~0xFFFF)
            self.ret(result, POPS[name])
        else:
            self.ret(1, POPS[name])

    def count(self, emu, address, size, _):
        self.counted[address] += 1

    def predicate(self, emu, address, size, _):
        """With an adversary: its answer for (stack argument, ESI), `ret 4`."""
        if self.adversary is None:
            return
        sp = emu.reg_read(UC_X86_REG_ESP)
        a, b = self.read(self.read(sp + 4) + 4), self.read(emu.reg_read(UC_X86_REG_ESI) + 4)
        self.ret(int(self.adversary.less(a, b)), 4)

    def sort(self, world, site, list_, stage, lod, switches=(0, 0, 0)):
        """The game's call at `site` of sort_models(list_, stage, lod); its state after."""
        self.world = world
        self.emu.mem_write(OBJECTS, bytes(world.mem))
        for slot, me in world.default.items():
            self.word(DEFAULT_EFFECTS + 4 * slot, me)
        for at, on in zip(SWITCHES, switches):
            self.emu.mem_write(at, bytes([on]))
        call, back = SITES[site]
        sp = STACK - 0x100
        self.emu.mem_write(sp, struct.pack("<3I", list_, stage, lod))
        for reg, value in GAME.items():
            self.emu.reg_write(reg, value)
        self.emu.reg_write(UC_X86_REG_ESP, sp)
        try:
            self.emu.emu_start(call, back, count=LIMIT)
        except UcError as error:
            raise SystemExit(f"{site}: {error} at {self.emu.reg_read(UC_X86_REG_EIP):#x}")
        if self.emu.reg_read(UC_X86_REG_EIP) != back:
            raise SystemExit(f"{site}: stopped at {self.emu.reg_read(UC_X86_REG_EIP):#x}")
        return (bytes(self.emu.mem_read(OBJECTS, len(world.mem))),
                tuple(self.emu.reg_read(r) for r in KEPT))


class Adversary:
    """McIlroy's "A killer adversary for quicksort": values made up as the sort asks."""

    def __init__(self, items):
        self.value = {item: None for item in items}
        self.gas, self.solid, self.candidate = len(items), 0, None

    def freeze(self, item):
        self.value[item] = self.solid
        self.solid += 1

    def less(self, a, b):
        if self.value[a] is None and self.value[b] is None:
            self.freeze(a if a == self.candidate else b)
        if self.value[a] is None:
            self.candidate = a
        elif self.value[b] is None:
            self.candidate = b
        va = self.gas if self.value[a] is None else self.value[a]
        vb = self.gas if self.value[b] is None else self.value[b]
        return va < vb


def f32(x):
    return struct.unpack("<I", struct.pack("<f", x))[0]


FACTORS = [0.0, -0.0, 1.0, 0.5, 2.0, 1e-3, 3.4e38, f32(float("inf")), f32(float("-inf")), 1e-45, 1e-40, -1e-40]


def factor_bits(rng, spread):
    pick = rng.random()
    if pick < 0.3:
        return rng.choice([v if isinstance(v, int) else f32(v) for v in FACTORS])
    if pick < 0.6:
        return f32(float(rng.randrange(spread)))
    return f32(rng.uniform(-1e4, 1e4))


def random_case(rng):
    """A made-up list: its world, site, stage, LOD flag, the list."""
    world = World()
    site = rng.choice(["gbuffer", "gbuffer", "shadow"])
    stage = 1 if site == "gbuffer" else 0x1A
    lod = rng.choice([1, 1, 0, 0x100, 0xFF]) if site == "gbuffer" else 0
    n = rng.choice([0, 1, 2, 3, 15, 16, 17, 33, rng.randrange(100), rng.randrange(1000), rng.randrange(3001)])
    shaders = [rng.getrandbits(32) for _ in range(rng.choice([1, 2, 3, 8, 40]))] + [0, 0xFFFFFFFF]
    shaders = shaders[:max(1, rng.randrange(len(shaders) + 1))]
    textures = [rng.getrandbits(32) for _ in range(6)] + [0, 0xFFFFFFFF]
    lists = []
    for _ in range(rng.choice([1, 2, 5, 20, 80])):
        if lists and rng.random() < 0.2:
            lists.append(list(rng.choice(lists)))                # the same textures, another list
        elif lists and rng.random() < 0.2:
            base_list = rng.choice(lists)
            lists.append(base_list[:rng.randrange(len(base_list) + 1)])   # a start of another
        else:
            lists.append([rng.choice(textures) for _ in range(rng.choice([0, 1, 2, 3, 4, 8]))])
    made = [world.texture_list(t) for t in lists]
    pixel = [world.pixel_shader(rng.choice(shaders), rng.choice(made)) for _ in range(len(made) + 2)]
    effects = []
    for _ in range(rng.choice([1, 3, 10, 50])):
        pairs = [(rng.choice(pixel), rng.getrandbits(32)) for _ in range(2)]
        effects.append(world.effects({stage: pairs}, (rng.getrandbits(8), rng.getrandbits(8))))
    materials = [world.material(me) for me in effects]
    for slot in range(15):
        world.default[slot] = rng.choice(effects)
    spread = rng.choice([2, 10, 1000])
    instances = []
    for _ in range(n):
        lod_al = rng.choice([0, 1])
        if rng.random() < 0.2:
            instances.append(world.instance(factor_bits(rng, spread), lod_al, default_slot=rng.randrange(15)))
        else:
            instances.append(world.instance(factor_bits(rng, spread), lod_al, material=rng.choice(materials)))
    return world, site, stage, lod, world.vector(instances)


def flat_case(values):
    """One shader and one texture list: the factors alone order the list."""
    world = World()
    me = world.effects({1: [(world.pixel_shader(7, world.texture_list([1, 2])), 9)] * 2,
                        0x1A: [(world.pixel_shader(7, world.texture_list([1, 2])), 9)] * 2})
    material = world.material(me)
    instances = [world.instance(f32(float(v)), 0, material=material) for v in values]
    return world, instances


def captured(path):
    """The diagnostic build's lists: "SMC1", then for each call u32 stage, lod, n, n x (u32 shader,
    texture list, factor bits, get_shader_lod_index's AL), u32 m, m x (u32 texture list, count,
    count x u32 texture)."""
    data = open(path, "rb").read()
    if data[:4] != b"SMC1":
        raise SystemExit(f"{path}: not a capture")
    at = 4
    while at < len(data):
        stage, lod, n = struct.unpack_from("<3I", data, at)
        at += 12
        surfaces = [struct.unpack_from("<4I", data, at + 16 * i) for i in range(n)]
        at += 16 * n
        (m,) = struct.unpack_from("<I", data, at)
        at += 4
        lists = {}
        for _ in range(m):
            address, count = struct.unpack_from("<2I", data, at)
            lists[address] = list(struct.unpack_from(f"<{count}I", data, at + 8))
            at += 8 + 4 * count
        world = World()
        made, materials = {}, {}
        for shader, address, _, _ in surfaces:
            key = (shader, address)
            if key not in materials:
                if address not in made:
                    made[address] = world.texture_list(lists[address])
                ps = world.pixel_shader(shader, made[address])
                me = world.effects({stage: [(ps, 0)] * 2})
                materials[key] = world.material(me)
        instances = [world.instance(bits, al & 0xFF, material=materials[(shader, address)])
                     for shader, address, bits, al in surfaces]
        yield world, ("gbuffer" if stage == 1 else "shadow"), stage, lod, world.vector(instances)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    original = open(sys.argv[1], "rb").read()
    code = open(base.default_bin("section"), "rb").read()
    built, _ = base.build(original, "section", code, None, open(base.late_join_bin(), "rb").read())
    machines = [Machine(original), Machine(bytes(built))]
    failed = 0
    steps = [0, 0]

    def both(case, switches=(0, 0, 0), label="", game_sort=False):
        """Both machines on `case`; the build must sort it itself, or call the game's when
        `game_sort`."""
        nonlocal failed
        before = machines[1].counted[SORT_MODELS]
        world, site, stage, lod, list_ = case
        results = []
        for i, machine in enumerate(machines):
            results.append(machine.sort(world, site, list_, stage, lod, switches))
        same = results[0] == results[1] and (machines[1].counted[SORT_MODELS] > before) == game_sort
        if not same:
            failed += 1
            print(f"  FAIL  {label}: {site} stage {stage:#x} lod {lod:#x}, "
                  f"{(len(world.mem))} bytes, kept {[hex(r) for r in results[0][1]]} / {[hex(r) for r in results[1][1]]}")
        return same

    rng = random.Random(360)
    cases = 1500
    for i in range(cases):
        both(random_case(rng), label=f"case {i}")
    print(f"  {'ok' if not failed else 'FAIL'}  {cases} made-up lists, each sorted by the build itself: the same "
          "order, objects and registers")

    heap_lists = 0
    for n in (200, 600, 1500, 3000):
        world, instances = flat_case(range(n))
        original_machine = machines[0]
        original_machine.adversary = Adversary(instances)
        original_machine.sort(world, "shadow", world.vector(instances), 0x1A, 0)
        adversary, original_machine.adversary = original_machine.adversary, None
        values = [adversary.gas if adversary.value[i] is None else adversary.value[i] for i in instances]
        world, instances = flat_case(values)
        before = original_machine.counted[HEAP_SORT]
        same = both((world, "shadow", 0x1A, 0, world.vector(instances)), label=f"adversary {n}")
        heap_lists += original_machine.counted[HEAP_SORT] > before and same
    print(f"  {'ok' if heap_lists == 4 else 'FAIL'}  {heap_lists} of 4 adversary lists sent the original into "
          f"its heap sort, the same order")
    failed += heap_lists != 4

    for i, switches in enumerate(((1, 0, 0), (0, 1, 0), (0, 0, 1))):
        ok = all(both(random_case(rng), switches, f"switch {i}", game_sort=True) for _ in range(20))
        print(f"  {'ok' if ok else 'FAIL'}  switch {['r_sort_by_distance', 'r_sort0', 'r_sort2'][i]} on: the game's sort")
    world, instances = flat_case([1, 2, 3] * 10)
    world.put(instances[7] + 0x5C, "<I", 0x7FC00000)
    ok = both((world, "gbuffer", 1, 1, world.vector(instances)), label="NaN", game_sort=True)
    print(f"  {'ok' if ok else 'FAIL'}  a NaN factor: the game's sort")

    for path in sys.argv[2:]:
        calls = sizes = 0
        ok = True
        for case in captured(path):
            ok &= both(case, label=f"{path} call {calls}")
            calls += 1
            sizes += (struct.unpack_from("<I", case[0].mem, case[4] + 4 - OBJECTS)[0]
                      - struct.unpack_from("<I", case[0].mem, case[4] - OBJECTS)[0]) // 4
        print(f"  {'ok' if ok else 'FAIL'}  {path}: {calls} captured lists ({sizes} surfaces), the same order")

    print("FAILED" if failed else "all the same")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
